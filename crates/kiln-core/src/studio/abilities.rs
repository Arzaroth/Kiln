use super::*;

#[derive(Deserialize, Serialize)]
struct Ability {
    x86_64: Asset,
    #[serde(skip_serializing_if = "Option::is_none")]
    aarch64: Option<Asset>,
    parts: BTreeMap<String, Asset>,
}

static CATALOG: LazyLock<BTreeMap<String, Ability>> =
    LazyLock::new(|| serde_json::from_str(include_str!("abilities.json")).unwrap());

impl Ability {
    fn named(name: &str) -> Result<&'static Self> {
        CATALOG.get(name).context("Unknown ability")
    }

    fn program(&self) -> Option<&Asset> {
        if cfg!(target_arch = "aarch64") {
            self.aarch64.as_ref()
        } else {
            Some(&self.x86_64)
        }
    }

    fn size(&self) -> u64 {
        self.program().map_or(0, |asset| asset.1)
            + self.parts.values().map(|asset| asset.1).sum::<u64>()
    }

    fn folder(&self, name: &str) -> Result<PathBuf> {
        let hash = format!("{:x}", Sha256::digest(serde_json::to_vec(self)?));
        Ok(root()?.join(format!("{name}-{}", &hash[..12])))
    }
}

pub(crate) fn installed(name: &str) -> Result<PathBuf> {
    let folder = Ability::named(name)?.folder(name)?;
    ensure!(folder.is_dir(), "Turn this ability on in Launcher first");
    Ok(folder)
}

pub(super) fn list(card: &Value) -> Vec<Value> {
    CATALOG
        .iter()
        .filter(|(name, ability)| {
            let usable = *name != router::NAME || !card["id"].is_null();
            ability.program().is_some() && (usable || installed(name).is_ok())
        })
        .map(|(name, ability)| {
            json!({"name":name,"size":ability.size(),"installed":installed(name).is_ok()})
        })
        .collect()
}

fn folders(name: &str) -> Result<Vec<PathBuf>> {
    let mut found = vec![];
    for entry in fs::read_dir(root()?).into_iter().flatten().flatten() {
        let file = entry.file_name().to_string_lossy().into_owned();
        let ours = file
            .strip_prefix(name)
            .and_then(|rest| rest.strip_prefix('-'))
            .is_some_and(|hash| hash.len() == 12 && hash.bytes().all(|c| c.is_ascii_hexdigit()));
        if ours && entry.file_type()?.is_dir() {
            found.push(entry.path());
        }
    }
    found.sort();
    Ok(found)
}

pub(super) async fn plan(r: &Request) -> Result<Value> {
    let ability = Ability::named(&r.engine)?;
    let folders = folders(&r.engine)?;
    if r.action == "disable" {
        ensure!(!folders.is_empty(), "This ability is already off");
        return Ok(json!({"folders":folders,"size":ability.size()}));
    }
    ensure!(installed(&r.engine).is_err(), "This ability is already on");
    let program = ability
        .program()
        .context("Not available for this processor")?;
    if r.engine == router::NAME {
        router::check().await?;
    }
    check_space(ability.size() * 2).await?;
    Ok(json!({"download":ability.size(),"build":program.0,"folders":folders}))
}

async fn unpack(work: &Path, asset: &Asset, dest: &Path) -> Result<()> {
    let (url, size, hash) = asset;
    let file = download(work, url, *size, hash).await?;
    fs::create_dir(dest)?;
    output(
        Command::new("tar")
            .args(["--no-same-owner", "--strip-components=1", "-xf"])
            .arg(file)
            .arg("-C")
            .arg(dest),
        &[],
        300,
    )
    .await
    .context("Check tar and bzip2")?;
    Ok(())
}

pub(super) async fn enable(r: &Request) -> Result<()> {
    let ability = Ability::named(&r.engine)?;
    let old = folders(&r.engine)?;
    let work = tempfile::tempdir_in(root()?)?;
    let stage = work.path().join("stage");
    fs::create_dir(&stage)?;
    let program = ability
        .program()
        .context("Not available for this processor")?;
    if r.engine == router::NAME {
        router::checkout(program, &stage.join("bin")).await?;
    } else {
        unpack(work.path(), program, &stage.join("bin")).await?;
    }
    for (name, asset) in &ability.parts {
        fs::create_dir_all(stage.join(name).parent().context("Invalid file")?)?;
        if asset.0.contains(".tar.") {
            unpack(work.path(), asset, &stage.join(name)).await?;
        } else {
            fetch(&stage.join(name), asset, false, false).await?;
        }
    }
    if r.engine == router::NAME {
        router::prove(&stage).await?;
    }
    fs::rename(stage, ability.folder(&r.engine)?)?;
    for folder in old {
        fs::remove_dir_all(folder)?;
    }
    Ok(())
}

pub(super) fn disable(r: &Request) -> Result<()> {
    for folder in folders(&r.engine)? {
        fs::remove_dir_all(folder)?;
    }
    Ok(())
}
