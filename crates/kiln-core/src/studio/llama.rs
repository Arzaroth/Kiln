use super::*;
use crate::{
    catalog,
    fit::{self, GIB},
};
use regex::Regex;
use std::collections::BTreeSet;

pub(super) const ENGINE: &str = "llama.cpp";

#[derive(Deserialize)]
struct Catalog {
    runtime: Vec<Asset>,
    files: BTreeMap<String, Asset>,
    models: BTreeMap<String, Model>,
}

static CATALOG: LazyLock<Catalog> =
    LazyLock::new(|| serde_json::from_str(include_str!("llama.json")).unwrap());

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Model {
    pub(super) base: String,
    pub(super) adapter: Option<String>,
    pub(super) projector: Option<String>,
    pub(super) mtp: Option<u8>,
}

pub(super) fn component_files(name: &str) -> Result<impl Iterator<Item = String> + '_> {
    static SPLIT: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^(.+)-([0-9]+)-of-([0-9]+)\.gguf$").unwrap());
    let (prefix, count) = if let Some(parts) = SPLIT.captures(name) {
        let (_, [prefix, index, total]) = parts.extract();
        ensure!(
            index == "00001" && total.len() == 5 && total != "00000",
            "Select the first shard of a split GGUF"
        );
        (prefix, total.parse::<u32>()?)
    } else {
        ("", 1)
    };
    Ok(std::iter::once(name.to_owned())
        .chain((2..=count).map(move |n| format!("{prefix}-{n:05}-of-{count:05}.gguf"))))
}

impl Model {
    fn parts(&self) -> impl Iterator<Item = (&str, &String)> {
        [
            ("-m", Some(&self.base)),
            ("--lora", self.adapter.as_ref()),
            ("--mmproj", self.projector.as_ref()),
        ]
        .into_iter()
        .filter_map(|(flag, file)| Some((flag, file?)))
    }

    pub(super) fn files(&self) -> Vec<String> {
        self.parts()
            .filter_map(|(_, file)| component_files(file).ok())
            .flatten()
            .collect()
    }

    fn inventory(&self) -> Result<Value> {
        let mut files = BTreeMap::new();
        let mut size = 0u64;
        let mut installed = true;
        let dir = directory()?;
        let assets = assets()?;
        for (_, component) in self.parts() {
            for name in component_files(component)? {
                let id = file_identity(&dir.join(&name))?;
                if let Some(asset) = assets.get(&name) {
                    size += asset.1;
                    installed &= id.is_some_and(|i| i[2] == asset.1);
                } else {
                    size += id.context("Missing local GGUF component")?[2];
                }
                files.insert(name, id);
            }
        }
        Ok(json!({"size":size,"installed":installed,"files":files,"mtp":self.mtp}))
    }
}

pub(super) fn directory() -> Result<PathBuf> {
    Ok(root()?.join("gguf"))
}

pub(super) fn bin() -> Result<PathBuf> {
    Ok(root()?.join(format!("llama-{}", &CATALOG.runtime[1].2[..12])))
}

pub(super) fn assets() -> Result<BTreeMap<String, Asset>> {
    let mut files = library::load()?.files;
    files.extend(CATALOG.files.clone());
    Ok(files)
}

pub(super) fn exclusive(name: &str) -> Result<Vec<String>> {
    let mut models = models()?;
    let model = models.remove(name).context("Unknown GGUF")?;
    let kept: BTreeSet<_> = models.values().flat_map(Model::files).collect();
    Ok(model
        .files()
        .into_iter()
        .filter(|file| !kept.contains(file))
        .collect())
}

pub(super) fn models() -> Result<BTreeMap<String, Model>> {
    let mut models = CATALOG.models.clone();
    for (name, model) in catalog::additions::<Model>(ENGINE)? {
        ensure!(
            catalog::valid(&name, "")
                && !models.contains_key(&name)
                && model.mtp.is_none_or(|m| (1..=8).contains(&m))
                && model
                    .parts()
                    .all(|(_, file)| catalog::valid(file, "") && file.ends_with(".gguf")),
            "Invalid or duplicate llama.cpp definition"
        );
        models.insert(name, model);
    }
    for (name, model) in library::load()?.models {
        models.entry(name).or_insert(model);
    }
    let used: BTreeSet<_> = models.values().flat_map(Model::files).collect();
    if let Ok(entries) = fs::read_dir(directory()?) {
        for entry in entries.flatten() {
            let file = entry.file_name().to_string_lossy().into_owned();
            if let Some(name) = file.strip_suffix(".gguf")
                && catalog::valid(name, "")
                && !used.contains(&file)
                && !name.to_ascii_lowercase().starts_with("mmproj")
                && !name.to_ascii_lowercase().contains("adapter")
            {
                models.entry(name.into()).or_insert(Model {
                    base: file,
                    adapter: None,
                    projector: None,
                    mtp: None,
                });
            }
        }
    }
    Ok(models)
}

pub(super) fn list() -> Result<Vec<Value>> {
    let mut rows = vec![];
    let assets = assets()?;
    for (name, model) in models()? {
        if let Ok(mut info) = model.inventory() {
            info["downloadable"] = json!(model.parts().any(|(_, f)| assets.contains_key(f)));
            info["name"] = json!(name);
            info.as_object_mut().unwrap().remove("files");
            rows.push(info);
        }
    }
    Ok(rows)
}

