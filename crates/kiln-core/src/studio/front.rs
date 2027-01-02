use super::*;
use crate::{
    clients::{Session, complete},
    services::{Daemon, local_daemon},
};
use axum::{
    Router,
    body::Body,
    extract::DefaultBodyLimit,
    http::{HeaderMap, StatusCode},
    routing::{get, post},
};
use std::sync::Arc;
use tokio::net::UnixListener;

fn check(client: &str) -> Result<()> {
    ensure!(
        matches!(
            client,
            "webui" | "odysseus" | "librechat" | "lobehub" | "anythingllm"
        ),
        "Unknown frontend"
    );
    Ok(())
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ToolRouter {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    port: Option<u16>,
    model: String,
    think: String,
}

impl ToolRouter {
    fn managed() -> Self {
        Self {
            port: None,
            model: "ajax-router".into(),
            think: "ajax-think-router".into(),
        }
    }

    async fn ask(&self, own: &router::Router, data: Value) -> Result<Value> {
        let Some(port) = self.port else {
            return own.decide(abilities::installed(router::NAME)?, &data).await;
        };
        wire::query(&Self::endpoint(port), "/v1/systemone", Some(data)).await
    }

    fn endpoint(port: u16) -> Endpoint {
        Endpoint {
            kind: "openai".into(),
            port,
            key_env: None,
            managed: None,
            context: None,
            container: None,
            service: None,
        }
    }

    async fn validate(&self) -> Result<()> {
        let Some(port) = self.port else {
            let own = Self::managed();
            ensure!(
                self.model == own.model && self.think == own.think,
                "Invalid tool router"
            );
            abilities::installed(router::NAME)?;
            return Ok(());
        };
        ensure!(
            port >= 1024
                && crate::catalog::valid(&self.model, "")
                && crate::catalog::valid(&self.think, ""),
            "Invalid tool router"
        );
        let models = wire::query(&Self::endpoint(port), "/v1/models", None).await?;
        ensure!(
            [&self.model, &self.think].iter().all(|id| models["models"]
                .as_array()
                .is_some_and(|rows| rows.iter().any(|m| m["name"] == **id))),
            "Start the configured tool router and load its adapters"
        );
        Ok(())
    }
}

pub(super) async fn plan(r: &Request) -> Result<Value> {
    let state = read("frontends")?[&r.client].clone();
    if r.action == "bookmark" {
        ensure!(
            r.client == "custom" && r.port >= 1024,
            "Use a loopback port above 1023"
        );
        return Ok(state);
    }
    check(&r.client)?;
    let daemon = local_daemon().await?;
    if r.action == "disconnect" {
        ensure!(
            state["daemon"] == daemon.id,
            "Frontend missing or Docker daemon changed"
        );
        return Ok(state);
    }
    ensure!(
        r.action == "connect" && state.is_null() && r.port >= 1024,
        "Stop the current frontend before reconnecting"
    );
    std::net::TcpListener::bind(("127.0.0.1", r.port)).context("Frontend port in use")?;
    let router = tool_router(&r.client, &r.model)?;
    if let Some(ref spec) = router {
        spec.validate().await?;
    }
    describe(&r.model, r.port, router, &daemon).await
}

fn tool_router(client: &str, model: &str) -> Result<Option<ToolRouter>> {
    if client != "odysseus" {
        return Ok(None);
    }
    let chosen = crate::catalog::additions::<ToolRouter>("routers")?.remove(model);
    let name = model.rsplit('/').next().unwrap_or_default();
    let ajax = name.to_ascii_lowercase().starts_with("ajax");
    Ok(chosen
        .or_else(|| (ajax && abilities::installed(router::NAME).is_ok()).then(ToolRouter::managed)))
}

async fn describe(
    model: &str,
    port: u16,
    router: Option<ToolRouter>,
    daemon: &Daemon,
) -> Result<Value> {
    let (endpoint, item) = runtime::target(model, "opencode").await?;
    ensure!(
        endpoint.container.is_none()
            || stack::Docker::default().services().await? == daemon.docker.services().await?,
        "Docker target changed"
    );
    Ok(
        json!({"router":router,"model":model,"port":port,"daemon":daemon.id,"endpoint":endpoint,"active":endpoint.managed.as_ref().map(|instance| &instance.id),"context":item["context"]}),
    )
}

fn compose(client: &str, dir: &Path, state: &Value, secret: &str, key: &str) -> Result<Value> {
    let port = state["port"].as_u64().context("Missing port")?;
    let url = format!("http://127.0.0.1:{port}");
    let base = "http://link:8000/v1";
    let mut doc = json!({"services":{"link":{"image":"alpine/socat:1.8.1.3@sha256:c20bdf9720e300a0bf4995b28f795e45ff76ad1ad154a659e8e5f4e8e91e9ef6",
        "volumes":["./socket:/run/kiln:ro"],"command":["TCP-LISTEN:8000,fork,reuseaddr","UNIX-CONNECT:/run/kiln/api"]}},
        "volumes":{"data":{}}});
    let services = &mut doc["services"];
    let (image, internal, env, mounts) = match client {
        "odysseus" => {
            stack::write(
                &dir.join("Caddyfile"),
                r#"{
    admin off
    auto_https off
}
http://127.0.0.1:8000 {
    bind 127.0.0.1
    reverse_proxy unix//run/kiln/api {
        header_up Authorization "Bearer {$KILN_TOKEN}"
        flush_interval -1
    }
}
"#,
            )?;
            services["link"] = json!({
                "image":"caddy:2-alpine@sha256:003a97808e781aa9f7e75cc2f43d34d461099031faf5e20faefb9f61126836f0",
                "tmpfs":["/data","/config"],"network_mode":"service:chat","environment":{"KILN_TOKEN":key},
                "volumes":["./socket:/run/kiln:ro","./Caddyfile:/etc/caddy/Caddyfile:ro"]
            });
            services["chromadb"] = json!({"image":"docker.io/chromadb/chroma:1.5.9@sha256:1e0b73a187a28757c572acba508c46f48c9e8b0acaf5c20e6d95cdedce1acdf6","volumes":["chroma:/data"],"environment":{"ANONYMIZED_TELEMETRY":"FALSE"}});
            let mut env = json!({"APP_BIND":"127.0.0.1","AUTH_ENABLED":"true","LOCALHOST_BYPASS":"false","LLM_HOST":"127.0.0.1","LLM_HOSTS":"127.0.0.1","CHROMADB_HOST":"chromadb","CHROMADB_PORT":"8000"});
            if !state["router"].is_null() {
                env["ODYSSEUS_SPEC_ROUTER_URL"] = json!("http://127.0.0.1:8000");
                env["ODYSSEUS_SPEC_ROUTER_MODEL"] = state["router"]["model"].clone();
                env["ODYSSEUS_SPEC_THINK_MODEL"] = state["router"]["think"].clone();
                env["ODYSSEUS_SPEC_ROUTER_TIMEOUT"] = json!("30");
            }
            (
                "ghcr.io/odysseus-dev/odysseus@sha256:075680d14b79e7966ae386d447c620ad7ffe0a1c135a1114179b9aad86ca0a92",
                7000,
                env,
                json!(["data:/app/data"]),
            )
        }
        "webui" => (
            "ghcr.io/open-webui/open-webui:v0.13.5@sha256:e0dc5a8bf5c71cadf339d1e7b9408b357da75fb2854f82cad57a1609fadf2a22",
            8080,
            json!({
                "ENABLE_OLLAMA_API":"false","ENABLE_PERSISTENT_CONFIG":"false","OPENAI_API_BASE_URL":base,
                "OPENAI_API_KEY":key,"WEBUI_SECRET_KEY":secret,"DEFAULT_MODELS":"selected","WEBUI_AUTH":"true"
            }),
            json!(["data:/app/backend/data"]),
        ),
        "anythingllm" => (
            "mintplexlabs/anythingllm:1.21.0@sha256:7e2815041a52827b60144367091d8d1277548e8ecfb5accd88b1b81f70f26f86",
            3001,
            json!({
                "STORAGE_DIR":"/app/server/storage","LLM_PROVIDER":"generic-openai","GENERIC_OPEN_AI_BASE_PATH":base,
                "GENERIC_OPEN_AI_MODEL_PREF":"selected","GENERIC_OPEN_AI_API_KEY":key,"GENERIC_OPEN_AI_MODEL_TOKEN_LIMIT":state["context"].as_u64().unwrap_or(4096).to_string(),
                "DISABLE_TELEMETRY":"true","JWT_SECRET":secret
            }),
            json!(["data:/app/server/storage"]),
        ),
        "librechat" => {
            services["mongo"] = json!({"image":"mongo:8.0.20@sha256:098862b1339f031900ca66cf8fef799e616d6324fa41b9a263f2ec899552c1ef","volumes":["data:/data/db"]});
            stack::write(
                &dir.join("librechat.yaml"),
                serde_json::to_vec(&json!({"version":"1.3.20","cache":false,
                "endpoints":{"custom":[{"name":"Kiln","apiKey":"${KILN_TOKEN}","baseURL":base,"models":{"default":["selected"],"fetch":false}}]}}))?,
            )?;
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(
                dir.join("librechat.yaml"),
                fs::Permissions::from_mode(0o644),
            )?;
            (
                "registry.librechat.ai/librechat-ai/librechat-dev:latest@sha256:4189d0351de619fd969d57df2f7484462d6c1ce1ec7bc5706579942bfed26b9b",
                3080,
                json!({
                    "HOST":"0.0.0.0","PORT":"3080","DOMAIN_CLIENT":url,"DOMAIN_SERVER":url,"MONGO_URI":"mongodb://mongo:27017/LibreChat","KILN_TOKEN":key,
                    "JWT_SECRET":secret,"JWT_REFRESH_SECRET":format!("{:x}",Sha256::digest(secret)),"CREDS_KEY":secret,"CREDS_IV":&secret[..32],
                    "ENDPOINTS":"custom","SEARCH":"false"
                }),
                json!(["./librechat.yaml:/app/librechat.yaml:ro"]),
            )
        }
        _ => {
            services["postgres"] = json!({"image":"paradedb/paradedb:latest-pg17@sha256:eb163aa2c6e738f9b0b4a2f96dff2d21133bfe857684222bc4e54a3df7f05255","environment":{"POSTGRES_PASSWORD":secret,"POSTGRES_DB":"lobe"},"volumes":["data:/var/lib/postgresql/data"]});
            services["redis"] = json!({"image":"redis:7-alpine@sha256:7f7d30b7fdd09467bac58198a1f166dd69789d348d4fe859cccb20e0cf287fbe"});
            (
                "lobehub/lobehub:2.3.12@sha256:46dc722608f5f69380b9a06db5aea16edc3bca1be308b12ae8e68b04d8043745",
                3210,
                json!({
                    "APP_URL":url,"INTERNAL_APP_URL":"http://localhost:3210","AUTH_SECRET":secret,"KEY_VAULTS_SECRET":&secret[..32],
                    "DATABASE_URL":format!("postgresql://postgres:{secret}@postgres:5432/lobe"),"REDIS_URL":"redis://redis:6379",
                    "OPENAI_API_KEY":key,"OPENAI_PROXY_URL":base,"OPENAI_MODEL_LIST":"-all,+selected"
                }),
                json!([]),
            )
        }
    };
    let deps = services
        .as_object()
        .unwrap()
        .keys()
        .filter(|s| client != "odysseus" || *s != "link")
        .cloned()
        .collect::<Vec<_>>();
    services["chat"] = json!({"image":image,"ports":[format!("127.0.0.1:{port}:{internal}")],"environment":env,"depends_on":deps,"volumes":mounts,"restart":"on-failure:5"});
    if client == "odysseus" {
        doc["volumes"]["chroma"] = json!({});
    }
    Ok(doc)
}

