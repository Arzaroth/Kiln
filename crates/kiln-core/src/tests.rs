use crate::{
    catalog::Catalog,
    fit,
    memory::{self, Host},
    reconfigure,
};
use axum::{
    Router,
    http::{HeaderMap, Uri},
};
use serde_json::json;
use tokio::net::TcpListener;

fn hybrid(element: u8) -> Vec<u8> {
    let mut data = b"GGUF".to_vec();
    for (field, value) in [
        ("block_count", 4u32),
        ("attention.key_length", 64),
        ("attention.value_length", 32),
        ("context_length", 65536),
    ] {
        data.extend(format!("hybrid.{field}\x04\0\0\0").bytes());
        data.extend(value.to_le_bytes());
    }
    data.extend(b"hybrid.attention.head_count_kv\x09\0\0\0");
    data.extend([element, 0, 0, 0]);
    data.extend(4u64.to_le_bytes());
    for heads in [0u32, 2, 0, 1] {
        data.extend(heads.to_le_bytes());
    }
    data
}

async fn fixture(uri: Uri, headers: HeaderMap) -> String {
    match uri.path() {
        "/search" => r#"<a href="/library/demo"><a href="/library/demo"><a href="/library/demo-cloud">"#.into(),
        "/library/demo/tags" => r#"<a href="/library/demo:4b"><a href="/library/demo:cloud">"#.into(),
        "/api/models" => json!([{"id":"org/model"},{"id":"org/gated","gated":true},{"id":"org/model"}]).to_string(),
        "/api/models/org/model" => json!({"siblings": [
            {"rfilename":"x.gguf"}, {"rfilename":"mmproj.gguf"},
            {"rfilename":"x-01-of-02.gguf"}, {"rfilename":"README"}
        ]}).to_string(),
        "/org/model/resolve/main/config.json" => json!({"text_config": {
            "num_hidden_layers": 12, "num_attention_heads": 8,
            "num_key_value_heads": 4, "hidden_size": 1024, "max_position_embeddings": 4096
        }}).to_string(),
        "/library/demo:4b/blobs/aaaaaaaaaaaa" => ">general.architecture</div><div class=x>test</div>>general.file_type</div><div class=x>Q4</div>>test.context_length</div><div class=x>16384</div>".into(),
        "/v2/org/model/manifests/x.gguf"|"/demo/manifests/4b" => json!({"layers": [{
            "digest": format!("sha256:{}", "a".repeat(64)),
            "mediaType": "application/vnd.ollama.image.model", "size": 2147483648u64
        }]}).to_string(),
        path if path == format!("/demo/blobs/sha256:{}", "a".repeat(64))
            && headers.get("range").is_some_and(|r| r == "bytes=0-2097151") => String::from_utf8(hybrid(5)).unwrap(),
        _ => String::new()
    }
}

#[tokio::test]
async fn catalogs() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let catalog = Catalog {
        library: &url,
        hub: &url,
        registry: &url,
    };
    tokio::spawn(async move {
        axum::serve(listener, Router::new().fallback(fixture))
            .await
            .unwrap()
    });
    assert_eq!(catalog.search("ollama", "demo").await.unwrap(), ["demo"]);
    assert_eq!(catalog.search("hf", "demo").await.unwrap(), ["org/model"]);
    assert_eq!(catalog.variants("ollama", "demo").await.unwrap(), ["4b"]);
    assert_eq!(
        catalog.variants("hf", "org/model").await.unwrap(),
        ["x.gguf"]
    );
    let item = catalog.remote("ollama", "demo", "4b").await.unwrap();
    assert_eq!(item["quant"], "Q4");
    assert_eq!(item["limit"], 16384);
    assert_eq!(item["kv"], 576.);
    assert_eq!(item["size"], 2.);
    let item = catalog.remote("hf", "org/model", "x.gguf").await.unwrap();
    assert_eq!(item["model"], "hf.co/org/model:x.gguf");
    assert_eq!(item["kv"], 24576.);
    assert!(
        catalog
            .remote("hf", "org/model", "mmproj.gguf")
            .await
            .is_err()
    );
    assert!(catalog.search("unknown", "").await.is_err());
    assert!(catalog.search("hf", "?secret").await.is_err());
    assert!(catalog.variants("ollama", "../").await.is_err());
}

