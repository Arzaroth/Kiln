use crate::{
    config, runtime,
    stack::{self, write, yaml},
    wire,
};
use anyhow::{Context, Result, bail, ensure};
use regex::Regex;
use serde::Serialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{fs, time::Duration};
use tokio::{process::Command, time::sleep};
use tokio_util::sync::CancellationToken;

pub(crate) fn preset(family: &str, variant: &str) -> Result<String> {
    Ok(Regex::new("[^a-z0-9_]+")?
        .replace_all(&format!("kiln-{family}-{variant}").to_lowercase(), "-")
        .into_owned())
}

pub fn select(text: &str, family: &str, variant: &str, context: u64) -> Result<String> {
    let mut before = yaml(text)?;
    let settings = before
        .pointer_mut("/services/strata/environment")
        .and_then(|v| v.as_object_mut())
        .context("Expected explicit Strata settings")?;
    for key in ["MODEL_PATH", "GGUF_DIR"] {
        ensure!(
            settings.get(key).is_none_or(|v| v.is_null() || v == ""),
            "Cannot replace a mounted Strata model"
        );
    }
    let preset = preset(family, variant)?;
    let values = [
        ("FAMILY", family.to_owned()),
        ("MODEL", variant.to_owned()),
        ("CONTEXT", context.to_string()),
        ("PRESET", preset),
    ];
    let named = settings.contains_key("PRESET");
    let mut parents: Vec<(usize, &str)> = vec![];
    let mut out = String::new();
    let mut count = 0;
    for line in text.split_inclusive('\n') {
        let start = line.trim_start();
        if start.starts_with('#') || start.is_empty() {
            out.push_str(line);
            continue;
        }
        let indent = line.len() - start.len();
        while parents.last().is_some_and(|(i, _)| *i >= indent) {
            parents.pop();
        }
        if let Some((key, value)) = start.split_once(':') {
            if parents
                .iter()
                .map(|(_, k)| *k)
                .eq(["services", "strata", "environment"])
                && let Some((_, replacement)) = values.iter().find(|(k, _)| *k == key)
            {
                let scalar = value.split(" #").next().unwrap().trim();
                ensure!(
                    !scalar.is_empty() && !scalar.starts_with(['|', '>', '&', '*']),
                    "Expected explicit Strata settings"
                );
                let offset = line.len() - value.trim_start().len();
                let new = json!(replacement);
                out.push_str(&line[..offset]);
                out.push_str(&new.to_string());
                out.push_str(&line[offset + scalar.len()..]);
                settings.insert(key.into(), new);
                count += 1;
                if key == "MODEL" && !named {
                    let (name, preset) = &values[3];
                    if !out.ends_with('\n') {
                        out.push('\n');
                    }
                    out.push_str(&format!("{}{name}: {}\n", &line[..indent], json!(preset)));
                    settings.insert((*name).into(), json!(preset));
                    count += 1;
                }
                continue;
            }
            parents.push((indent, key));
        }
        out.push_str(line);
    }
    ensure!(
        count == values.len() && yaml(&out)? == before,
        "Cannot safely change shared Compose settings"
    );
    Ok(out)
}

pub fn route(text: &str, alias: &str, kind: &str, model: &str) -> Result<String> {
    let mut data = yaml(text)?;
    let entries = data["model_list"]
        .as_array_mut()
        .context("Expected a list of LiteLLM routes")?;
    ensure!(
        !entries.iter().any(|entry| entry["model_name"] == alias),
        "WebUI alias already exists"
    );
    let params = if kind == "strata" {
        json!({
            "model": format!("openai/{model}"),
            "api_base": "http://strata:8080/v1",
            "api_key": "os.environ/STRATA_API_KEY"
        })
    } else {
        json!({"model":format!("ollama_chat/{model}"),"api_base":"http://ollama:11434"})
    };
    let entry = json!({"model_name":alias,"litellm_params":params});
    let mut offset = 0;
    let mut found = false;
    for line in text.split_inclusive('\n') {
        let start = line.trim_start();
        if found && !start.is_empty() && !start.starts_with('#') {
            if !start.starts_with("- ") {
                break;
            }
            let pad = &line[..line.len() - start.len()];
            let mut out = text.to_owned();
            out.insert_str(offset, &format!("{pad}- {entry}\n"));
            entries.insert(0, entry);
            ensure!(yaml(&out)? == data, "Cannot safely add a LiteLLM route");
            return Ok(out);
        }
        found |= line.starts_with("model_list:")
            && line.split('#').next().unwrap().trim_end() == "model_list:";
        offset += line.len();
    }
    bail!("Expected a block list of LiteLLM routes")
}

