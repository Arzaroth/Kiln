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
