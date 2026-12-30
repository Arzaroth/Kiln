pub mod images;
pub(crate) mod registry;
use crate::stack::Docker;
use crate::{catalog, config, fit, reconfigure, stack};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{env, fs, path::Path};

const FLASH: &str = "qwen3.8-flash-next-iq2_xs";
const COMPACT: &str = "qwen4-35b-a3b-compact";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Variant {
    family: String,
    variant: String,
}

#[derive(Serialize)]
struct Choice {
    id: String,
    title: String,
    family: String,
    variant: String,
    preset: String,
}

fn choices() -> Result<Vec<Choice>> {
    let mut models = vec![];
    for (id, title, family, variant) in [
        (FLASH, "Qwen3.8 Flash Next · IQ2_XS", "qwen", "IQ2_XS"),
        (COMPACT, "Qwen4 35B · Compact", "qwen4-35b-a3b", "Compact"),
    ] {
        models.push(Choice {
            id: id.into(),
            title: title.into(),
            family: family.into(),
            variant: variant.into(),
            preset: reconfigure::preset(family, variant)?,
        });
    }
    for (id, Variant { family, variant }) in catalog::additions("strata")? {
        ensure!(
            [&id, &family, &variant]
                .into_iter()
                .all(|s| catalog::valid(s, "")),
            "Invalid Strata model in models.json"
        );
        let preset = reconfigure::preset(&family, &variant)?;
        ensure!(
            !models.iter().any(|m| m.id == id || m.preset == preset),
            "Duplicate Strata model or preset in models.json"
        );
        models.push(Choice {
            title: format!("{family} · {variant}"),
            id,
            family,
            variant,
            preset,
        });
    }
    Ok(models)
}

#[derive(Serialize)]
struct Settings {
    #[serde(skip)]
    images: Vec<(String, String)>,
    nvidia: bool,
    qwen4: bool,
    model: String,
    context: String,
    port: u16,
}

impl Settings {
    fn read(source: &str, models: &[Choice]) -> Option<Self> {
        let config = stack::yaml(source).ok()?;
        let services = &config["services"];
        let template = stack::yaml(stack::TEMPLATE).ok()?;
        let mut images = vec![];
        for name in stack::SERVICES {
            let original = template["services"][name]["image"].as_str()?;
            let actual = services[name]["image"].as_str()?;
            if original != actual {
                registry::split(name, actual)?;
                images.push((original.into(), actual.into()));
            }
        }
        let env = &services["strata"]["environment"];
        let model = models
            .iter()
            .find(|m| env["FAMILY"] == m.family && env["MODEL"] == m.variant)?;
        let settings = Self {
            images,
            nvidia: services["ollama"]["devices"].is_array(),
            qwen4: model.id == COMPACT,
            model: model.id.clone(),
            context: services["strata"]["environment"]["CONTEXT"]
                .as_str()?
                .into(),
            port: services["open-webui"]["ports"][0]
                .as_str()?
                .split(':')
                .nth(1)?
                .parse()
                .ok()?,
        };
        (matches!(settings.context.as_str(), "8k" | "32k" | "128k")
            && settings.render(model) == source)
            .then_some(settings)
    }

    fn render(&self, model: &Choice) -> String {
        let mut text = stack::TEMPLATE
            .replace("CONTEXT: 128k", &format!("CONTEXT: {}", self.context))
            .replace(
                "127.0.0.1:8080:8080",
                &format!("127.0.0.1:{}:8080", self.port),
            );
        for (original, actual) in &self.images {
            text = text.replace(original, actual);
        }
        if model.id != FLASH {
            let scalar = |s: &str| {
                if model.id == COMPACT {
                    s.to_owned()
                } else {
                    json!(s).to_string()
                }
            };
            text = text.replace(
                "FAMILY: qwen\n      MODEL: IQ2_XS",
                &format!(
                    "FAMILY: {}\n      MODEL: {}\n      PRESET: {}",
                    scalar(&model.family),
                    scalar(&model.variant),
                    model.preset
                ),
            );
        }
        if self.nvidia {
            text = text.replace(
                "    healthcheck:",
                "    devices:\n      - nvidia.com/gpu=all\n    healthcheck:",
            );
        }
        text
    }
}

