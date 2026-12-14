use crate::{
    catalog::{self, PUBLIC, valid},
    config,
    fit::{self, GIB},
    private_dir,
    reconfigure::{self, Edit},
    runtime::{self, Endpoint},
    stack::{self, GPU},
    wire::{self, progress},
};
use anyhow::{Context, Result, bail, ensure};
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{env, fs, os::unix::fs::MetadataExt, path::PathBuf};
use tokio::signal::unix::{SignalKind, signal};
use tokio_util::sync::CancellationToken;

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Selection {
    runtime: String,
    source: String,
    query: String,
    name: String,
    variant: String,
    context: u64,
    path: String,
    webui: bool,
    #[serde(skip_serializing)]
    token: String,
}
struct Plan {
    summary: Value,
    spec: Endpoint,
    edits: Vec<Edit>,
}

fn tag(model: &str) -> String {
    if model.contains(':') {
        model.to_owned()
    } else {
        format!("{model}:latest")
    }
}

impl Selection {
    async fn endpoint(&self) -> Result<Endpoint> {
        runtime::endpoints(&stack::services().await?)?
            .remove(&self.runtime)
            .filter(|e| GPU.contains(&e.kind.as_str()))
            .context("Choose a running Ollama or Strata runtime")
    }
    fn family(&self) -> &str {
        self.name.split(" · ").next().unwrap()
    }
    fn file(&self) -> Result<PathBuf> {
        Ok(if let Some(p) = self.path.strip_prefix("~/") {
            PathBuf::from(env::var_os("HOME").context("Missing home")?).join(p)
        } else {
            self.path.clone().into()
        })
    }
    async fn browse(&self, op: &str) -> Result<Vec<String>> {
        if op == "engines" {
            return Ok(runtime::endpoints(&stack::services().await?)?
                .into_iter()
                .filter(|(_, e)| GPU.contains(&e.kind.as_str()))
                .map(|(k, _)| k)
                .collect());
        }
        let spec = self.endpoint().await?;
        if spec.kind != "strata" {
            return if op == "search" {
                PUBLIC.search(&self.source, &self.query).await
            } else {
                PUBLIC.variants(&self.source, &self.name).await
            };
        }
        let rows = catalog::strata(spec.service.as_deref().unwrap()).await?;
        let mut result = vec![];
        for row in rows {
            if op == "search" {
                let family = row["family"].as_str().unwrap();
                let title = row["title"].as_str().context("Missing family title")?;
                let label = format!("{family} · {title}");
                if format!("{family} {title}")
                    .to_lowercase()
                    .contains(&self.query.to_lowercase())
                    && !result.contains(&label)
                {
                    result.push(label)
                }
            } else if row["family"] == self.family() {
                result.push(row["variant"].as_str().unwrap().into())
            }
        }
        Ok(result)
    }

    async fn local(&self, spec: &Endpoint) -> Result<Value> {
        let path = self.file()?;
        ensure!(
            path.is_absolute()
                && path.is_file()
                && (valid(&self.name, "") || valid(&self.name, ":")),
            "Enter an absolute file path and a local name such as demo:latest"
        );
        let s = fs::metadata(&path)?;
        let mut item = if self.source == "gguf" {
            let mut item = fit::gguf(&path)?;
            item["size"] = json!(s.len() as f64 / GIB);
            item
        } else {
            ensure!(
                self.source == "file" && spec.container.is_some() && s.len() <= 1048576,
                "Modelfiles require Compose Ollama and a file under 1 MiB"
            );
            let text = fs::read_to_string(path)?;
            let bases = Regex::new(r"(?im)^\s*FROM[ \t]+(\S+)")?
                .captures_iter(&text)
                .map(|c| tag(&c[1]))
                .collect::<Vec<_>>();
            ensure!(
                bases.len() == 1 && !Regex::new(r"(?im)^\s*ADAPTER\s")?.is_match(&text),
                "Use one installed FROM tag and no adapter paths"
            );
            let base = &bases[0];
            let row = runtime::discover("ollama", spec)
                .await?
                .into_iter()
                .find(|r| r["model"] == *base)
                .context("Install the Modelfile base tag first")?;
            json!({
                "size": 0,
                "weights": row["size"].as_f64().unwrap_or_default()/GIB,
                "base": base
            })
        };
        item["model"] = json!(tag(&self.name));
        item["stamp"] = json!([
            s.dev(),
            s.ino(),
            s.size(),
            s.mtime(),
            s.mtime_nsec(),
            s.ctime(),
            s.ctime_nsec()
        ]);
        Ok(item)
    }

