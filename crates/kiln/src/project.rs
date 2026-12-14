use anyhow::{Result, ensure};
use selvedge::{Frontend, Project, Restart, VersionSource, state, update};
use serde_json::{Value, json};
use std::process::Command;

const OMARCHY: Frontend = Frontend {
    id: "omarchy",
    label: "Kiln bar widget",
    payload: "omarchy/arzaroth.local-models",
    artifact: "arzaroth.local-models",
    version_source: VersionSource::ManifestVersion,
    gsettings_schemas: false,
    compiled: false,
    restart: Restart::Cheap("omarchy-shell -q shell rescanPlugins"),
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
    if let Some(dir) = OMARCHY.dest_dir()
        && (dir.is_symlink()
            || dir.join(".git").exists()
            || (dir.exists() && !dir.join(".kiln-install").is_file()))
    {
        return Ok(Some(
            "Widget managed separately. Update it through its original installer.".into(),
        ));
    }
    Ok(None)
}

pub fn status(force: bool) -> Result<Value> {
    let path = state::update_cache_file(&KILN);
    let status = if force {
        let target = update::arch_target(&KILN)?;
        match update::check_cached(&KILN, &path, true) {
            Ok(status) => Some(status),
            Err(error)
                if error.to_string() == format!("no release with a {target} asset found") =>
            {
                None
            }
            Err(error) => return Err(error),
        }
    } else {
        state::read_update_status(&path)
    };
    let latest = status.and_then(|s| s.latest);
    let available = latest
        .as_ref()
        .is_some_and(|v| update::version_gt(v, KILN.version));
    Ok(
        json!({"current":KILN.version,"latest":latest,"available":available,"owner":managed_elsewhere()?}),
    )
}

pub fn apply() -> Result<()> {
    if let Some(message) = managed_elsewhere()? {
        anyhow::bail!("{message}")
    }
    let installed = OMARCHY.is_installed();
    let result = update::apply(&KILN, &state::update_cache_file(&KILN))?;
    if needs_rescan(installed, &result)? {
        let _ = Command::new("omarchy-shell")
            .args(["-q", "shell", "rescanPlugins"])
            .status();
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
mod tests {
    use super::*;
    use std::{fs, path::Path};

    #[test]
    fn release_payload_replaces_only_the_widget() -> Result<()> {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let temp = tempfile::tempdir()?;
        let source = temp.path().join("archive");
        let payload = source.join("frontends").join(OMARCHY.payload);
        assert!(
            Command::new(root.join("scripts/stage-widget.sh"))
                .arg(payload)
                .status()?
                .success()
        );
        let target = temp.path().join("plugins").join(OMARCHY.artifact);
        fs::create_dir_all(&target)?;
        fs::write(target.join("old.qml"), "")?;
        OMARCHY.install_into(&source, &target)?;
        assert!(!target.join("old.qml").exists());
        assert!(target.join(".kiln-install").is_file());
        assert_eq!(OMARCHY.version_in(&target).as_deref(), Some(KILN.version));
        let manifest: Value = serde_json::from_slice(&fs::read(target.join("manifest.json"))?)?;
        assert_eq!(manifest["id"], OMARCHY.artifact);
        assert!(
            target
                .join(manifest["entryPoints"]["barWidget"].as_str().unwrap())
                .is_file()
        );
        Ok(())
    }

    #[test]
    fn rescan_requires_a_complete_upgrade() -> Result<()> {
        let mut applied = update::Applied {
            version: KILN.version.into(),
            frontends: vec![],
            installer_launched: false,
        };
        assert!(!needs_rescan(true, &applied)?);
        applied.version = "9.0.0".into();
        assert!(!needs_rescan(false, &applied)?);
        assert!(needs_rescan(true, &applied).is_err());
        applied.frontends.push(update::FrontendOutcome {
            id: OMARCHY.id,
            label: OMARCHY.label,
            version: Some(KILN.version.into()),
            restart_hint: "",
            needs_session_restart: false,
            error: None,
        });
        assert!(needs_rescan(true, &applied).is_err());
        applied.frontends[0].version = Some(applied.version.clone());
        assert!(needs_rescan(true, &applied)?);
        applied.frontends[0].error = Some("failed".into());
        assert!(needs_rescan(true, &applied).is_err());
        Ok(())
    }
}
