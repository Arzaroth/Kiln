use super::*;
use crate::resident::Resident;

pub(super) const NAME: &str = "route";
const SPACE: u64 = 2600;

fn jeff(folder: &Path, socket: &Path) -> Command {
    let mut command = Command::new(folder.join("bin/.venv/bin/python"));
    command
        .current_dir(folder)
        .env("JEFF_CHECKPOINT", folder.join("base"))
        .env("JEFF_ADAPTERS", folder.join("adapters"))
        .env("TRITON_CACHE_DIR", folder.join("cache"))
        .env("HF_HUB_OFFLINE", "1")
        .args(["-I", "-m", "uvicorn", "jeff.server:app", "--uds"])
        .arg(socket);
    command
}

pub(super) fn playing() -> bool {
    config().is_ok_and(|dir| dir.join("paused.json").exists())
}

pub(super) struct Router(Resident);

impl Default for Router {
    fn default() -> Self {
        Self(Resident::new(jeff))
    }
}

impl Router {
    pub(super) async fn decide(&self, folder: PathBuf, data: &Value) -> Result<Value> {
        ensure!(!playing(), "Gaming mode is on");
        let (status, reply) = self
            .0
            .ask(folder, |client| {
                Ok(client.post("http://kiln/v1/systemone").json(data))
            })
            .await?;
        ensure!(status.is_success(), "The tool router refused the request");
        Ok(serde_json::from_slice(&reply)?)
    }

    pub(super) async fn rest(&self) {
        self.0
            .rest(|| playing() || abilities::installed(NAME).is_err())
            .await
    }
}

pub(super) async fn check() -> Result<()> {
    let card = gpu().await;
    ensure!(!card["id"].is_null(), "The tool router needs an NVIDIA GPU");
    ensure!(
        !playing() && card["free"].as_u64().is_some_and(|free| free >= SPACE),
        "Free 2.6 GB of GPU memory first. Kiln tries the router once"
    );
    Ok(())
}

pub(super) async fn checkout(asset: &Asset, dest: &Path) -> Result<()> {
    let (url, _, commit) = asset;
    fs::create_dir(dest)?;
    wire::progress("verify", 0, 0);
    let mut head = String::new();
    for args in [
        &["init", "-q"][..],
        &["fetch", "-q", "--depth", "1", url, commit],
        &["checkout", "-q", "--detach", "FETCH_HEAD"],
        &["rev-parse", "HEAD"],
    ] {
        let mut git = Command::new("git");
        git.current_dir(dest)
            .env("GIT_TERMINAL_PROMPT", "0")
            .args(["-c", "core.hooksPath=/dev/null"])
            .args(args);
        head = output(&mut git, &[], 600).await.context("Check git")?;
    }
    ensure!(head.trim() == commit, "The router source changed");
    output(
        Command::new("uv")
            .current_dir(dest)
            .env_remove("UV_PROJECT_ENVIRONMENT")
            .args(["sync", "--frozen", "--no-editable", "--compile-bytecode"])
            .args(["--no-default-groups", "--extra", "lora", "--extra", "cuda"]),
        &[],
        3600,
    )
    .await
    .context("Check uv 0.12.19 or later and the Python dependencies")?;
    Ok(())
}

pub(super) async fn prove(folder: &Path) -> Result<()> {
    wire::progress("load", 0, 0);
    let question = json!({"type":"choice","criteria":{"search":"Search the web","none":"No tool"}});
    Router::default()
        .decide(
            folder.into(),
            &json!({"model":"ajax-router","state":"User: hello","questions":{"tool":question}}),
        )
        .await
        .context("The tool router did not answer. Check free GPU memory")?;
    Ok(())
}
