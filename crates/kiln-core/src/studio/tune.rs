use super::*;

pub(super) fn identity(r: &Request) -> Result<Value> {
    if r.engine == llama::ENGINE {
        return llama::identity(&r.model);
    }
    Ok(json!(packs::identity(&r.model)?))
}

fn measured(r: &Request, gpu: &Value, history: &Value) -> Option<Request> {
    let id = format!("{}/{}", endpoint_name(&r.engine), r.model);
    history
        .as_array()?
        .iter()
        .filter(|run| {
            run["id"] == id
                && run["gpu_id"] == *gpu
                && run["settings"]["engine"] == r.engine
                && run["settings"]["context"] == r.context
        })
        .filter_map(|run| {
            let rate = run["rate"].as_f64()?;
            Some((
                rate,
                serde_json::from_value::<Request>(run["settings"].clone()).ok()?,
            ))
        })
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, settings)| settings)
}

pub(super) fn tune(r: &Request, card: &Value, system: &Value, history: &Value) -> Result<Value> {
    let mut best = r.clone();
    best.action = "start".into();
    best.profile = "auto".into();
    if best.port == 0 {
        best.port = 18091;
    }
    if r.engine == llama::ENGINE {
        let vram = card["free"].as_u64().unwrap_or_default();
        let limit = if r.context == 0 { 32768 } else { r.context };
        (best.context, best.spec) = llama::fitting(&r.model, limit, vram)?;
        return Ok(json!({"settings":best,"measured":false}));
    }
    engine_asset(&r.engine)?;
    let limit = packs::context(&r.model);
    best.context = if r.context == 0 { 65536 } else { r.context }.min(limit);
    let total = system["total"].as_u64().unwrap_or_default();
    best.ram = match total {
        90000.. => 16384,
        45000.. => 8192,
        22000.. => 4096,
        _ => 2048,
    };
    best.reserve = if card["total"].as_u64() >= Some(20000) {
        1536
    } else {
        1024
    };
    let previous = measured(&best, &card["id"], history);
    if let Some(run) = &previous {
        best.kv = run.kv.clone();
        best.spec = run.spec;
    } else {
        let streams = r.engine == "basalt-rtx40" && r.model.starts_with("Qwen4-");
        best.spec = None;
        best.kv = match best.context {
            ..=65536 => "int8",
            ..=262144 if streams => "int8-stream",
            _ if streams => "q4_0-stream",
            _ => "k8v4",
        }
        .into();
    }
    best.validate()?;
    Ok(json!({"settings":best,"measured":previous.is_some()}))
}
