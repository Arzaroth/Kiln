use crate::stack::{Services, output};
use anyhow::{Context, Result};
use serde_json::{Value, json};
use std::{fs, path::PathBuf};
use tokio::process::Command;

const STALLED: f64 = 10.;
const MIB: u64 = 1 << 20;

pub(crate) struct Host {
    pub(crate) proc: PathBuf,
    pub(crate) cgroup: PathBuf,
}

impl Default for Host {
    fn default() -> Self {
        Self {
            proc: "/proc".into(),
            cgroup: "/sys/fs/cgroup".into(),
        }
    }
}

fn mib(meminfo: &str, name: &str) -> Option<u64> {
    meminfo
        .lines()
        .find_map(|line| line.strip_prefix(name)?.strip_prefix(':'))
        .and_then(|rest| rest.split_whitespace().next()?.parse::<u64>().ok())
        .map(|kib| kib / 1024)
}

fn stall(pressure: &str) -> Option<f64> {
    pressure
        .lines()
        .find_map(|line| line.strip_prefix("full avg10="))?
        .split_whitespace()
        .next()?
        .parse()
        .ok()
}

impl Host {
    pub(crate) fn system(&self) -> Result<Value> {
        let info = fs::read_to_string(self.proc.join("meminfo"))?;
        let swap = mib(&info, "SwapTotal").unwrap_or_default();
        Ok(json!({
            "total": mib(&info, "MemTotal").context("Missing system memory")?,
            "available": mib(&info, "MemAvailable").context("Missing system memory")?,
            "swap": swap,
            "swapped": swap.saturating_sub(mib(&info, "SwapFree").unwrap_or(swap)),
            "stall": fs::read_to_string(self.proc.join("pressure/memory")).ok().as_deref().and_then(stall)
        }))
    }

    fn owner(&self, pid: u32, marker: &str) -> Option<String> {
        let text = fs::read_to_string(self.proc.join(pid.to_string()).join("cgroup")).ok()?;
        let path = text.lines().find_map(|line| line.strip_prefix("0::/"))?;
        (path.contains(marker) && !path.split('/').any(|part| part == "..")).then(|| path.into())
    }

    pub(crate) fn video(&self, marker: &str, apps: &str) -> Option<u64> {
        let mut total = None;
        for (pid, mib) in apps.lines().filter_map(|line| line.split_once(',')) {
            let (Ok(pid), Ok(mib)) = (pid.trim().parse(), mib.trim().parse::<u64>()) else {
                continue;
            };
            if self.owner(pid, marker).is_some() {
                total = Some(total.unwrap_or(0) + mib);
            }
        }
        total
    }

    pub(crate) fn group(&self, name: &str, marker: &str, pid: &str, apps: &str) -> Option<Value> {
        let pid: u32 = pid.trim().parse().ok().filter(|n| *n > 0)?;
        let dir = self.cgroup.join(self.owner(pid, marker)?);
        let read = |file: &str| fs::read_to_string(dir.join(file)).ok();
        let bytes = |file: &str| read(file)?.trim().parse::<u64>().ok();
        let limit = dir
            .ancestors()
            .take_while(|folder| *folder != self.cgroup)
            .filter_map(|folder| fs::read_to_string(folder.join("memory.max")).ok())
            .filter_map(|value| value.trim().parse::<u64>().ok())
            .min();
        Some(json!({
            "name": name,
            "used": bytes("memory.current")? / MIB,
            "swapped": bytes("memory.swap.current").unwrap_or_default() / MIB,
            "limit": limit.map(|n| n / MIB),
            "vram": self.video(marker, apps),
            "stall": read("memory.pressure").as_deref().and_then(stall)
        }))
    }
}

pub(crate) fn warnings(system: &Value, engines: &[Value]) -> Vec<Value> {
    let over = |row: &Value| row["stall"].as_f64().is_some_and(|n| n >= STALLED);
    let mut found = vec![];
    for row in engines {
        let used = row["used"].as_u64().unwrap_or_default();
        let capped = row["limit"]
            .as_u64()
            .is_some_and(|limit| used * 10 >= limit * 9);
        let code = if capped {
            "capped"
        } else if over(row) {
            "thrashing"
        } else if row["swapped"].as_u64() >= Some(1024) {
            "swapped"
        } else {
            continue;
        };
        found.push(json!({"code":code,"engine":row["name"],"limit":row["limit"]}));
    }
    if found.is_empty() && over(system) {
        found.push(json!({"code":"pressure"}));
    }
    found
}

async fn video_apps() -> String {
    output(
        Command::new("nvidia-smi").args([
            "--query-compute-apps=pid,used_gpu_memory",
            "--format=csv,noheader,nounits",
        ]),
        &[],
        5,
    )
    .await
    .unwrap_or_default()
}

pub(crate) async fn unit(name: &str, unit: &str, apps: &str) -> Option<Value> {
    let pid = output(
        Command::new("systemctl").args(["--user", "show", "--property=MainPID", "--value", unit]),
        &[],
        5,
    )
    .await
    .unwrap_or_default();
    Host::default().group(name, unit, &pid, apps)
}

pub(crate) async fn held(name: &str) -> Option<u64> {
    let row = unit(name, name, &video_apps().await).await?;
    Some((row["used"].as_u64()? + row["vram"].as_u64().unwrap_or_default()) * MIB)
}

pub(crate) async fn snapshot(managed: Option<(&str, String)>, current: &Services) -> Result<Value> {
    let host = Host::default();
    let system = host.system()?;
    let mut engines = vec![];
    let apps = video_apps().await;
    if let Some((name, id)) = managed {
        engines.extend(unit(name, &id, &apps).await);
    }
    for (name, service) in current {
        if !service.running || !crate::stack::GPU.contains(&name.as_str()) {
            continue;
        }
        let pid = output(
            Command::new("docker").args(["inspect", "--format", "{{.State.Pid}}", &service.id]),
            &[],
            5,
        )
        .await
        .unwrap_or_default();
        engines.extend(host.group(name, &service.id, &pid, &apps));
    }
    let warnings = warnings(&system, &engines);
    Ok(json!({"system":system,"engines":engines,"warnings":warnings}))
}

pub(crate) fn placement(bytes: u64, vram: u64, ram: u64) -> &'static str {
    let size = bytes / MIB;
    if size + size / 20 + 1024 <= vram {
        "gpu"
    } else if size <= vram + ram / 2 {
        "split"
    } else if size + 8192 <= vram + ram {
        "tight"
    } else {
        "disk"
    }
}
