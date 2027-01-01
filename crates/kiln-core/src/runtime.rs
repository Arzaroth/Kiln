use crate::{
    config,
    stack::{self, GPU, Services, output},
    wire::{query, transfer},
};
use anyhow::{Context, Result, bail, ensure};
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::BTreeMap, fs, path::Path, sync::LazyLock};
use tokio::{
    process::Command,
    time::{Duration, Instant, timeout_at},
};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Endpoint {
    pub kind: String,
    #[serde(default)]
    pub port: u16,
    pub key_env: Option<String>,
    pub context: Option<u64>,
    #[serde(skip_deserializing)]
    pub container: Option<String>,
    #[serde(skip_deserializing)]
    pub service: Option<String>,
    #[serde(skip)]
    pub managed: Option<crate::studio::Instance>,
}

impl Endpoint {
    fn engine_api(&self) -> bool {
        matches!(
            self.kind.as_str(),
            "strata" | "basalt" | "basalt-rtx40" | "basalt-ada" | "basalt-ampere"
        )
    }

    pub fn has_catalog(&self) -> bool {
        self.kind == "ollama" || (self.kind == "strata" && self.service.is_some())
    }

    fn engine_model(&self, item: &Value) -> Option<Value> {
        if !item["alias_of"].is_null()
            || item["architecture"]["output_modalities"]
                .as_array()
                .is_some_and(|m| !m.iter().any(|v| v == "text"))
        {
            return None;
        }
        let status = &item["status"];
        let loaded = match status["value"].as_str().or_else(|| status.as_str()) {
            Some("loaded") => Some(true),
            Some("unloaded") => Some(false),
            Some("starting" | "loading" | "failed") => return None,
            _ => None,
        };
        let context = [
            &item["context_length"],
            &item["max_model_len"],
            &item["meta"]["n_ctx"],
        ]
        .into_iter()
        .filter_map(Value::as_u64)
        .find(|n| *n > 0)
        .or(self.context);
        Some(
            json!({"model":item["id"], "loaded":loaded, "context":context, "parent":item["parent"]}),
        )
    }
}

pub fn profiles() -> Result<Value> {
    let p = config()?.join("profiles.json");
    Ok(if p.exists() {
        serde_json::from_slice(&fs::read(p)?)?
    } else {
        json!({})
    })
}

pub fn endpoints(current: &Services) -> Result<BTreeMap<String, Endpoint>> {
    let file = config()?.join("endpoints.json");
    let mut result: BTreeMap<String, Endpoint> = if file.exists() {
        serde_json::from_slice(&fs::read(file)?)?
    } else {
        BTreeMap::new()
    };
    let name_pattern = Regex::new("^[a-z][a-z0-9-]{0,30}$")?;
    for (name, spec) in &result {
        ensure!(
            name_pattern.is_match(name)
                && !matches!(name.as_str(), "service" | "omarchy" | "ollama" | "strata")
                && (spec.engine_api()
                    || matches!(
                        spec.kind.as_str(),
                        "ollama" | "llama.cpp" | "lmstudio" | "openai"
                    ))
                && spec.port > 0,
            "Invalid endpoint in endpoints.json"
        );
    }
    if let Some(router) = current.get("litellm").filter(|s| s.running) {
        for name in GPU {
            if let Some(service) = current.get(name).filter(|s| s.running) {
                result.insert(
                    name.into(),
                    Endpoint {
                        kind: name.into(),
                        port: 0,
                        managed: None,
                        key_env: None,
                        context: None,
                        container: Some(router.id.clone()),
                        service: Some(service.id.clone()),
                    },
                );
            }
        }
    }
    if let Some(engine) = crate::studio::managed()? {
        let name = crate::studio::endpoint_name(&engine.kind);
        ensure!(
            result.insert(name.into(), engine).is_none(),
            "Endpoint name {name} already in use"
        );
    }
    Ok(result)
}

pub fn local_name(model: &str) -> bool {
    static MODEL: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^[A-Za-z0-9][A-Za-z0-9_./:+-]{0,199}$").unwrap());
    let lower = model.to_ascii_lowercase();
    MODEL.is_match(model)
        && !model.contains("..")
        && !lower.ends_with(":cloud")
        && !lower.ends_with("-cloud")
}

