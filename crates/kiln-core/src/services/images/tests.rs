use super::*;
use axum::{
    Router,
    http::{HeaderMap, Uri},
    response::{IntoResponse, Response},
};
use tokio::net::TcpListener;

async fn fixture(
    axum::extract::State(other): axum::extract::State<String>,
    uri: Uri,
    headers: HeaderMap,
) -> Response {
    if uri.path() == "/token" {
        assert!(uri.query().unwrap().contains(":pull"));
        return json!({"token":"public"}).to_string().into_response();
    }
    assert_eq!(headers["authorization"], "Bearer public");
    let repo = uri
        .path()
        .trim_start_matches("/v2/")
        .trim_end_matches("/tags/list");
    let body = |tags: &[&str]| json!({"name":repo,"tags":tags}).to_string();
    match repo {
        "ollama/ollama" if uri.query().unwrap().contains("last=") => body(&[
            "0.41.10",
            "0.41.2",
            "latest",
            "0.41.3-rc0",
            "1.0.0-rocm",
            "v0.41.5",
        ])
        .into_response(),
        "ollama/ollama" => (
            [(
                "Link",
                "</v2/ollama/ollama/tags/list?last=tag>; rel=\"next\"",
            )],
            body(&["0.40.21", "0.41.2"]),
        )
            .into_response(),
        "niko1221/strata" => body(&[
            "0.3.28",
            "0.3.28-cuda12",
            "0.3.29-cuda13",
            "0.3.30-cuda13-rc1",
        ])
        .into_response(),
        "berriai/litellm" => (
            [(
                "Link",
                format!("<{other}/v2/berriai/litellm/tags/list?last=tag>; rel=\"next\""),
            )],
            body(&[]),
        )
            .into_response(),
        _ => body(&["v0.14.0", "v0.13.4", "main"]).into_response(),
    }
}

#[tokio::test]
async fn stable_tags_and_pagination() {
    let untrusted = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let other = format!("http://{}", untrusted.local_addr().unwrap());
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let host: &'static str = Box::leak(url.into_boxed_str());
    let registry = registry::Registry {
        docker: host,
        auth: host,
        github: host,
    };
    tokio::spawn(async move {
        axum::serve(listener, Router::new().fallback(fixture).with_state(other))
            .await
            .unwrap()
    });
    let source = stack::TEMPLATE.to_owned();
    let manifest = stack::yaml(&source).unwrap();
    let current = stack::SERVICES
        .into_iter()
        .map(|name| {
            (
                name.into(),
                stack::Service {
                    running: true,
                    health: "healthy".into(),
                    url: None,
                    id: "aaaaaaaaaaaa".into(),
                    image: manifest["services"][name]["image"].as_str().unwrap().into(),
                },
            )
        })
        .collect();
    let mut plan = Catalog {
        source,
        manifest,
        current,
        daemon: Default::default(),
        inputs: [0; 32],
        summary: Value::Null,
        router: None,
    };
    let offers = tokio::select! {
        result = discover(&plan,registry) => result.unwrap(),
        _ = untrusted.accept() => panic!("Cross-origin pagination request"),
    };
    assert_eq!(offers["ollama"].versions, ["0.41.10", "0.41.2"]);
    assert_eq!(offers["strata"].versions, ["0.3.29-cuda13"]);
    assert_eq!(offers["open-webui"].versions, ["v0.14.0"]);
    assert_eq!(offers["litellm"].problem.as_deref(), Some("registryFailed"));
    assert!(!registry::newer("0.9.9", "1.0.0"));
    assert!(registry::split("other", "ollama/ollama:0.1.0").is_none());
    let old = "ollama/ollama:0.40.21";
    let next = "ollama/ollama:0.40.22";
    plan.source =
        format!("services:\n  ollama:\n    image: {old}\n    environment:\n      OTHER: {old}\n");
    assert!(replace_image(&mut plan, "ollama", old, next).is_err());
    plan.source =
        format!("services:\n  ollama:\n    image: &shared {old}\n  other:\n    image: *shared\n");
    assert!(replace_image(&mut plan, "ollama", old, next).is_err());
    plan.source = format!("services:\n  ollama:\n    image: {old} # next tag {next}\n");
    assert!(replace_image(&mut plan, "ollama", old, next).is_err());
    for image in [
        "other/ollama:0.1.2",
        "ollama/ollama:latest",
        "ollama/ollama:0.1.2@sha256:abc",
    ] {
        assert!(registry::split("ollama", image).is_none());
    }
}
