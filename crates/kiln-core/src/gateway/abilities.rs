use super::{Failure, Shared};
use crate::{stack::output, studio::installed};
use anyhow::{Context, Result, ensure};
use axum::{
    body::Bytes,
    extract::{Multipart, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};
use tokio::{
    process::{Child, Command},
    sync::{Mutex, Semaphore},
    time::Instant,
};

const IDLE: Duration = Duration::from_secs(600);
const VOICES: [&str; 10] = [
    "alloy", "ash", "ballad", "coral", "echo", "fable", "nova", "onyx", "sage", "shimmer",
];
const TONGUES: [(&str, whatlang::Lang); 30] = {
    use whatlang::Lang::*;
    [
        ("en", Eng),
        ("ko", Kor),
        ("ja", Jpn),
        ("ar", Ara),
        ("bg", Bul),
        ("cs", Ces),
        ("da", Dan),
        ("de", Deu),
        ("el", Ell),
        ("es", Spa),
        ("et", Est),
        ("fi", Fin),
        ("fr", Fra),
        ("hi", Hin),
        ("hr", Hrv),
        ("hu", Hun),
        ("id", Ind),
        ("it", Ita),
        ("lt", Lit),
        ("lv", Lav),
        ("nl", Nld),
        ("pl", Pol),
        ("pt", Por),
        ("ro", Ron),
        ("ru", Rus),
        ("sk", Slk),
        ("sl", Slv),
        ("sv", Swe),
        ("tr", Tur),
        ("uk", Ukr),
    ]
};

struct Embedder {
    child: Child,
    client: reqwest::Client,
    folder: PathBuf,
    used: Instant,
    _dir: tempfile::TempDir,
}

impl Embedder {
    async fn start(folder: PathBuf) -> Result<Self> {
        let dir = tempfile::tempdir()?;
        let socket = dir.path().join("api.sock");
        let child = Command::new(folder.join("bin/llama-server"))
            .arg("-m")
            .arg(folder.join("model.gguf"))
            .args(["--embedding", "-c", "4096", "-np", "2"])
            .args(["-b", "2048", "-ub", "2048", "--host"])
            .arg(&socket)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .spawn()?;
        let client = reqwest::Client::builder()
            .no_proxy()
            .timeout(Duration::from_secs(600))
            .unix_socket(socket)
            .build()?;
        let mut embedder = Self {
            child,
            client,
            folder,
            used: Instant::now(),
            _dir: dir,
        };
        for _ in 0..600 {
            ensure!(embedder.running(), "The embedding model stopped");
            let health = embedder.client.get("http://kiln/health").send().await;
            if health.is_ok_and(|reply| reply.status().is_success()) {
                return Ok(embedder);
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        anyhow::bail!("The embedding model did not start")
    }

    async fn ask(&mut self, body: &Value) -> Result<(StatusCode, Value)> {
        let reply = self
            .client
            .post("http://kiln/v1/embeddings")
            .json(body)
            .send()
            .await?;
        self.used = Instant::now();
        Ok((reply.status(), reply.json().await?))
    }

    fn running(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }
}

pub(super) struct Abilities {
    embedder: Mutex<Option<Embedder>>,
    jobs: Semaphore,
}

impl Default for Abilities {
    fn default() -> Self {
        Self {
            embedder: Mutex::default(),
            jobs: Semaphore::new(2),
        }
    }
}

impl Abilities {
    pub(super) async fn embed(&self, body: &Value) -> Result<(StatusCode, Value)> {
        let folder = installed("search")?;
        let mut slot = self.embedder.lock().await;
        if let Some(embedder) = slot.as_mut()
            && embedder.folder == folder
            && embedder.running()
            && let Ok(reply) = embedder.ask(body).await
        {
            return Ok(reply);
        }
        *slot = None;
        let mut embedder = Embedder::start(folder).await?;
        let reply = embedder.ask(body).await?;
        *slot = Some(embedder);
        Ok(reply)
    }

    pub(super) async fn rest(&self) {
        loop {
            tokio::time::sleep(Duration::from_secs(60)).await;
            let mut slot = self.embedder.lock().await;
            if slot.as_ref().is_some_and(|e| e.used.elapsed() > IDLE) {
                *slot = None;
            }
        }
    }
}

fn threads() -> String {
    let count = std::thread::available_parallelism().map_or(4, |n| n.get());
    (count / 2).clamp(1, 8).to_string()
}

fn absent(name: &str) -> Option<Failure> {
    installed(name).is_err().then_some((
        StatusCode::NOT_FOUND,
        "Turn this ability on in Launcher first",
    ))
}

pub(super) async fn embeddings(
    State(gateway): State<Shared>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, Failure> {
    gateway.admit(&headers)?;
    let data: Value = serde_json::from_slice(&body)
        .ok()
        .filter(|data: &Value| data["input"].is_string() || data["input"].is_array())
        .ok_or((StatusCode::BAD_REQUEST, "Expected an embeddings request"))?;
    if let Some(failure) = absent("search") {
        return Err(failure);
    }
    let mut ask = json!({"input":data["input"],"model":"kiln/search"});
    if data["encoding_format"] == "base64" {
        ask["encoding_format"] = json!("base64");
    }
    let (status, mut reply) = gateway
        .abilities
        .embed(&ask)
        .await
        .map_err(|_| (StatusCode::BAD_GATEWAY, "The embedding model failed"))?;
    if !status.is_success() {
        return Err((
            StatusCode::BAD_REQUEST,
            "The embedding model refused this input. Send shorter passages.",
        ));
    }
    reply["model"] = json!("kiln/search");
    Ok(([("content-type", "application/json")], reply.to_string()).into_response())
}

async fn convert(input: &Path, dest: &Path, options: &[&str]) -> Result<()> {
    output(
        Command::new("ffmpeg")
            .args(["-nostdin", "-v", "error", "-y"])
            .args(["-protocol_whitelist", "file", "-format_whitelist"])
            .arg("wav,mp3,ogg,flac,aac,matroska,webm,mov,mp4,m4a,3gp,3g2,mj2")
            .arg("-i")
            .arg(input)
            .args(options)
            .arg(dest),
        &[],
        600,
    )
    .await?;
    Ok(())
}

#[derive(Default)]
struct Recording {
    audio: Bytes,
    language: String,
    prompt: String,
    format: String,
}

impl Recording {
    async fn read(mut form: Multipart) -> Option<Self> {
        let mut recording = Self::default();
        while let Some(field) = form.next_field().await.ok()? {
            match field.name().unwrap_or_default().to_owned().as_str() {
                "file" => recording.audio = field.bytes().await.ok()?,
                "language" => recording.language = field.text().await.ok()?,
                "prompt" => recording.prompt = field.text().await.ok()?,
                "response_format" => recording.format = field.text().await.ok()?,
                _ => (),
            }
        }
        if recording.language.is_empty() {
            recording.language = "auto".into();
        }
        let known = recording.language.len() <= 4
            && recording.language.bytes().all(|c| c.is_ascii_lowercase())
            && matches!(
                recording.format.as_str(),
                "" | "json" | "text" | "srt" | "vtt" | "verbose_json"
            );
        (known && !recording.audio.is_empty()).then_some(recording)
    }

    async fn transcribe(&self) -> Result<(&'static str, String)> {
        let folder = installed("listen")?;
        let work = tempfile::tempdir()?;
        let raw = work.path().join("recording");
        fs::write(&raw, &self.audio)?;
        let wav = work.path().join("recording.wav");
        let ready = convert(&raw, &wav, &["-vn", "-ac", "1", "-ar", "16000"]).await;
        let out = work.path().join("text");
        let mut command = Command::new(folder.join("bin/whisper-cli"));
        command
            .arg("-m")
            .arg(folder.join("model.bin"))
            .arg("-f")
            .arg(if ready.is_ok() { &wav } else { &raw })
            .args(["-l", &self.language, "-t", &threads(), "-np"])
            .args(["-oj", "-osrt", "-ovtt", "-of"])
            .arg(&out);
        if !self.prompt.is_empty() {
            command.args(["--prompt", &self.prompt]);
        }
        output(&mut command, &[], 3600).await?;
        if matches!(self.format.as_str(), "srt" | "vtt") {
            let text = fs::read_to_string(out.with_extension(&self.format))?;
            return Ok(("text/plain; charset=utf-8", text));
        }
        let data: Value = serde_json::from_slice(&fs::read(out.with_extension("json"))?)?;
        let rows = data["transcription"]
            .as_array()
            .context("Missing transcription")?;
        let text: String = rows.iter().filter_map(|row| row["text"].as_str()).collect();
        let text = text.trim();
        if self.format == "text" {
            return Ok(("text/plain; charset=utf-8", format!("{text}\n")));
        }
        let mut reply = json!({"text":text});
        if self.format == "verbose_json" {
            let seconds =
                |row: &Value, edge: &str| row["offsets"][edge].as_f64().unwrap_or(0.) / 1000.;
            reply["task"] = json!("transcribe");
            reply["language"] = data["result"]["language"].clone();
            reply["duration"] = json!(rows.last().map_or(0., |row| seconds(row, "to")));
            reply["segments"] = rows
                .iter()
                .enumerate()
                .map(|(id, row)| {
                    json!({"id":id,"start":seconds(row, "from"),"end":seconds(row, "to"),"text":row["text"]})
                })
                .collect();
        }
        Ok(("application/json", reply.to_string()))
    }
}

pub(super) async fn transcriptions(
    State(gateway): State<Shared>,
    headers: HeaderMap,
    form: Multipart,
) -> Result<Response, Failure> {
    gateway.admit(&headers)?;
    if let Some(failure) = absent("listen") {
        return Err(failure);
    }
    let recording = Recording::read(form).await.ok_or((
        StatusCode::BAD_REQUEST,
        "Expected a recording to transcribe",
    ))?;
    let _job = gateway.abilities.jobs.acquire().await;
    let (kind, text) = recording.transcribe().await.map_err(|_| {
        (
            StatusCode::BAD_REQUEST,
            "Could not read this recording. Install ffmpeg for more formats.",
        )
    })?;
    Ok(([("content-type", kind)], text).into_response())
}

fn tongue(text: &str, locale: &str) -> &'static str {
    let allowed = TONGUES.iter().map(|(_, lang)| *lang).collect();
    let guess = whatlang::Detector::with_allowlist(allowed).detect(text);
    let local = TONGUES.iter().find(|(code, _)| locale.starts_with(code));
    guess
        .filter(|info| info.is_reliable() || local.is_none() || text.chars().count() >= 24)
        .and_then(|info| TONGUES.iter().find(|(_, lang)| *lang == info.lang()))
        .or(local)
        .map_or("en", |(code, _)| code)
}

#[derive(Deserialize)]
struct Speech {
    input: String,
    #[serde(default)]
    voice: Value,
    #[serde(default)]
    language: String,
    response_format: Option<String>,
    speed: Option<f64>,
}

impl Speech {
    fn read(body: &[u8]) -> Option<Self> {
        let speech: Self = serde_json::from_slice(body).ok()?;
        let fine = !speech.input.trim().is_empty()
            && speech.input.len() <= 32768
            && !speech.input.contains('\0')
            && speech.speed.is_none_or(|s| (0.25..=4.).contains(&s))
            && (speech.language.is_empty()
                || TONGUES.iter().any(|(code, _)| *code == speech.language))
            && speech
                .response_format
                .as_deref()
                .is_none_or(|f| ["mp3", "wav", "opus", "aac", "flac", "pcm"].contains(&f));
        fine.then_some(speech)
    }

    async fn synthesize(&self) -> Result<(&'static str, Vec<u8>)> {
        let folder = installed("speak")?;
        let voice = folder.join("voice");
        let work = tempfile::tempdir()?;
        let wav = work.path().join("speech.wav");
        let locale = std::env::var("LANG").unwrap_or_default();
        let language = if self.language.is_empty() {
            tongue(&self.input, &locale)
        } else {
            &self.language
        };
        let name = self.voice.as_str().unwrap_or_default();
        let sid = VOICES.iter().position(|v| *v == name).unwrap_or(0);
        let mut command = Command::new(folder.join("bin/bin/sherpa-onnx-offline-tts"));
        for (flag, file) in [
            ("duration-predictor", "duration_predictor.int8.onnx"),
            ("text-encoder", "text_encoder.int8.onnx"),
            ("vector-estimator", "vector_estimator.int8.onnx"),
            ("vocoder", "vocoder.int8.onnx"),
            ("tts-json", "tts.json"),
            ("unicode-indexer", "unicode_indexer.bin"),
            ("voice-style", "voice.bin"),
        ] {
            command.arg(format!(
                "--supertonic-{flag}={}",
                voice.join(file).display()
            ));
        }
        command
            .arg(format!("--lang={language}"))
            .arg(format!("--sid={sid}"))
            .arg(format!("--speed={}", self.speed.unwrap_or(1.)))
            .arg(format!("--num-threads={}", threads()))
            .arg("--num-steps=8")
            .arg(format!("--output-filename={}", wav.display()))
            .arg(format!(" {}", self.input));
        output(&mut command, &[], 1800).await?;
        let format = self.response_format.as_deref();
        let (kind, options): (_, &[&str]) = match format.unwrap_or("mp3") {
            "wav" => return Ok(("audio/wav", fs::read(wav)?)),
            "opus" => ("audio/ogg", &["-f", "ogg", "-c:a", "libopus"]),
            "aac" => ("audio/aac", &["-f", "adts"]),
            "flac" => ("audio/flac", &["-f", "flac"]),
            "pcm" => ("audio/pcm", &["-f", "s16le", "-ac", "1", "-ar", "24000"]),
            _ => ("audio/mpeg", &["-f", "mp3"]),
        };
        let encoded = work.path().join("encoded");
        match convert(&wav, &encoded, options).await {
            Ok(()) => Ok((kind, fs::read(encoded)?)),
            Err(_) if format.is_none() => Ok(("audio/wav", fs::read(wav)?)),
            Err(error) => Err(error),
        }
    }
}

pub(super) async fn speech(
    State(gateway): State<Shared>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, Failure> {
    gateway.admit(&headers)?;
    if let Some(failure) = absent("speak") {
        return Err(failure);
    }
    let speech =
        Speech::read(&body).ok_or((StatusCode::BAD_REQUEST, "Expected text to read aloud"))?;
    let _job = gateway.abilities.jobs.acquire().await;
    let (kind, audio) = speech.synthesize().await.map_err(|_| {
        (
            StatusCode::BAD_GATEWAY,
            "Speech failed. Install ffmpeg for formats other than wav.",
        )
    })?;
    Ok(([("content-type", kind)], audio).into_response())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_the_language_of_the_text() {
        for (text, locale, code) in [
            (
                "Bonjour, ton assistant local fonctionne sans connexion.",
                "en_US.UTF-8",
                "fr",
            ),
            (
                "Kiln keeps every conversation on this computer.",
                "fr_FR.UTF-8",
                "en",
            ),
            ("Добрый день, как ваши дела?", "C", "ru"),
            ("Ok", "fr_FR.UTF-8", "fr"),
            ("12", "C", "en"),
        ] {
            assert_eq!(tongue(text, locale), code, "{text}");
        }
    }

    #[test]
    fn refuses_unusable_speech_requests() {
        for body in [
            r#"{"input":" "}"#,
            r#"{"input":"a","speed":9}"#,
            r#"{"input":"a","language":"xx"}"#,
            r#"{"input":"a","response_format":"exe"}"#,
            r#"{}"#,
        ] {
            assert!(Speech::read(body.as_bytes()).is_none(), "{body}");
        }
    }
}