pub async fn discover(name: &str, spec: &Endpoint) -> Result<Vec<Value>> {
    let mut rows = vec![];
    match spec.kind.as_str() {
        "strata" if spec.service.is_some() => {
            let raw = output(
                Command::new("docker").args([
                    "exec",
                    spec.service
                        .as_deref()
                        .context("Missing Strata container")?,
                    "strata",
                    "status",
                    "--json",
                ]),
                &[],
                12,
            )
            .await?;
            let data: Value = serde_json::from_str(&raw)?;
            let info = &data["snapshot"]["model"];
            ensure!(info["id"].is_string(), "Strata not ready");
            rows.push(json!({
                "model": info["id"],
                "loaded": info["loaded"],
                "context": info["context"]
            }));
        }
        "ollama" => {
            let live = query(spec, "/api/ps", None).await?;
            let models = live["models"].as_array().context("Missing active models")?;
            let tags = query(spec, "/api/tags", None).await?;
            for item in tags["models"].as_array().context("Missing tags")? {
                if ["remote_host", "remote_model"]
                    .iter()
                    .any(|k| item[*k].as_str().is_some_and(|s| !s.is_empty()))
                {
                    continue;
                }
                let active = models.iter().find(|m| m["name"] == item["name"]);
                let info = active.unwrap_or(&Value::Null);
                rows.push(json!({
                    "model": item["name"],
                    "loaded": active.is_some(),
                    "size": item["size"],
                    "quant": item["details"]["quantization_level"],
                    "context": info["context_length"],
                    "ram": info["size"].as_u64().zip(info["size_vram"].as_u64())
                        .and_then(|(total, gpu)| total.checked_sub(gpu)),
                    "vram": info["size_vram"],
                    "port": spec.port
                }));
            }
        }
        _ => {
            let data = query(spec, "/v1/models", None).await?;
            for item in data["data"].as_array().context("Missing model list")? {
                if spec.engine_api() {
                    rows.extend(spec.engine_model(item));
                } else {
                    rows.push(json!({"model":item["id"],"loaded":null,"context":spec.context}));
                }
            }
        }
    }
    let presets = profiles()?;
    rows.retain(|row| row["model"].as_str().is_some_and(local_name));
    for row in &mut rows {
        let id = format!("{name}/{}", row["model"].as_str().unwrap());
        let profile = &presets[&id];
        if spec.engine_api() && spec.container.is_none() {
            row["console"] = json!(spec.port);
        }
        let mut actions = vec!["opencode", "pi"];
        if (spec.kind == "ollama" || spec.engine_api())
            && row["parent"].is_null()
            && let Some(loaded) = row["loaded"].as_bool()
        {
            actions.push(if loaded { "unload" } else { "load" });
        }
        if spec.kind == "ollama" {
            actions.push("remove");
        }
        if row["context"].is_null() {
            row["context"] = profile["context"].clone();
        }
        for field in ["label", "ram_gib", "vram_gib"] {
            row[field] = profile[field].clone();
        }
        row["id"] = json!(id);
        row["kind"] = json!(spec.kind);
        row["runtime"] = json!(name);
        row["actions"] = json!(actions);
    }
    Ok(rows)
}

async fn strata_memory(container: &str, row: &mut Value) {
    let Ok(processes) = output(
        Command::new("docker").args(["top", container, "-eo", "pid,rss,comm"]),
        &[],
        3,
    )
    .await
    else {
        return;
    };
    let mut engines = BTreeMap::new();
    for line in processes.lines() {
        let mut fields = line.split_whitespace();
        let (Some(pid), Some(rss), Some(name)) = (fields.next(), fields.next(), fields.next())
        else {
            continue;
        };
        if (name == "strata" || name == "strata-vision" || name.starts_with("strata-split-"))
            && pid.parse::<u32>().is_ok()
            && let Ok(kib) = rss.parse::<u64>()
        {
            engines.insert(pid, kib);
        }
    }
    if engines.is_empty() {
        return;
    }
    row["ram"] = json!(
        engines
            .values()
            .copied()
            .try_fold(0u64, u64::checked_add)
            .and_then(|kib| kib.checked_mul(1024))
    );
    let Ok(devices) = output(
        Command::new("docker").args([
            "exec",
            container,
            "nvidia-smi",
            "--query-compute-apps=pid,used_gpu_memory",
            "--format=csv,noheader,nounits",
        ]),
        &[],
        3,
    )
    .await
    else {
        return;
    };
    let mut total: Option<u64> = None;
    for (pid, mib) in devices.lines().filter_map(|s| s.split_once(',')) {
        if engines.contains_key(pid.trim()) {
            let Ok(size) = mib.trim().parse::<u64>() else {
                return;
            };
            total = total.unwrap_or_default().checked_add(size);
            if total.is_none() {
                return;
            }
        }
    }
    row["vram"] = json!(total.and_then(|mib| mib.checked_mul(1048576)));
}

