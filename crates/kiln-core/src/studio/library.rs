use super::*;
use crate::{
    catalog::valid,
    fit::{self, GIB},
    memory,
};

const HUB: &str = "https://huggingface.co";

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Library {
    pub(super) packs: BTreeMap<String, Asset>,
    pub(super) files: BTreeMap<String, Asset>,
    pub(super) models: BTreeMap<String, llama::Model>,
}

#[derive(Serialize)]
pub(crate) struct Query<'a> {
    pub(crate) engine: &'a str,
    pub(crate) text: &'a str,
    pub(crate) repo: &'a str,
    pub(crate) variant: &'a str,
    pub(crate) context: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Blob {
    pub(super) path: String,
    pub(super) asset: Asset,
}

#[derive(Serialize)]
struct Choice {
    name: String,
    files: BTreeMap<String, Asset>,
    model: Option<llama::Model>,
}

pub(super) fn load() -> Result<Library> {
    Ok(match read("library")? {
        Value::Null => Library::default(),
        data => serde_json::from_value(data).context("Check the Kiln library file")?,
    })
}

pub(crate) async fn engines() -> Vec<&'static str> {
    let card = gpu().await;
    let mut names = vec![];
    if cfg!(target_arch = "x86_64") {
        if card["engines"].as_array().is_some_and(|e| !e.is_empty()) {
            names.push(endpoint_name("basalt"));
        }
        if card["id"].is_string() {
            names.push(endpoint_name(llama::ENGINE));
        }
    }
    names
}

async fn hub(path: &str) -> Result<Value> {
    let text = output(
        Command::new("curl").args([
            "-q",
            "--fail",
            "--silent",
            "--location",
            "--proto",
            "=https",
            "--max-time",
            "20",
            "--max-filesize",
            "16777216",
            &format!("{HUB}/api/models{path}"),
        ]),
        &[],
        25,
    )
    .await
    .context("Hugging Face is unavailable. Check connectivity and the repository name.")?;
    Ok(serde_json::from_str(&text)?)
}

pub(super) fn blobs(repo: &str, listing: &Value, suffix: &str) -> Result<Vec<Blob>> {
    let commit = listing["sha"]
        .as_str()
        .filter(|s| s.len() == 40 && s.bytes().all(|c| c.is_ascii_hexdigit()))
        .context("Missing repository revision")?;
    Ok(listing["siblings"]
        .as_array()
        .context("Missing repository files")?
        .iter()
        .filter_map(|item| {
            let path = item["rfilename"].as_str()?;
            let hash = item["lfs"]["sha256"].as_str()?;
            let size = item["size"].as_u64().filter(|n| *n > 0)?;
            (path.ends_with(suffix)
                && path.split('/').all(|part| valid(part, ""))
                && hash.len() == 64
                && hash.bytes().all(|c| c.is_ascii_hexdigit()))
            .then(|| Blob {
                path: path.into(),
                asset: (
                    format!("{HUB}/{repo}/resolve/{commit}/{path}"),
                    size,
                    hash.to_ascii_lowercase(),
                ),
            })
        })
        .collect())
}

fn base(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

pub(super) fn role(path: &str) -> &'static str {
    let name = base(path).to_ascii_lowercase();
    if name.contains("mmproj") {
        "projector"
    } else if name.contains("adapter") || name.contains("lora") {
        "adapter"
    } else if name.starts_with("mtp-") || name.contains("draft") || name.contains("dflash") {
        "draft"
    } else if name.contains("imatrix") {
        "data"
    } else {
        "base"
    }
}

fn shards(first: &str) -> Option<Vec<String>> {
    let (folder, file) = first.rsplit_once('/').unwrap_or(("", first));
    let names = llama::component_files(file).ok()?;
    Some(
        names
            .map(|name| {
                if folder.is_empty() {
                    name
                } else {
                    format!("{folder}/{name}")
                }
            })
            .collect(),
    )
}

pub(super) fn bases(blobs: &[Blob]) -> Vec<&str> {
    blobs
        .iter()
        .map(|blob| blob.path.as_str())
        .filter(|path| role(path) == "base")
        .filter(|path| {
            shards(path).is_some_and(|parts| {
                parts
                    .iter()
                    .all(|part| blobs.iter().any(|blob| blob.path == *part))
            })
        })
        .collect()
}

pub(super) fn parts<'a>(blobs: &'a [Blob], kind: &str) -> Option<&'a Blob> {
    let mut found: Vec<_> = blobs.iter().filter(|b| role(&b.path) == kind).collect();
    if kind == "adapter" {
        return (found.len() == 1).then(|| found[0]);
    }
    found.sort_by_key(|blob| {
        let name = blob.path.to_ascii_lowercase();
        (name.contains("bf16"), !name.contains("f16"))
    });
    found.first().copied()
}

