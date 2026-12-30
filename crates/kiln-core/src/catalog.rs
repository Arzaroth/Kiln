use crate::{
    fit::{self, GIB, dimensions},
    runtime::local_name,
    stack,
};
use anyhow::{Context, Result, bail, ensure};
use regex::Regex;
use serde_json::{Value, json};
use std::{collections::BTreeMap, time::Duration};
use tokio::process::Command;

const PART: &str = r"[A-Za-z0-9][A-Za-z0-9_.-]{0,110}";

pub fn valid(name: &str, separator: &str) -> bool {
    let suffix = if separator.is_empty() {
        String::new()
    } else {
        format!("{separator}{PART}")
    };
    local_name(name)
        && Regex::new(&format!("^{PART}{suffix}$"))
            .unwrap()
            .is_match(name)
}

pub(crate) fn additions<T: serde::de::DeserializeOwned>(
    section: &str,
) -> Result<BTreeMap<String, T>> {
    let path = crate::config()?.join("models.json");
    if !path.try_exists()? {
        return Ok(BTreeMap::new());
    }
    let mut groups: BTreeMap<String, Value> =
        serde_json::from_slice(&std::fs::read(path)?).context("Check models.json")?;
    match groups.remove(section) {
        Some(entries) => serde_json::from_value(entries)
            .with_context(|| format!("Check {section} in models.json")),
        None => Ok(BTreeMap::new()),
    }
}

pub struct Catalog<'a> {
    pub library: &'a str,
    pub hub: &'a str,
    pub registry: &'a str,
}
pub const PUBLIC: Catalog<'static> = Catalog {
    library: "https://ollama.com",
    hub: "https://huggingface.co",
    registry: "https://registry.ollama.ai/v2/library",
};

async fn request(url: String, range: Option<usize>) -> Result<reqwest::Response> {
    let mut request = reqwest::Client::builder()
        .timeout(Duration::from_secs(12))
        .https_only(!cfg!(test))
        .build()?
        .get(url);
    if let Some(size) = range {
        request = request.header(reqwest::header::RANGE, format!("bytes=0-{}", size - 1));
    }
    request
        .send()
        .await
        .and_then(|r| r.error_for_status())
        .context("Catalog request failed. Check connectivity and public access to the variant.")
}

async fn fetch(url: String) -> Result<String> {
    let mut response = request(url, None).await?;
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await? {
        ensure!(
            bytes.len() + chunk.len() <= 4194304,
            "Catalog response too large"
        );
        bytes.extend(chunk);
    }
    Ok(String::from_utf8(bytes)?)
}

async fn head(url: String) -> Result<Vec<u8>> {
    let mut response = request(url, Some(fit::HEADER)).await?;
    let mut bytes = Vec::new();
    while bytes.len() < fit::HEADER
        && let Some(chunk) = response.chunk().await?
    {
        bytes.extend(chunk);
    }
    bytes.truncate(fit::HEADER);
    Ok(bytes)
}

async fn get(url: String) -> Result<Value> {
    Ok(serde_json::from_str(&fetch(url).await?)?)
}

fn links(html: &str, prefix: &str) -> Result<Vec<String>> {
    let re = Regex::new(&format!(
        r#"href="/library/{}({PART})""#,
        regex::escape(prefix)
    ))?;
    let mut names = vec![];
    for cap in re.captures_iter(html) {
        let s = cap[1].to_owned();
        if local_name(&format!("{prefix}{s}")) && !names.contains(&s) {
            names.push(s)
        }
    }
    Ok(names)
}

