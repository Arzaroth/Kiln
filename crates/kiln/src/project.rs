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

const LEGACY: Frontend = Frontend {
    payload: "omarchy/arzaroth.local-models",
    artifact: "arzaroth.local-models",
    ..OMARCHY
};

pub const KILN: Project = Project {
    binaries: &["kiln"],
    repo: "Arzaroth/Kiln",
    repo_env: "KILN_REPO",
    version: env!("CARGO_PKG_VERSION"),
    frontends: &[],
    aliases: &[],
    legacy: &[],
    targets: selvedge::SHORT_TARGETS,
    msi_marker_key: None,
};

enum UpdateTarget {
    Managed(Project),
    External(String),
}

fn update_target() -> Result<UpdateTarget> {
    if let Some(owner) = update::owner(&KILN)? {
        return Ok(UpdateTarget::External(owner.advice(&KILN)));
    }
    let mut project = KILN;
    for widget in [&OMARCHY, &LEGACY] {
        let Some(dir) = widget.dest_dir() else {
            continue;
        };
        if !dir.is_symlink() && !dir.try_exists()? {
            continue;
        }
        if !project.frontends.is_empty() {
            return Ok(UpdateTarget::External(
                "Both Kiln plugin directories exist. Keep only the widget you use.".into(),
            ));
        }
        let marker = dir.join(".kiln-install");
        let git = dir.join(".git");
        if dir.is_symlink()
            || !dir.is_dir()
            || git.is_symlink()
            || git.try_exists()?
            || marker.is_symlink()
            || !marker.is_file()
        {
            return Ok(UpdateTarget::External(
                "Widget managed separately. Migrate the widget with its original installer.".into(),
            ));
        }
        project.frontends = std::slice::from_ref(widget);
    }
    Ok(UpdateTarget::Managed(project))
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
    let owner = match update_target() {
        Ok(UpdateTarget::Managed(_)) => None,
        Ok(UpdateTarget::External(message)) => Some(message),
        Err(error) => Some(format!("Cannot verify update ownership ({error}).")),
    };
    Ok(json!({
        "current": KILN.version,
        "latest": latest,
        "available": available,
        "owner": owner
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
    let project = match update_target()? {
        UpdateTarget::Managed(project) => project,
        UpdateTarget::External(message) => anyhow::bail!("{message}"),
    };
    let exe = std::env::current_exe()?;
    let installed = !project.frontends.is_empty();
    let result = update::apply(&project, &state::update_cache_file(&KILN))?;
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
