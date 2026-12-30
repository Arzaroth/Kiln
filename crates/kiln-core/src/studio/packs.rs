use super::{ASSETS, Asset, root};
use crate::catalog;
use anyhow::{Result, ensure};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    os::unix::fs::MetadataExt,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Download {
    repo: String,
    size: u64,
    sha256: String,
}

pub(super) fn downloads() -> Result<BTreeMap<String, Asset>> {
    let mut packs: BTreeMap<_, _> = ASSETS
        .iter()
        .filter(|(name, _)| !name.starts_with("basalt"))
        .map(|(name, asset)| (name.clone(), asset.clone()))
        .collect();
    for (name, entry) in catalog::additions::<Download>("basalt")? {
        ensure!(
            catalog::valid(&name, "")
                && !ASSETS.contains_key(&name)
                && catalog::valid(&entry.repo, "/")
                && entry.size > 0
                && entry.size <= 1 << 50
                && entry.sha256.len() == 64
                && entry.sha256.bytes().all(|c| c.is_ascii_hexdigit()),
            "Invalid or duplicate Basalt download in models.json"
        );
        let url = format!(
            "https://huggingface.co/{}/resolve/main/{name}.basalt",
            entry.repo
        );
        packs.insert(name, (url, entry.size, entry.sha256.to_ascii_lowercase()));
    }
    Ok(packs)
}

pub(super) fn identity(name: &str) -> Result<Option<[u64; 5]>> {
    let file = root()?.join(format!("{name}.basalt"));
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

pub(super) fn context(name: &str) -> u64 {
    if name.starts_with("Qwen4-") {
        1048576
    } else {
        262144
    }
}

pub(super) fn list() -> Result<Vec<Value>> {
    let downloads = downloads()?;
    let mut names: BTreeSet<_> = downloads.keys().cloned().collect();
    let dir = root()?;
    if dir.try_exists()? {
        for entry in fs::read_dir(dir)?.flatten() {
            if let Some(name) = entry
                .file_name()
                .to_str()
                .and_then(|s| s.strip_suffix(".basalt"))
                && catalog::valid(name, "")
            {
                names.insert(name.to_owned());
            }
        }
    }
    let mut rows = vec![];
    for name in names {
        let Ok(file) = identity(&name) else {
            continue;
        };
        let local = file.map(|id| id[2]);
        let asset = downloads.get(&name);
        let size = asset.map(|a| a.1).or(local);
        if let Some(size) = size {
            rows.push(json!({"name":name, "size":size, "installed":local==Some(size),
                "downloadable":asset.is_some(), "context":context(&name), "speculative":name.starts_with("Qwen4-")}));
        }
    }
    rows.sort_by_key(|row| row["size"].as_u64());
    Ok(rows)
}