fn folder(client: &str) -> Result<PathBuf> {
    check(client)?;
    Ok(root()?.join(client))
}

struct Deployment {
    client: String,
    name: String,
    dir: PathBuf,
    daemon: Daemon,
    doc: Vec<u8>,
    key: String,
}

impl Deployment {
    async fn open(client: &str, plan: &Value, key: String, create: bool) -> Result<Self> {
        let dir = folder(client)?;
        let daemon = local_daemon().await?;
        ensure!(plan["daemon"] == daemon.id, "Docker daemon changed");
        fs::create_dir_all(dir.join("socket"))?;
        if !dir.join("secret").exists() {
            ensure!(create, "Missing frontend identity");
            stack::write(&dir.join("secret"), stack::secret()?)?
        }
        let secret = fs::read_to_string(dir.join("secret"))?;
        ensure!(
            secret.len() == 64 && secret.bytes().all(|c| c.is_ascii_hexdigit()),
            "Invalid frontend secret"
        );
        let fingerprint = format!("{:x}", Sha256::digest(&secret));
        let name = format!("kiln-{client}-{}", &fingerprint[..16]);
        ensure!(
            create || plan["project"] == name,
            "Frontend identity changed"
        );
        Ok(Self {
            client: client.into(),
            doc: serde_json::to_vec(&compose(client, &dir, plan, &secret, &key)?)?,
            name,
            dir,
            daemon,
            key,
        })
    }

