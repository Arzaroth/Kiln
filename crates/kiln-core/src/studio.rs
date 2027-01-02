use crate::{
    config, gateway, knowledge, memory, private_dir,
    runtime::{self, Endpoint},
    stack::{self, output},
    wire,
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs,
    os::unix::fs::DirBuilderExt,
    path::{Path, PathBuf},
    sync::LazyLock,
};
use tokio::process::Command;

mod abilities;
mod bench;
mod front;
pub(crate) mod library;
mod llama;
mod packs;
mod router;
mod switch;
mod tune;
pub(crate) use abilities::installed;
pub(crate) use switch::{activate, switchable};

type Asset = (String, u64, String);
static ASSETS: LazyLock<BTreeMap<String, Asset>> =
    LazyLock::new(|| serde_json::from_str(include_str!("studio/assets.json")).unwrap());
pub(crate) fn endpoint_name(kind: &str) -> &'static str {
    if kind == llama::ENGINE {
        "kiln-llama"
    } else {
        "kiln-basalt"
    }
}

#[derive(Serialize, Deserialize, Default, Clone)]
#[serde(default, deny_unknown_fields)]
struct Request {
    action: String,
    engine: String,
    model: String,
    client: String,
    port: u16,
    context: u64,
    kv: String,
    reserve: u32,
    ram: u32,
    profile: String,
    spec: Option<u8>,
    token: String,
    unload: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    switch: bool,
    #[serde(skip_serializing_if = "String::is_empty")]
    text: String,
}
fn root() -> Result<PathBuf> {
    Ok(config()?.join("studio"))
}
fn read(name: &str) -> Result<Value> {
    let file = root()?.join(name);
    Ok(if file.exists() {
        serde_json::from_slice(&fs::read(file)?)?
    } else {
        Value::Null
    })
}
fn save(name: &str, data: &Value) -> Result<()> {
    stack::write(&root()?.join(name), serde_json::to_vec(data)?)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Instance {
    id: String,
    fingerprint: String,
}

fn fingerprint(key: &str) -> String {
    format!("{:x}", Sha256::digest(key))
}

impl Instance {
    pub(crate) fn key(&self) -> Result<String> {
        let key = fs::read_to_string(root()?.join("key"))?;
        ensure!(
            fingerprint(&key) == self.fingerprint && read("active")?["id"] == self.id,
            "Engine session expired"
        );
        Ok(key)
    }
}

fn endpoint(engine: &str, port: u16, instance: Instance) -> Endpoint {
    Endpoint {
        kind: engine.trim_end_matches("-sm80").into(),
        port,
        key_env: None,
        managed: Some(instance),
        context: None,
        service: None,
        container: None,
    }
}

fn request(state: &Value) -> Result<Request> {
    let mut request = state["request"].clone();
    if let Some(fields) = request.as_object_mut() {
        fields.remove("cuda");
    }
    Ok(serde_json::from_value(request)?)
}

pub(crate) fn managed() -> Result<Option<Endpoint>> {
    let state = read("active")?;
    if state.is_null() {
        return Ok(None);
    }
    let r = request(&state)?;
    let id = unit_id(&state)?.to_owned();
    let fingerprint = match state.get("key_fingerprint") {
        Some(value) => value
            .as_str()
            .context("Invalid key fingerprint")?
            .to_owned(),
        None => fingerprint(&fs::read_to_string(root()?.join("key"))?),
    };
    let mut server = endpoint(&r.engine, r.port, Instance { id, fingerprint });
    if r.engine == llama::ENGINE {
        server.context = Some(r.context);
    }
    Ok(Some(server))
}

fn engine_asset(name: &str) -> Result<&'static Asset> {
    ASSETS
        .get(name)
        .filter(|_| name.starts_with("basalt"))
        .context("Unknown engine")
}

fn engine_dir(name: &str) -> Result<PathBuf> {
    let hash = &engine_asset(name)?.2;
    Ok(root()?.join(format!("{name}-{}", &hash[..12])))
}

fn pack_path(name: &str) -> Result<PathBuf> {
    ensure!(crate::catalog::valid(name, ""), "Invalid Basalt pack name");
    Ok(root()?.join(format!("{name}.basalt")))
}

