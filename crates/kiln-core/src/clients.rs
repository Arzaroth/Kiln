use crate::{
    runtime::{Endpoint, local_name, target},
    stack,
    wire::{self, Payload},
};
use anyhow::{Result, bail, ensure};
use axum::{
    Router,
    body::{Body, Bytes},
    extract::{DefaultBodyLimit, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::post,
};
use serde_json::{Value, json};
use tokio::{net::TcpListener, process::Command};
use tokio_util::io::ReaderStream;

#[derive(Clone)]
struct Session {
    bearer: String,
    model: Value,
    endpoint: Endpoint,
}

async fn complete(
    State(session): State<Session>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, StatusCode> {
    if headers.get("authorization").map(|v| v.as_bytes()) != Some(session.bearer.as_bytes()) {
        return Err(StatusCode::UNAUTHORIZED);
    }
    let mut data: Value = serde_json::from_slice(&body).map_err(|_| StatusCode::BAD_REQUEST)?;
    if data["model"] != "selected" {
        return Err(StatusCode::BAD_REQUEST);
    }
    data["model"] = session.model;
    let mime = if data["stream"] == true {
        "text/event-stream"
    } else {
        "application/json"
    };
    let reply = wire::request(
        &session.endpoint,
        "/v1/chat/completions",
        Payload::Json(data),
    )
    .await
    .map_err(|_| StatusCode::BAD_GATEWAY)?;
    Ok((
        [("content-type", mime)],
        Body::from_stream(ReaderStream::new(reply)),
    )
        .into_response())
}

pub async fn launch(client: &str, identity: &str) -> Result<i32> {
    let mut command = Command::new(client);
    if let Some(recipe) = identity.strip_prefix("omarchy/") {
        ensure!(local_name(recipe), "Invalid recipe");
        if client == "pi" {
            command = Command::new("omarchy-agent");
            command.args(["--local-model", recipe]);
        } else {
            let overlay = stack::output(
                Command::new("omarchy-models").args(["overlay", "opencode", recipe]),
                &[],
                30,
            )
            .await?;
            let lines = overlay.lines().collect::<Vec<_>>();
            let [path, provider, model] = lines.as_slice() else {
                bail!("Invalid Omarchy overlay")
            };
            command
                .env("OPENCODE_CONFIG", path)
                .env(
                    "OPENCODE_CONFIG_CONTENT",
                    json!({"model":format!("{provider}/{model}")}).to_string(),
                )
                .arg("--standalone");
        }
        return Ok(command.status().await?.code().unwrap_or(1));
    }
    let (endpoint, item) = target(identity, client).await?;
    let context = item["context"].as_u64().unwrap_or(4096);
    let limit = 16384.min(context / 2);
    let listener = TcpListener::bind(("127.0.0.1", 0)).await?;
    let url = format!("http://{}/v1", listener.local_addr()?);
    let token = stack::secret()?;
    let session = Session {
        model: item["model"].clone(),
        bearer: format!("Bearer {token}"),
        endpoint,
    };
    let app = Router::new()
        .route("/v1/chat/completions", post(complete))
        .layer(DefaultBodyLimit::max(32 << 20))
        .with_state(session);
    let directory;
    if client == "opencode" {
        let provider = json!({
            "name": "Kiln",
            "npm": "@ai-sdk/openai-compatible",
            "options": {"baseURL": url, "apiKey": token},
            "models": {"selected": {"name": identity, "limit": {"context": context, "output": limit}}}
        });
        command
            .env(
                "OPENCODE_CONFIG_CONTENT",
                json!({"model":"kiln/selected","provider":{"kiln":provider}}).to_string(),
            )
            .arg("--standalone");
    } else {
        let model = json!({
            "id": "selected", "name": identity, "baseUrl": url,
            "contextWindow": context, "maxTokens": limit,
            "input": ["text"], "reasoning": false,
            "cost": {"input": 0, "output": 0, "cacheRead": 0, "cacheWrite": 0}
        });
        let provider = json!({
            "name": "Kiln",
            "baseUrl": url,
            "apiKey": token,
            "api": "openai-completions",
            "models": [model]
        });
        directory = tempfile::tempdir()?;
        let path = directory.path().join("kiln.ts");
        stack::write(
            &path,
            format!(
                "export default function(pi) {{ pi.registerProvider(\"kiln\", {provider}); }}\n"
            ),
        )?;
        command
            .arg("--extension")
            .arg(path)
            .args(["--provider", "kiln", "--model", "selected"]);
    }
    tokio::select! {
        result = command.status() => Ok(result?.code().unwrap_or(1)),
        _ = axum::serve(listener,app) => bail!("Session bridge closed"),
    }
}
