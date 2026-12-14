use anyhow::{Context, Result};
use std::{env, fs, os::unix::fs::DirBuilderExt, path::PathBuf};

pub fn config() -> Result<PathBuf> {
    Ok(PathBuf::from(env::var_os("HOME").context("HOME is unset")?).join(".config/kiln"))
}

pub fn private_dir() -> Result<PathBuf> {
    let path = config()?;
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&path)?;
    Ok(path)
}
pub mod acquire;
mod catalog;
pub mod clients;
mod fit;
mod reconfigure;
pub mod runtime;
pub mod stack;
pub mod wire;

#[cfg(test)]
mod tests;