#[derive(Default, Serialize)]
pub(crate) struct Daemon {
    pub(crate) docker: Docker,
    pub(crate) id: String,
}

impl Docker {
    async fn query(&self, args: &[&str]) -> Result<String> {
        stack::output(self.command().args(args), &[], 6).await
    }

    async fn id(&self) -> Result<String> {
        let id = self.query(&["info", "--format", "{{.ID}}"]).await?;
        ensure!(!id.trim().is_empty(), "Docker unavailable");
        Ok(id.trim().to_owned())
    }
}

pub(crate) async fn local_daemon() -> Result<Daemon> {
    let host = match (env::var("DOCKER_CONTEXT"), env::var("DOCKER_HOST")) {
        (Err(_), Ok(host)) if !host.is_empty() => host,
        _ => {
            Docker::default()
                .query(&[
                    "context",
                    "inspect",
                    "--format",
                    "{{.Endpoints.docker.Host}}",
                ])
                .await?
        }
    };
    ensure!(host.starts_with("unix://"), "Select a local Docker context");
    let docker = Docker(Some(host.trim().into()));
    let id = docker.id().await?;
    Ok(Daemon { docker, id })
}

#[derive(Deserialize)]
struct Device {
    #[serde(rename = "ID")]
    id: String,
}

#[derive(Deserialize)]
struct Info {
    #[serde(rename = "ID")]
    id: String,
    #[serde(rename = "DiscoveredDevices")]
    devices: Option<Vec<Device>>,
}

async fn inspect(fresh: bool) -> Result<(Daemon, bool)> {
    let daemon = local_daemon()
        .await
        .context("Check local Docker access and context")?;
    let docker = &daemon.docker;
    docker
        .query(&["compose", "version"])
        .await
        .context("Install Docker with Compose v2")?;
    if fresh {
        for resource in ["container", "network", "volume"] {
            let mut args = vec![
                resource,
                "ls",
                "-q",
                "--filter",
                "label=com.docker.compose.project=kiln",
            ];
            if resource == "container" {
                args.push("-a")
            }
            ensure!(
                docker.query(&args).await?.trim().is_empty(),
                "Docker project kiln already exists. Review it before initializing."
            );
        }
    }
    let diagnostic = "Cannot check GPU devices. Check Docker access and CDI support.";
    let raw = docker
        .query(&["info", "--format", "{{json .}}"])
        .await
        .context(diagnostic)?;
    let info: Info = serde_json::from_str(&raw).context(diagnostic)?;
    ensure!(daemon.id == info.id, "Docker daemon changed");
    let nvidia = info
        .devices
        .unwrap_or_default()
        .iter()
        .any(|d| d.id == "nvidia.com/gpu=all");
    Ok((daemon, nvidia))
}

struct Catalog {
    source: String,
    daemon: Daemon,
    summary: Value,
    manifest: Value,
    inputs: [u8; 32],
    router: Option<String>,
    current: stack::Services,
}

fn inputs(dir: &Path) -> Result<[u8; 32]> {
    let mut hash = Sha256::new();
    for name in [".env", "litellm.yaml"] {
        let path = dir.join(name);
        if path.try_exists()? {
            hash.update(name);
            hash.update(Sha256::digest(fs::read(path)?));
        }
    }
    Ok(hash.finalize().into())
}

fn fingerprint(manifest: &Value, source: &str, inputs: &[u8; 32]) -> Result<String> {
    let payload = serde_json::to_vec(&(manifest, source, inputs))?;
    Ok(format!("{:x}", Sha256::digest(payload)))
}

