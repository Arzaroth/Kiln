use super::*;
use std::{fs, path::Path};

#[test]
fn release_payload_replaces_only_the_widget() -> Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let temp = tempfile::tempdir()?;
    let source = temp.path().join("archive");
    for widget in [OMARCHY, LEGACY] {
        assert!(
            Command::new(root.join("scripts/stage-widget.sh"))
                .arg(source.join("frontends/omarchy").join(widget.artifact))
                .arg(widget.artifact)
                .status()?
                .success()
        );
    }
    for widget in [OMARCHY, LEGACY] {
        let plugins = temp.path().join(widget.artifact).join("plugins");
        let target = plugins.join(widget.artifact);
        fs::create_dir_all(&target)?;
        fs::write(target.join("old.qml"), "")?;
        widget.install_into(&source, &target)?;
        assert_eq!(fs::read_dir(plugins)?.count(), 1);
        assert!(!target.join("old.qml").exists());
        assert!(target.join(".kiln-install").is_file());
        assert_eq!(widget.version_in(&target).as_deref(), Some(KILN.version));
        let manifest: Value = serde_json::from_slice(&fs::read(target.join("manifest.json"))?)?;
        assert_eq!(manifest["id"], widget.artifact);
        let entry = target.join(manifest["entryPoints"]["barWidget"].as_str().unwrap());
        assert!(
            fs::read_to_string(entry)?.contains(&format!("moduleName: \"{}\"", widget.artifact))
        );
    }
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

#[test]
fn refresh_only_the_managed_binary_digest() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let home = temp.path();
    let bin = home.join(".local/bin/kiln");
    let marker = home.join(".local/share/kiln/.kiln-install");
    fs::create_dir_all(bin.parent().unwrap())?;
    fs::create_dir_all(marker.parent().unwrap())?;
    fs::write(&bin, "new binary")?;
    record_binary(home, &bin)?;
    assert!(!marker.exists());
    fs::write(&marker, "previous")?;
    record_binary(home, &home.join("another"))?;
    assert_eq!(fs::read_to_string(&marker)?, "previous");
    record_binary(home, &bin)?;
    assert_eq!(
        fs::read_to_string(marker)?.trim(),
        format!("{:x}", Sha256::digest("new binary"))
    );
    Ok(())
}

#[test]
fn distinguishes_unpublished_platform_from_failed_checks() -> Result<()> {
    let target = update::arch_target(&KILN)?;
    let missing = anyhow::anyhow!("no release with a {target} asset found");
    assert!(checked_status(Err(missing))?.is_none());
    let failure = anyhow::anyhow!("request timed out");
    assert_eq!(
        checked_status(Err(failure)).unwrap_err().to_string(),
        "request timed out"
    );
    let status = state::UpdateStatus {
        latest: Some("9.0.0".into()),
        ..Default::default()
    };
    assert_eq!(
        checked_status(Ok(status))?.unwrap().latest.as_deref(),
        Some("9.0.0")
    );
    Ok(())
}

#[test]
fn reports_failed_activation_only_when_a_rescan_is_needed() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let exe = temp.path().join("kiln");
    let applied = || update::Applied {
        version: "9.0.0".into(),
        frontends: vec![update::FrontendOutcome {
            id: OMARCHY.id,
            label: OMARCHY.label,
            version: Some("9.0.0".into()),
            restart_hint: "",
            needs_session_restart: false,
            error: None,
        }],
        installer_launched: false,
    };
    let missing = || Command::new(temp.path().join("missing"));
    finish_update(&exe, false, applied(), missing())?;
    for shell in [missing(), Command::new("false")] {
        let error = finish_update(&exe, true, applied(), shell).unwrap_err();
        assert!(error.to_string().contains("rescanPlugins"));
    }
    let mut shell = Command::new("sh");
    shell.args(["-c", r#"test "$*" = "shell rescanPlugins""#, "mock"]);
    finish_update(&exe, true, applied(), shell)
}