async fn gpu() -> Value {
    let raw = output(
        Command::new("nvidia-smi").args([
            "--query-gpu=name,compute_cap,uuid,memory.total,memory.free",
            "--format=csv,noheader,nounits",
            "-i",
            "0",
        ]),
        &[],
        5,
    )
    .await
    .unwrap_or_default();
    let v: Vec<_> = raw.trim().split(',').map(str::trim).collect();
    if let [name, cap, id, total, free] = v.as_slice() {
        let engines: &[&str] = match *cap {
            "12.0" => &["basalt"],
            "8.9" => &["basalt-rtx40", "basalt-ada"],
            "8.0" => &["basalt-ampere-sm80"],
            "8.6" => &["basalt-ampere"],
            _ => &[],
        };
        return json!({"name":name,"id":id,"engines":engines,"total":total.parse::<u32>().ok(),"free":free.parse::<u32>().ok()});
    }
    json!({"engines":[]})
}

async fn status() -> Result<Value> {
    let card = gpu().await;
    let active = read("active")?;
    let unit = if active.is_null() {
        None
    } else {
        let engine = active["request"]["engine"].as_str().unwrap_or_default();
        Some((endpoint_name(engine), unit(&active)?))
    };
    let usage = memory::snapshot(unit, &stack::services().await.unwrap_or_default())
        .await
        .unwrap_or_default();
    let (mut packs, mut problem) = match packs::list() {
        Ok(rows) => (rows, None),
        Err(error) => (vec![], Some(error.to_string())),
    };
    let mut installed = vec![];
    for name in ASSETS.keys().filter(|name| name.starts_with("basalt")) {
        let path = engine_dir(name)?;
        if path.join("ready").is_file() && path.join("bin/basalt").is_file() {
            installed.push(name.as_str())
        }
    }
    let mut gguf = if card["id"].is_string() && cfg!(target_arch = "x86_64") {
        if llama::bin()?.join("llama-server").is_file() {
            installed.push(llama::ENGINE);
        }
        llama::list().unwrap_or_else(|e| {
            problem = Some(e.to_string());
            vec![]
        })
    } else {
        vec![]
    };
    if let (Some(vram), Some(ram)) = (card["total"].as_u64(), usage["system"]["total"].as_u64()) {
        for row in packs.iter_mut().chain(&mut gguf) {
            row["fit"] = json!(memory::placement(
                row["size"].as_u64().unwrap_or_default(),
                vram,
                ram
            ));
        }
    }
    let mut links = read("frontends")?;
    if let Some(items) = links.as_object_mut() {
        for item in items.values_mut() {
            *item = json!({"port":item["port"],"model":item["model"],"pending":item["pending"]});
        }
    }
    let history = read("history")?;
    Ok(
        json!({"gateway":gateway::status()?,"abilities":abilities::list(&card),"knowledge":knowledge::status()?,"gpu":card,"packs":packs,"gguf":gguf,"problem":problem,"installed":installed,"active":active["request"],"memory":usage,
        "profiles":read("profiles")?,"history":history,"frontends":links}),
    )
}

fn file_identity(file: &Path) -> Result<Option<[u64; 5]>> {
    use std::os::unix::fs::MetadataExt;
    if !file.try_exists()? {
        return Ok(None);
    }
    let m = file.metadata()?;
    Ok((m.is_file() && m.len() > 0).then(|| {
        [
            m.dev(),
            m.ino(),
            m.len(),
            m.ctime() as u64,
            m.ctime_nsec() as u64,
        ]
    }))
}

async fn checksum(path: &Path) -> Result<String> {
    let output = output(Command::new("sha256sum").arg(path), &[], 1800).await?;
    Ok(output
        .split_whitespace()
        .next()
        .context("Missing SHA-256 digest")?
        .to_owned())
}

