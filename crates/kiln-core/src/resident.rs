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
        tokio::select! {
            biased;
            () = self.pause() => {
                if let Ok(mut slot) = self.slot.try_lock() {
                    *slot = None;
                }
                anyhow::bail!("The local model is paused")
            }
            reply = self.answer(folder, request) => reply,
        }
    }

    async fn pause(&self) {
        while !(self.unwanted)() {
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
    }

    async fn answer(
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
        let mut process = Process::start(self.build, folder).await?;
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
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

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

    static STALLED: AtomicBool = AtomicBool::new(false);
    static GAMING: AtomicBool = AtomicBool::new(false);

    fn stalling(_: &Path, socket: &Path) -> Command {
        let listener = tokio::net::UnixListener::bind(socket).unwrap();
        tokio::spawn(async move {
            while let Ok((mut stream, _)) = listener.accept().await {
                tokio::spawn(async move {
                    let mut bytes = [0; 1024];
                    while let Ok(count @ 1..) = stream.read(&mut bytes).await {
                        if !bytes[..count].starts_with(b"GET /health") {
                            STALLED.store(true, SeqCst);
                            std::future::pending::<()>().await;
                        }
                        let reply = b"HTTP/1.1 200 OK\r\ncontent-length: 0\r\n\r\n";
                        stream.write_all(reply).await.unwrap();
                    }
                });
            }
        });
        let mut command = Command::new("sleep");
        command.arg("30");
        command
    }

    #[tokio::test]
    async fn a_pause_ends_a_stalled_request() {
        let resident = Resident::new(stalling, || GAMING.load(SeqCst));
        let ask = || resident.ask("/".into(), |client| Ok(client.get("http://kiln/")));
        let pause = async {
            while !STALLED.load(SeqCst) {
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
            GAMING.store(true, SeqCst);
            ask().await
        };
        let asked = async { tokio::join!(ask(), pause) };
        let (stalled, late) = tokio::time::timeout(Duration::from_secs(5), asked)
            .await
            .unwrap();
        assert!(stalled.is_err() && late.is_err());
        assert!(resident.slot.lock().await.is_none());
    }
}