    fn unit(&self) -> String {
        format!("{}-link.service", self.name)
    }

    fn command(&self) -> Command {
        let mut cmd = self.daemon.docker.command();
        cmd.current_dir(&self.dir).args([
            "compose",
            "--project-name",
            &self.name,
            "--env-file",
            "/dev/null",
            "-f",
            "-",
        ]);
        cmd
    }

    async fn connect(&self, plan: &Value, attempted: &mut bool) -> Result<()> {
        let id = plan["model"].as_str().context("Missing model")?;
        let (endpoint, _) = runtime::target(id, "opencode").await?;
        ensure!(json!(endpoint) == plan["endpoint"], "Endpoint changed");
        let mut start = Command::new("systemd-run");
        start.args([
            "--user",
            "--collect",
            "--service-type=exec",
            "--unit",
            &self.unit(),
            "--property=StandardOutput=null",
            "--property=StandardError=null",
        ]);
        if endpoint.container.is_some() {
            start
                .arg(format!(
                    "--setenv=DOCKER_HOST={}",
                    self.daemon.docker.0.as_ref().unwrap()
                ))
                .arg("--property=UnsetEnvironment=DOCKER_CONTEXT");
        }
        if let Some(var) = endpoint.key_env {
            ensure!(
                var.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
                    && std::env::var(&var).is_ok(),
                "Missing provider key"
            );
            start.arg(format!("--setenv={var}"));
        }
        let mut current = read("frontends")?;
        current[&self.client] = plan.clone();
        current[&self.client]["project"] = json!(self.name);
        current[&self.client]["pending"] = json!(true);
        save("frontends", &current)?;
        stack::write(
            &self.dir.join("session"),
            serde_json::to_vec(&json!({"plan":plan,"key":self.key}))?,
        )?;
        output(
            start
                .arg(std::env::current_exe()?)
                .args(["studio", "relay", "--data", &self.client]),
            &[],
            30,
        )
        .await?;
        *attempted = true;
        output(
            self.command()
                .args(["up", "-d", "--wait", "--wait-timeout", "120"]),
            &self.doc,
            3600,
        )
        .await?;
        current[&self.client]["pending"] = json!(false);
        save("frontends", &current)
    }