async fn download(work: &Path, url: &str, size: u64, hash: &str) -> Result<PathBuf> {
    let file = work.join("download");
    wire::progress("download", 0, size);
    let mut command = Command::new("curl");
    let transfer = output(
        command
            .args([
                "-q",
                "--fail",
                "--silent",
                "--location",
                "--proto",
                "=https",
                "--retry",
                "2",
                "--output",
            ])
            .arg(&file)
            .arg(url),
        &[],
        43200,
    );
    tokio::pin!(transfer);
    loop {
        tokio::select! {
            result = &mut transfer => {
                result?;
                break;
            }
            _ = tokio::time::sleep(std::time::Duration::from_secs(1)) => {
                wire::progress("download", file.metadata().map_or(0, |m| m.len()), size)
            }
        }
    }
    ensure!(file.metadata()?.len() == size, "Incomplete download");
    ensure!(checksum(&file).await? == hash, "Download checksum mismatch");
    wire::progress("download", size, size);
    Ok(file)
}

async fn fetch(dest: &Path, asset: &Asset, engine: bool, replace: bool) -> Result<()> {
    let (url, size, hash) = asset;
    if dest.exists() && !replace {
        return Ok(());
    }
    let work = tempfile::tempdir_in(root()?)?;
    let file = match library::local_copy(asset)? {
        Some(source) if !engine && source != dest => {
            let copy = work.path().join("copy");
            output(
                Command::new("cp")
                    .arg("--reflink=auto")
                    .arg("--")
                    .arg(source)
                    .arg(&copy),
                &[],
                3600,
            )
            .await?;
            if checksum(&copy).await? == *hash {
                copy
            } else {
                download(work.path(), url, *size, hash).await?
            }
        }
        _ => download(work.path(), url, *size, hash).await?,
    };
    if engine {
        let unpack = work.path().join("unpack");
        fs::create_dir(&unpack)?;
        output(
            Command::new("tar")
                .args(["--no-same-owner", "-xzf"])
                .arg(file)
                .arg("-C")
                .arg(&unpack),
            &[],
            180,
        )
        .await?;
        let source = std::iter::once(unpack.clone())
            .chain(fs::read_dir(&unpack)?.flatten().map(|e| e.path()))
            .find(|p| p.join("bin/basalt").is_file() && p.join("pyproject.toml").is_file())
            .context("Unsupported release layout")?;
        fs::rename(source, dest)?;
    } else {
        fs::rename(file, dest)?;
    }
    Ok(())
}

async fn install(r: &Request, plan: &Value) -> Result<()> {
    let dir = engine_dir(&r.engine)?;
    fetch(&dir, engine_asset(&r.engine)?, true, false).await?;
    wire::progress("verify", 0, 0);
    output(
        Command::new("uv")
            .current_dir(&dir)
            .env_remove("UV_PROJECT_ENVIRONMENT")
            .args(["sync", "--frozen"]),
        &[],
        1800,
    )
    .await
    .context("Check uv and Python dependencies")?;
    output(
        Command::new("./bin/basalt")
            .current_dir(&dir)
            .args(["doctor", "--port", "0"]),
        &[],
        120,
    )
    .await
    .context("Basalt doctor failed. Check CUDA 13, cuBLAS and the NVIDIA driver")?;
    stack::write(&dir.join("ready"), "ok")?;
    if let Some(asset) = serde_json::from_value::<Option<Asset>>(plan["pack"].clone())? {
        fetch(
            &pack_path(&r.model)?,
            &asset,
            false,
            plan["replace"] == true,
        )
        .await?;
    }
    Ok(())
}

fn unit_id(active: &Value) -> Result<&str> {
    active["id"]
        .as_str()
        .filter(|s| s.len() == 32 && s.bytes().all(|c| c.is_ascii_hexdigit()))
        .context("Missing unit identity")
}

fn unit(active: &Value) -> Result<String> {
    Ok(format!(
        "{}-{}.service",
        endpoint_name(active["request"]["engine"].as_str().unwrap_or_default()),
        unit_id(active)?
    ))
}
async fn unit_running(name: &str) -> Result<bool> {
    let state = output(
        Command::new("systemctl").args([
            "--user",
            "show",
            "--property=ActiveState",
            "--value",
            name,
        ]),
        &[],
        10,
    )
    .await?;
    Ok(matches!(state.trim(), "active" | "activating"))
}

