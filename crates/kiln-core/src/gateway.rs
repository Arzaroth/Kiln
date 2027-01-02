use crate::{
    config, knowledge, private_dir, runtime, stack, studio,
    wire::{self, Payload, Reply},
};
use anyhow::{Context, Result, ensure};
use axum::{
    Router,
    body::{Body, Bytes},
    extract::{DefaultBodyLimit, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use futures_util::StreamExt;
use learn::{Candidate, Learned, blend};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    fs,
    path::PathBuf,
    sync::{Arc, Mutex, MutexGuard},
    time::Duration,
};
use tokio::{
    io::AsyncReadExt,
    net::TcpListener,
    process::Command,
    sync::{OwnedRwLockReadGuard, RwLock},
    time::Instant,
};
use tokio_util::io::ReaderStream;

pub(crate) mod abilities;
pub(crate) mod learn;
mod voice;

pub const AUTO: &str = "kiln/auto";
const KNOWLEDGE: &str = "kiln/knowledge";
const STALE: Duration = Duration::from_secs(600);
const UNIT: &str = "kiln-gateway.service";
const FRESH: Duration = Duration::from_secs(5);
const LIMIT: u64 = 32 << 20;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Settings {
    pub(crate) port: u16,
    pub(crate) switch: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            port: 18100,
            switch: false,
        }
    }
}

fn root() -> Result<PathBuf> {
    Ok(config()?.join("gateway"))
}

fn load<T: Default + serde::de::DeserializeOwned>(name: &str) -> Result<T> {
    let file = root()?.join(name);
    if !file.exists() {
        return Ok(T::default());
    }
    serde_json::from_slice(&fs::read(file)?).with_context(|| format!("Check gateway/{name}"))
}

fn save(name: &str, data: &impl Serialize) -> Result<()> {
    private_dir()?;
    fs::create_dir_all(root()?)?;
    stack::write(&root()?.join(name), serde_json::to_vec(data)?)
}

fn unit_file() -> Result<PathBuf> {
    Ok(config()?
        .parent()
        .context("Missing configuration folder")?
        .join("systemd/user")
        .join(UNIT))
}

pub(crate) fn status() -> Result<Value> {
    let settings: Settings = load("settings")?;
    let learned: Learned = load("learned")?;
    let last: Value = load("last")?;
    Ok(
        json!({"enabled":unit_file()?.exists(),"port":settings.port,"switch":settings.switch,"last":last,"tasks":learned.tasks.len()}),
    )
}

async fn systemctl(args: &[&str]) -> Result<()> {
    stack::output(Command::new("systemctl").arg("--user").args(args), &[], 60).await?;
    Ok(())
}

pub(crate) async fn enable(settings: &Settings) -> Result<()> {
    ensure!(settings.port >= 1024, "Choose a port above 1023");
    let same = unit_file()?.exists() && load::<Settings>("settings")?.port == settings.port;
    if !same {
        std::net::TcpListener::bind(("127.0.0.1", settings.port)).context("Gateway port in use")?;
    }
    save("settings", settings)?;
    let key = root()?.join("key");
    if !key.exists() {
        stack::write(&key, stack::secret()?)?;
    }
    let home = PathBuf::from(std::env::var_os("HOME").context("HOME is unset")?);
    let linked = home.join(".local/bin/kiln");
    let program = if linked.is_file() {
        linked
    } else {
        std::env::current_exe()?
    };
    let quote = |text: &str| {
        ensure!(
            !text.contains(['"', '\\', '\n', '%', '$']),
            "Unsupported character in a system path"
        );
        Ok(format!("\"{text}\""))
    };
    let program = quote(program.to_str().context("Unsupported Kiln path")?)?;
    let path = quote(&format!(
        "PATH={}",
        std::env::var("PATH").context("PATH is unset")?
    ))?;
    let file = unit_file()?;
    fs::create_dir_all(file.parent().context("Missing unit folder")?)?;
    stack::write(
        &file,
        format!(
            "[Unit]\nDescription=Kiln API gateway\n\n[Service]\nEnvironment={path}\nExecStart={program} gateway serve\nRestart=on-failure\nStandardOutput=null\nStandardError=null\n\n[Install]\nWantedBy=default.target\n"
        ),
    )?;
    let started = async {
        systemctl(&["daemon-reload"]).await?;
        systemctl(&["enable", UNIT]).await?;
        systemctl(&["restart", UNIT]).await
    };
    if let Err(error) = started.await {
        disable().await.context("Gateway cleanup is incomplete")?;
        return Err(error);
    }
    Ok(())
}

