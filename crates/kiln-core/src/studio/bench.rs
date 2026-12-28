use super::*;
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, BufReader},
    time::{Duration, Instant, sleep, timeout},
};

async fn sample(endpoint: &Endpoint, model: &str) -> Result<Value> {
    let prompt = format!(
        "Run {}. List the next 100 integers in ascending order, separated by commas. {}",
        &stack::secret()?[..8],
        "Start at one. ".repeat(128)
    );
    let body = json!({"model":model,"messages":[{"role":"user","content":prompt}],
        "max_tokens":128,"stream":true,"stream_options":{"include_usage":true},"temperature":0});
    let start = Instant::now();
    let stream = wire::request(endpoint, "/v1/chat/completions", wire::Payload::Json(body)).await?;
    let mut lines = BufReader::new(stream.take(4 << 20)).lines();
    let mut first = None;
    let mut usage = Value::Null;
    let mut last = start;
    while let Some(line) = lines.next_line().await? {
        let Some(data) = line.strip_prefix("data:") else {
            continue;
        };
        if data.trim() == "[DONE]" {
            break;
        }
        let chunk: Value = serde_json::from_str(data)?;
        if chunk["usage"].is_object() {
            usage = chunk["usage"].clone();
        }
        let delta = &chunk["choices"][0]["delta"];
        if ["content", "reasoning_content", "reasoning"]
            .iter()
            .any(|k| delta[k].as_str().is_some_and(|s| !s.is_empty()))
        {
            last = Instant::now();
            first.get_or_insert(last);
        }
    }
    let first = first.context("No streamed tokens")?;
    let tokens = usage["completion_tokens"]
        .as_u64()
        .context("Missing token usage")?;
    let input = usage["prompt_tokens"]
        .as_u64()
        .context("Missing prompt usage")?;
    ensure!(
        tokens > 1 && last > first && first > start,
        "Insufficient benchmark data"
    );
    let seconds = (first - start).as_secs_f64();
    Ok(
        json!({"ttft":seconds,"tokens":tokens,"input":input,"prompt_rate":input as f64/seconds,
        "rate":(tokens-1) as f64/(last-first).as_secs_f64()}),
    )
}

async fn measure(
    endpoint: &Endpoint,
    model: &str,
    identity: &str,
    settings: &Value,
) -> Result<f64> {
    let mut samples = vec![];
    for n in 0..3 {
        wire::progress("measure", n, 3);
        samples.push(timeout(Duration::from_secs(300), sample(endpoint, model)).await??);
    }
    samples.sort_by(|a, b| a["rate"].as_f64().partial_cmp(&b["rate"].as_f64()).unwrap());
    let mut record = samples.remove(1);
    record["id"] = json!(identity);
    record["settings"] = settings.clone();
    record["gpu"] = gpu().await["name"].clone();
    record["time"] = json!(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_secs()
    );
    let mut history = read("history")?.as_array().cloned().unwrap_or_default();
    history.insert(0, record.clone());
    history.truncate(50);
    save("history", &json!(history))?;
    Ok(record["rate"].as_f64().unwrap())
}

pub(super) async fn run(r: &Request, plan: &Value) -> Result<()> {
    let (endpoint, item) = runtime::target(&r.model, "opencode").await?;
    ensure!(json!(endpoint) == plan["endpoint"], "Endpoint changed");
    let settings = if endpoint.managed.is_some() {
        plan["active"]["request"].clone()
    } else {
        json!({"engine":endpoint.kind,"context":item["context"]})
    };
    measure(
        &endpoint,
        item["model"].as_str().unwrap(),
        &r.model,
        &settings,
    )
    .await?;
    Ok(())
}

pub(super) async fn optimize(r: &Request) -> Result<Request> {
    let mut best = None;
    let mut top = 0.;
    for kv in ["int8", "k8v4", "fp16"] {
        let mut trial = r.clone();
        trial.kv = kv.into();
        trial.profile = "custom".into();
        wire::progress(kv, 0, 0);
        start(&trial).await?;
        let server = managed()?.context("Missing Basalt session")?;
        let result = async {
            let wait = async {
                loop {
                    if let Ok(rows) = runtime::discover(NAME, &server).await
                        && rows.iter().any(|m| m["model"] == r.model)
                    {
                        break;
                    }
                    sleep(Duration::from_secs(2)).await;
                }
            };
            timeout(Duration::from_secs(180), wait).await?;
            measure(
                &server,
                &r.model,
                &format!("{NAME}/{}", r.model),
                &json!(trial),
            )
            .await
        }
        .await;
        stop().await?;
        if let Ok(rate) = result
            && rate > top
        {
            best = Some(trial);
            top = rate;
        }
    }
    best.context("No usable measurements. Check the engine and memory budget.")
}
