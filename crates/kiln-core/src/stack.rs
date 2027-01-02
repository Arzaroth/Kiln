use crate::{config, private_dir};
use anyhow::{Context, Result, bail, ensure};
use serde::Serialize;
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    fs,
    io::{Read, Write},
    os::unix::fs::symlink,
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};
use tokio::{io::AsyncWriteExt, process::Command};

pub const SERVICES: [&str; 4] = ["ollama", "strata", "litellm", "open-webui"];
pub const GPU: [&str; 2] = ["ollama", "strata"];

#[derive(Debug, Serialize, Clone, PartialEq)]
pub struct Service {
    pub id: String,
    pub running: bool,
    pub health: String,
    pub image: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}
pub type Services = BTreeMap<String, Service>;

pub fn secret() -> Result<String> {
    let mut bytes = [0u8; 32];
    fs::File::open("/dev/urandom")?.read_exact(&mut bytes)?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

pub fn write(path: &Path, data: impl AsRef<[u8]>) -> Result<()> {
    let mut staged = tempfile::NamedTempFile::new_in(path.parent().context("Missing parent")?)?;
    staged.write_all(data.as_ref())?;
    staged.persist(path)?;
    Ok(())
}

pub async fn output(cmd: &mut Command, input: &[u8], seconds: u64) -> Result<String> {
    let program = cmd.as_std().get_program().to_string_lossy().to_string();
    let task = async {
        let mut child = cmd
            .kill_on_drop(true)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        let mut pipe = child.stdin.take().unwrap();
        let send = async {
            pipe.write_all(input).await?;
            drop(pipe);
            Ok::<_, std::io::Error>(())
        };
        let ((), result) = tokio::try_join!(send, child.wait_with_output())?;
        ensure!(result.status.success(), "{program} command failed");
        Ok(String::from_utf8(result.stdout)?)
    };
    tokio::time::timeout(Duration::from_secs(seconds), task)
        .await
        .context("Command timed out")?
}

#[derive(Default, Serialize)]
pub(crate) struct Docker(pub Option<String>);

impl Docker {
    pub fn command(&self) -> Command {
        let mut command = Command::new("docker");
        if let Some(host) = &self.0 {
            command
                .env("DOCKER_HOST", host)
                .env_remove("DOCKER_CONTEXT")
                .env_remove("COMPOSE_PROJECT_NAME")
                .env("COMPOSE_REMOVE_ORPHANS", "false");
        }
        command
    }

    pub async fn compose(&self, dir: &Path, args: &[&str], seconds: u64) -> Result<String> {
        output(
            self.command()
                .args(["compose", "--project-directory"])
                .arg(dir)
                .arg("-f")
                .arg(dir.join("compose.yaml"))
                .args(["--profile", "*"])
                .args(args),
            &[],
            seconds,
        )
        .await
    }

    pub async fn manifest(&self, dir: &Path) -> Result<Value> {
        let text = self
            .compose(dir, &["config", "--format", "json"], 15)
            .await?;
        let mut config: Value = serde_json::from_str(&text)?;
        for service in config["services"]
            .as_object_mut()
            .context("Invalid Compose file")?
            .values_mut()
        {
            if let Some(vols) = service.get_mut("volumes").and_then(Value::as_array_mut) {
                for vol in vols.iter_mut().filter(|v| v["type"] == "bind") {
                    ensure!(
                        vol["source"].as_str().map(Path::new) == Some(&dir.join("litellm.yaml")),
                        "Unexpected bind mount in deployment"
                    );
                    vol["source"] = json!("litellm.yaml");
                }
            }
        }
        Ok(config)
    }

    pub async fn services(&self) -> Result<Services> {
        let folder = config()?.join("stack");
        let mut result = Services::new();
        if !folder.exists() {
            return Ok(result);
        }
        for line in self
            .compose(&folder, &["ps", "-a", "--format", "json"], 15)
            .await?
            .lines()
            .filter(|l| !l.is_empty())
        {
            let row: Value = serde_json::from_str(line)?;
            let field = |key: &str| row[key].as_str().unwrap_or_default();
            let (name, id) = (field("Service"), field("ID"));
            if !SERVICES.contains(&name)
                || !(12..=64).contains(&id.len())
                || !id.bytes().all(|c| c.is_ascii_hexdigit())
            {
                continue;
            }
            if field("Labels").split(',').any(|label| {
                label
                    .trim()
                    .eq_ignore_ascii_case("com.docker.compose.oneoff=true")
            }) {
                continue;
            }
            ensure!(
                !result.contains_key(name),
                "Multiple containers for service {name}"
            );
            let mut url = None;
            for port in row["Publishers"].as_array().into_iter().flatten() {
                if name == "open-webui"
                    && port["TargetPort"] == 8080
                    && let Some(n) = port["PublishedPort"]
                        .as_u64()
                        .filter(|p| (1..=65535).contains(p))
                {
                    let host = match port["URL"].as_str().unwrap_or_default() {
                        "" | "0.0.0.0" | "::" => "127.0.0.1",
                        other => other,
                    };
                    let addr: std::net::IpAddr = host.parse()?;
                    url = Some(format!(
                        "http://{}",
                        std::net::SocketAddr::new(addr, n as u16)
                    ));
                }
            }
            let health = if field("Health").is_empty() {
                field("State")
            } else {
                field("Health")
            };
            result.insert(
                name.to_owned(),
                Service {
                    id: id.into(),
                    running: field("State") == "running",
                    image: field("Image").into(),
                    health: health.into(),
                    url,
                },
            );
        }
        Ok(result)
    }
}

pub async fn compose(dir: &Path, args: &[&str], seconds: u64) -> Result<String> {
    Docker::default().compose(dir, args, seconds).await
}

pub async fn manifest(dir: &Path) -> Result<Value> {
    Docker::default().manifest(dir).await
}

pub async fn services() -> Result<Services> {
    Docker::default().services().await
}

pub fn install_lock() -> Result<fs::File> {
    let lock = fs::File::options()
        .create(true)
        .append(true)
        .open(private_dir()?.join("install.lock"))?;
    lock.try_lock()
        .context("Another Kiln installation is in progress")?;
    Ok(lock)
}

pub(crate) const TEMPLATE: &str = include_str!("../templates/compose.yaml");

pub fn initialize() -> Result<PathBuf> {
    initialize_with(TEMPLATE, None)
}

pub(crate) fn initialize_with(compose: &str, route: Option<(&str, &str)>) -> Result<PathBuf> {
    let root = private_dir()?;
    let target = root.join("stack");
    ensure!(!target.exists(), "A Kiln deployment already exists");
    let temp = tempfile::tempdir_in(root)?;
    let mut routes = include_str!("../templates/litellm.yaml").to_owned();
    if let Some((alias, model)) = route {
        routes = routes
            .replace(
                "model_name: qwen3.8-flash",
                &format!("model_name: {}", json!(alias)),
            )
            .replace(
                "model: openai/qwen3.8-flash-next-iq2_xs",
                &format!("model: openai/{model}"),
            );
    }
    for (name, data) in [("compose.yaml", compose), ("litellm.yaml", &routes)] {
        write(&temp.path().join(name), data)?;
    }
    write(
        &temp.path().join(".env"),
        format!(
            "LITELLM_MASTER_KEY=sk-{}\nSTRATA_API_KEY={}\n",
            secret()?,
            secret()?
        ),
    )?;
    fs::rename(temp.path(), &target)?;
    Ok(target)
}

pub async fn adopt(source: &Path) -> Result<PathBuf> {
    let source = source.canonicalize()?;
    let root = private_dir()?;
    let target = root.join("stack");
    ensure!(!target.exists(), "A Kiln deployment already exists");
    let original = manifest(&source).await?;
    ensure!(
        original["services"]
            .as_object()
            .unwrap()
            .keys()
            .all(|n| SERVICES.contains(&n.as_str())),
        "Unexpected service in Compose project"
    );
    let stage = tempfile::tempdir_in(root)?;
    let files = ["compose.yaml", "litellm.yaml", ".env", ".env.example"]
        .into_iter()
        .filter(|name| source.join(name).is_file())
        .collect::<Vec<_>>();
    for file in &files {
        let path = source.join(file);
        ensure!(!path.is_symlink(), "Expected ordinary deployment files");
        fs::hard_link(path, stage.path().join(file))?;
    }
    ensure!(
        manifest(stage.path()).await? == original,
        "Moving would change Compose configuration"
    );
    let links = tempfile::tempdir_in(&source)?;
    for file in &files {
        symlink(target.join(file), links.path().join(file))?;
    }
    fs::rename(stage.path(), &target)?;
    let mut moved = Vec::new();
    let outcome = async {
        for file in &files {
            fs::rename(links.path().join(file), source.join(file))?;
            moved.push(*file);
        }
        ensure!(
            manifest(&source).await? == original,
            "Original Compose commands would change"
        );
        Ok::<(), anyhow::Error>(())
    }
    .await;
    if let Err(e) = outcome {
        for file in moved {
            fs::rename(target.join(file), source.join(file))?;
        }
        fs::rename(&target, stage.path())?;
        return Err(e);
    }
    Ok(target)
}

pub fn yaml(text: &str) -> Result<Value> {
    serde_yaml::from_str(text).map_err(|_| anyhow::anyhow!("Check deployment YAML"))
}

pub fn routes() -> Result<Vec<Value>> {
    let path = config()?.join("stack/litellm.yaml");
    if !path.exists() {
        return Ok(vec![]);
    }
    let data = yaml(&fs::read_to_string(path)?)?;
    let mut fallback = BTreeMap::new();
    for entry in data["router_settings"]["fallbacks"]
        .as_array()
        .into_iter()
        .flatten()
    {
        if let Some(map) = entry.as_object() {
            fallback.extend(map.iter());
        }
    }
    let mut routes = vec![];
    for entry in data["model_list"].as_array().context("Invalid routes")? {
        if entry["model_info"]["hidden"] == true {
            continue;
        }
        let name = entry["model_name"].as_str().context("Missing model name")?;
        let targets = fallback
            .get(&name.to_string())
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();
        routes.push(json!({
            "name": name,
            "model": entry["litellm_params"]["model"],
            "fallbacks": targets
        }));
    }
    Ok(routes)
}

pub async fn control(
    action: &str,
    name: &str,
    current: &Services,
    expected: Option<&str>,
) -> Result<()> {
    let service = current.get(name).context("Service unavailable")?;
    ensure!(
        matches!(action, "start" | "stop") && expected.is_none_or(|id| id == service.id),
        "Container changed. Refresh and retry."
    );
    output(Command::new("docker").args([action, &service.id]), &[], 150).await?;
    Ok(())
}

pub async fn switch(name: &str, current: &Services) -> Result<()> {
    let other = GPU.iter().find(|n| **n != name).unwrap();
    let target = current.get(name).context("Target is not deployed")?;
    let paused = current.get(*other).is_some_and(|s| s.running);
    if paused {
        control("stop", other, current, None).await?;
    }
    if !target.running
        && let Err(e) = control("start", name, current, None).await
    {
        if paused {
            control("start", other, current, None).await?;
        }
        return Err(e);
    }
    Ok(())
}

pub async fn gaming(on: bool, current: &Services) -> Result<()> {
    let _lock = install_lock()?;
    let path = config()?.join("paused.json");
    if on {
        if path.exists() {
            bail!("Gaming mode is already active")
        }
        write(&path, b"{}")?;
        if let Err(error) = crate::studio::pause_for_game().await {
            fs::remove_file(&path)
                .with_context(|| format!("{error:#}. Could not clear the gaming marker"))?;
            return Err(error);
        }
        let mut paused = BTreeMap::new();
        for name in GPU {
            if let Some(service) = current.get(name).filter(|s| s.running) {
                paused.insert(name, &service.id);
                write(&path, serde_json::to_vec(&paused)?)?;
                control("stop", name, current, None).await?;
            }
        }
    } else if path.exists() {
        let paused: Value = serde_json::from_slice(&fs::read(&path)?)?;
        for name in GPU {
            if current
                .get(name)
                .is_some_and(|s| !s.running && paused[name] == s.id)
            {
                control("start", name, current, None).await?;
            }
        }
        fs::remove_file(path)?;
        crate::studio::resume_after_game()
            .await
            .context("Gaming mode is off but the managed engine did not restart. Open Launcher")?;
    }
    Ok(())
}