async fn catalog() -> Result<Catalog> {
    catalog_with(&[]).await
}

async fn catalog_with(models: &[Choice]) -> Result<Catalog> {
    let dir = config()?.join("stack");
    let fresh = !dir.try_exists()?;
    let source = if fresh {
        stack::TEMPLATE.to_owned()
    } else {
        fs::read_to_string(dir.join("compose.yaml")).context("Check stack/compose.yaml")?
    };
    let template = stack::yaml(&source)?;
    let project = template["name"].as_str().filter(|name| !name.contains('$'));
    let (machine, capacity) = tokio::join!(inspect(fresh), fit::capacity("ollama", None));
    let capacity = capacity?;
    let mut problem = machine.as_ref().err().map(ToString::to_string);
    let (daemon, nvidia) = machine.unwrap_or_default();
    let settings = Settings::read(&source, models);
    let manifest = if fresh || problem.is_some() {
        template
    } else {
        let manifest = daemon.docker.manifest(&dir).await?;
        if let Some(expected) = project {
            ensure!(manifest["name"] == expected, "Compose project name changed");
        }
        manifest
    };
    if env::var("COMPOSE_PROJECT_NAME").is_ok_and(|v| !v.is_empty() && manifest["name"] != v) {
        problem = Some("Unset COMPOSE_PROJECT_NAME before deploying this project".into());
    }
    let current = if fresh || problem.is_some() {
        stack::Services::new()
    } else {
        daemon.docker.services().await?
    };
    let definitions = &manifest["services"];
    let mut rows = vec![];
    for name in stack::SERVICES {
        let service = &definitions[name];
        let image = service["image"].as_str().unwrap_or_default();
        let state = if let Some(entry) = current.get(name) {
            if entry.running {
                entry.health.as_str()
            } else {
                "stopped"
            }
        } else if image.is_empty() {
            "undefinedService"
        } else if name == "strata" && settings.is_some() && !nvidia {
            "needsNvidia"
        } else if name != "litellm"
            && current
                .get("litellm")
                .is_some_and(|s| !s.running || !matches!(s.health.as_str(), "healthy" | "running"))
        {
            "startRouter"
        } else if name != "litellm" && !definitions["litellm"]["image"].is_string() {
            "missingRouter"
        } else {
            "available"
        };
        let image = image.split_once('@').map_or(image, |(tag, _)| tag);
        rows.push(json!({"id":name,"image":image,"state":state,
            "router":name != "litellm" && !current.contains_key("litellm")}));
    }
    let inputs = inputs(&dir)?;
    let digest = fingerprint(&manifest, &source, &inputs)?;
    let token = format!(
        "{:x}",
        Sha256::digest(serde_json::to_vec(&(
            &daemon, fresh, nvidia, &current, &digest, &models
        ))?)
    );
    let summary = json!({"fresh":fresh, "settings":settings, "strata":models, "rows":rows, "problem":problem,
                         "token":token, "nvidia":nvidia, "ram":capacity["ram"],"gpu":capacity["gpu"]});
    Ok(Catalog {
        source,
        daemon,
        summary,
        manifest,
        inputs,
        router: current.get("litellm").map(|s| s.id.clone()),
        current,
    })
}

pub async fn list() -> Result<Value> {
    Ok(catalog_with(&choices()?).await?.summary)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    service: String,
    token: String,
    nvidia: Option<bool>,
    qwen4: Option<bool>,
    model: Option<String>,
    context: Option<String>,
    port: Option<u16>,
}