impl Catalog<'_> {
    pub async fn search(&self, source: &str, term: &str) -> Result<Vec<String>> {
        ensure!(
            Regex::new(r"^[a-zA-Z0-9_ ./+-]{0,90}$")?.is_match(term),
            "Use a model or repository name"
        );
        let q = urlencoding::encode(term);
        let mut names = match source {
            "ollama" => links(&fetch(format!("{}/search?q={q}", self.library)).await?, "")?,
            "hf" => {
                let data = get(format!(
                    "{}/api/models?filter=gguf&limit=50&search={q}",
                    self.hub
                ))
                .await?;
                let mut names = vec![];
                for row in data.as_array().context("Invalid catalog")? {
                    if let Some(id) = row["id"].as_str()
                        && (row["gated"].is_null() || row["gated"] == false)
                        && valid(id, "/")
                        && !names.iter().any(|s| s == id)
                    {
                        names.push(id.to_owned())
                    }
                }
                names
            }
            _ => bail!("Unknown catalog"),
        };
        names.truncate(100);
        Ok(names)
    }
    pub async fn variants(&self, source: &str, name: &str) -> Result<Vec<String>> {
        match source {
            "ollama" if valid(name, "") => links(
                &fetch(format!("{}/library/{name}/tags", self.library)).await?,
                &format!("{name}:"),
            ),
            "hf" if valid(name, "/") => {
                let data = get(format!("{}/api/models/{name}?blobs=true", self.hub)).await?;
                let skip = Regex::new(r"(?i)mmproj|-\d+-of-\d+")?;
                Ok(data["siblings"]
                    .as_array()
                    .context("Missing repository files")?
                    .iter()
                    .filter_map(|s| s["rfilename"].as_str())
                    .filter(|s| {
                        valid(s, "") && s.to_lowercase().ends_with(".gguf") && !skip.is_match(s)
                    })
                    .map(str::to_string)
                    .collect())
            }
            _ => bail!("Invalid model name"),
        }
    }

    async fn metadata(&self, name: &str, tag: &str, digest: &str, hub: bool) -> Result<Value> {
        if hub {
            let data = get(format!("{}/{name}/resolve/main/config.json", self.hub)).await?;
            let config = data.get("text_config").unwrap_or(&data);
            return Ok(dimensions(|key| {
                config[match key {
                    "block_count" => "num_hidden_layers",
                    "attention.head_count" => "num_attention_heads",
                    "attention.head_count_kv" => "num_key_value_heads",
                    "embedding_length" => "hidden_size",
                    "context_length" => "max_position_embeddings",
                    _ => "head_dim",
                }]
                .as_u64()
                .unwrap_or_default()
            }));
        }
        ensure!(
            Regex::new("^sha256:[0-9a-f]{64}$")?.is_match(digest),
            "Missing digest"
        );
        let html = fetch(format!(
            "{}/library/{name}:{tag}/blobs/{}",
            self.library,
            &digest[7..19]
        ))
        .await?;
        let fields: BTreeMap<_, _> =
            Regex::new(r">([\w.-]+)</div>\s*<div [^>]+>\s*([\w.-]+)</div>")?
                .captures_iter(&html)
                .map(|cap| (cap[1].to_string(), cap[2].to_string()))
                .collect();
        let arch = fields
            .get("general.architecture")
            .context("Missing architecture")?;
        let mut result = dimensions(|key| {
            fields
                .get(&format!("{arch}.{key}"))
                .and_then(|s| s.parse().ok())
                .unwrap_or_default()
        });
        result["quant"] = json!(fields.get("general.file_type"));
        Ok(result)
    }
    async fn header(&self, base: &str, name: &str, digest: &str) -> Result<Value> {
        ensure!(
            Regex::new("^sha256:[0-9a-f]{64}$")?.is_match(digest),
            "Missing digest"
        );
        fit::header(&head(format!("{base}/{name}/blobs/{digest}")).await?)
    }
    pub async fn remote(&self, source: &str, name: &str, tag: &str) -> Result<Value> {
        ensure!(
            self.variants(source, name).await?.iter().any(|s| s == tag),
            "Variant unavailable. Refresh the catalog."
        );
        let hub = source == "hf";
        let (prefix, base) = if hub {
            ("hf.co/", format!("{}/v2", self.hub))
        } else {
            ("", self.registry.to_string())
        };
        let model = format!("{prefix}{name}:{tag}");
        let manifest = get(format!("{base}/{name}/manifests/{tag}")).await?;
        let layers = manifest["layers"].as_array().context("Missing layers")?;
        let digest = layers
            .iter()
            .find(|r| r["mediaType"] == "application/vnd.ollama.image.model")
            .and_then(|r| r["digest"].as_str())
            .filter(|_| local_name(&model))
            .context("No local weights in this variant")?;
        let mut item = self
            .metadata(name, tag, digest, hub)
            .await
            .unwrap_or_else(|_| json!({}));
        if item["kv"].as_f64().unwrap_or_default() == 0.
            && let Ok(header) = self.header(&base, name, digest).await
        {
            item["kv"] = header["kv"].clone();
            if item["limit"].as_u64().unwrap_or_default() == 0 {
                item["limit"] = header["limit"].clone();
            }
        }
        let mut size = 0.;
        let mut files = vec![];
        for layer in layers {
            size += layer["size"].as_u64().context("Missing layer size")? as f64;
            files.push(&layer["digest"]);
        }
        item["model"] = json!(model);
        item["size"] = json!(size / GIB);
        item["files"] = json!(files);
        Ok(item)
    }
}

pub fn supported_context(n: u64) -> bool {
    (2048..=1_048_576).contains(&n) && n.is_power_of_two()
}

pub fn contexts(row: &Value) -> Vec<u64> {
    row["contexts"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_u64)
        .filter(|n| supported_context(*n))
        .collect()
}

pub async fn strata(container: &str) -> Result<Vec<Value>> {
    let raw = stack::output(
        Command::new("docker").args([
            "exec",
            "-w",
            "/opt/strata/terminal",
            container,
            "./python/bin/python3",
            "-B",
            "-c",
            include_str!("../helpers/strata.py"),
        ]),
        &[],
        30,
    )
    .await?;
    let mut rows: Vec<Value> = serde_json::from_str(&raw)?;
    rows.retain(|row| {
        ["family", "variant"]
            .iter()
            .all(|k| row[k].as_str().is_some_and(|s| valid(s, "")))
            && row["model"].as_str().is_some_and(local_name)
    });
    for row in &mut rows {
        for k in ["size", "disk", "weights"] {
            row[k] = json!(row[k].as_f64().context("Missing Strata size")? * 1e9 / GIB)
        }
    }
    Ok(rows)
}
