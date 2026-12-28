use crate::runtime::Endpoint;
use anyhow::{Result, bail, ensure};
use futures_util::TryStreamExt;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{io, pin::Pin, process::Stdio, time::Duration};
use tokio::{
    fs::File,
    io::{AsyncBufReadExt, AsyncRead, AsyncReadExt, AsyncWriteExt, BufReader},
    process::Command,
};
use tokio_util::io::{ReaderStream, StreamReader};

pub type Reply = Pin<Box<dyn AsyncRead + Send>>;

async fn timed<T>(operation: impl Future<Output = io::Result<T>>) -> io::Result<T> {
    tokio::time::timeout(Duration::from_secs(600), operation)
        .await
        .map_err(io::Error::other)?
}

pub fn progress(stage: &str, completed: u64, total: u64) {
    use std::io::Write;
    let _ = writeln!(
        io::stdout(),
        "{}",
        json!({"stage":stage,"completed":completed,"total":total})
    );
}

pub enum Payload {
    Get,
    Json(Value),
    Live(Value),
    File(File, u64),
}

fn check(status: u16) -> Result<()> {
    if status == 409 {
        bail!("Runtime is busy. Retry when outstanding requests finish.")
    }
    ensure!(
        (200..300).contains(&status),
        "Runtime refused request (HTTP {status})"
    );
    Ok(())
}

pub async fn request(endpoint: &Endpoint, path: &str, payload: Payload) -> Result<Reply> {
    if let Some(id) = &endpoint.container {
        let mode = match &payload {
            Payload::File(_, length) => length.to_string(),
            Payload::Live(_) => "live".into(),
            _ => String::new(),
        };
        let mut child = Command::new("docker")
            .args([
                "exec",
                "-i",
                id,
                "python",
                "-c",
                include_str!("../helpers/wire.py"),
                &endpoint.kind,
                path,
                &mode,
            ])
            .kill_on_drop(true)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        let mut pipe = child.stdin.take().unwrap();
        match payload {
            Payload::File(mut file, len) => {
                let mut buf = vec![0; 4 << 20];
                let mut done = 0;
                loop {
                    let n = file.read(&mut buf).await?;
                    if n == 0 {
                        break;
                    }
                    timed(pipe.write_all(&buf[..n])).await?;
                    done += n as u64;
                    progress("uploading", done, len);
                }
                ensure!(done == len, "File size changed during upload");
            }
            Payload::Live(value) | Payload::Json(value) => {
                timed(pipe.write_all(&serde_json::to_vec(&value)?)).await?;
            }
            Payload::Get => {}
        }
        if mode == "live" {
            timed(pipe.write_all(b"\n")).await?;
            child.stdin = Some(pipe)
        } else {
            drop(pipe)
        }
        let mut reader = BufReader::new(child.stdout.take().unwrap());
        let mut code = String::new();
        timed((&mut reader).take(8).read_line(&mut code)).await?;
        check(
            code.trim()
                .parse()
                .map_err(|_| anyhow::anyhow!("Runtime API unavailable"))?,
        )?;
        let chunks = futures_util::stream::try_unfold(
            (ReaderStream::new(reader), child),
            |(mut stream, mut child)| async move {
                if let Some(chunk) = timed(stream.try_next()).await? {
                    return Ok(Some((chunk, (stream, child))));
                }
                if !timed(child.wait()).await?.success() {
                    return Err(io::Error::other("Container transport failed"));
                }
                Ok(None)
            },
        );
        Ok(Box::pin(StreamReader::new(chunks)))
    } else {
        let client = reqwest::Client::builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .read_timeout(Duration::from_secs(600))
            .build()?;
        let url = format!("http://127.0.0.1:{}{}", endpoint.port, path);
        let mut req = match payload {
            Payload::Get => client.get(url),
            Payload::File(file, len) => {
                let mut done = 0;
                let data = ReaderStream::with_capacity(file, 4 << 20).inspect_ok(move |b| {
                    done += b.len() as u64;
                    progress("uploading", done, len);
                });
                client
                    .post(url)
                    .header("Content-Type", "application/octet-stream")
                    .header("Content-Length", len)
                    .body(reqwest::Body::wrap_stream(data))
            }
            Payload::Live(data) | Payload::Json(data) => if path == "/api/delete" {
                client.delete(url)
            } else {
                client.post(url)
            }
            .json(&data),
        };
        if let Some(id) = &endpoint.managed {
            req = req.bearer_auth(crate::studio::key(id)?);
        } else if let Some(key) = endpoint
            .key_env
            .as_ref()
            .and_then(|k| std::env::var(k).ok())
        {
            req = req.bearer_auth(key);
        }
        let response = req.send().await?;
        check(response.status().as_u16())?;
        let body = StreamReader::new(response.bytes_stream().map_err(io::Error::other));
        Ok(Box::pin(body))
    }
}

