use super::*;

pub(super) const ENGINE: &str = "basalt-rtx40";
pub(super) const SOURCE: &str = "https://codeload.github.com/FahadAlAlawi/Basalt-RTX40/tar.gz/1ed0b395ed711d4e206f1166fa55d2c88d2397e6";
pub(super) const SIZE: u64 = 16945196;
const HASH: &str = "c4ccf7fea05684e4a41f174f519c0771aa1302d8c2652bb53b195adf749e57f3";
const PATCH: &[u8] = include_bytes!("cuda/verify.patch");
const PICK: &[u8] = include_bytes!("cuda/kiln_pick.cu");
const TEST: &[u8] = include_bytes!("cuda/parity.cu");

pub(super) fn binary() -> Result<PathBuf> {
    let digest = Sha256::new()
        .chain_update(HASH)
        .chain_update(PATCH)
        .chain_update(PICK)
        .chain_update(TEST)
        .finalize();
    Ok(location(ENGINE, true)?.join(format!("bin/kiln-{digest:x}")))
}

pub(super) async fn build() -> Result<()> {
    let work = tempfile::tempdir_in(root()?)?;
    let dir = work.path();
    let source = download(dir, SOURCE, SIZE, HASH).await?;
    let run = |program: &str| {
        let mut cmd = Command::new(program);
        cmd.current_dir(dir).env_remove("UV_PROJECT_ENVIRONMENT");
        cmd
    };
    output(
        run("tar")
            .args(["--no-same-owner", "--strip-components=1", "-xzf"])
            .arg(source),
        &[],
        120,
    )
    .await?;
    output(run("patch").args(["-p1", "--batch", "--fuzz=0"]), PATCH, 30).await?;
    fs::write(dir.join("kiln_pick.cu"), PICK)?;
    fs::write(dir.join("parity.cu"), TEST)?;
    wire::progress("CUDA", 1, 3);
    output(
        run("nvcc").args([
            "-std=c++20",
            "-arch=sm_89",
            "-O3",
            "-I.",
            "-Iinclude",
            "parity.cu",
            "-o",
            "parity",
        ]),
        &[],
        300,
    )
    .await
    .context("Check nvcc and CUDA 13 development headers")?;
    output(&mut run("./parity"), &[], 120)
        .await
        .context("CUDA token selection failed parity checks")?;
    wire::progress("CUDA", 2, 3);
    output(
        run("cmake").args([
            "-S",
            ".",
            "-B",
            "build",
            "-G",
            "Ninja",
            "-DCMAKE_BUILD_TYPE=Release",
            "-DCMAKE_CUDA_ARCHITECTURES=89",
            "-DBASALT_MODELS=qwen4exp",
        ]),
        &[],
        300,
    )
    .await
    .context("Check CMake, Ninja, CUDA 13 and the host compiler")?;
    output(
        run("cmake").args(["--build", "build", "--target", "basalt", "--parallel", "2"]),
        &[],
        7200,
    )
    .await
    .context("Could not compile the Qwen4 verifier")?;
    fs::rename(dir.join("bin/basalt"), binary()?)?;
    wire::progress("CUDA", 3, 3);
    Ok(())
}