pub(crate) async fn disable() -> Result<()> {
    let file = unit_file()?;
    if file.exists() {
        systemctl(&["disable", "--now", UNIT]).await?;
        fs::remove_file(file)?;
        systemctl(&["daemon-reload"]).await?;
    }
    Ok(())
}

#[derive(Default)]
struct Memory {
    learned: Learned,
    rows: Option<(Instant, Vec<Value>)>,
    talks: HashMap<String, (String, String, bool)>,
}

struct Gateway {
    bearer: String,
    settings: Settings,
    memory: Mutex<Memory>,
    slot: Arc<RwLock<()>>,
    abilities: abilities::Abilities,
    reader: knowledge::Reader,
    checked: Mutex<Option<Instant>>,
}

type Shared = Arc<Gateway>;
type Failure = (StatusCode, &'static str);

fn digest(data: &Value) -> String {
    format!("{:x}", Sha256::digest(data.to_string()))
}

struct Talk {
    thread: String,
    turn: String,
}

fn talk(data: &Value) -> Talk {
    let messages = data["messages"].as_array();
    let opening: Vec<_> = messages
        .into_iter()
        .flatten()
        .scan(false, |done, message| {
            let keep = !*done;
            *done |= message["role"] == "user";
            keep.then_some(message)
        })
        .collect();
    Talk {
        thread: digest(&json!(opening)),
        turn: digest(&data["messages"]),
    }
}

impl Gateway {
    fn open() -> Result<Self> {
        let key = fs::read_to_string(root()?.join("key")).context("Turn the gateway on first")?;
        let mut learned: Learned = load("learned")?;
        for run in studio::measurements()? {
            if let Some(id) = run["id"].as_str() {
                let pace = learned.pace(id);
                pace.rate = pace.rate.or(run["rate"].as_f64());
                pace.prompt = pace.prompt.or(run["prompt_rate"].as_f64());
            }
        }
        Ok(Self {
            bearer: format!("Bearer {key}"),
            settings: load("settings")?,
            memory: Mutex::new(Memory {
                learned,
                ..Default::default()
            }),
            slot: Default::default(),
            abilities: Default::default(),
            reader: Default::default(),
            checked: Default::default(),
        })
    }

    fn memory(&self) -> MutexGuard<'_, Memory> {
        self.memory.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn admit(&self, headers: &HeaderMap) -> Result<(), Failure> {
        let given = headers.get("authorization").map(|v| v.as_bytes());
        if given != Some(self.bearer.as_bytes()) {
            return Err((StatusCode::UNAUTHORIZED, "Use the Kiln gateway key"));
        }
        Ok(())
    }

    async fn rows(&self) -> Result<Vec<Value>> {
        if let Some((at, rows)) = &self.memory().rows
            && at.elapsed() < FRESH
        {
            return Ok(rows.clone());
        }
        let inventory = runtime::inventory().await?;
        let mut rows = inventory["models"].as_array().cloned().unwrap_or_default();
        if self.settings.switch {
            rows.extend(studio::switchable().await?);
        }
        self.memory().rows = Some((Instant::now(), rows.clone()));
        Ok(rows)
    }

    fn learn(&self, update: impl FnOnce(&mut Learned)) {
        let mut memory = self.memory();
        update(&mut memory.learned);
        let _ = save("learned", &memory.learned);
    }

    fn freshen(self: &Arc<Self>) {
        let mut checked = self.checked.lock().unwrap_or_else(|e| e.into_inner());
        if checked.is_none_or(|at| at.elapsed() > STALE) {
            *checked = Some(Instant::now());
            let gateway = self.clone();
            tokio::spawn(async move {
                let _ = knowledge::refresh(&gateway.abilities).await;
            });
        }
    }

    async fn prepare(&self, row: &Value) -> Result<Option<OwnedRwLockReadGuard<()>>> {
        let id = row["id"].as_str().context("Missing model")?;
        if row["switch"] == true {
            let slot = self.slot.clone().write_owned().await;
            let start = Instant::now();
            if runtime::target(id, "opencode").await.is_err() {
                self.memory().rows = None;
                studio::activate(id).await?;
                let seconds = start.elapsed().as_secs_f64();
                self.learn(|l| l.pace(id).load = blend(l.pace(id).load, seconds));
            }
            return Ok(Some(slot.downgrade()));
        } else if row["loaded"] == false && row["kind"] != "ollama" {
            let start = Instant::now();
            runtime::manage("load", id, None, None).await?;
            self.memory().rows = None;
            let seconds = start.elapsed().as_secs_f64();
            self.learn(|l| l.pace(id).load = blend(l.pace(id).load, seconds));
        }
        Ok(if id.starts_with("kiln-") {
            Some(self.slot.clone().read_owned().await)
        } else {
            None
        })
    }
}

struct Meter {
    gateway: Shared,
    task: &'static str,
    id: String,
    input: u64,
    warm: bool,
    start: Instant,
    first: Option<Instant>,
    last: Instant,
    chunks: u64,
    finished: bool,
    _slot: Option<OwnedRwLockReadGuard<()>>,
}

impl Meter {
    fn finish(&mut self) {
        self.finished = true;
    }

    fn observe(&mut self, bytes: &[u8]) {
        let pieces = bytes.windows(6).filter(|w| *w == b"data: ").count() as u64;
        if pieces > 0 {
            self.last = Instant::now();
            self.first.get_or_insert(self.last);
            self.chunks += pieces;
        }
    }
}

impl Drop for Meter {
    fn drop(&mut self) {
        if !self.finished {
            return;
        }
        self.gateway.clone().learn(|learned| {
            learned.tally(self.task, &self.id).ok += 1.;
            let Some(first) = self.first else {
                return;
            };
            let wait = (first - self.start).as_secs_f64();
            let span = (self.last - first).as_secs_f64();
            let pace = learned.pace(&self.id);
            if self.chunks >= 16 && span > 0. {
                pace.rate = blend(pace.rate, self.chunks as f64 / span);
            }
            if !self.warm {
                pace.load = blend(pace.load, wait);
            } else if self.input >= 256 && wait > 0. {
                pace.prompt = blend(pace.prompt, self.input as f64 / wait);
            }
        });
    }
}

async fn forward(
    gateway: &Shared,
    row: &Value,
    task: &'static str,
    data: &Value,
) -> Result<(Reply, Meter)> {
    let id = row["id"].as_str().context("Missing model")?;
    let slot = gateway.prepare(row).await?;
    let (endpoint, item) = runtime::target(id, "opencode").await?;
    let mut body = data.clone();
    body["model"] = item["model"].clone();
    let start = Instant::now();
    let reply = wire::request(&endpoint, "/v1/chat/completions", Payload::Json(body)).await?;
    Ok((
        reply,
        Meter {
            gateway: gateway.clone(),
            task,
            id: id.into(),
            input: learn::tokens(data),
            warm: item["loaded"] != false,
            start,
            first: None,
            last: start,
            chunks: 0,
            finished: false,
            _slot: slot,
        },
    ))
}

async fn complete(
    State(gateway): State<Shared>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, Failure> {
    gateway.admit(&headers)?;
    let mut data: Value = serde_json::from_slice(&body)
        .ok()
        .filter(|data: &Value| data["messages"].is_array())
        .ok_or((
            StatusCode::BAD_REQUEST,
            "Expected a chat completion request",
        ))?;
    let asked = data["model"].as_str().unwrap_or(AUTO).to_owned();
    let rows = gateway
        .rows()
        .await
        .map_err(|_| (StatusCode::BAD_GATEWAY, "No local runtime answered"))?;
    let task = learn::task(&data);
    let talk = talk(&data);
    let informed = asked == KNOWLEDGE;
    let automatic = informed || asked == AUTO;
    let mut passages = 0;
    if informed {
        passages = gateway.reader.inform(&gateway.abilities, &mut data).await;
        gateway.freshen();
    }
    let choices = if automatic {
        let candidates: Vec<_> = rows
            .iter()
            .filter(|row| row["kind"] != "openai")
            .filter_map(|row| {
                Some(Candidate {
                    id: row["id"].as_str()?.into(),
                    ready: row["loaded"] != false,
                    context: row["context"].as_u64(),
                    size: row["size"].as_u64(),
                })
            })
            .collect();
        let previous = gateway.memory().talks.get(&talk.thread).cloned();
        if let Some((turn, id, true)) = &previous
            && *turn == talk.turn
        {
            gateway.learn(|l| l.prefer(task, id, -0.5));
        }
        let last = previous
            .as_ref()
            .filter(|(turn, ..)| *turn != talk.turn)
            .map(|(_, id, _)| id.as_str());
        let answer = data["max_tokens"].as_u64().unwrap_or(1024).min(4096);
        let mut choices =
            gateway
                .memory()
                .learned
                .rank(task, learn::tokens(&data), answer, last, &candidates);
        choices.truncate(3);
        choices
    } else {
        if !rows.iter().any(|row| row["id"] == asked) {
            return Err((StatusCode::NOT_FOUND, "Unknown local model"));
        }
        gateway.learn(|l| l.prefer(task, &asked, 0.2));
        vec![learn::Choice {
            id: asked.clone(),
            reason: "requested",
            seconds: 0.,
        }]
    };
    let streaming = data["stream"] == true;
    for choice in choices {
        let Some(row) = rows.iter().find(|row| row["id"] == choice.id) else {
            continue;
        };
        let (mut reply, mut meter) = match forward(&gateway, row, task, &data).await {
            Ok(parts) => parts,
            Err(_) => {
                gateway.memory().rows = None;
                gateway.learn(|l| l.tally(task, &choice.id).failed += 1.);
                continue;
            }
        };
        {
            let mut memory = gateway.memory();
            if memory.talks.len() >= 512 {
                memory.talks.clear();
            }
            memory.talks.insert(
                talk.thread.clone(),
                (talk.turn.clone(), choice.id.clone(), automatic),
            );
            if row["loaded"] == false {
                memory.rows = None;
            }
        }
        let _ = save(
            "last",
            &json!({"task":task,"model":choice.id,"reason":choice.reason}),
        );
        let named = [
            ("x-kiln-model", choice.id),
            ("x-kiln-reason", choice.reason.into()),
            ("x-kiln-passages", passages.to_string()),
        ];
        if !streaming {
            let mut bytes = vec![];
            if (&mut reply)
                .take(LIMIT + 1)
                .read_to_end(&mut bytes)
                .await
                .is_err()
                || bytes.len() as u64 > LIMIT
            {
                return Err((StatusCode::BAD_GATEWAY, "The model stopped answering"));
            }
            if meter.input < 256 {
                meter.first = Some(Instant::now());
            }
            meter.finish();
            return Ok((named, [("content-type", "application/json")], bytes).into_response());
        }
        let stream = futures_util::stream::unfold(
            (ReaderStream::new(reply), meter),
            |(mut stream, mut meter)| async move {
                match stream.next().await {
                    Some(Ok(bytes)) => {
                        meter.observe(&bytes);
                        Some((Ok(bytes), (stream, meter)))
                    }
                    Some(Err(error)) => Some((Err(error), (stream, meter))),
                    None => {
                        meter.finish();
                        None
                    }
                }
            },
        );
        return Ok((
            named,
            [("content-type", "text/event-stream")],
            Body::from_stream(stream),
        )
            .into_response());
    }
    Err((StatusCode::BAD_GATEWAY, "No local model could answer"))
}

async fn models(State(gateway): State<Shared>, headers: HeaderMap) -> Result<Response, Failure> {
    gateway.admit(&headers)?;
    let rows = gateway.rows().await.unwrap_or_default();
    let data: Vec<_> = std::iter::once(json!(AUTO))
        .chain((!knowledge::empty()).then(|| json!(KNOWLEDGE)))
        .chain(rows.iter().map(|row| row["id"].clone()))
        .map(|id| json!({"id":id,"object":"model","owned_by":"kiln"}))
        .collect();
    Ok((
        [("content-type", "application/json")],
        json!({"object":"list","data":data}).to_string(),
    )
        .into_response())
}

async fn serve() -> Result<()> {
    let gateway = Arc::new(Gateway::open()?);
    let listener = TcpListener::bind(("127.0.0.1", gateway.settings.port)).await?;
    let app = Router::new()
        .route("/v1/models", get(models))
        .route("/v1/chat/completions", post(complete))
        .route("/v1/embeddings", post(abilities::embeddings))
        .route("/v1/audio/transcriptions", post(abilities::transcriptions))
        .route("/v1/audio/speech", post(abilities::speech))
        .route("/kiln/feedback", post(feedback))
        .layer(DefaultBodyLimit::max(LIMIT as usize))
        .with_state(gateway.clone());
    let mut stop = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;
    let server = axum::serve(listener, app).with_graceful_shutdown(async move {
        stop.recv().await;
    });
    tokio::select! {
        result = server => result?,
        () = gateway.abilities.rest() => (),
    }
    Ok(())
}

#[derive(Deserialize, Serialize, Default)]
#[serde(default, deny_unknown_fields)]
struct Feedback {
    operation: String,
    task: String,
    model: String,
}

impl Feedback {
    fn check(&self) -> Result<()> {
        ensure!(
            self.operation == "forget"
                || matches!(self.operation.as_str(), "prefer" | "avoid")
                    && learn::TASKS.contains(&self.task.as_str())
                    && runtime::local_name(&self.model),
            "Choose a task and a model"
        );
        Ok(())
    }

    fn apply(&self, learned: &mut Learned) {
        match self.operation.as_str() {
            "forget" => *learned = Learned::default(),
            "prefer" => learned.prefer(&self.task, &self.model, 5.),
            _ => learned.prefer(&self.task, &self.model, -5.),
        }
    }
}

async fn feedback(
    State(gateway): State<Shared>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<StatusCode, Failure> {
    gateway.admit(&headers)?;
    let feedback = serde_json::from_slice::<Feedback>(&body)
        .ok()
        .filter(|f| f.check().is_ok())
        .ok_or((StatusCode::BAD_REQUEST, "Choose a task and a model"))?;
    if feedback.operation == "forget" {
        gateway.memory().talks.clear();
    }
    gateway.learn(|learned| feedback.apply(learned));
    Ok(StatusCode::NO_CONTENT)
}

async fn teach(feedback: Feedback) -> Result<()> {
    feedback.check()?;
    let key = fs::read_to_string(root()?.join("key")).context("Turn the gateway on first")?;
    let port = load::<Settings>("settings")?.port;
    let sent = reqwest::Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(10))
        .build()?
        .post(format!("http://127.0.0.1:{port}/kiln/feedback"))
        .bearer_auth(key)
        .json(&feedback)
        .send()
        .await;
    match sent {
        Ok(reply) => ensure!(
            reply.status().is_success(),
            "The gateway refused the feedback"
        ),
        Err(error) if error.is_connect() => {
            let mut learned: Learned = load("learned")?;
            feedback.apply(&mut learned);
            save("learned", &learned)?;
        }
        Err(error) => return Err(error.into()),
    }
    println!("{}", json!({"stage":"done"}));
    Ok(())
}

pub async fn run(operation: &str, data: &str) -> Result<()> {
    match operation {
        "serve" => serve().await?,
        "voice" => voice::say(&serde_json::from_reader(std::io::stdin())?)?,
        "status" => println!("{}", status()?),
        "key" => println!(
            "{}",
            fs::read_to_string(root()?.join("key")).context("Turn the gateway on first")?
        ),
        "learned" => println!("{}", json!(load::<Learned>("learned")?)),
        _ => {
            let mut feedback: Feedback = serde_json::from_str(data)?;
            feedback.operation = operation.into();
            teach(feedback).await?;
        }
    }
    Ok(())
}
