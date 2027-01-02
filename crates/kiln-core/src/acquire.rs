use crate::{
    catalog::{self, PUBLIC, valid},
    config,
    fit::{self, GIB},
    reconfigure::{self, Edit},
    runtime::{self, Endpoint},
    stack,
    studio::library,
    wire::{self, progress},
};
use anyhow::{Context, Result, bail, ensure};
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    env, fs,
    io::{Read, Seek},
    os::unix::fs::MetadataExt,
    path::PathBuf,
};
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
enum Input {
    Registry,
    Modelfile(String),
    Gguf(fs::File),
}

struct Plan {
    input: Input,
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

fn modelfile_base(text: &str) -> Result<String> {
    let mut base = None;
    let mut quote = None;
    for line in text.lines().map(str::trim) {
        if let Some(delimiter) = quote {
            if line.ends_with(delimiter) {
                quote = None
            }
            continue;
        }
        if line.starts_with('#') || line.is_empty() {
            continue;
        }
        let (directive, rest) = line
            .split_once(char::is_whitespace)
            .context("Expected a Modelfile directive")?;
        let value = rest.trim();
        match directive.to_ascii_uppercase().as_str() {
            "FROM" => {
                let name = value.trim_matches('"');
                ensure!(
                    base.is_none() && runtime::local_name(name),
                    "Use one installed FROM tag"
                );
                base = Some(tag(name));
            }
            "ADAPTER" => bail!("Adapter paths are not supported"),
            key => {
                let body = if matches!(key, "MESSAGE" | "PARAMETER") {
                    value
                        .split_once(char::is_whitespace)
                        .map_or("", |(_, s)| s.trim())
                } else {
                    value
                };
                for delim in ["\"\"\"", "\""] {
                    if let Some(rest) = body.strip_prefix(delim) {
                        if !rest.ends_with(delim) {
                            quote = Some(delim)
                        }
                        break;
                    }
                }
            }
        }
    }
    ensure!(quote.is_none(), "Unterminated quoted value");
    base.context("Use one installed FROM tag")
}

impl Selection {
    async fn endpoint(&self) -> Result<Endpoint> {
        runtime::endpoints(&stack::services().await?)?
            .remove(&self.runtime)
            .filter(Endpoint::has_catalog)
            .context("Choose a running Ollama or Compose Strata runtime")
    }
    fn managed(&self) -> bool {
        matches!(self.runtime.as_str(), "kiln-basalt" | "kiln-llama")
    }
    fn library(&self) -> library::Query<'_> {
        library::Query {
            engine: &self.runtime,
            text: &self.query,
            repo: &self.name,
            variant: &self.variant,
            context: self.context,
        }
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
                .filter(|(_, e)| e.has_catalog())
                .map(|(k, _)| k)
                .chain(library::engines().await.into_iter().map(str::to_owned))
                .collect());
        }
        if self.managed() {
            return library::browse(op, &self.library()).await;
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

    async fn installed(&self) -> Result<Vec<Value>> {
        let spec = self.endpoint().await?;
        ensure!(
            spec.kind == "strata",
            "Only Strata lists downloaded variants"
        );
        let labels = runtime::profiles()?;
        Ok(catalog::strata(spec.service.as_deref().unwrap())
            .await?
            .into_iter()
            .filter(|row| row["installed"] == true)
            .map(|row| {
                let id = format!("{}/{}", self.runtime, row["model"].as_str().unwrap());
                json!({
                    "id": id,
                    "model": row["model"],
                    "label": labels[&id]["label"],
                    "family": row["family"],
                    "variant": row["variant"],
                    "size": row["size"],
                    "contexts": catalog::contexts(&row)
                })
            })
            .collect())
    }

    async fn local(&self, spec: &Endpoint) -> Result<(Value, Input)> {
        let path = self.file()?;
        ensure!(
            path.is_absolute()
                && path.is_file()
                && (valid(&self.name, "") || valid(&self.name, ":")),
            "Enter an absolute file path and a local name such as demo:latest"
        );
        let mut file = fs::File::open(&path)?;
        let s = file.metadata()?;
        let input;
        let mut item = if self.source == "gguf" {
            let mut item = fit::gguf(&mut file)?;
            file.rewind()?;
            input = Input::Gguf(file);
            item["size"] = json!(s.len() as f64 / GIB);
            item
        } else {
            ensure!(
                self.source == "file" && spec.container.is_some() && s.len() <= 1048576,
                "Modelfiles require Compose Ollama and a file under 1 MiB"
            );
            let mut text = String::new();
            file.take(1048577).read_to_string(&mut text)?;
            ensure!(text.len() <= 1048576, "Modelfile too large");
            let base = modelfile_base(&text)?;
            input = Input::Modelfile(text);
            let row = runtime::discover("ollama", spec)
                .await?
                .into_iter()
                .find(|r| r["model"] == base)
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
        Ok((item, input))
    }

    async fn plan(&self) -> Result<Plan> {
        let spec = self.endpoint().await?;
        ensure!(
            catalog::supported_context(self.context),
            "Unsupported context length"
        );
        let dir = config()?.join("stack");
        let mut edits = vec![];
        let mut input = Input::Registry;
        let item = if spec.kind == "strata" {
            let id = spec.service.as_ref().unwrap();
            let item = catalog::strata(id)
                .await?
                .into_iter()
                .find(|r| r["family"] == self.family() && r["variant"] == self.variant)
                .context("Strata no longer offers this variant")?;
            let contexts = catalog::contexts(&item);
            if !contexts.contains(&self.context) {
                let choices = contexts
                    .iter()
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
                fingerprint: String::new(),
            });
            item
        } else if matches!(self.source.as_str(), "hf" | "ollama") {
            PUBLIC
                .remote(&self.source, &self.name, &self.variant)
                .await?
        } else {
            let (item, local) = self.local(&spec).await?;
            input = local;
            item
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
                fingerprint: String::new(),
            });
        }
        if !edits.is_empty() {
            let manifest = stack::manifest(&dir).await?;
            for edit in &mut edits {
                edit.fingerprint = edit.configuration(&manifest)?;
            }
        }
        let free = fit::capacity(&spec.kind, spec.service.as_deref()).await?;
        let mut summary = fit::estimate(&item, self.context, free);
        let fingerprint = serde_json::to_vec(&(self, &spec, &item, &edits))?;
        summary["token"] = json!(format!("{:x}", Sha256::digest(fingerprint)));
        summary["model"] = json!(model);
        summary["alias"] = json!(alias);
        summary["base"] = json!(item["base"].as_str().unwrap_or_default());
        Ok(Plan {
            input,
            summary,
            spec,
            edits,
        })
    }

    async fn prepare(&self) -> Result<Plan> {
        let plan = self.plan().await?;
        let summary = &plan.summary;
        ensure!(
            summary["token"] == self.token && plan.spec == self.endpoint().await?,
            "Selection or deployment changed. Review it again."
        );
        ensure!(
            summary["verdict"] != "diskLow",
            "Not enough disk space for this variant"
        );
        Ok(plan)
    }

    async fn install(&self) -> Result<()> {
        let _lock = stack::install_lock()?;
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
        if self.managed() {
            let query = self.library();
            return tokio::select! {
                result = library::install(&query, &self.token) => result,
                _ = cancel.cancelled() => bail!("Installation canceled"),
            };
        }
        let Plan {
            spec,
            summary,
            edits,
            input,
        } = tokio::select! {
            result = self.prepare() => result?,
            _ = cancel.cancelled() => bail!("Installation canceled"),
        };
        let model = summary["model"].as_str().unwrap();
        progress("processing", 0, 0);
        if spec.kind == "ollama" {
            if let Input::Modelfile(text) = input {
                ensure!(!cancel.is_cancelled(), "Installation canceled");
                progress("creating", 0, 0);
                runtime::create(&spec, model, text.as_bytes(), None).await?;
            } else {
                let file = if let Input::Gguf(file) = input {
                    Some(file)
                } else {
                    None
                };
                tokio::select! {
                    result = wire::transfer(&spec,model,file,true) => result?,
                    _ = cancel.cancelled() => bail!("Installation canceled"),
                }
            }
        }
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
        "installed" => println!("{}", serde_json::to_string(&selection.installed().await?)?),
        "preview" if selection.managed() => {
            println!("{}", library::preview(&selection.library()).await?)
        }
        "preview" => println!("{}", selection.plan().await?.summary),
        _ => println!(
            "{}",
            serde_json::to_string(&selection.browse(operation).await?)?
        ),
    }
    Ok(())
}
