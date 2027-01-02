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
    async fn start(resident: &Resident, folder: PathBuf) -> Result<Self> {
        let dir = tempfile::tempdir()?;
        let socket = dir.path().join("api.sock");
        let child = (resident.build)(&folder, &socket)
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
            ensure!(!(resident.unwanted)(), "The local model is paused");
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
    unwanted: fn() -> bool,
    slot: Mutex<Option<Process>>,
}

impl Resident {
    pub(crate) fn new(build: fn(&Path, &Path) -> Command, unwanted: fn() -> bool) -> Self {
        Self {
            build,
            unwanted,
            slot: Mutex::default(),
        }
    }

    pub(crate) async fn ask(
        &self,
        folder: PathBuf,
        request: impl Fn(&Client) -> Result<RequestBuilder>,
    ) -> Result<(StatusCode, Vec<u8>)> {
        let mut slot = self.slot.lock().await;
        ensure!(!(self.unwanted)(), "The local model is paused");
        if let Some(process) = slot.as_mut()
            && process.folder == folder
            && process.running()
            && let Ok(reply) = process.ask(&request).await
        {
            return Ok(reply);
        }
        *slot = None;
        let mut process = Process::start(self, folder).await?;
        let reply = process.ask(&request).await?;
        *slot = Some(process);
        Ok(reply)
    }

    pub(crate) async fn rest(&self) {
        loop {
            tokio::time::sleep(Duration::from_secs(5)).await;
            let mut slot = self.slot.lock().await;
            if slot
                .as_ref()
                .is_some_and(|process| process.used.elapsed() > IDLE || (self.unwanted)())
            {
                *slot = None;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst};

    static PAUSED: AtomicBool = AtomicBool::new(false);
    static STARTS: AtomicUsize = AtomicUsize::new(0);

    fn silent(_: &Path, _: &Path) -> Command {
        STARTS.fetch_add(1, SeqCst);
        let mut command = Command::new("sleep");
        command.arg("30");
        command
    }

    #[tokio::test]
    async fn a_pause_rejects_starting_and_queued_requests() {
        let resident = Resident::new(silent, || PAUSED.load(SeqCst));
        let ask = || resident.ask("/".into(), |client| Ok(client.get("http://kiln/")));
        let pause = async {
            tokio::time::sleep(Duration::from_millis(300)).await;
            PAUSED.store(true, SeqCst);
        };
        let asked = async { tokio::join!(ask(), ask(), pause) };
        let (first, second, ()) = tokio::time::timeout(Duration::from_secs(5), asked)
            .await
            .unwrap();
        assert!(first.is_err() && second.is_err());
        assert_eq!(STARTS.load(SeqCst), 1);
        assert!(resident.slot.lock().await.is_none());
    }
}