impl Request {
    fn configured_manifest(&self, mut manifest: Value, source: &str) -> Result<Value> {
        let service = &mut manifest["services"][&self.service];
        match self.service.as_str() {
            "ollama" if self.nvidia == Some(true) => {
                service["devices"] = json!([{"source":"nvidia.com/gpu=all","target":"nvidia.com/gpu=all","permissions":"rwm"}]);
            }
            "ollama" => {
                service
                    .as_object_mut()
                    .context("Missing Ollama service")?
                    .remove("devices");
            }
            "strata" => {
                let selected = &stack::yaml(source)?["services"]["strata"]["environment"];
                let env = service["environment"]
                    .as_object_mut()
                    .context("Missing Strata environment")?;
                for key in ["CONTEXT", "FAMILY", "MODEL", "PRESET"] {
                    if selected[key].is_null() {
                        env.remove(key);
                    } else {
                        env.insert(key.into(), selected[key].clone());
                    }
                }
            }
            _ => {
                let port = service
                    .pointer_mut("/ports/0/published")
                    .context("Missing WebUI port")?;
                *port = json!(self.port.context("Missing port")?.to_string());
            }
        }
        Ok(manifest)
    }

    fn configure<'a>(
        &self,
        catalog: &Catalog,
        models: &'a [Choice],
    ) -> Result<(String, Option<&'a str>)> {
        let mut settings = Settings::read(&catalog.source, models);
        ensure!(
            (self.qwen4.is_none() && self.model.is_none())
                || (self.service == "strata"
                    && settings.is_some()
                    && !(self.qwen4.is_some() && self.model.is_some())),
            "Model selection requires the Strata template"
        );
        match (self.service.as_str(), &mut settings) {
            ("ollama", Some(s)) => {
                s.nvidia = self.nvidia.context("Select CPU or NVIDIA")?;
                ensure!(
                    !s.nvidia || catalog.summary["nvidia"] == true,
                    "NVIDIA CDI is unavailable"
                );
            }
            ("strata", Some(s)) => {
                let context = self.context.as_deref().context("Select a context")?;
                ensure!(
                    matches!(context, "8k" | "32k" | "128k"),
                    "Invalid Strata context"
                );
                s.context = context.into();
                if let Some(id) = &self.model {
                    s.model = id.clone();
                } else if let Some(compact) = self.qwen4 {
                    s.model = if compact { COMPACT } else { FLASH }.into();
                }
            }
            ("open-webui", Some(s)) => {
                s.port = self
                    .port
                    .filter(|n| *n >= 1024)
                    .context("Choose port 1024 to 65535")?;
                std::net::TcpListener::bind(("127.0.0.1", s.port))
                    .context("WebUI port unavailable")?;
            }
            _ => ensure!(
                self.nvidia.is_none() && self.context.is_none() && self.port.is_none(),
                "This service uses existing configuration"
            ),
        }
        let Some(settings) = settings else {
            return Ok((catalog.source.clone(), None));
        };
        let model = models
            .iter()
            .find(|m| m.id == settings.model)
            .context("Unknown Strata model")?;
        Ok((
            settings.render(model),
            (model.id != FLASH).then_some(model.id.as_str()),
        ))
    }
}

fn report(service: &str, stage: &str) {
    println!("{}", json!({"service":service,"stage":stage}));
}

async fn verify(
    dir: &Path,
    daemon: &Daemon,
    digest: &str,
    name: &str,
    router: Option<&str>,
) -> Result<()> {
    ensure!(
        daemon.docker.id().await? == daemon.id,
        "Docker daemon changed"
    );
    let manifest = daemon.docker.manifest(dir).await?;
    ensure!(
        fingerprint(
            &manifest,
            &fs::read_to_string(dir.join("compose.yaml"))?,
            &inputs(dir)?
        )? == digest,
        "Compose configuration changed"
    );
    let current = daemon.docker.services().await?;
    if let Some(id) = router {
        ensure!(
            current.get("litellm").is_some_and(|s| s.id == id
                && s.running
                && matches!(s.health.as_str(), "healthy" | "running")),
            "LiteLLM changed or became unavailable"
        );
    }
    ensure!(!current.contains_key(name), "Service already exists");
    Ok(())
}