async fn stop_unit(name: &str) -> Result<()> {
    let state = output(
        Command::new("systemctl").args(["--user", "show", "--property=LoadState", "--value", name]),
        &[],
        10,
    )
    .await?;
    if state.trim() != "not-found" {
        output(
            Command::new("systemctl").args(["--user", "stop", name]),
            &[],
            180,
        )
        .await?;
    }
    Ok(())
}
fn check_stop(active: &Value) -> Result<()> {
    unit(active)?;
    ensure!(
        !read("frontends")?
            .as_object()
            .is_some_and(|links| links.values().any(|link| link["active"] == active["id"])),
        "Disconnect the managed frontend first"
    );
    Ok(())
}

pub(crate) async fn pause_for_game() -> Result<()> {
    forget("resume")?;
    let active = read("active")?;
    if active.is_null() {
        return Ok(());
    }
    if !unit_running(&unit(&active)?).await? {
        return stop().await;
    }
    save("resume", &switch::running(&active)?)?;
    if let Err(error) = stop().await {
        forget("resume")?;
        return Err(error);
    }
    eprintln!("Stopped managed engine. Gaming off restarts it.");
    Ok(())
}

pub(crate) async fn resume_after_game() -> Result<()> {
    let saved = read("resume")?;
    if saved.is_null() {
        return Ok(());
    }
    forget("resume")?;
    switch::restore(&saved).await
}

fn forget(name: &str) -> Result<()> {
    match fs::remove_file(root()?.join(name)) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error.into()),
        _ => Ok(()),
    }
}

async fn stop() -> Result<()> {
    stop_unit(&unit(&read("active")?)?).await?;
    fs::remove_file(root()?.join("active"))?;
    Ok(())
}

fn arguments(r: &Request) -> Result<Vec<String>> {
    let mut args = vec![
        "serve".into(),
        pack_path(&r.model)?.to_string_lossy().into_owned(),
        "--host".into(),
        "127.0.0.1".into(),
        "--port".into(),
        r.port.to_string(),
        "--gpu".into(),
        "0".into(),
        "--alias".into(),
        r.model.clone(),
        "--kv".into(),
        r.kv.trim_end_matches("-stream").into(),
        "--max-context".into(),
        r.context.to_string(),
        "--vram-reserve-mib".into(),
        r.reserve.to_string(),
        "--ram-reserve-mib".into(),
        r.ram.to_string(),
        "--expert-cache".into(),
        "auto".into(),
        "--api-key-file".into(),
        root()?.join("key").to_string_lossy().into_owned(),
    ];
    if r.kv.ends_with("-stream") {
        args.extend(["--kv-resident".into(), "32768".into()]);
    }
    if let Some(window) = r.spec {
        args.extend(["--spec".into(), window.to_string()]);
    }
    Ok(args)
}

async fn start(r: &Request, plan: &Value) -> Result<Endpoint> {
    let (dir, bin, args) = if r.engine == llama::ENGINE {
        (llama::bin()?, "llama-server", llama::arguments(r, plan)?)
    } else {
        (engine_dir(&r.engine)?, "bin/basalt", arguments(r)?)
    };
    let key = stack::secret()?;
    let fingerprint = fingerprint(&key);
    let id = fingerprint[..32].to_owned();
    let active = json!({"id":id,"key_fingerprint":fingerprint,"request":r});
    let name = unit(&active)?;
    stack::write(&root()?.join("key"), key)?;
    save("active", &active)?;
    let result = output(
        Command::new("systemd-run")
            .args([
                "--user",
                "--collect",
                "--service-type=exec",
                "--unit",
                &name,
                "--property=StandardOutput=null",
                "--property=StandardError=null",
                "--working-directory",
            ])
            .arg(&dir)
            .arg(dir.join(bin))
            .args(args),
        &[],
        30,
    )
    .await;
    if let Err(e) = result {
        fs::remove_file(root()?.join("active"))?;
        return Err(e);
    }
    Ok(endpoint(&r.engine, r.port, Instance { id, fingerprint }))
}

async fn free_space() -> Result<u64> {
    let home = config()?.parent().unwrap().parent().unwrap().to_owned();
    let free = output(
        Command::new("df")
            .arg("-Pk")
            .arg(if root()?.exists() { root()? } else { home }),
        &[],
        10,
    )
    .await?;
    Ok(free
        .lines()
        .last()
        .and_then(|line| line.split_whitespace().nth(3))
        .context("Check free disk space")?
        .parse()?)
}

