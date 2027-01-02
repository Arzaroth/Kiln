use anyhow::{Result, ensure};
use reqwest::{Client, RequestBuilder, StatusCode};
use std::{
    path::{Path, PathBuf},
    process::Stdio,
    time::{Duration, Instant},
};
use tokio::{
    process::{Child, Command},
    sync::Mutex,
};

const IDLE: Duration = Duration::from_secs(600);

struct Process {
    child: Child,
    client: Client,
    folder: PathBuf,
    used: Instant,
    _dir: tempfile::TempDir,
}

impl Process {
    async fn start(build: fn(&Path, &Path) -> Command, folder: PathBuf) -> Result<Self> {
        let dir = tempfile::tempdir()?;
        let socket = dir.path().join("api.sock");
        let child = build(&folder, &socket)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .spawn()?;
        let client = Client::builder()
            .no_proxy()
            .timeout(Duration::from_secs(3600))
            .unix_socket(socket)
            .build()?;
        let mut process = Self {
            child,
            client,
            folder,
            used: Instant::now(),
            _dir: dir,
        };
        for _ in 0..600 {
            ensure!(process.running(), "The local model stopped");
            let health = process.client.get("http://kiln/health").send().await;
            if health.is_ok_and(|reply| reply.status().is_success()) {
                return Ok(process);
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        anyhow::bail!("The local model did not start")
    }

    async fn ask(
        &mut self,
        request: &impl Fn(&Client) -> Result<RequestBuilder>,
    ) -> Result<(StatusCode, Vec<u8>)> {
        let reply = request(&self.client)?.send().await?;
        self.used = Instant::now();
        Ok((reply.status(), reply.bytes().await?.into()))
    }

    fn running(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }
}

pub(crate) struct Resident {
    build: fn(&Path, &Path) -> Command,
    slot: Mutex<Option<Process>>,
}

impl Resident {
    pub(crate) fn new(build: fn(&Path, &Path) -> Command) -> Self {
        Self {
            build,
            slot: Mutex::default(),
        }
    }

    pub(crate) async fn ask(
        &self,
        folder: PathBuf,
        request: impl Fn(&Client) -> Result<RequestBuilder>,
    ) -> Result<(StatusCode, Vec<u8>)> {
        let mut slot = self.slot.lock().await;
        if let Some(process) = slot.as_mut()
            && process.folder == folder
            && process.running()
            && let Ok(reply) = process.ask(&request).await
        {
            return Ok(reply);
        }
        *slot = None;
        let mut process = Process::start(self.build, folder).await?;
        let reply = process.ask(&request).await?;
        *slot = Some(process);
        Ok(reply)
    }

    pub(crate) async fn rest(&self, unwanted: fn() -> bool) {
        loop {
            tokio::time::sleep(Duration::from_secs(5)).await;
            let mut slot = self.slot.lock().await;
            if slot
                .as_ref()
                .is_some_and(|process| process.used.elapsed() > IDLE || unwanted())
            {
                *slot = None;
            }
        }
    }
}