    async fn cleanup(&self, deployed: bool) -> Result<()> {
        let down = if deployed {
            output(self.command().arg("down"), &self.doc, 180)
                .await
                .map(|_| ())
        } else {
            Ok(())
        };
        stop_unit(&self.unit()).await?;
        if let Err(error) = fs::remove_file(self.dir.join("session"))
            && error.kind() != std::io::ErrorKind::NotFound
        {
            return Err(error.into());
        }
        down?;
        let mut current = read("frontends")?;
        if let Some(links) = current.as_object_mut() {
            links.remove(&self.client);
        }
        save("frontends", &current)
    }
}

pub(super) async fn apply(r: &Request, plan: &Value) -> Result<()> {
    if r.action == "bookmark" {
        let mut current = read("frontends")?;
        current[&r.client] = json!({"port":r.port});
        return save("frontends", &current);
    }
    let connecting = r.action == "connect";
    let site = Deployment::open(&r.client, plan, stack::secret()?, connecting).await?;
    if !connecting {
        return site.cleanup(true).await;
    }
    let mut attempted = false;
    if let Err(error) = site.connect(plan, &mut attempted).await {
        site.cleanup(attempted)
            .await
            .context("Setup failed and cleanup is incomplete. Disconnect to retry cleanup.")?;
        return Err(error);
    }
    Ok(())
}