async fn check_space(download: u64) -> Result<()> {
    ensure!(
        free_space().await? >= download.div_ceil(1024) + 2 * 1024 * 1024,
        "Not enough disk space. Allow at least 2 GiB beyond the download."
    );
    Ok(())
}

impl Request {
    fn validate(&self) -> Result<()> {
        ensure!(
            self.spec.is_none()
                || (matches!(self.spec, Some(0 | 2 | 4 | 8))
                    && matches!(self.engine.as_str(), "basalt-rtx40" | "basalt-ada")
                    && self.model.starts_with("Qwen4-")),
            "Unsupported speculative window"
        );
        let limit = packs::context(&self.model);
        let extended = self.engine == "basalt-rtx40" && self.model.starts_with("Qwen4-");
        let supported = matches!(self.kv.as_str(), "int8" | "fp16" | "k8v4")
            || (extended
                && (self.kv == "q4_0"
                    || (self.context > 32768
                        && matches!(self.kv.as_str(), "int8-stream" | "q4_0-stream"))));
        ensure!(
            self.context.is_power_of_two()
                && (8192..=limit).contains(&self.context)
                && supported
                && (512..=8192).contains(&self.reserve)
                && (2048..=32768).contains(&self.ram)
                && self.port >= 1024
                && matches!(
                    self.profile.as_str(),
                    "auto" | "speed" | "balanced" | "quality" | "long" | "custom"
                ),
            "Invalid tuning profile"
        );
        Ok(())
    }

    async fn plan(&self) -> Result<Value> {
        let active = read("active")?;
        if self.action == "stop" {
            check_stop(&active)?;
            return Ok(active);
        }
        if self.action == "benchmark" {
            let (endpoint, _) = runtime::target(&self.model, "opencode").await?;
            return Ok(json!({"endpoint":endpoint,"active":active,"gpu":gpu().await["id"]}));
        }
        if self.action == "delete" {
            return library::removal(self, &active);
        }
        if matches!(self.action.as_str(), "gateway" | "ungateway") {
            let state = gateway::status()?;
            return Ok(
                json!({"enabled":state["enabled"],"port":state["port"],"switch":state["switch"]}),
            );
        }
        if matches!(
            self.action.as_str(),
            "index" | "unindex" | "remember" | "forget"
        ) {
            return knowledge::plan(&self.action, &self.text).await;
        }
        if matches!(self.action.as_str(), "enable" | "disable") {
            return abilities::plan(self).await;
        }
        if !matches!(
            self.action.as_str(),
            "install" | "start" | "switch" | "optimize"
        ) {
            return front::plan(self).await;
        }
        let card = gpu().await;
        let switching = self.action == "switch";
        ensure!(
            switching || active.is_null(),
            "Stop the managed engine first"
        );
        ensure!(!switching || !active.is_null(), "Start an engine first");
        let mut plan = if self.engine == llama::ENGINE {
            llama::plan(self, &card).await?
        } else {
            self.basalt_plan(&card).await?
        };
        if self.action != "install" {
            self.check_launch(&active)?;
            plan["loaded"] = json!(switch::loaded().await);
        }
        if switching {
            plan["previous"] = switch::running(&active)?;
        }
        Ok(plan)
    }

    fn check_launch(&self, active: &Value) -> Result<()> {
        ensure!(
            !config()?.join("paused.json").try_exists()?,
            "Turn gaming mode off first"
        );
        ensure!(
            runtime::endpoints(&Default::default())?
                .get(endpoint_name(&self.engine))
                .is_none_or(|endpoint| endpoint.managed.is_some()),
            "Reserved endpoint name in use"
        );
        if active["request"]["port"] != self.port {
            std::net::TcpListener::bind(("127.0.0.1", self.port)).context("Engine port in use")?;
        }
        Ok(())
    }

