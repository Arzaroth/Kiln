use crate::stack::Docker;
use crate::{config, fit, stack};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{env, fs, path::Path};

#[derive(Serialize)]
struct Settings {
    nvidia: bool,
    context: String,
    port: u16,
}

impl Settings {
    fn read(source: &str) -> Option<Self> {
        let config = stack::yaml(source).ok()?;
        let services = &config["services"];
        let settings = Self {
            nvidia: services["ollama"]["devices"].is_array(),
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
        (matches!(settings.context.as_str(), "8k" | "32k" | "128k") && settings.render() == source)
            .then_some(settings)
    }

    fn render(&self) -> String {
        let mut text = stack::TEMPLATE
            .replace("CONTEXT: 128k", &format!("CONTEXT: {}", self.context))
            .replace(
                "127.0.0.1:8080:8080",
                &format!("127.0.0.1:{}:8080", self.port),
            );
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
struct Daemon {
    docker: Docker,
    id: String,
}

impl Docker {
    async fn query(&self, args: &[&str]) -> Result<String> {
        stack::output(self.command().args(args), &[], 6).await
    }

    async fn id(&self) -> Result<String> {
        let id = self.query(&["info", "--format", "{{.ID}}"]).await?;
        ensure!(!id.trim().is_empty(), "Docker unavailable");
        Ok(id)
    }
}

async fn local_daemon() -> Result<Daemon> {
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

async fn inspect(fresh: bool, project: Option<&str>) -> Result<(Daemon, bool)> {
    ensure!(
        env::var("COMPOSE_PROJECT_NAME")
            .map_or(true, |v| v.is_empty() || Some(v.as_str()) == project),
        "Unset COMPOSE_PROJECT_NAME before deploying this project"
    );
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
    let devices = docker
        .query(&[
            "info",
            "--format",
            "{{if .DiscoveredDevices}}{{json .DiscoveredDevices}}{{else}}[]{{end}}",
        ])
        .await
        .context(diagnostic)?;
    let nvidia = serde_json::from_str::<Vec<Device>>(&devices)
        .context(diagnostic)?
        .iter()
        .any(|d| d.id == "nvidia.com/gpu=all");
    Ok((daemon, nvidia))
}

struct Catalog {
    source: String,
    daemon: Daemon,
    summary: Value,
    digest: String,
    router: Option<String>,
}

fn fingerprint(dir: &Path, manifest: &Value, source: &str) -> Result<String> {
    let mut hash = Sha256::new();
    hash.update(serde_json::to_vec(manifest)?);
    hash.update(source);
    for name in [".env", "litellm.yaml"] {
        let path = dir.join(name);
        if path.try_exists()? {
            hash.update(name);
            hash.update(fs::read(path)?);
        }
    }
    Ok(format!("{:x}", hash.finalize()))
}

async fn catalog() -> Result<Catalog> {
    let dir = config()?.join("stack");
    let fresh = !dir.try_exists()?;
    let source = if fresh {
        stack::TEMPLATE.to_owned()
    } else {
        fs::read_to_string(dir.join("compose.yaml")).context("Check stack/compose.yaml")?
    };
    let template = stack::yaml(&source)?;
    let project = template["name"].as_str();
    let (machine, capacity) = tokio::join!(inspect(fresh, project), fit::capacity("ollama", None));
    let capacity = capacity?;
    let problem = machine.as_ref().err().map(ToString::to_string);
    let (daemon, nvidia) = machine.unwrap_or_default();
    let settings = Settings::read(&source);
    let (manifest, current) = if fresh || problem.is_some() {
        (template, stack::Services::new())
    } else {
        let manifest = daemon.docker.manifest(&dir).await?;
        if let (Some(expected), Some(actual)) = (project, manifest["name"].as_str()) {
            ensure!(expected == actual, "Compose project name changed");
        }
        (manifest, daemon.docker.services().await?)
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
    let digest = fingerprint(&dir, &manifest, &source)?;
    let token = format!(
        "{:x}",
        Sha256::digest(serde_json::to_vec(&(
            &daemon, fresh, nvidia, &current, &digest
        ))?)
    );
    let summary = json!({"fresh":fresh, "settings":settings, "rows":rows, "problem":problem,
                         "token":token, "nvidia":nvidia, "ram":capacity["ram"],"gpu":capacity["gpu"]});
    Ok(Catalog {
        source,
        daemon,
        summary,
        digest,
        router: current.get("litellm").map(|s| s.id.clone()),
    })
}

pub async fn list() -> Result<Value> {
    Ok(catalog().await?.summary)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    service: String,
    token: String,
    nvidia: Option<bool>,
    context: Option<String>,
    port: Option<u16>,
}

impl Request {
    fn configure(&self, catalog: &Catalog) -> Result<String> {
        let mut settings = Settings::read(&catalog.source);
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
        Ok(settings.map_or_else(|| catalog.source.clone(), |s| s.render()))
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
            dir,
            &manifest,
            &fs::read_to_string(dir.join("compose.yaml"))?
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
    report(name, "healthCheck");
    let limit = if name == "strata" { 1800 } else { 180 };
    let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(limit);
    let mut identity = None;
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
    let catalog = catalog().await?;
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
    let source = request.configure(&catalog)?;
    let dir = config()?.join("stack");
    report(&request.service, "configureService");
    if summary["fresh"] == true {
        stack::initialize_with(&source)?;
    } else if source != catalog.source {
        let path = dir.join("compose.yaml");
        ensure!(
            !path.is_symlink() && fs::read_to_string(&path)? == catalog.source,
            "Compose file changed"
        );
        stack::write(&dir.join("compose.yaml.kiln-backup"), &catalog.source)?;
        stack::write(&path, &source)?;
    }
    let manifest = catalog.daemon.docker.manifest(&dir).await?;
    let digest = fingerprint(&dir, &manifest, &source)?;
    if summary["fresh"] == false && source == catalog.source {
        ensure!(digest == catalog.digest, "Compose configuration changed");
    }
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