fn free_name(name: &str, hash: &str, taken: impl Fn(&str) -> bool) -> String {
    if taken(name) {
        format!("{}-{name}", &hash[..8])
    } else {
        name.into()
    }
}

fn pick(engine: &str, blobs: &[Blob], variant: &str) -> Result<Choice> {
    let chosen = blobs
        .iter()
        .find(|blob| blob.path == variant)
        .context("Variant unavailable. Search again.")?;
    let hash = &chosen.asset.2;
    if engine == endpoint_name("basalt") {
        let known = packs::downloads()?;
        let stem = base(variant).trim_end_matches(".basalt");
        let name = free_name(stem, hash, |name| match known.get(name) {
            Some(asset) => asset.2 != *hash,
            None => packs::identity(name).is_ok_and(|id| id.is_some()),
        });
        return Ok(Choice {
            files: [(format!("{name}.basalt"), chosen.asset.clone())].into(),
            name,
            model: None,
        });
    }
    ensure!(
        bases(blobs).contains(&variant),
        "Select a complete GGUF model"
    );
    let known = llama::assets()?;
    let folder = llama::directory()?;
    let occupied = |name: &str, hash: &str| match known.get(name) {
        Some(asset) => asset.2 != hash,
        None => folder.join(name).exists(),
    };
    let same = |hash: &str| {
        known
            .iter()
            .find(|(_, asset)| asset.2 == hash)
            .map(|(name, _)| name.clone())
    };
    let paths = shards(variant).context("Select the first shard")?;
    let pieces: Vec<&Blob> = paths
        .iter()
        .filter_map(|path| blobs.iter().find(|blob| blob.path == *path))
        .collect();
    let clash = pieces
        .iter()
        .any(|blob| occupied(base(&blob.path), &blob.asset.2));
    let local = |blob: &Blob| free_name(base(&blob.path), hash, |_| clash);
    let mut files: BTreeMap<_, _> = pieces
        .iter()
        .map(|blob| (local(blob), blob.asset.clone()))
        .collect();
    let mut extra = |kind: &str, prefix: &str| {
        let blob = parts(blobs, kind)?;
        let name =
            same(&blob.asset.2).unwrap_or_else(|| format!("{prefix}-{}.gguf", &blob.asset.2[..12]));
        files.insert(name.clone(), blob.asset.clone());
        Some(name)
    };
    let model = llama::Model {
        adapter: extra("adapter", "adapter"),
        projector: extra("projector", "mmproj"),
        base: local(chosen),
        mtp: None,
    };
    let stem = model.base.trim_end_matches(".gguf");
    let stem = stem.split("-00001-of-").next().unwrap_or(stem);
    let wanted = model.files();
    let installed = load()?
        .models
        .into_iter()
        .find(|(_, other)| other.files() == wanted);
    let name = match installed {
        Some((name, _)) => name,
        None => {
            let defined = llama::models()?;
            free_name(stem, hash, |name| {
                defined
                    .get(name)
                    .is_some_and(|other| other.files() != wanted)
            })
        }
    };
    Ok(Choice {
        name,
        files,
        model: Some(model),
    })
}

fn target(engine: &str, name: &str) -> Result<PathBuf> {
    Ok(if engine == endpoint_name("basalt") {
        root()?.join(name)
    } else {
        llama::directory()?.join(name)
    })
}

fn caches() -> Vec<PathBuf> {
    let env = |key: &str| std::env::var_os(key).map(PathBuf::from);
    let home = env("HOME").unwrap_or_default();
    let hub = env("HF_HUB_CACHE")
        .or_else(|| env("HF_HOME").map(|dir| dir.join("hub")))
        .unwrap_or_else(|| {
            env("XDG_CACHE_HOME")
                .unwrap_or_else(|| home.join(".cache"))
                .join("huggingface/hub")
        });
    let mut dirs: Vec<_> = fs::read_dir(hub)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path().join("blobs"))
        .collect();
    dirs.push(home.join(".ollama/models/blobs"));
    dirs
}

pub(super) fn local_copy(asset: &Asset) -> Result<Option<PathBuf>> {
    let (_, size, hash) = asset;
    let folder = llama::directory()?;
    let own = llama::assets()?
        .into_iter()
        .filter(|(_, known)| known.2 == *hash)
        .map(|(name, _)| folder.join(name));
    let cached = caches()
        .into_iter()
        .flat_map(|dir| [dir.join(hash), dir.join(format!("sha256-{hash}"))]);
    Ok(own
        .chain(cached)
        .find(|path| fs::metadata(path).is_ok_and(|m| m.is_file() && m.len() == *size)))
}

