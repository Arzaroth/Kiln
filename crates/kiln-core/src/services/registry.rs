use anyhow::{Context, Result, bail, ensure};
use regex::Regex;
use reqwest::{Client, header::LINK};
use serde_json::Value;
use std::{collections::BTreeSet, sync::LazyLock, time::Duration};

pub(super) fn split(name: &str, image: &str) -> Option<(&'static str, String)> {
    let repo = match name {
        "ollama" => "ollama/ollama",
        "strata" => "ghcr.io/niko1221/strata",
        "litellm" => "ghcr.io/berriai/litellm",
        "open-webui" => "ghcr.io/open-webui/open-webui",
        _ => return None,
    };
    let tag = image.strip_prefix(repo)?.strip_prefix(':')?;
    version(tag)?;
    Some((repo, tag.into()))
}

fn version(tag: &str) -> Option<([u32; 3], &str)> {
    static TAG: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(concat!(
            r"^v?([0-9]+)\.([0-9]+)\.([0-9]+)",
            r"(-(?:cuda[0-9]*|rocm(?:-gfx[0-9]+)?|cpu|sycl|vulkan|slim|ollama))?$"
        ))
        .unwrap()
    });
    let found = TAG.captures(tag)?;
    Some((
        [
            found[1].parse().ok()?,
            found[2].parse().ok()?,
            found[3].parse().ok()?,
        ],
        found.get(4).map_or("", |v| v.as_str()),
    ))
}

pub(super) fn newer(current: &str, tag: &str) -> bool {
    let (Some((a, x)), Some((b, y))) = (version(current), version(tag)) else {
        return false;
    };
    b > a && a[0] == b[0] && x == y && current.starts_with('v') == tag.starts_with('v')
}

#[derive(Clone, Copy)]
pub(crate) struct Registry<'a> {
    pub docker: &'a str,
    pub auth: &'a str,
    pub github: &'a str,
}

pub(super) const PUBLIC: Registry<'static> = Registry {
    docker: "https://registry-1.docker.io",
    auth: "https://auth.docker.io",
    github: "https://ghcr.io",
};

async fn request(request: reqwest::RequestBuilder) -> Result<(Value, Option<String>)> {
    let mut response = request.send().await?.error_for_status()?;
    let link = response
        .headers()
        .get(LINK)
        .map(|h| h.to_str())
        .transpose()?
        .map(String::from);
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await? {
        ensure!(
            body.len() + chunk.len() <= 4194304,
            "Registry response too large"
        );
        body.extend(chunk);
    }
    Ok((serde_json::from_slice(&body)?, link))
}

impl Registry<'_> {
    pub(crate) async fn versions(&self, repo: &str, current: &str) -> Result<Vec<String>> {
        let client = Client::builder()
            .https_only(!cfg!(test))
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(12))
            .build()?;
        let (host, auth, service, path) = match repo.strip_prefix("ghcr.io/") {
            Some(path) => (self.github, self.github, "ghcr.io", path),
            None => (self.docker, self.auth, "registry.docker.io", repo),
        };
        let (data, _) = request(client.get(format!(
            "{auth}/token?service={service}&scope=repository:{path}:pull"
        )))
        .await?;
        let token = data["token"]
            .as_str()
            .context("Registry authentication failed")?;
        let prefix = format!("/v2/{path}/tags/list?");
        let mut next = format!("{prefix}n=2000");
        let mut tags = BTreeSet::new();
        for _ in 0..96 {
            let (page, link) =
                request(client.get(format!("{host}{next}")).bearer_auth(token)).await?;
            ensure!(page["name"] == path, "Unexpected registry repository");
            for tag in page["tags"]
                .as_array()
                .context("Missing registry tags")?
                .iter()
                .filter_map(Value::as_str)
            {
                if newer(current, tag) {
                    tags.insert((version(tag).unwrap().0, tag.to_owned()));
                }
            }
            let Some(link) = link else {
                return Ok(tags.into_iter().rev().map(|(_, tag)| tag).collect());
            };
            let target = link
                .strip_prefix('<')
                .and_then(|s| s.split_once('>'))
                .context("Invalid registry pagination")?
                .0;
            let target = target.strip_prefix(host).unwrap_or(target);
            ensure!(
                target.starts_with(&prefix) && target != next,
                "Unexpected registry page"
            );
            next = target.into();
        }
        bail!("Registry page limit reached")
    }
}
