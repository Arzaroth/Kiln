use crate::stack::output;
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::{fs, io::Read};
use tokio::process::Command;

pub const GIB: f64 = 1073741824.;

pub async fn capacity(kind: &str, container: Option<&str>) -> Result<Value> {
    let memory = fs::read_to_string("/proc/meminfo")?;
    let ram = memory
        .lines()
        .find(|line| line.starts_with("MemAvailable:"))
        .and_then(|line| line.split_whitespace().nth(1))
        .context("Missing system memory")?
        .parse::<u64>()? as f64
        / 1048576.;
    let mut probe = if let Some(id) = container {
        let mut cmd = Command::new("docker");
        cmd.args(["exec", id, "nvidia-smi"]);
        cmd
    } else {
        Command::new("nvidia-smi")
    };
    let cards = output(
        probe.args(["--query-gpu=memory.free", "--format=csv,noheader,nounits"]),
        &[],
        10,
    )
    .await
    .unwrap_or_default();
    let gpu = cards
        .lines()
        .filter_map(|s| s.trim().parse::<u64>().ok())
        .max()
        .map(|n| n as f64 / 1024.);
    let mut disk = None;
    if let Some(id) = container {
        let path = if kind == "strata" {
            "/data"
        } else {
            "/root/.ollama"
        };
        if let Ok(stats) = output(
            Command::new("docker").args(["exec", id, "df", "-Pk", path]),
            &[],
            10,
        )
        .await
        {
            disk = stats
                .lines()
                .last()
                .and_then(|s| s.split_whitespace().rev().nth(2))
                .and_then(|s| s.parse::<u64>().ok())
                .map(|n| n as f64 / 1048576.);
        }
    }
    Ok(json!({"ram":ram,"gpu":gpu,"disk":disk}))
}

pub fn dimensions(field: impl Fn(&str) -> u64) -> Value {
    let heads = field("block_count").saturating_mul(field("attention.head_count_kv"));
    layered(field, heads)
}

fn layered(field: impl Fn(&str) -> u64, cache_heads: u64) -> Value {
    let heads = field("attention.head_count");
    let dim = field("embedding_length").checked_div(heads).unwrap_or(0);
    let width = |key| {
        (match field(key) {
            0 => dim,
            n => n,
        }) as f64
    };
    let rate =
        2. * cache_heads as f64 * (width("attention.key_length") + width("attention.value_length"));
    json!({"kv":rate,"limit":field("context_length")})
}

pub const HEADER: usize = 2 << 20;

pub fn gguf(file: &mut fs::File) -> Result<Value> {
    let mut data = vec![];
    file.take(HEADER as u64).read_to_end(&mut data)?;
    header(&data)
}

pub fn header(data: &[u8]) -> Result<Value> {
    ensure!(data.starts_with(b"GGUF"), "Expected a GGUF model file");
    let after = |name: &str, kind: &[u8]| {
        let key = [b".", name.as_bytes(), kind].concat();
        data.windows(key.len())
            .position(|w| w == key)
            .map(|i| &data[i + key.len()..])
    };
    let field = |name: &str| {
        after(name, b"\x04\0\0\0")
            .and_then(|b| b.first_chunk())
            .map_or(0, |b| u32::from_le_bytes(*b) as u64)
    };
    let per_layer = || {
        [b"\x09\0\0\0\x04\0\0\0", b"\x09\0\0\0\x05\0\0\0"]
            .iter()
            .find_map(|kind| after("attention.head_count_kv", *kind))
            .and_then(|b| {
                let (count, rest) = b.split_first_chunk()?;
                let size = usize::try_from(u64::from_le_bytes(*count))
                    .ok()?
                    .checked_mul(4)?;
                Some(
                    rest.get(..size)?
                        .as_chunks()
                        .0
                        .iter()
                        .map(|n| u32::from_le_bytes(*n) as u64)
                        .sum(),
                )
            })
    };
    let heads = match per_layer() {
        Some(_) if field("attention.sliding_window") != 0 => 0,
        Some(heads) => heads,
        None => field("block_count") * field("attention.head_count_kv"),
    };
    Ok(layered(field, heads))
}

pub fn estimate(item: &Value, context: u64, free: Value) -> Value {
    let size = item["size"].as_f64().unwrap_or_default();
    let disk = item["disk"].as_f64().unwrap_or(size);
    let weights = item["weights"].as_f64().unwrap_or(size);
    let measured = item["kv"].as_f64().filter(|n| *n > 0.);
    let fallback = if weights <= 6. {
        128.
    } else if weights <= 20. {
        256.
    } else {
        512.
    };
    let rate = measured.or_else(|| (weights > 0.).then_some(fallback * 1024.));
    let cache = rate.map(|n| n * context as f64 / GIB);
    let need = cache
        .filter(|_| weights > 0.)
        .map(|n| weights * 1.08 + n + 0.75);
    let gpu = free["gpu"].as_f64().unwrap_or_default();
    let upper_bound = item["files"].is_array();
    let verdict =
        if !upper_bound && disk > 0. && free["disk"].as_f64().is_some_and(|n| n < disk + 0.5) {
            "diskLow"
        } else if item["limit"].as_u64().is_some_and(|n| n > 0 && context > n) {
            "contextHigh"
        } else {
            match need {
                None => "unknownFit",
                Some(n) if gpu >= n => "gpuFit",
                Some(n) if free["ram"].as_f64().unwrap_or_default() + gpu >= n + 2. => {
                    if gpu > 0. {
                        "splitFit"
                    } else {
                        "ramFit"
                    }
                }
                _ => "memoryLow",
            }
        };
    json!({
        "free": free,
        "cache": cache,
        "need": need,
        "heuristic": measured.is_none(),
        "size": size,
        "disk": disk,
        "diskUpperBound": upper_bound,
        "verdict": verdict,
        "limit": item["limit"],
        "quant": item["quant"]
    })
}