pub(crate) async fn browse(operation: &str, query: &Query<'_>) -> Result<Vec<String>> {
    let suffix = if query.engine == endpoint_name("basalt") {
        ".basalt"
    } else {
        ".gguf"
    };
    if operation == "search" {
        ensure!(
            query.text.len() <= 90
                && query
                    .text
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "_ ./+-".contains(c)),
            "Use a model or repository name"
        );
        let rows = hub(&format!(
            "?filter={}&sort=downloads&limit=50&search={}",
            &suffix[1..],
            urlencoding::encode(query.text)
        ))
        .await?;
        return Ok(rows
            .as_array()
            .context("Invalid catalog")?
            .iter()
            .filter(|row| row["gated"].is_null() || row["gated"] == false)
            .filter_map(|row| row["id"].as_str().filter(|id| valid(id, "/")))
            .map(str::to_owned)
            .collect());
    }
    let blobs = files(query.repo, suffix).await?;
    Ok(if suffix == ".basalt" {
        blobs.into_iter().map(|blob| blob.path).collect()
    } else {
        bases(&blobs).into_iter().map(str::to_owned).collect()
    })
}

async fn files(repo: &str, suffix: &str) -> Result<Vec<Blob>> {
    ensure!(valid(repo, "/"), "Invalid model name");
    blobs(repo, &hub(&format!("/{repo}?blobs=true")).await?, suffix)
}

async fn header(asset: &Asset) -> Result<Value> {
    let file = tempfile::NamedTempFile::new()?;
    output(
        Command::new("curl")
            .args([
                "-q",
                "--fail",
                "--silent",
                "--location",
                "--proto",
                "=https",
                "--max-time",
                "20",
                "--range",
                &format!("0-{}", fit::HEADER - 1),
                "--output",
            ])
            .arg(file.path())
            .arg(&asset.0),
        &[],
        25,
    )
    .await?;
    fit::gguf(&mut file.reopen()?)
}

fn similar(
    engine: &str,
    size: u64,
    fit: &Value,
    card: &Value,
    system: &Value,
) -> Result<Option<Value>> {
    let (Some(vram), Some(ram)) = (card["total"].as_u64(), system["total"].as_u64()) else {
        return Ok(None);
    };
    let sizes: BTreeMap<String, u64> = packs::list()?
        .into_iter()
        .chain(llama::list()?)
        .filter_map(|row| Some((row["name"].as_str()?.to_owned(), row["size"].as_u64()?)))
        .collect();
    let history = read("history")?;
    Ok(history
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|run| {
            let name = run["id"]
                .as_str()?
                .strip_prefix(engine)?
                .strip_prefix('/')?;
            let other = *sizes.get(name)?;
            let close = other <= size * 3 / 2 && size <= other * 3 / 2;
            (run["gpu_id"] == card["id"] && close && *fit == memory::placement(other, vram, ram))
                .then(|| {
                    (
                        other.abs_diff(size),
                        json!({"name":name,"rate":run["rate"]}),
                    )
                })
        })
        .min_by_key(|(distance, _)| *distance)
        .map(|(_, run)| run))
}

struct Entry<'a> {
    engine: &'a str,
    name: String,
    files: Vec<PathBuf>,
}

impl Drop for Entry<'_> {
    fn drop(&mut self) {
        if !self.files.is_empty() && !self.files.iter().any(|file| file.exists()) {
            let _ = discard(self.engine, &self.name);
        }
    }
}

async fn plan(query: &Query<'_>) -> Result<(Choice, Value)> {
    let basalt = query.engine == endpoint_name("basalt");
    let suffix = if basalt { ".basalt" } else { ".gguf" };
    let blobs = files(query.repo, suffix).await?;
    let choice = pick(query.engine, &blobs, query.variant)?;
    let mut missing = 0;
    let mut reused = 0;
    let mut damaged = vec![];
    let recorded = if basalt {
        packs::downloads()?
            .into_iter()
            .map(|(name, asset)| (format!("{name}.basalt"), asset))
            .collect()
    } else {
        llama::assets()?
    };
    let mut state = vec![];
    for (name, asset) in &choice.files {
        let identity = file_identity(&target(query.engine, name)?)?;
        let wrong = identity.is_some_and(|id| id[2] != asset.1);
        if wrong {
            ensure!(
                recorded.get(name).is_some_and(|known| known.2 == asset.2),
                "{name} already exists and Kiln did not download it. Move it aside first."
            );
            damaged.push(name.clone());
        }
        if identity.is_none() || wrong {
            missing += asset.1;
            if local_copy(asset)?.is_some() {
                reused += asset.1;
            }
        }
        state.push(identity);
    }
    let total: u64 = choice.files.values().map(|asset| asset.1).sum();
    let mut item = if basalt {
        json!({})
    } else {
        header(
            &blobs
                .iter()
                .find(|b| b.path == query.variant)
                .unwrap()
                .asset,
        )
        .await
        .unwrap_or_else(|_| json!({}))
    };
    item["size"] = json!(total as f64 / GIB);
    item["disk"] = json!(missing as f64 / GIB);
    let mut free = fit::capacity(query.engine, None).await?;
    free["disk"] = json!(free_space().await? as f64 / 1048576.);
    let mut summary = fit::estimate(&item, query.context, free);
    let system = memory::Host::default().system()?;
    let card = gpu().await;
    if let (Some(vram), Some(ram)) = (card["total"].as_u64(), system["total"].as_u64()) {
        summary["fit"] = json!(memory::placement(total, vram, ram));
    }
    summary["model"] = json!(choice.name);
    summary["similar"] = json!(similar(
        query.engine,
        total,
        &summary["fit"],
        &card,
        &system
    )?);
    summary["damaged"] = json!(damaged);
    summary["reused"] = json!(reused as f64 / GIB);
    summary["parts"] = json!(
        choice
            .model
            .iter()
            .flat_map(|m| [
                m.adapter.as_ref().map(|_| "adapter"),
                m.projector.as_ref().map(|_| "projector")
            ])
            .flatten()
            .collect::<Vec<_>>()
    );
    summary["token"] = json!(format!(
        "{:x}",
        Sha256::digest(serde_json::to_vec(&(query, &choice, state))?)
    ));
    Ok((choice, summary))
}