pub(super) async fn reconnect(client: &str, model: &str) -> Result<()> {
    let mut current = read("frontends")?;
    let old = current[client].clone();
    let Some(id) = old["model"].as_str() else {
        return Ok(());
    };
    let daemon = local_daemon().await?;
    ensure!(old["daemon"] == daemon.id, "Docker daemon changed");
    current[client]["pending"] = json!(true);
    save("frontends", &current)?;
    let session: Value = serde_json::from_slice(&fs::read(folder(client)?.join("session"))?)?;
    let key = session["key"].as_str().context("Missing secret")?;
    let mut router = tool_router(client, model)?;
    if let Some(spec) = &router
        && spec.validate().await.is_err()
    {
        router = None;
    }
    let port = serde_json::from_value(old["port"].clone())?;
    let mut plan = describe(model, port, router, &daemon).await?;
    let mut aliases = old["aliases"].as_array().cloned().unwrap_or_default();
    let name = json!(id.split_once('/').map_or(id, |(_, name)| name));
    if client == "odysseus" && !aliases.contains(&name) {
        aliases.push(name);
    }
    plan["aliases"] = json!(aliases);
    plan["project"] = old["project"].clone();
    let site = Deployment::open(client, &plan, key.into(), false).await?;
    stop_unit(&site.unit()).await?;
    site.connect(&plan, &mut false).await
}

pub(super) async fn relay(client: &str) -> Result<()> {
    let dir = folder(client)?;
    let session: Value = serde_json::from_slice(&fs::read(dir.join("session"))?)?;
    let plan = &session["plan"];
    let id = plan["model"].as_str().context("Missing model")?;
    let (endpoint, item) = runtime::target(id, "opencode").await?;
    ensure!(json!(endpoint) == plan["endpoint"], "Target changed");
    ensure!(
        json!(endpoint.managed.as_ref().map(|instance| &instance.id)) == plan["active"],
        "Managed engine changed"
    );
    let bearer = format!(
        "Bearer {}",
        session["key"].as_str().context("Missing secret")?
    );
    let list = bearer.clone();
    let alias = if client == "odysseus" {
        item["model"].clone()
    } else {
        json!("selected")
    };
    let label = alias.clone();
    let mut app = Router::new()
        .route("/v1/chat/completions", post(complete))
        .route("/v1/models", get(move |headers: HeaderMap| async move {
            if headers.get("authorization").map(|v| v.as_bytes()) != Some(list.as_bytes()) {
                return Err(StatusCode::UNAUTHORIZED);
            }
            let models = json!({"object":"list","data":[{"id":label,"object":"model","owned_by":"kiln"}]});
            Ok(([("content-type","application/json")], Body::from(models.to_string())))
        }));
    if client == "odysseus" && !plan["router"].is_null() {
        let spec: ToolRouter = serde_json::from_value(plan["router"].clone())?;
        let key = bearer.clone();
        let own = Arc::new(router::Router::default());
        let idle = own.clone();
        tokio::spawn(async move { idle.rest().await });
        app = app.route(
            "/v1/systemone",
            post(
                move |headers: HeaderMap, body: axum::body::Bytes| async move {
                    if headers.get("authorization").map(|v| v.as_bytes()) != Some(key.as_bytes()) {
                        return Err(StatusCode::UNAUTHORIZED);
                    }
                    let data: Value =
                        serde_json::from_slice(&body).map_err(|_| StatusCode::BAD_REQUEST)?;
                    if data["model"] != spec.model && data["model"] != spec.think {
                        return Err(StatusCode::BAD_REQUEST);
                    }
                    spec.ask(&own, data)
                        .await
                        .map(|v| {
                            (
                                [("content-type", "application/json")],
                                Body::from(v.to_string()),
                            )
                        })
                        .map_err(|_| StatusCode::BAD_GATEWAY)
                },
            ),
        );
    }
    let app = app
        .layer(DefaultBodyLimit::max(32 << 20))
        .with_state(Session {
            aliases: std::iter::once(alias)
                .chain(plan["aliases"].as_array().into_iter().flatten().cloned())
                .collect(),
            model: item["model"].clone(),
            bearer,
            endpoint,
        });
    let path = dir.join("socket/api");
    if path.exists() {
        fs::remove_file(&path)?
    }
    let mut stop = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;
    let socket = UnixListener::bind(&path)?;
    axum::serve(socket, app)
        .with_graceful_shutdown(async move {
            stop.recv().await;
        })
        .await?;
    fs::remove_file(path)?;
    Ok(())
}