#[test]
fn memory() {
    let cached = fit::estimate(
        &json!({"size":8,"files":["sha256:abc"]}),
        8192,
        json!({"disk":4,"ram":32}),
    );
    assert_eq!(cached["diskUpperBound"], true);
    assert_eq!(cached["verdict"], "ramFit");
    for (size, gpu, ram, limit, verdict) in [
        (0, 0, 0, 0, "unknownFit"),
        (2, 8, 1, 0, "gpuFit"),
        (2, 1, 8, 0, "splitFit"),
        (10, 0, 32, 0, "ramFit"),
        (24, 8, 4, 0, "memoryLow"),
        (2, 8, 4, 2048, "contextHigh"),
    ] {
        let plan = fit::estimate(
            &json!({"size":size,"limit":limit}),
            8192,
            json!({"gpu":gpu,"ram":ram}),
        );
        assert_eq!(plan["verdict"], verdict);
        assert_eq!(plan["heuristic"], true)
    }
}

#[test]
fn edits() {
    let text = "services:\n  strata:\n    environment:\n      # comment\n      MODEL: old # keep\n      FAMILY: demo\n      CONTEXT: 8k\n";
    assert!(
        reconfigure::select(text, "other", "Q4", 8192)
            .unwrap()
            .contains("MODEL: \"Q4\" # keep")
    );
    let first = reconfigure::select(text, "nemochonk", "Compact", 8192).unwrap();
    assert!(first.contains("# keep\n      PRESET: \"kiln-nemochonk-compact\"\n      FAMILY:"));
    let second = reconfigure::select(&first, "qwen", "UD-Q4.1", 8192).unwrap();
    assert!(second.contains("PRESET: \"kiln-qwen-ud-q4-1\""));
    assert_eq!(second.matches("PRESET").count(), 1);
    let last = "services:\n  strata:\n    environment:\n      FAMILY: demo\n      CONTEXT: 8k\n      MODEL: old";
    assert!(
        reconfigure::select(last, "q", "Q4", 8192)
            .unwrap()
            .ends_with("MODEL: \"Q4\"\n      PRESET: \"kiln-q-q4\"\n")
    );
    assert!(
        reconfigure::select(
            &text.replace("MODEL: old", "MODEL: &anchor old"),
            "q",
            "Q4",
            8192
        )
        .is_err()
    );
    for text in ["model_list: []", "model_list:\n  []", "model_list: {}"] {
        assert!(reconfigure::route(text, "x", "strata", "model").is_err())
    }
}

#[test]
fn gguf_uses_explicit_attention_widths_and_ignores_truncated_fields() {
    use std::io::{Seek, Write};
    let mut file = tempfile::tempfile().unwrap();
    file.write_all(b"GGUF").unwrap();
    for (field, value) in [
        ("block_count", 32u32),
        ("attention.head_count_kv", 8),
        ("attention.key_length", 128),
        ("attention.value_length", 64),
    ] {
        write!(file, "llama.{field}\x04\0\0\0").unwrap();
        file.write_all(&value.to_le_bytes()).unwrap();
    }
    file.write_all(b"llama.context_length\x04\0\0\0\xff")
        .unwrap();
    file.rewind().unwrap();
    assert_eq!(
        fit::gguf(&mut file).unwrap(),
        json!({"kv":98304.0,"limit":0})
    );
}

#[test]
fn gguf_counts_cache_heads_per_layer() {
    for element in [4, 5] {
        assert_eq!(
            fit::header(&hybrid(element)).unwrap(),
            json!({"kv":576.0,"limit":65536})
        );
    }
    let whole = hybrid(5);
    assert_eq!(fit::header(&whole[..whole.len() - 1]).unwrap()["kv"], 0.);
    assert!(fit::header(b"<html>").is_err());
}

