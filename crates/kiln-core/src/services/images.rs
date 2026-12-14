use super::{Catalog, catalog, fingerprint, registry};
use crate::{config, stack};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

#[derive(Serialize, Deserialize)]
struct Offer {
    image: String,
    container: String,
    token: String,
    versions: Vec<String>,
    problem: Option<String>,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct State {
    daily: bool,
    checked: u64,
    skipped: BTreeMap<String, String>,
    offers: BTreeMap<String, Offer>,
}

fn now() -> Result<u64> {
    Ok(SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs())
}

impl State {
    fn read() -> Result<Self> {
        let path = config()?.join("image-updates.json");
        if !path.try_exists()? {
            return Ok(Self::default());
        }
        Ok(serde_json::from_slice(&fs::read(path)?)?)
    }

    fn save(&self) -> Result<()> {
        stack::write(
            &config()?.join("image-updates.json"),
            serde_json::to_vec_pretty(self)?,
        )
    }

    fn offer(&self, name: &str, tag: &str, token: &str) -> Result<&Offer> {
        let offer = self
            .offers
            .get(name)
            .context("Check for image updates first")?;
        ensure!(
            offer.token == token && offer.versions.iter().any(|v| v == tag),
            "Refresh image versions and review again"
        );
        Ok(offer)
    }
}

fn review(plan: &Catalog, name: &str) -> Result<String> {
    let digest = fingerprint(&plan.manifest, &plan.source, &plan.inputs)?;
    Ok(format!(
        "{:x}",
        Sha256::digest(serde_json::to_vec(&(
            &plan.daemon,
            digest,
            name,
            plan.current.get(name).map(|s| &s.id)
        ))?)
    ))
}

async fn snapshot() -> Result<Catalog> {
    let plan = catalog().await?;
    if let Some(reason) = plan.summary["problem"].as_str() {
        anyhow::bail!("{reason}")
    }
    ensure!(plan.summary["fresh"] == false, "Deploy a service first");
    Ok(plan)
}

pub fn status() -> Result<Value> {
    let state = State::read()?;
    let mut result = serde_json::to_value(&state)?;
    result["due"] = json!(state.daily && now()?.saturating_sub(state.checked) >= 86400);
    Ok(result)
}

pub fn preferences(operation: &str, name: &str, tag: &str, token: &str) -> Result<()> {
    let _lock = stack::install_lock()?;
    let mut state = State::read()?;
    match operation {
        "daily" => state.daily = true,
        "manual" => state.daily = false,
        "skip" => {
            state.offer(name, tag, token)?;
            state.skipped.insert(name.into(), tag.into());
        }
        "unskip" => {
            ensure!(
                state.skipped.get(name).is_some_and(|v| v == tag),
                "Skipped version changed"
            );
            state.skipped.remove(name);
        }
        _ => anyhow::bail!("Unknown preference"),
    }
    state.save()
}

pub async fn check() -> Result<()> {
    let plan = snapshot().await?;
    let offers = discover(&plan, registry::PUBLIC).await?;
    let _lock = stack::install_lock()?;
    let mut state = State::read()?;
    state.offers = offers;
    state.checked = now()?;
    state.save()
}

async fn discover(
    plan: &Catalog,
    registry: registry::Registry<'static>,
) -> Result<BTreeMap<String, Offer>> {
    let mut pending = tokio::task::JoinSet::new();
    let mut offers = BTreeMap::new();
    let source = stack::yaml(&plan.source)?;
    for (name, container) in &plan.current {
        let image = plan.manifest["services"][name]["image"]
            .as_str()
            .unwrap_or_default();
        let token = review(plan, name)?;
        let mut offer = Offer {
            image: container.image.clone(),
            container: container.id.clone(),
            token,
            versions: vec![],
            problem: None,
        };
        if let Some((repo, current)) = registry::split(name, image)
            && source["services"][name]["image"] == image
            && container.image == image
        {
            let name = name.clone();
            pending.spawn(async move {
                match tokio::time::timeout(
                    Duration::from_secs(120),
                    registry.versions(repo, &current),
                )
                .await
                {
                    Ok(Ok(versions)) => offer.versions = versions,
                    _ => offer.problem = Some("registryFailed".into()),
                }
                (name, offer)
            });
        } else {
            offer.problem = Some("unsupportedImage".into());
            offers.insert(name.clone(), offer);
        }
    }
    while let Some(task) = pending.join_next().await {
        let (name, offer) = task?;
        offers.insert(name, offer);
    }
    Ok(offers)
}