async fn deploy(
    dir: &Path,
    daemon: &Daemon,
    digest: &str,
    name: &str,
    router: Option<&str>,
) -> Result<String> {
    verify(dir, daemon, digest, name, router).await?;
    report(name, "pullImage");
    daemon
        .docker
        .compose(dir, &["pull", "--quiet", "--policy", "missing", name], 3600)
        .await
        .with_context(|| {
            format!("Cannot pull the {name} image. Check Docker access and disk space.")
        })?;
    verify(dir, daemon, digest, name, router).await?;
    report(name, "startContainer");
    daemon
        .docker
        .compose(
            dir,
            &[
                "up",
                "-d",
                "--no-deps",
                "--no-build",
                "--no-recreate",
                "--pull",
                "never",
                name,
            ],
            300,
        )
        .await
        .with_context(|| format!("Cannot start {name}. Check Docker ports and devices."))?;
    health(daemon, name, None).await
}

async fn health(daemon: &Daemon, name: &str, mut identity: Option<String>) -> Result<String> {
    report(name, "healthCheck");
    let limit = if name == "strata" { 1800 } else { 180 };
    let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(limit);
    loop {
        let services = daemon.docker.services().await?;
        let entry = services.get(name).context("Container disappeared")?;
        ensure!(
            identity.get_or_insert_with(|| entry.id.clone()) == &entry.id,
            "Container changed"
        );
        ensure!(
            entry.running && entry.health != "unhealthy",
            "{name} failed its health check. Inspect Services and Docker logs."
        );
        if matches!(entry.health.as_str(), "healthy" | "running") {
            report(name, &entry.health);
            return Ok(entry.id.clone());
        }
        ensure!(
            tokio::time::Instant::now() < deadline,
            "Still starting. Check Services for status."
        );
        tokio::time::sleep(std::time::Duration::from_secs(2)).await;
    }
}

pub async fn install(data: &str) -> Result<()> {
    let request: Request = serde_json::from_str(data)?;
    let _lock = stack::install_lock()?;
    let models = choices()?;
    let catalog = catalog_with(&models).await?;
    let summary = &catalog.summary;
    ensure!(
        summary["problem"].is_null() && summary["token"] == request.token,
        "Deployment changed. Refresh and review it again."
    );
    let row = summary["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["id"] == request.service && r["state"] == "available")
        .context("Service unavailable or already deployed")?;
    let (source, model) = request.configure(&catalog, &models)?;
    let dir = config()?.join("stack");
    report(&request.service, "configureService");
    let digest = if summary["fresh"] == true {
        let route = model.map(|id| (if id == COMPACT { "qwen4-35b" } else { id }, id));
        stack::initialize_with(&source, route)?;
        let inputs = inputs(&dir)?;
        let manifest = catalog.daemon.docker.manifest(&dir).await?;
        ensure!(manifest["name"] == "kiln", "Compose project name changed");
        fingerprint(&manifest, &source, &inputs)?
    } else if source != catalog.source {
        let expected = request.configured_manifest(catalog.manifest, &source)?;
        ensure!(
            inputs(&dir)? == catalog.inputs,
            "Compose configuration changed"
        );
        let path = dir.join("compose.yaml");
        ensure!(
            !path.is_symlink() && fs::read_to_string(&path)? == catalog.source,
            "Compose file changed"
        );
        stack::write(&dir.join("compose.yaml.kiln-backup"), &catalog.source)?;
        stack::write(&path, &source)?;
        fingerprint(&expected, &source, &catalog.inputs)?
    } else {
        fingerprint(&catalog.manifest, &source, &catalog.inputs)?
    };
    let router = if row["router"] == true {
        Some(deploy(&dir, &catalog.daemon, &digest, "litellm", None).await?)
    } else {
        catalog.router
    };
    deploy(
        &dir,
        &catalog.daemon,
        &digest,
        &request.service,
        router.as_deref(),
    )
    .await?;
    Ok(())
}
