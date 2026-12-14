use super::{Catalog, catalog, fingerprint, health, registry, report};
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
    rollbacks: BTreeMap<String, Rollback>,
}

#[derive(Serialize, Deserialize)]
struct Rollback {
    previous: String,
    original_id: String,
    pending: Option<Pending>,
    image: String,
    token: String,
}

#[derive(Serialize, Deserialize)]
struct Pending {
    container: String,
    target_id: String,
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
    review_for(plan, name, plan.current.get(name).map(|s| s.id.as_str()))
}

fn review_for(plan: &Catalog, name: &str, container: Option<&str>) -> Result<String> {
    let digest = fingerprint(&plan.manifest, &plan.source, &plan.inputs)?;
    Ok(format!(
        "{:x}",
        Sha256::digest(serde_json::to_vec(&(
            &plan.daemon,
            digest,
            name,
            container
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
    ensure!(
        plan.summary["token"] == snapshot().await?.summary["token"],
        "Deployment changed while checking images. Retry."
    );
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

fn replace_image(plan: &mut Catalog, name: &str, from: &str, to: &str) -> Result<()> {
    let mut before = stack::yaml(&plan.source)?;
    ensure!(
        before["services"][name]["image"] == from && plan.source.matches(from).count() == 1,
        "Expected a unique literal image in compose.yaml"
    );
    let source = plan.source.replacen(from, to, 1);
    ensure!(
        source.matches(to).count() == 1,
        "The new image reference would prevent rollback"
    );
    before["services"][name]["image"] = json!(to);
    ensure!(
        stack::yaml(&source)? == before,
        "Image is shared by other services"
    );
    plan.source = source;
    plan.manifest["services"][name]["image"] = json!(to);
    Ok(())
}

impl Catalog {
    async fn image_id(&self, image: &str) -> Result<String> {
        let id = self
            .daemon
            .docker
            .query(&["image", "inspect", "--format", "{{.Id}}", image])
            .await
            .context("Image unavailable locally. Check Docker images.")?;
        let id = id.trim();
        ensure!(
            id.starts_with("sha256:")
                && id.len() == 71
                && id[7..].bytes().all(|c| c.is_ascii_hexdigit()),
            "Invalid image ID"
        );
        Ok(id.into())
    }

    async fn check_container(&self, name: &str, id: &str) -> Result<()> {
        let entry = self.current.get(name).context("Container disappeared")?;
        let running = self
            .daemon
            .docker
            .query(&["container", "inspect", "--format", "{{.Image}}", &entry.id])
            .await?;
        ensure!(running.trim() == id, "Container image changed");
        Ok(())
    }
}

impl State {
    fn rebind(&mut self, before: &Catalog, after: &Catalog, changed: &str) -> Result<()> {
        for service in stack::SERVICES {
            if service == changed {
                continue;
            }
            let current = before.current.get(service).map(|s| s.id.as_str());
            let refresh = |token: &mut String, container: Option<&str>| -> Result<()> {
                if *token == review_for(before, service, container)? {
                    *token = review_for(after, service, container)?;
                }
                Ok(())
            };
            if let Some(offer) = self.offers.get_mut(service) {
                refresh(&mut offer.token, current)?;
            }
            if let Some(undo) = self.rollbacks.get_mut(service) {
                let pending = undo.pending.as_ref().map(|p| p.container.as_str());
                refresh(&mut undo.token, pending.or(current))?;
            }
        }
        Ok(())
    }
}

async fn target(
    plan: &Catalog,
    state: &State,
    name: &str,
    tag: &str,
    token: &str,
    rollback: bool,
) -> Result<(String, String, String)> {
    let from = plan.manifest["services"][name]["image"]
        .as_str()
        .context("Missing image")?
        .to_owned();
    let (repo, current) = registry::split(name, &from).context("Unsupported service image")?;
    let (to, previous_id) = if rollback {
        let undo = state.rollbacks.get(name).context("No previous image")?;
        let (_, previous) =
            registry::split(name, &undo.previous).context("Invalid rollback image")?;
        ensure!(
            undo.token == token
                && undo.image == from
                && tag == previous
                && registry::newer(tag, &current),
            "Rollback target changed"
        );
        (undo.previous.clone(), undo.original_id.clone())
    } else {
        let offer = state.offer(name, tag, token)?;
        ensure!(
            offer.image == from && registry::newer(&current, tag),
            "Incompatible image"
        );
        ensure!(
            plan.current
                .get(name)
                .is_some_and(|s| s.running && s.image == from && s.id == offer.container),
            "Start the configured service before updating"
        );
        let previous = plan.image_id(&from).await?;
        plan.check_container(name, &previous).await?;
        (format!("{repo}:{tag}"), previous)
    };
    Ok((from, to, previous_id))
}

async fn recreate(
    mut plan: Catalog,
    state: &mut State,
    name: &str,
    rollback: bool,
    to: &str,
    target_id: &str,
) -> Result<()> {
    let dir = config()?.join("stack");
    report(name, "startContainer");
    let created = plan
        .daemon
        .docker
        .compose(
            &dir,
            &[
                "up",
                "--no-start",
                "--no-deps",
                "--no-build",
                "--force-recreate",
                "--pull",
                "never",
                name,
            ],
            300,
        )
        .await;
    let previous = plan.current.remove(name);
    plan.current = plan.daemon.docker.services().await?;
    if !rollback {
        if let Some(entry) = plan.current.get(name) {
            ensure!(
                entry.image == to || previous.is_some_and(|p| p.id == entry.id),
                "Unexpected replacement container"
            );
        }
        let undo = state.rollbacks.get_mut(name).unwrap();
        undo.token = review(&plan, name)?;
        undo.pending = None;
        state.save()?;
    }
    created.context("Service recreation failed. Inspect Docker logs before recovery.")?;
    plan.check_container(name, target_id).await?;
    let entry = &plan.current[name];
    ensure!(
        !entry.running && entry.image == to,
        "Unexpected container state before start"
    );
    stack::output(
        plan.daemon
            .docker
            .command()
            .args(["container", "start", &entry.id]),
        &[],
        300,
    )
    .await
    .context("Service start failed. Inspect Docker logs before recovery.")?;
    health(&plan.daemon, name, Some(entry.id.clone())).await?;
    Ok(())
}

async fn recover_pending(
    state: &mut State,
    plan: &Catalog,
    name: &str,
    token: &str,
) -> Result<String> {
    let current = review(plan, name)?;
    let Some(undo) = state.rollbacks.get_mut(name) else {
        return Ok(token.into());
    };
    let Some(pending) = &undo.pending else {
        return Ok(token.into());
    };
    ensure!(
        undo.token == token && review_for(plan, name, Some(&pending.container))? == token,
        "Deployment changed during recreation"
    );
    if let Some(entry) = plan.current.get(name) {
        if entry.id == pending.container {
            plan.check_container(name, &undo.original_id).await?;
        } else {
            ensure!(
                entry.image == undo.image,
                "Unexpected replacement container"
            );
            plan.check_container(name, &pending.target_id).await?;
        }
    }
    undo.pending = None;
    undo.token = current.clone();
    Ok(current)
}

#[derive(Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Update {
    service: String,
    image: String,
    container: String,
    tag: String,
    token: String,
}

impl State {
    fn updates(&self, plan: &Catalog) -> Result<Vec<Update>> {
        let mut updates = Vec::new();
        for name in stack::SERVICES {
            let Some(offer) = self.offers.get(name) else {
                continue;
            };
            let Some(tag) = offer.versions.first() else {
                continue;
            };
            if offer.problem.is_some()
                || self.skipped.get(name) == Some(tag)
                || !plan
                    .current
                    .get(name)
                    .is_some_and(|s| s.running && s.image == offer.image && s.id == offer.container)
            {
                continue;
            }
            ensure!(
                review(plan, name)? == offer.token,
                "Deployment changed. Check for updates again."
            );
            updates.push(Update {
                service: name.into(),
                image: offer.image.clone(),
                container: offer.container.clone(),
                tag: tag.clone(),
                token: offer.token.clone(),
            });
        }
        Ok(updates)
    }
}

pub async fn update_all(confirmed: Option<&str>) -> Result<()> {
    let _lock = stack::install_lock()?;
    let mut state = State::read()?;
    let mut plan = snapshot().await?;
    let updates = state.updates(&plan)?;
    let Some(data) = confirmed else {
        println!("{}", serde_json::to_string(&updates)?);
        return Ok(());
    };
    ensure!(
        !updates.is_empty() && serde_json::from_str::<Vec<Update>>(data)? == updates,
        "Image updates changed. Check images and review again."
    );
    for update in &updates {
        let name = &update.service;
        let (from, to, _) = target(&plan, &state, name, &update.tag, &update.token, false)
            .await
            .map_err(|error| anyhow::anyhow!("{name}: {error}"))?;
        replace_image(&mut plan, name, &from, &to)
            .map_err(|error| anyhow::anyhow!("{name}: {error}"))?;
    }
    for update in updates {
        let name = &update.service;
        let token = state.offers[name].token.clone();
        apply_one(&mut state, name, &update.tag, &token, false)
            .await
            .map_err(|error| anyhow::anyhow!("{name}: {error}"))?;
    }
    Ok(())
}

pub async fn apply(name: &str, tag: &str, token: &str, rollback: bool) -> Result<()> {
    ensure!(stack::SERVICES.contains(&name), "Select a service");
    let _lock = stack::install_lock()?;
    let mut state = State::read()?;
    apply_one(&mut state, name, tag, token, rollback).await
}

async fn apply_one(
    state: &mut State,
    name: &str,
    tag: &str,
    token: &str,
    rollback: bool,
) -> Result<()> {
    let mut plan = snapshot().await?;
    let recovered;
    let token = if rollback {
        recovered = recover_pending(state, &plan, name, token).await?;
        recovered.as_str()
    } else {
        token
    };
    ensure!(
        token == review(&plan, name)?,
        "Deployment changed. Check for updates again."
    );
    let (from, to, previous_id) = target(&plan, state, name, tag, token, rollback).await?;
    let dir = config()?.join("stack");
    let path = dir.join("compose.yaml");
    let original = plan.source.clone();
    replace_image(&mut plan, name, &from, &to)?;
    if !rollback {
        report(name, "pullImage");
        stack::output(
            plan.daemon
                .docker
                .command()
                .args(["image", "pull", "--quiet", &to]),
            &[],
            3600,
        )
        .await
        .context("Image pull failed. The service was left unchanged.")?;
    }
    let target_id = plan.image_id(&to).await?;
    if rollback {
        ensure!(
            target_id == previous_id,
            "The saved image tag no longer points to the original image"
        );
    } else {
        ensure!(
            plan.image_id(&from).await? == previous_id,
            "Previous image changed"
        );
    }
    let before = snapshot().await?;
    ensure!(
        review(&before, name)? == token
            && (rollback || before.current.get(name).is_some_and(|s| s.running))
            && !path.is_symlink()
            && fs::read_to_string(&path)? == original,
        "Deployment changed while preparing image"
    );
    report(name, "configureService");
    stack::write(&path, &plan.source)?;
    let checked = async {
        let observed = snapshot().await?;
        ensure!(
            review(&observed, name)? == review(&plan, name)?
                && (rollback || observed.current.get(name).is_some_and(|s| s.running))
                && plan.image_id(&to).await? == target_id
                && fs::read_to_string(&path)? == plan.source
                && super::inputs(&dir)? == plan.inputs,
            "Compose configuration or image changed"
        );
        state.rebind(&before, &observed, name)?;
        state.offers.remove(name);
        if rollback {
            state.rollbacks.remove(name);
        } else {
            state.rollbacks.insert(
                name.into(),
                Rollback {
                    previous: from,
                    original_id: previous_id,
                    pending: Some(Pending {
                        container: plan.current[name].id.clone(),
                        target_id: target_id.clone(),
                    }),
                    image: to.clone(),
                    token: review(&plan, name)?,
                },
            );
        }
        state.save()
    }
    .await;
    if let Err(error) = checked {
        if !path.is_symlink() && fs::read_to_string(&path)? == plan.source {
            stack::write(&path, &original)?;
        }
        return Err(error);
    }
    recreate(plan, state, name, rollback, &to, &target_id).await
}

#[cfg(test)]
mod tests;