pub async fn inventory() -> Result<Value> {
    let deadline = Instant::now() + Duration::from_secs(28);
    let current = stack::services().await?;
    let specs = endpoints(&current)?;
    let mut rows = vec![];
    let mut errors: Vec<String> = GPU
        .into_iter()
        .filter(|n| current.get(*n).is_some_and(|s| s.running) && !specs.contains_key(*n))
        .map(str::to_string)
        .collect();
    let mut tasks = tokio::task::JoinSet::new();
    for (name, spec) in specs {
        tasks.spawn(async move {
            let mut result = discover(&name, &spec).await;
            if spec.kind == "strata"
                && let Some(container) = &spec.service
                && let Ok(rows) = &mut result
                && let Some(row) = rows.first_mut()
                && row["loaded"] == true
            {
                let _ = timeout_at(deadline, strata_memory(container, row)).await;
            }
            (name, result)
        });
    }
    while let Some(task) = tasks.join_next().await {
        let (name, result) = task?;
        match result {
            Ok(items) => rows.extend(items),
            Err(_) => errors.push(name),
        }
    }
    rows.sort_by(|a, b| a["runtime"].as_str().cmp(&b["runtime"].as_str()));
    errors.sort();
    let loaded: Vec<_> = rows
        .iter()
        .filter(|r| r["loaded"] == true)
        .map(|r| r["runtime"].clone())
        .collect();
    for row in &mut rows {
        row["contention"] = json!(loaded.iter().any(|n| n != &row["runtime"]));
    }
    Ok(json!({
        "models": rows,
        "services": current,
        "errors": errors,
        "routes": stack::routes()?
    }))
}

pub async fn target(identity: &str, action: &str) -> Result<(Endpoint, Value)> {
    let (source, model) = identity.split_once('/').context("Expected RUNTIME/MODEL")?;
    ensure!(local_name(model), "Unknown model");
    let spec = endpoints(&stack::services().await?)?
        .remove(source)
        .context("Unknown runtime")?;
    if matches!(action, "pull" | "create") && spec.kind == "ollama" {
        return Ok((spec, json!({"model":model})));
    }
    let item = discover(source, &spec)
        .await?
        .into_iter()
        .find(|item| {
            item["id"] == identity
                && item["actions"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|a| a == action)
        })
        .context("Model unavailable or action no longer allowed")?;
    Ok((spec, item))
}

pub async fn create(
    spec: &Endpoint,
    model: &str,
    data: &[u8],
    quantize: Option<&str>,
) -> Result<()> {
    let id = spec
        .service
        .as_deref()
        .context("Creation requires a Compose Ollama service")?;
    let script = r#"set -eu
file=$(mktemp)
trap 'rm -f "$file"' EXIT
cat > "$file"
ollama create "$@" -f "$file""#;
    let mut cmd = Command::new("docker");
    cmd.args(["exec", "-i", id, "sh", "-c", script, "kiln", model]);
    if let Some(q) = quantize {
        cmd.args(["--quantize", q]);
    }
    output(&mut cmd, data, 3600).await?;
    Ok(())
}

pub async fn manage(
    action: &str,
    identity: &str,
    file: Option<&Path>,
    quantize: Option<&str>,
) -> Result<()> {
    let (spec, item) = target(identity, action).await?;
    let model = item["model"].as_str().unwrap();
    if spec.engine_api() {
        ensure!(
            matches!(action, "load" | "unload"),
            "Unsupported engine operation"
        );
        let reply = query(
            &spec,
            &format!("/v1/{action}"),
            Some(json!({"model":model})),
        )
        .await?;
        ensure!(
            reply["model"] == model && reply["loaded"] == (action == "load"),
            "Engine did not confirm the requested model state"
        );
        return Ok(());
    }
    match action {
        "create" => {
            let preset = profiles()?;
            let fallback = preset[identity]["modelfile"]
                .as_str()
                .filter(|f| f.starts_with("Modelfile") && !f.contains('/'));
            let path = match file {
                Some(p) => p.to_owned(),
                None => config()?
                    .join("models")
                    .join(fallback.context("Provide a Modelfile")?),
            };
            create(&spec, model, &fs::read(path)?, quantize).await?;
        }
        "pull" => transfer(&spec, model, None, false).await?,
        "remove" => {
            query(&spec, "/api/delete", Some(json!({"model":model}))).await?;
        }
        "load" | "unload" => {
            let keep = if action == "load" {
                json!("10m")
            } else {
                json!(0)
            };
            query(
                &spec,
                "/api/generate",
                Some(json!({"model":model,"keep_alive":keep,"stream":false})),
            )
            .await?;
        }
        _ => bail!("Unknown model action"),
    }
    Ok(())
}
