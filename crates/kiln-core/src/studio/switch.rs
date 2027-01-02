use super::*;

pub(super) fn running(active: &Value) -> Result<Value> {
    let links: Vec<_> = read("frontends")?
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(_, link)| link["active"] == active["id"])
        .map(|(client, link)| {
            ensure!(link["pending"] != true, "Disconnect {client} first");
            Ok(client.clone())
        })
        .collect::<Result<_>>()?;
    let identity = request(active)
        .and_then(|r| tune::identity(&r))
        .unwrap_or_default();
    Ok(json!({"id":active["id"],"request":active["request"],"identity":identity,"links":links}))
}

pub(super) async fn loaded() -> Vec<Value> {
    let Ok(inventory) = runtime::inventory().await else {
        return vec![];
    };
    inventory["models"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|row| {
            row["loaded"] == true
                && row["actions"]
                    .as_array()
                    .is_some_and(|actions| actions.iter().any(|a| a == "unload"))
                && !row["runtime"]
                    .as_str()
                    .is_some_and(|name| name.starts_with("kiln-"))
        })
        .map(|row| row["id"].clone())
        .collect()
}

async fn residency(action: &str, models: &[String]) -> Result<()> {
    for id in models {
        wire::progress(action, 0, 0);
        runtime::manage(action, id, None, None)
            .await
            .with_context(|| format!("Could not {action} {id}"))?;
    }
    Ok(())
}

async fn reconnect(links: &Value, r: &Request) -> Result<()> {
    let model = format!("{}/{}", endpoint_name(&r.engine), r.model);
    let mut failed = vec![];
    for client in links.as_array().into_iter().flatten() {
        let client = client.as_str().context("Invalid frontend")?;
        wire::progress("reconnect", 0, 0);
        if front::reconnect(client, &model).await.is_err() {
            failed.push(client);
        }
    }
    ensure!(
        failed.is_empty(),
        "The engine is running but {} did not reconnect. Disconnect to clean up.",
        failed.join(", ")
    );
    Ok(())
}

pub(super) async fn restore(saved: &Value) -> Result<()> {
    let mut r = request(saved)?;
    r.action = "start".into();
    ensure!(
        tune::identity(&r)? == saved["identity"],
        "Model files changed"
    );
    let plan = r.plan().await?;
    let r = bench::launch(r, &plan).await?;
    reconnect(&saved["links"], &r).await
}

pub(super) async fn launch(r: Request, plan: &Value, unload: bool) -> Result<Request> {
    let previous = &plan["previous"];
    let freed: Vec<String> = if unload {
        serde_json::from_value(plan["loaded"].clone())?
    } else {
        vec![]
    };
    let revive = !previous.is_null() && unit_running(&unit(previous)?).await?;
    let attempt = async {
        residency("unload", &freed).await?;
        if !previous.is_null() {
            stop().await?;
        }
        bench::launch(r, plan).await
    };
    let error = match attempt.await {
        Ok(r) => {
            reconnect(&previous["links"], &r).await?;
            return Ok(r);
        }
        Err(error) => error,
    };
    wire::progress("restore", 0, 0);
    residency("load", &freed)
        .await
        .with_context(|| format!("{error:#}"))?;
    if !revive || !read("active")?.is_null() {
        return Err(error);
    }
    restore(previous)
        .await
        .with_context(|| format!("{error:#}. The previous engine did not restart"))?;
    Err(anyhow::anyhow!("{error:#}. Restored the previous engine"))
}