pub(super) fn identity(name: &str) -> Result<Value> {
    models()?.remove(name).context("Unknown GGUF")?.inventory()
}

pub(super) fn fitting(name: &str, limit: u64, vram: u64) -> Result<(u64, Option<u8>)> {
    let model = models()?.remove(name).context("Unknown GGUF")?;
    let size = model.inventory()?["size"].as_u64().unwrap_or_default() as f64 / GIB;
    let base = directory()?.join(&model.base);
    let header = fs::File::open(base)
        .map_err(anyhow::Error::from)
        .and_then(|mut file| fit::gguf(&mut file))
        .unwrap_or_default();
    let supported = header["limit"].as_u64().filter(|n| *n > 0);
    ensure!(
        supported.is_none_or(|n| n >= 8192),
        "This model supports less than the 8192 tokens Kiln needs"
    );
    let rate = header["kv"].as_f64().unwrap_or_default();
    let free = vram as f64 / 1024.;
    let mut context = limit.min(supported.unwrap_or(limit)).clamp(8192, 262144);
    context = 1 << context.ilog2();
    while context > 8192 && size * 1.08 + rate * context as f64 / GIB + 0.75 > free {
        context /= 2;
    }
    Ok((context, model.mtp))
}

pub(super) async fn plan(r: &Request, card: &Value) -> Result<Value> {
    ensure!(
        cfg!(target_arch = "x86_64") && card["id"].is_string(),
        "Choose an NVIDIA GPU"
    );
    let model = models()?.remove(&r.model).context("Unknown GGUF")?;
    let info = model.inventory()?;
    let dir = bin()?;
    let ready = dir.join("llama-server").is_file();
    let mut download = if ready {
        0
    } else {
        CATALOG.runtime.iter().map(|a| a.1).sum::<u64>()
    };
    let mut space = download;
    if r.action == "install" {
        let assets = assets()?;
        for name in model.files() {
            if let Some(asset) = assets.get(&name) {
                let file = directory()?.join(&name);
                if file.try_exists()? || file.is_symlink() {
                    ensure!(
                        file.is_file() && checksum(&file).await? == asset.2,
                        "Move the damaged GGUF component aside before installing"
                    );
                } else {
                    space += asset.1;
                    if library::local_copy(asset)?.is_none() {
                        download += asset.1;
                    }
                }
            }
        }
        check_space(space).await?;
    } else {
        ensure!(
            matches!(r.action.as_str(), "start" | "switch") && ready && info["installed"] == true,
            "Install llama.cpp and the GGUF components first"
        );
        ensure!(
            r.context.is_power_of_two()
                && (8192..=262144).contains(&r.context)
                && r.port >= 1024
                && (r.spec.unwrap_or(0) == 0 || r.spec == model.mtp),
            "Invalid llama.cpp tuning"
        );
    }
    Ok(
        json!({"gpu":card["id"],"download":download,"build":CATALOG.runtime[1].0,"model":model,"inventory":info,"ready":ready}),
    )
}

pub(super) async fn install(plan: &Value) -> Result<()> {
    let dir = bin()?;
    if plan["ready"] != true {
        let work = tempfile::tempdir_in(root()?)?;
        let unpack = work.path().join("bin");
        fs::create_dir(&unpack)?;
        for (url, size, hash) in &CATALOG.runtime {
            let file = download(work.path(), url, *size, hash).await?;
            output(
                Command::new("tar")
                    .args(["--no-same-owner", "--strip-components=1", "-xzf"])
                    .arg(file)
                    .arg("-C")
                    .arg(&unpack),
                &[],
                180,
            )
            .await?;
        }
        ensure!(
            unpack.join("llama-server").is_file(),
            "Missing llama-server"
        );
        fs::rename(unpack, dir)?;
    }
    fs::create_dir_all(directory()?)?;
    let model: Model = serde_json::from_value(plan["model"].clone())?;
    let assets = assets()?;
    for name in model.files() {
        if let Some(asset) = assets.get(&name) {
            fetch(&directory()?.join(name), asset, false, false).await?;
        }
    }
    Ok(())
}

pub(super) fn arguments(r: &Request, plan: &Value) -> Result<Vec<String>> {
    let model: Model = serde_json::from_value(plan["model"].clone())?;
    let mut args = vec![
        "--host".into(),
        "127.0.0.1".into(),
        "--port".into(),
        r.port.to_string(),
        "--alias".into(),
        r.model.clone(),
        "--api-key-file".into(),
        root()?.join("key").to_string_lossy().into_owned(),
        "--jinja".into(),
        "-ngl".into(),
        "99".into(),
        "-np".into(),
        "1".into(),
        "-c".into(),
        r.context.to_string(),
    ];
    for (flag, file) in model.parts() {
        args.extend([
            flag.into(),
            directory()?.join(file).to_string_lossy().into_owned(),
        ]);
    }
    if let Some(window) = r.spec.or(model.mtp).filter(|v| *v > 0) {
        args.extend([
            "--spec-type".into(),
            "draft-mtp".into(),
            "--spec-draft-n-max".into(),
            window.to_string(),
        ]);
    }
    Ok(args)
}
