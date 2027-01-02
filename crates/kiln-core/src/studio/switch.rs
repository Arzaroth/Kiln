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

async fn unload(models: &[String]) -> Result<()> {
    for id in models {
        wire::progress("unload", 0, 0);
        runtime::manage("unload", id, None, None)
            .await
            .with_context(|| format!("Could not unload {id}"))?;
    }
    Ok(())
}

async fn reload(models: &[String]) -> Vec<&str> {
    let mut failed = vec![];
    for id in models {
        wire::progress("load", 0, 0);
        if runtime::manage("load", id, None, None).await.is_err() {
            failed.push(id.as_str());
        }
    }
    failed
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
        self::unload(&freed).await?;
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
    let mut report = format!("{error:#}");
    let failed = reload(&freed).await;
    if !failed.is_empty() {
        report += &format!(". Could not reload {}", failed.join(", "));
    }
    if revive && read("active")?.is_null() {
        report += &match restore(previous).await {
            Ok(()) => ". Restored the previous engine".into(),
            Err(error) => format!(". The previous engine did not restart: {error:#}"),
        };
    }
    Err(anyhow::anyhow!(report))
}

fn builds(card: &Value) -> Result<Vec<String>> {
    let mut names = vec![];
    for engine in card["engines"].as_array().into_iter().flatten() {
        let engine = engine.as_str().unwrap_or_default();
        if engine_dir(engine)?.join("ready").is_file() {
            names.push(engine.to_owned());
        }
    }
    Ok(names)
}

pub(crate) fn switchable() -> Result<Vec<Value>> {
    let active = read("active")?;
    let ready = ASSETS.keys().any(|name| {
        name.starts_with("basalt") && engine_dir(name).is_ok_and(|dir| dir.join("ready").is_file())
    });
    let mut rows = vec![];
    if ready {
        rows.extend(packs::list()?.into_iter().map(|row| ("basalt", row)));
    }
    if llama::bin()?.join("llama-server").is_file() {
        rows.extend(llama::list()?.into_iter().map(|row| (llama::ENGINE, row)));
    }
    Ok(rows
        .into_iter()
        .filter(|(engine, row)| {
            row["installed"] == true
                && !(active["request"]["model"] == row["name"]
                    && endpoint_name(active["request"]["engine"].as_str().unwrap_or_default())
                        == endpoint_name(engine))
        })
        .map(|(engine, row)| {
            json!({"id":format!("{}/{}", endpoint_name(engine), row["name"].as_str().unwrap_or_default()),
                "loaded":false,"switch":true,"size":row["size"],"context":row["context"]})
        })
        .collect())
}

pub(crate) async fn activate(id: &str) -> Result<()> {
    let _lock = stack::install_lock()?;
    let (source, model) = id.split_once('/').context("Unknown model")?;
    let card = gpu().await;
    let engine = if source == endpoint_name(llama::ENGINE) {
        llama::ENGINE.to_owned()
    } else {
        builds(&card)?
            .into_iter()
            .next()
            .context("Unknown engine")?
    };
    let active = read("active")?;
    let mut r = Request {
        engine,
        model: model.into(),
        ..Default::default()
    };
    let saved = read("profiles")?[profile(&card["id"], &r)].clone();
    if saved.is_null() {
        let system = memory::Host::default().system()?;
        let plan = tune::tune(&r, &card, &system, &read("history")?)?;
        r = serde_json::from_value(plan["settings"].clone())?;
    } else {
        r = serde_json::from_value(saved)?;
    }
    r.action = "start".into();
    if !active.is_null() {
        r.action = "switch".into();
        r.port = serde_json::from_value(active["request"]["port"].clone())?;
    }
    let plan = r.plan().await?;
    r.action = "start".into();
    remember(&launch(r, &plan, false).await?, &plan)
}