    async fn plan(&self) -> Result<Plan> {
        let spec = self.endpoint().await?;
        ensure!(
            (2048..=262144).contains(&self.context) && self.context.is_power_of_two(),
            "Unsupported context length"
        );
        let dir = config()?.join("stack");
        let mut edits = vec![];
        let item = if spec.kind == "strata" {
            let id = spec.service.as_ref().unwrap();
            let item = catalog::strata(id)
                .await?
                .into_iter()
                .find(|r| r["family"] == self.family() && r["variant"] == self.variant)
                .context("Strata no longer offers this variant")?;
            let contexts = item["contexts"]
                .as_array()
                .context("Missing supported contexts")?;
            if !contexts.contains(&json!(self.context)) {
                let choices = contexts
                    .iter()
                    .filter_map(Value::as_u64)
                    .filter(|n| *n <= 262144 && n.is_power_of_two())
                    .map(|n| format!("{}K", n / 1024))
                    .collect::<Vec<_>>();
                bail!("Choose a supported Strata context: {}", choices.join(", "))
            }
            let original = fs::read_to_string(dir.join("compose.yaml"))?;
            let changed =
                reconfigure::select(&original, self.family(), &self.variant, self.context)?;
            edits.push(Edit {
                service: "strata",
                original,
                changed,
                target: item["model"].as_str().unwrap().into(),
                identity: id.clone(),
            });
            item
        } else if matches!(self.source.as_str(), "hf" | "ollama") {
            PUBLIC
                .remote(&self.source, &self.name, &self.variant)
                .await?
        } else {
            self.local(&spec).await?
        };
        let model = item["model"].as_str().unwrap();
        let mut alias = String::new();
        if self.webui {
            let id = spec
                .container
                .as_ref()
                .context("WebUI routes require a Compose runtime")?;
            alias = format!(
                "kiln-{}",
                Regex::new("[^a-z0-9.-]")?.replace_all(&model.to_lowercase(), "-")
            );
            let original = fs::read_to_string(dir.join("litellm.yaml"))?;
            let changed = reconfigure::route(&original, &alias, &spec.kind, model)?;
            edits.push(Edit {
                service: "litellm",
                original,
                changed,
                target: alias.clone(),
                identity: id.clone(),
            });
        }
        if !edits.is_empty() {
            stack::manifest(&dir).await?;
        }
        let free = fit::capacity(&spec.kind, spec.service.as_deref()).await?;
        let mut summary = fit::estimate(&item, self.context, free);
        let fingerprint = serde_json::to_vec(&(self, &spec, &item, &edits))?;
        summary["token"] = json!(format!("{:x}", Sha256::digest(fingerprint)));
        summary["model"] = json!(model);
        summary["alias"] = json!(alias);
        summary["base"] = json!(item["base"].as_str().unwrap_or_default());
        Ok(Plan {
            summary,
            spec,
            edits,
        })
    }

    async fn prepare(&self) -> Result<Vec<Edit>> {
        let Plan {
            spec,
            summary,
            edits,
        } = self.plan().await?;
        ensure!(
            summary["token"] == self.token && spec == self.endpoint().await?,
            "Selection or deployment changed. Review it again."
        );
        ensure!(
            summary["verdict"] != "diskLow",
            "Not enough disk space for this variant"
        );
        let model = summary["model"].as_str().unwrap();
        progress("processing", 0, 0);
        if spec.kind == "ollama" {
            match self.source.as_str() {
                "file" => runtime::create(&spec, model, &self.file()?, None).await?,
                "gguf" => wire::transfer(&spec, model, Some(&self.file()?), true).await?,
                _ => wire::transfer(&spec, model, None, true).await?,
            }
        }
        Ok(edits)
    }

    async fn install(&self) -> Result<()> {
        let lock = fs::File::options()
            .create(true)
            .append(true)
            .open(private_dir()?.join("install.lock"))?;
        lock.try_lock()
            .context("Another Kiln installation is in progress")?;
        let cancel = CancellationToken::new();
        let notify = cancel.clone();
        let mut term = signal(SignalKind::terminate())?;
        let mut interrupt = signal(SignalKind::interrupt())?;
        tokio::spawn(async move {
            tokio::select! {
                _ = term.recv() => (),
                _ = interrupt.recv() => (),
            }
            notify.cancel();
        });
        let edits = tokio::select! {
            result = self.prepare() => result?,
            _ = cancel.cancelled() => bail!("Installation canceled"),
        };
        for edit in edits {
            let result = edit.apply(&cancel).await;
            if edit.service == "litellm" {
                result.context(
                    "Model installed. WebUI setup did not finish. Check LiteLLM and its routes.",
                )?
            } else {
                result?
            }
        }
        progress("complete", 0, 0);
        Ok(())
    }
}

pub async fn run(operation: &str, data: &str) -> Result<()> {
    let selection: Selection = serde_json::from_str(data).context("Invalid catalog request")?;
    match operation {
        "install" => selection.install().await?,
        "preview" => println!("{}", selection.plan().await?.summary),
        _ => println!(
            "{}",
            serde_json::to_string(&selection.browse(operation).await?)?
        ),
    }
    Ok(())
}