pub async fn query(endpoint: &Endpoint, path: &str, body: Option<Value>) -> Result<Value> {
    let seconds = if body.is_some() { 600 } else { 10 };
    tokio::time::timeout(Duration::from_secs(seconds), async {
        let reply = request(
            endpoint,
            path,
            body.map(Payload::Json).unwrap_or(Payload::Get),
        )
        .await?;
        let mut bytes = Vec::new();
        reply.take(4194305).read_to_end(&mut bytes).await?;
        ensure!(bytes.len() <= 4194304, "Oversized runtime response");
        Ok(if bytes.is_empty() {
            json!({})
        } else {
            serde_json::from_slice(&bytes)?
        })
    })
    .await?
}

pub async fn transfer(
    endpoint: &Endpoint,
    model: &str,
    file: Option<std::fs::File>,
    report: bool,
) -> Result<()> {
    let (path, body) = if let Some(file) = file {
        let mut source = File::from_std(file);
        let len = source.metadata().await?.len();
        let mut hash = Sha256::new();
        let mut buf = vec![0; 4 << 20];
        let mut done = 0;
        loop {
            let n = source.read(&mut buf).await?;
            if n == 0 {
                break;
            }
            hash.update(&buf[..n]);
            done += n as u64;
            progress("hashing", done, len);
        }
        let digest = format!("sha256:{:x}", hash.finalize());
        use tokio::io::AsyncSeekExt;
        source.rewind().await?;
        let mut reply = request(
            endpoint,
            &format!("/api/blobs/{digest}"),
            Payload::File(source, len),
        )
        .await?;
        tokio::io::copy(&mut reply, &mut tokio::io::sink()).await?;
        (
            "/api/create",
            json!({"model":model,"files":{"model.gguf":digest}}),
        )
    } else {
        ("/api/pull", json!({"model":model,"stream":true}))
    };
    let mut stream = BufReader::new(request(endpoint, path, Payload::Live(body)).await?);
    let mut last = None;
    let mut line = Vec::new();
    let mut success = false;
    const MAX_LINE: u64 = 1 << 20;
    while (&mut stream)
        .take(MAX_LINE + 1)
        .read_until(b'\n', &mut line)
        .await?
        != 0
    {
        ensure!(line.len() as u64 <= MAX_LINE, "Oversized transfer record");
        let entry: Value = serde_json::from_slice(&line)?;
        line.clear();
        ensure!(
            entry.get("error").is_none(),
            "Ollama could not install this variant"
        );
        success = entry["status"] == "success";
        if success {
            continue;
        }
        let total = entry["total"].as_u64().unwrap_or_default();
        let done = entry["completed"].as_u64().unwrap_or_default();
        let tick = (
            entry["digest"].clone(),
            done.saturating_mul(200) / total.max(1),
        );
        if report && last.as_ref() != Some(&tick) {
            progress(
                if total == 0 { "processing" } else { "pulling" },
                done,
                total,
            );
            last = Some(tick);
        }
    }
    ensure!(
        success,
        "Transfer ended before Ollama confirmed installation"
    );
    Ok(())
}
