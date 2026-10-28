//! Build the existing pinned Cloudflare client with Developer's native edge
//! dialer patch. No proxy daemon, packet redirection or alternate tunnel stack.
use crate::pins::Pins;
use anyhow::{Context, Result, bail};
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

pub fn package(root: &Path, pins: &Pins) -> Result<PathBuf> {
    package_for(root, pins, "linux", "amd64")
}

pub fn package_for(root: &Path, pins: &Pins, goos: &str, goarch: &str) -> Result<PathBuf> {
    if !matches!(goos, "linux" | "windows") {
        bail!("unsupported cloudflared GOOS {goos:?}");
    }
    if !matches!(goarch, "amd64" | "arm64") {
        bail!("unsupported cloudflared GOARCH {goarch:?}");
    }
    let patch = root.join("patches/cloudflared-edge-proxy.patch");
    let hash: String = Sha256::digest(fs::read(&patch)?)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    let build_root = if let Some(build_root) = std::env::var_os("DEVELOPER_BUILD_ROOT") {
        PathBuf::from(build_root).join("cloudflared")
    } else if cfg!(windows) {
        std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .context("Windows LOCALAPPDATA is unavailable for cloudflared build cache")?
            .join("DeveloperBuild")
            .join("cloudflared")
    } else {
        root.join("dist/dependencies")
    };
    let commit_key = pins
        .cloudflared_linux_tag_commit
        .chars()
        .take(12)
        .collect::<String>();
    let patch_key = hash.chars().take(12).collect::<String>();
    let directory = build_root.join(format!(
        "cf-{commit_key}-go{}-{goos}-{goarch}-{patch_key}",
        pins.cloudflared_go
    ));
    let binary = directory.join(if goos == "windows" {
        "cloudflared.exe"
    } else {
        "cloudflared"
    });
    if binary.is_file() {
        return Ok(binary);
    }
    fs::create_dir_all(&directory)?;
    let source = directory.join("source");
    if source.exists() {
        fs::remove_dir_all(&source)?;
    }
    fs::create_dir(&source)?;
    let run = |program: &str, args: &[&str]| -> Result<()> {
        let status = Command::new(program)
            .args(args)
            .current_dir(&source)
            .status()
            .with_context(|| format!("cannot execute {program} for native cloudflared"))?;
        if !status.success() {
            bail!("native cloudflared {program} failed");
        }
        Ok(())
    };
    run("git", &["init", "--quiet"])?;
    run(
        "git",
        &[
            "fetch",
            "--quiet",
            "--depth=1",
            "https://github.com/cloudflare/cloudflared.git",
            &pins.cloudflared_linux_tag_commit,
        ],
    )?;
    run("git", &["checkout", "--quiet", "--detach", "FETCH_HEAD"])?;
    run(
        "git",
        &[
            "apply",
            "--check",
            patch.to_str().context("non-UTF8 patch path")?,
        ],
    )?;
    run("git", &["apply", patch.to_str().unwrap()])?;
    let version = format!(
        "-s -w -X main.Version={}+developer.proxy1",
        pins.cloudflared_linux_release
    );
    let status = Command::new("go")
        .current_dir(&source)
        .env("GOTOOLCHAIN", format!("go{}", pins.cloudflared_go))
        .env("CGO_ENABLED", "0")
        .env("GOOS", goos)
        .env("GOARCH", goarch)
        .args([
            "build",
            "-mod=readonly",
            "-trimpath",
            "-buildvcs=false",
            "-ldflags",
            &version,
            "-o",
        ])
        .arg(&binary)
        .arg("./cmd/cloudflared")
        .status()?;
    if !status.success() {
        bail!("native cloudflared build failed");
    }
    Ok(binary)
}