#[derive(Serialize)]
pub struct Edit {
    pub service: &'static str,
    pub original: String,
    pub changed: String,
    pub target: String,
    pub identity: String,
    pub fingerprint: String,
}

impl Edit {
    pub fn configuration(&self, manifest: &Value) -> Result<String> {
        let mut config = manifest.clone();
        let service = manifest["services"]
            .get(self.service)
            .context("Service missing from Compose")?;
        config["services"] = json!({(self.service):service});
        Ok(format!(
            "{:x}",
            Sha256::digest(serde_json::to_vec(&config)?)
        ))
    }

    async fn verify(&self) -> Result<()> {
        let manifest = stack::manifest(&config()?.join("stack")).await?;
        ensure!(
            self.configuration(&manifest)? == self.fingerprint,
            "Deployment changed. Review it again."
        );
        Ok(())
    }

    async fn ready(&self) -> Result<bool> {
        let current = stack::services().await?;
        let service = current.get(self.service).context("Service missing")?;
        ensure!(
            service.running && service.health != "unhealthy",
            "Service failed its startup check"
        );
        if self.service == "litellm" {
            return Ok(stack::output(
                Command::new("docker").args([
                    "exec",
                    &service.id,
                    "python",
                    "-c",
                    include_str!("../helpers/route.py"),
                    &self.target,
                ]),
                &[],
                10,
            )
            .await
            .is_ok());
        }
        let endpoints = runtime::endpoints(&current)?;
        let spec = endpoints.get("strata").context("Strata unavailable")?;
        Ok(wire::query(spec, "/v1/status", None)
            .await
            .is_ok_and(|r| r["model"] == self.target))
    }

    async fn deploy(&self) -> Result<()> {
        stack::compose(
            &config()?.join("stack"),
            &[
                "up",
                "-d",
                "--no-deps",
                "--force-recreate",
                "--pull",
                "never",
                self.service,
            ],
            300,
        )
        .await?;
        Ok(())
    }

    pub async fn apply(&self, cancel: &CancellationToken) -> Result<()> {
        let strata = self.service == "strata";
        let path = config()?.join("stack").join(if strata {
            "compose.yaml"
        } else {
            "litellm.yaml"
        });
        let current = stack::services().await?;
        self.verify().await?;
        ensure!(
            current
                .get(self.service)
                .is_some_and(|s| s.id == self.identity)
                && !path.is_symlink()
                && fs::read_to_string(&path)? == self.original,
            "Deployment changed. Review it again."
        );
        ensure!(!cancel.is_cancelled(), "Installation canceled");
        wire::progress(if strata { "replacing" } else { "routing" }, 0, 0);
        write(&path.with_extension("yaml.kiln-backup"), &self.original)?;
        write(&path, &self.changed)?;
        let deployment = self.deploy().await;
        let startup = async {
            deployment?;
            for _ in 0..if strata { 3600 } else { 60 } {
                if self.ready().await? {
                    return Ok(());
                }
                sleep(Duration::from_secs(2)).await;
            }
            bail!("Service did not become ready")
        };
        let outcome = tokio::select! {
            biased;
            _ = cancel.cancelled() => Err(anyhow::anyhow!("Installation canceled")),
            result = startup => result,
        };
        if outcome.is_err() {
            wire::progress("restoring", 0, 0);
            ensure!(
                !path.is_symlink() && fs::read_to_string(&path)? == self.changed,
                "Configuration changed during setup. Inspect the Kiln backup."
            );
            write(&path, &self.original)?;
            self.verify().await?;
            self.deploy().await?;
        }
        outcome
    }
}
