use anyhow::{Context, Result, ensure};
use std::{
    env, fs,
    os::unix::fs::{DirBuilderExt, MetadataExt},
    path::PathBuf,
};

pub fn config() -> Result<PathBuf> {
    let home = PathBuf::from(env::var_os("HOME").context("HOME is unset")?);
    ensure!(home.is_absolute(), "HOME must be absolute");
    Ok(home.join(".config/kiln"))
}

pub fn private_dir() -> Result<PathBuf> {
    let path = config()?;
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&path)?;
    let info = fs::metadata(&path)?;
    ensure!(
        info.uid() == rustix::process::geteuid().as_raw() && info.mode() & 0o022 == 0,
        "Kiln directory must be owned by you and writable only by you"
    );
    Ok(path)
}
pub mod acquire;
mod catalog;
pub mod clients;
mod fit;
pub mod gateway;
pub mod knowledge;
mod memory;
mod reconfigure;
mod resident;
pub mod runtime;
pub mod services;
pub mod stack;
pub mod studio;
pub mod wire;

#[cfg(test)]
mod tests;
