use anyhow::{Result, ensure};
use selvedge::{Frontend, Project, Restart, VersionSource, state, update};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{fs, path::Path, process::Command};

const OMARCHY: Frontend = Frontend {
    id: "omarchy",
    label: "Kiln bar widget",
    payload: "omarchy/arzaroth.kiln",
    artifact: "arzaroth.kiln",
    version_source: VersionSource::ManifestVersion,
    gsettings_schemas: false,
    compiled: false,
    restart: Restart::Cheap("omarchy-shell shell rescanPlugins"),
};

pub const KILN: Project = Project {
    binaries: &["kiln"],
    repo: "Arzaroth/Kiln",
    repo_env: "KILN_REPO",
    version: env!("CARGO_PKG_VERSION"),
    frontends: &[OMARCHY],
    aliases: &[],
    legacy: &[],
    targets: selvedge::SHORT_TARGETS,
    msi_marker_key: None,
};

fn managed_elsewhere() -> Result<Option<String>> {
    if let Some(owner) = update::owner(&KILN)? {
        return Ok(Some(owner.advice(&KILN)));
    }
    if let Some(dir) = OMARCHY.dest_dir() {
        let legacy = dir.with_file_name("arzaroth.local-models");
        if legacy.exists() || legacy.is_symlink() {
            return Ok(Some(
                "Kiln's plugin ID changed. Migrate the widget with its original installer.".into(),
            ));
        }
        let marker = dir.join(".kiln-install");
        if dir.is_symlink()
            || dir.join(".git").exists()
            || dir.join(".git").is_symlink()
            || marker.is_symlink()
            || (dir.exists() && !marker.is_file())
        {
            return Ok(Some(
                "Widget managed separately. Update it through its original installer.".into(),
            ));
        }
    }
    Ok(None)
}

fn checked_status(result: Result<state::UpdateStatus>) -> Result<Option<state::UpdateStatus>> {
    let target = update::arch_target(&KILN)?;
    Ok(match result {
        Ok(status) => Some(status),
        Err(error) if error.to_string() == format!("no release with a {target} asset found") => {
            None
        }
        Err(error) => return Err(error),
    })
}

pub fn status(force: bool) -> Result<Value> {
    let path = state::update_cache_file(&KILN);
    let status = if force {
        checked_status(update::check_cached(&KILN, &path, true))?
    } else {
        state::read_update_status(&path)
    };
    let latest = status.and_then(|s| s.latest);
    let available = latest
        .as_ref()
        .is_some_and(|v| update::version_gt(v, KILN.version));
    Ok(json!({
        "current": KILN.version,
        "latest": latest,
        "available": available,
        "owner": managed_elsewhere()?
    }))
}

fn record_binary(home: &Path, exe: &Path) -> Result<()> {
    let marker = home.join(".local/share/kiln/.kiln-install");
    if exe == home.join(".local/bin/kiln") && marker.is_file() && !marker.is_symlink() {
        let mut hash = Sha256::new();
        std::io::copy(&mut fs::File::open(exe)?, &mut hash)?;
        kiln_core::stack::write(&marker, format!("{:x}\n", hash.finalize()))?;
    }
    Ok(())
}

pub fn apply() -> Result<()> {
    if let Some(message) = managed_elsewhere()? {
        anyhow::bail!("{message}")
    }
    let exe = std::env::current_exe()?;
    let installed = OMARCHY.is_installed();
    let result = update::apply(&KILN, &state::update_cache_file(&KILN))?;
    finish_update(&exe, installed, result, Command::new("omarchy-shell"))
}

fn finish_update(
    exe: &Path,
    installed: bool,
    result: update::Applied,
    mut shell: Command,
) -> Result<()> {
    if result.version != KILN.version
        && let Some(home) = std::env::var_os("HOME")
    {
        record_binary(Path::new(&home), exe)?;
    }
    if needs_rescan(installed, &result)? {
        let rescan = shell.args(["shell", "rescanPlugins"]).status();
        ensure!(
            rescan.is_ok_and(|s| s.success()),
            "Kiln updated. Reload the widget with omarchy-shell shell rescanPlugins."
        );
    }
    println!("Kiln {}", result.version);
    Ok(())
}

fn needs_rescan(installed: bool, result: &update::Applied) -> Result<bool> {
    if !installed || result.version == KILN.version {
        return Ok(false);
    }
    let widget = result.frontends.iter().find(|f| f.id == OMARCHY.id);
    ensure!(
        widget.is_some_and(|w| w.error.is_none() && w.version.as_deref() == Some(&result.version)),
        "CLI updated but the widget did not match. Run the Kiln installer again."
    );
    Ok(true)
}

#[cfg(test)]
mod tests;