pub(crate) async fn preview(query: &Query<'_>) -> Result<Value> {
    Ok(plan(query).await?.1)
}

pub(crate) async fn install(query: &Query<'_>, token: &str) -> Result<()> {
    let (choice, summary) = plan(query).await?;
    ensure!(
        summary["token"] == token,
        "Selection or deployment changed. Review it again."
    );
    ensure!(
        summary["verdict"] != "diskLow",
        "Not enough disk space for this variant"
    );
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(private_dir()?.join("studio"))?;
    fs::create_dir_all(llama::directory()?)?;
    let damaged: Vec<String> = serde_json::from_value(summary["damaged"].clone())?;
    let mut wanted = vec![];
    for (name, asset) in &choice.files {
        let file = target(query.engine, name)?;
        if file.exists() && !damaged.contains(name) {
            wire::progress("checking", 0, 0);
            ensure!(
                checksum(&file).await? == asset.2,
                "{name} does not match its checksum. Move it aside, then add the model again."
            );
        } else {
            wanted.push((file, asset, damaged.contains(name)));
        }
    }
    let mut library = load()?;
    let known =
        library.models.contains_key(&choice.name) || library.packs.contains_key(&choice.name);
    let mut entry = Entry {
        engine: query.engine,
        name: choice.name.clone(),
        files: if known {
            vec![]
        } else {
            wanted.iter().map(|(file, ..)| file.clone()).collect()
        },
    };
    if let Some(model) = choice.model {
        library.models.insert(choice.name, model);
        library.files.extend(choice.files.clone());
    } else {
        library.packs.extend(
            choice
                .files
                .values()
                .map(|a| (choice.name.clone(), a.clone())),
        );
    }
    save("library", &json!(library))?;
    for (file, asset, replace) in &wanted {
        fetch(file, asset, false, *replace).await?;
    }
    entry.files.clear();
    wire::progress("complete", 0, 0);
    Ok(())
}

pub(super) fn removal(r: &Request, active: &Value) -> Result<Value> {
    ensure!(
        active["request"]["model"] != r.model,
        "Stop the managed engine first"
    );
    let files = if r.engine == llama::ENGINE {
        let folder = llama::directory()?;
        llama::exclusive(&r.model)?
            .into_iter()
            .map(|name| folder.join(name))
            .collect()
    } else {
        vec![pack_path(&r.model)?]
    };
    let mut size = 0;
    let mut found = BTreeMap::new();
    for file in files {
        if let Some(id) = file_identity(&file)? {
            size += id[2];
            found.insert(file, id);
        }
    }
    ensure!(!found.is_empty(), "No downloaded files");
    Ok(json!({"files":found,"size":size}))
}

pub(super) fn remove(r: &Request, plan: &Value) -> Result<()> {
    for file in plan["files"].as_object().context("Missing files")?.keys() {
        fs::remove_file(file)?;
    }
    discard(endpoint_name(&r.engine), &r.model)
}

fn discard(engine: &str, name: &str) -> Result<()> {
    let mut library = load()?;
    if engine == endpoint_name(llama::ENGINE) {
        library.models.remove(name);
        let used: std::collections::BTreeSet<_> =
            library.models.values().flat_map(|m| m.files()).collect();
        library.files.retain(|name, _| used.contains(name));
    } else {
        library.packs.remove(name);
    }
    save("library", &json!(library))
}