#[test]
fn gguf_does_not_measure_per_layer_heads_with_a_sliding_window() {
    let mut data = hybrid(5);
    data.extend(b"hybrid.attention.sliding_window\x04\0\0\0");
    let unused = [data.as_slice(), &0u32.to_le_bytes()].concat();
    assert_eq!(fit::header(&unused).unwrap()["kv"], 576.);
    data.extend(1024u32.to_le_bytes());
    let item = fit::header(&data).unwrap();
    assert_eq!(item, json!({"kv":0.0,"limit":65536}));
}

#[test]
fn dimensions_survive_oversized_metadata() {
    let item = fit::dimensions(|_| 1 << 32);
    assert!(item["kv"].as_f64().unwrap() > 1e19);
}

#[test]
fn memory_reports_limits_stalls_and_ownership() {
    let dir = tempfile::tempdir().unwrap();
    let host = Host {
        proc: dir.path().join("proc"),
        cgroup: dir.path().join("cgroup"),
    };
    let scope = host.cgroup.join("user.slice/engine-abc.scope");
    for folder in [
        host.proc.join("7"),
        host.proc.join("8"),
        host.proc.join("pressure"),
        scope.clone(),
    ] {
        std::fs::create_dir_all(folder).unwrap();
    }
    let write = |path: std::path::PathBuf, text: &str| std::fs::write(path, text).unwrap();
    let pressure =
        |n: &str| format!("some avg10=99.00 avg60=0\nfull avg10={n} avg60=0.00 total=1\n");
    assert!(host.system().is_err());
    write(
        host.proc.join("meminfo"),
        "MemTotal: 65536000 kB\nMemAvailable: 32768000 kB\nSwapTotal: 2048 kB\nSwapFree: 1024 kB\n",
    );
    let calm = host.system().unwrap();
    assert_eq!(
        calm,
        json!({"total":64000,"available":32000,"swap":2,"swapped":1,"stall":null})
    );
    write(host.proc.join("pressure/memory"), &pressure("42.50"));
    let busy = host.system().unwrap();
    assert_eq!(busy["stall"], 42.5);
    assert_eq!(
        memory::warnings(&busy, &[]),
        vec![json!({"code":"pressure"})]
    );

    write(
        host.proc.join("7/cgroup"),
        "0::/user.slice/engine-abc.scope\n",
    );
    write(host.proc.join("8/cgroup"), "0::/../engine-abc.scope\n");
    write(scope.join("memory.current"), "26843545600\n");
    write(scope.join("memory.max"), "max\n");
    write(scope.join("memory.pressure"), &pressure("0.00"));
    for (marker, pid) in [
        ("other", "7"),
        ("abc", "8"),
        ("abc", "0"),
        ("abc", "9"),
        ("abc", ""),
    ] {
        assert_eq!(host.group("strata", marker, pid), None);
    }
    let row = host.group("strata", "abc", "7\n").unwrap();
    assert_eq!(
        row,
        json!({"name":"strata","used":25600,"swapped":0,"limit":null,"stall":0.0})
    );
    assert!(memory::warnings(&calm, &[row]).is_empty());

    let code = || {
        let row = host.group("strata", "abc", "7").unwrap();
        memory::warnings(&busy, &[row])[0]["code"].clone()
    };
    write(scope.join("memory.swap.current"), "2147483648\n");
    assert_eq!(code(), "swapped");
    write(scope.join("memory.pressure"), &pressure("12.00"));
    assert_eq!(code(), "thrashing");
    write(host.cgroup.join("user.slice/memory.max"), "26843545600\n");
    assert_eq!(code(), "capped");
}

#[test]
fn placement_prefers_video_memory_then_half_of_system_memory() {
    for (gib, expected) in [(7, "gpu"), (32, "split"), (58, "tight"), (74, "disk")] {
        assert_eq!(memory::placement(gib << 30, 16384, 63389), expected);
    }
}