    async fn basalt_plan(&self, card: &Value) -> Result<Value> {
        ensure!(
            cfg!(target_arch = "x86_64")
                && card["engines"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|e| e == &self.engine),
            "Choose a compatible NVIDIA engine"
        );
        let dir = engine_dir(&self.engine)?;
        let pack = pack_path(&self.model)?;
        let ready = dir.join("ready").is_file() && dir.join("bin/basalt").is_file();
        let asset = packs::downloads()?.remove(&self.model);
        let identity = packs::identity(&self.model)?;
        let size = asset
            .as_ref()
            .map(|a| a.1)
            .or_else(|| identity.map(|id| id[2]))
            .context("Missing local pack")?;
        let existing = if self.action == "install" && asset.is_some() && pack.try_exists()? {
            ensure!(pack.is_file(), "Expected a regular pack file");
            Some(checksum(&pack).await?)
        } else {
            None
        };
        let present = identity.is_some_and(|id| id[2] == size)
            && existing
                .as_ref()
                .is_none_or(|value| asset.as_ref().is_some_and(|a| value == &a.2));
        let replace = existing.is_some() && !present;
        let download = if dir.exists() {
            0
        } else {
            engine_asset(&self.engine)?.1
        } + if present { 0 } else { size };
        if self.action != "install" {
            self.validate()?;
            ensure!(ready && present, "Install this engine and pack first");
        }
        let build = &engine_asset(&self.engine)?.0;
        if self.action == "install" {
            check_space(download).await?;
        }
        Ok(
            json!({"gpu":card["id"],"ready":ready,"download":download,"build":build,"pack":asset,"identity":identity,"existing":existing,"replace":replace}),
        )
    }
}

fn profile(card: &Value, r: &Request) -> String {
    format!(
        "{}/{}/{}",
        card.as_str().unwrap_or_default(),
        r.engine,
        r.model
    )
}

fn remember(r: &Request, plan: &Value) -> Result<()> {
    let mut profiles = read("profiles")?;
    profiles[profile(&plan["gpu"], r)] = json!(r);
    save("profiles", &profiles)
}

pub(crate) fn measurements() -> Result<Vec<Value>> {
    Ok(read("history")?.as_array().cloned().unwrap_or_default())
}

pub async fn run(operation: &str, data: &str) -> Result<()> {
    if operation == "status" {
        println!("{}", status().await?);
        return Ok(());
    }
    if operation == "relay" {
        return front::relay(data).await;
    }
    let mut r: Request = serde_json::from_str(data)?;
    if operation == "tune" {
        let system = memory::Host::default().system()?;
        let card = gpu().await;
        println!("{}", tune::tune(&r, &card, &system, &read("history")?)?);
        return Ok(());
    }
    let token = std::mem::take(&mut r.token);
    let unload = std::mem::take(&mut r.unload);
    let _lock = if operation == "apply" {
        Some(stack::install_lock()?)
    } else {
        None
    };
    let plan = r.plan().await?;
    let expected = format!("{:x}", Sha256::digest(serde_json::to_vec(&(&r, &plan))?));
    if operation == "preview" {
        println!(
            "{}",
            json!({"token":expected,"download":plan["download"],"build":plan["build"],"router":plan["router"],"replace":plan["replace"],"path":plan["path"],"files":plan["files"],
                "loaded":plan["loaded"],"size":plan["size"],"links":plan["previous"]["links"]})
        );
        return Ok(());
    }
    ensure!(token == expected, "Selection changed. Review again.");
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(private_dir()?.join("studio"))?;
    match r.action.as_str() {
        "install" if r.engine == llama::ENGINE => llama::install(&plan).await?,
        "install" => install(&r, &plan).await?,
        "stop" => stop().await?,
        "delete" => library::remove(&r, &plan)?,
        "gateway" => {
            gateway::enable(&gateway::Settings {
                port: r.port,
                switch: r.switch,
            })
            .await?
        }
        "ungateway" => gateway::disable().await?,
        "index" | "unindex" | "remember" | "forget" => {
            knowledge::apply(&r.action, &r.text, &plan).await?
        }
        "enable" => abilities::enable(&r).await?,
        "disable" => abilities::disable(&r)?,
        "start" | "switch" | "optimize" => {
            if r.action == "switch" {
                r.action = "start".into();
            }
            remember(&switch::launch(r, &plan, unload).await?, &plan)?;
        }
        "benchmark" => bench::run(&r, &plan).await?,
        _ => front::apply(&r, &plan).await?,
    }
    println!("{}", json!({"stage":"done"}));
    Ok(())
}
