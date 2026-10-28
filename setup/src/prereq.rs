//! Setup Phase 0 (LIFECYCLE.md §9): detect the target environment and repair missing
//! prerequisites before Cloudflare credentials are requested.
//!
//! An unsupported architecture, init system or package manager fails here — before any
//! credential and before any remote mutation. Fresh install asks once before repairing
//! missing requirements; the explicitly requested non-interactive update path repairs only
//! missing/broken release-pinned prerequisites automatically. Both paths re-run the checks
//! afterwards because a green `DONE` may never be printed on an unverified prerequisite state.

use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use anyhow::{Context, Result, bail};
use flate2::read::GzDecoder;
use sha2::{Digest, Sha256};
use tar::Archive;

use crate::embedded::{self, Dependencies};
use crate::terminal;

/// Everything setup installs for itself lives under one application-owned directory, so an
/// unrelated system Node or cloudflared installation is never replaced or rewritten.
pub const APPLICATION_ROOT: &str = "/opt/repository-runtime";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    LinuxSystemd,
    Termux,
}

/// The detected target. `owner`/`home` are the invoking identity captured before any
/// privilege escalation; both services later run under exactly this identity.
pub struct Environment {
    pub platform: Platform,
    pub architecture: &'static str,
    pub owner: String,
    pub home: PathBuf,
    /// Termux `$PREFIX`; empty on Linux.
    pub prefix: PathBuf,
    pub root: bool,
}

/// The absolute paths the two service definitions of Phase 6 must use.
pub struct Prerequisites {
    /// Directory holding `node`, `npm` and `npx` for the service PATH.
    pub node_bin: PathBuf,
    /// Directory holding `git` for the service PATH.
    pub git_bin: PathBuf,
    pub cloudflared: PathBuf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepairMode {
    Prompt,
    Automatic,
}

fn repair_approved(mode: RepairMode) -> Result<bool> {
    match mode {
        RepairMode::Prompt => terminal::confirm("Install missing requirements?", true),
        RepairMode::Automatic => Ok(true),
    }
}

impl Environment {
    pub fn label(&self) -> &'static str {
        match self.platform {
            Platform::LinuxSystemd => "linux",
            Platform::Termux => "termux",
        }
    }
}

/// PATH lookup without a shell.
fn which(program: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .map(|directory| directory.join(program))
        .find(|candidate| candidate.is_file())
}

/// Captured stdout of a command that is expected to succeed quietly.
fn output(program: &str, arguments: &[&str]) -> Option<String> {
    let result = Command::new(program)
        .args(arguments)
        .stdin(Stdio::null())
        .output()
        .ok()?;
    if !result.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&result.stdout).trim().to_string())
}

fn output_with_bin(program: &Path, arguments: &[&str], bin: &Path) -> Option<String> {
    let mut paths = vec![bin.to_path_buf()];
    if let Some(current) = std::env::var_os("PATH") {
        paths.extend(std::env::split_paths(&current));
    }
    let path = std::env::join_paths(paths).ok()?;
    let result = Command::new(program)
        .args(arguments)
        .env("PATH", path)
        .stdin(Stdio::null())
        .output()
        .ok()?;
    if !result.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&result.stdout).trim().to_string())
}

fn accepted_git() -> Option<PathBuf> {
    let git = which("git")?;
    output(&git.to_string_lossy(), &["--version"])?;
    Some(git)
}

fn can_execute(program: &str, arguments: &[&str]) -> bool {
    Command::new(program)
        .args(arguments)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok()
}

/// A command whose progress the owner should see, run to completion.
fn run(program: &str, arguments: &[&str], what: &str) -> Result<()> {
    let status = Command::new(program)
        .args(arguments)
        .status()
        .with_context(|| format!("{what}: cannot execute {program}"))?;
    if !status.success() {
        bail!("{what}: {program} exited with {status}");
    }
    Ok(())
}

pub fn detect() -> Result<Environment> {
    let prefix = std::env::var("PREFIX").unwrap_or_default();
    let termux = std::env::var_os("TERMUX_VERSION").is_some() || prefix.contains("com.termux");
    let architecture = match (termux, std::env::consts::ARCH) {
        (true, "arm") => "arm",
        (_, "x86_64") => "x86_64",
        (_, "aarch64") => "aarch64",
        (true, other) => {
            bail!("unsupported Termux architecture {other}: this release supports arm and aarch64")
        }
        (false, other) => {
            bail!(
                "unsupported architecture {other}: this release supports Linux x86_64 and aarch64"
            )
        }
    };
    if termux {
        let home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .context("Termux HOME is not set")?;
        return Ok(Environment {
            platform: Platform::Termux,
            architecture,
            owner: std::env::var("USER").unwrap_or_else(|_| "termux".to_string()),
            home,
            prefix: PathBuf::from(prefix),
            root: false,
        });
    }

    if !Path::new("/run/systemd/system").is_dir() {
        bail!("unsupported Linux service manager: this release requires systemd as PID 1");
    }
    let root = output("id", &["-u"]).as_deref() == Some("0");
    let owner = std::env::var("SUDO_USER")
        .ok()
        .filter(|user| !user.is_empty())
        .or_else(|| output("id", &["-un"]))
        .context("cannot determine the invoking user")?;
    let home = owner_home(&owner)?;
    Ok(Environment {
        platform: Platform::LinuxSystemd,
        architecture,
        owner,
        home,
        prefix: PathBuf::new(),
        root,
    })
}

/// The invoking owner's home, resolved from the account database rather than from a
/// possibly-elevated `HOME`.
fn owner_home(owner: &str) -> Result<PathBuf> {
    if let Some(entry) = output("getent", &["passwd", owner])
        && let Some(home) = entry.split(':').nth(5).filter(|home| !home.is_empty())
    {
        return Ok(PathBuf::from(home));
    }
    if std::env::var_os("SUDO_USER").is_none()
        && let Some(home) = std::env::var_os("HOME")
    {
        return Ok(PathBuf::from(home));
    }
    bail!("cannot resolve the home directory of {owner}")
}

/// LIFECYCLE.md §9.1: escalation happens once, through `sudo`, after the invoking identity
/// has been captured. The elevated process re-runs this executable unchanged.
pub fn escalate(environment: &Environment) -> Result<()> {
    if environment.platform != Platform::LinuxSystemd || environment.root {
        return Ok(());
    }
    if which("sudo").is_none() {
        bail!("package and service installation needs root or a working sudo");
    }
    let executable = std::env::current_exe().context("cannot locate this setup executable")?;
    terminal::line("Elevating once through sudo for package and service installation.");
    let mut command = Command::new("sudo");
    command.arg("-E").arg(executable);
    command.args(std::env::args_os().skip(1));
    let status = command.status().context("cannot execute sudo")?;
    std::process::exit(status.code().unwrap_or(1));
}

/// The frozen Linux table of LIFECYCLE.md §9.1: exactly one detected manager, exactly the
/// listed command(s). Setup never invents an install command for an unlisted manager.
fn git_installer() -> Option<(&'static str, Vec<Vec<&'static str>>)> {
    let table: Vec<(&str, Vec<Vec<&str>>)> = vec![
        (
            "apt-get",
            vec![vec!["update"], vec!["install", "-y", "git"]],
        ),
        ("dnf", vec![vec!["install", "-y", "git"]]),
        ("yum", vec![vec!["install", "-y", "git"]]),
        (
            "pacman",
            vec![vec!["-Sy", "--needed", "--noconfirm", "git"]],
        ),
        ("zypper", vec![vec!["--non-interactive", "install", "git"]]),
    ];
    table
        .into_iter()
        .find(|(manager, _)| which(manager).is_some())
}

fn private_node_root(version: &str) -> PathBuf {
    PathBuf::from(APPLICATION_ROOT).join("node").join(version)
}

fn accepted_node_bin(bin: &Path, minimum: u64) -> bool {
    let node = bin.join("node");
    let npm = bin.join("npm");
    let npx = bin.join("npx");
    if !node.is_file() || !npm.is_file() || !npx.is_file() {
        return false;
    }
    let Some(version) = output_with_bin(&node, &["--version"], bin) else {
        return false;
    };
    let major = version
        .trim_start_matches('v')
        .split('.')
        .next()
        .and_then(|part| part.parse::<u64>().ok());
    major.is_some_and(|major| major >= minimum)
        && output_with_bin(&npm, &["--version"], bin).is_some()
        && output_with_bin(&npx, &["--version"], bin).is_some()
}

/// An existing Node is reused only when Node, npm and npx all execute successfully and the
/// Node major version satisfies the runtime floor. Otherwise setup falls back to the release-
/// pinned private Node install without mutating the unrelated system installation.
fn accepted_node(minimum: u64, packaged_version: &str) -> Option<PathBuf> {
    if let Some(system) = which("node")
        && let Some(bin) = system.parent()
        && accepted_node_bin(bin, minimum)
    {
        return Some(bin.to_path_buf());
    }
    let private = private_node_root(packaged_version).join("bin");
    accepted_node_bin(&private, minimum).then_some(private)
}

/// Version-keyed application cache. A side-by-side release never overwrites the
/// cloudflared bytes another installed instance may still restart with.
fn application_cloudflared(release: &str) -> PathBuf {
    PathBuf::from(APPLICATION_ROOT)
        .join("cloudflared")
        .join(format!("{release}-developer-proxy1"))
        .join("cloudflared")
}

/// An accepted cloudflared: on Linux the exact embedded native build. On Termux the native Termux
/// package is authoritative and its version is not compared against the Linux pin
/// (EVIDENCE `TERMUX-CLOUDFLARED`).
fn accepted_cloudflared(environment: &Environment, release: &str) -> Option<PathBuf> {
    if environment.platform == Platform::Termux {
        let binary = which("cloudflared")?;
        return output(&binary.to_string_lossy(), &["--version"]).map(|_| binary);
    }
    let binary = application_cloudflared(release);
    // Version text alone cannot distinguish stock cloudflared from the native
    // edge-proxy build. Updates must preserve the exact packaged client.
    (!embedded::CLOUDFLARED.is_empty()
        && std::fs::read(&binary)
            .is_ok_and(|bytes| Sha256::digest(&bytes) == Sha256::digest(embedded::CLOUDFLARED)))
    .then_some(binary)
}

/// One official download, verified against the SHA-256 frozen into this executable at
/// package time. A mismatch is a hard failure; setup never installs an unverified binary.
async fn download(artifact: &embedded::Artifact, what: &str) -> Result<Vec<u8>> {
    terminal::line(&format!("Downloading {what}."));
    let client = reqwest::Client::builder()
        .user_agent(concat!("repository-runtime/", env!("CARGO_PKG_VERSION")))
        .build()
        .context("cannot build the download client")?;
    let response = client
        .get(&artifact.url)
        .send()
        .await
        .with_context(|| format!("{what}: {} is unreachable", artifact.url))?;
    if !response.status().is_success() {
        bail!(
            "{what}: {} returned HTTP {}",
            artifact.url,
            response.status()
        );
    }
    let bytes = response
        .bytes()
        .await
        .with_context(|| format!("{what}: incomplete download"))?
        .to_vec();
    let digest = embedded::hex(Sha256::digest(&bytes).as_slice());
    if digest != artifact.sha256 {
        bail!(
            "{what}: SHA-256 {digest} does not match the release-embedded {}",
            artifact.sha256
        );
    }
    Ok(bytes)
}

fn extract_node_archive(bytes: &[u8], staging: &Path) -> Result<PathBuf> {
    let decoder = GzDecoder::new(Cursor::new(bytes));
    let mut archive = Archive::new(decoder);
    archive
        .unpack(staging)
        .context("cannot safely unpack the verified Node archive")?;

    let mut entries = std::fs::read_dir(staging)
        .with_context(|| format!("cannot inspect {}", staging.display()))?
        .collect::<std::io::Result<Vec<_>>>()?;
    if entries.len() != 1 {
        bail!(
            "Node archive must contain exactly one top-level directory; found {}",
            entries.len()
        );
    }
    let extracted = entries.pop().expect("one Node archive entry").path();
    if !extracted.is_dir() {
        bail!("Node archive top-level entry is not a directory");
    }
    Ok(extracted)
}

/// The private Node install is version-scoped and staged atomically. The official archive is
/// SHA-256 verified before this function receives it, and the extracted Node/npm/npx are run
/// successfully before the staged directory can replace an invalid prior cache.
async fn install_node(dependencies: &Dependencies, architecture: &str) -> Result<PathBuf> {
    let artifact = dependencies.node.artifact(architecture)?;
    let bytes = download(artifact, &format!("Node {}", dependencies.node.version)).await?;
    let parent = PathBuf::from(APPLICATION_ROOT).join("node");
    std::fs::create_dir_all(&parent)
        .with_context(|| format!("cannot create {}", parent.display()))?;
    let root = private_node_root(&dependencies.node.version);
    let staging = parent.join(format!(
        ".install-{}-{}",
        dependencies.node.version,
        uuid::Uuid::new_v4()
    ));
    std::fs::create_dir(&staging)
        .with_context(|| format!("cannot create {}", staging.display()))?;

    let extracted = match extract_node_archive(&bytes, &staging) {
        Ok(extracted) => extracted,
        Err(error) => {
            std::fs::remove_dir_all(&staging).ok();
            return Err(error);
        }
    };
    let extracted_bin = extracted.join("bin");
    if !accepted_node_bin(&extracted_bin, dependencies.node_runtime_minimum) {
        std::fs::remove_dir_all(&staging).ok();
        bail!("downloaded Node/npm/npx failed post-install verification");
    }
    if root.exists() {
        std::fs::remove_dir_all(&root)
            .with_context(|| format!("cannot replace invalid Node cache {}", root.display()))?;
    }
    std::fs::rename(&extracted, &root).with_context(|| {
        format!(
            "cannot activate verified Node {} at {}",
            dependencies.node.version,
            root.display()
        )
    })?;
    std::fs::remove_dir(&staging).ok();
    Ok(root.join("bin"))
}

/// The embedded native cloudflared binary in its version-keyed application cache. The
/// instance installer later copies these exact bytes into the instance directory.
async fn install_cloudflared(dependencies: &Dependencies) -> Result<PathBuf> {
    let bytes = embedded::CLOUDFLARED;
    if bytes.is_empty() {
        bail!("the packaged native cloudflared payload is missing");
    }
    let binary = application_cloudflared(&dependencies.cloudflared.version);
    let directory = binary
        .parent()
        .expect("the application binary path has a parent");
    std::fs::create_dir_all(directory)
        .with_context(|| format!("cannot create {}", directory.display()))?;
    std::fs::write(&binary, bytes).with_context(|| format!("cannot write {}", binary.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&binary, std::fs::Permissions::from_mode(0o755))?;
    }
    Ok(binary)
}

fn install_git() -> Result<()> {
    let (manager, commands) = git_installer()
        .context("no supported package manager (apt, dnf, yum, pacman, zypper) was detected")?;
    for arguments in commands {
        run(manager, &arguments, "Git install")?;
    }
    Ok(())
}

/// Phase 0 for Linux: detect, ask once, install only what is missing, then recheck.
async fn ensure_linux(
    environment: &Environment,
    dependencies: &Dependencies,
    repair_mode: RepairMode,
) -> Result<Prerequisites> {
    let mut git = accepted_git();
    let mut node = accepted_node(
        dependencies.node_runtime_minimum,
        &dependencies.node.version,
    );
    let mut cloudflared = accepted_cloudflared(environment, &dependencies.cloudflared.version);

    let mut missing = Vec::new();
    if git.is_none() {
        missing.push("git");
    }
    if node.is_none() {
        missing.push("node");
    }
    if cloudflared.is_none() {
        missing.push("cloudflared");
    }

    if !missing.is_empty() {
        terminal::line(&format!("Missing requirements: {}", missing.join(", ")));
        if !repair_approved(repair_mode)? {
            bail!("unresolved prerequisites: {}", missing.join(", "));
        }
        if git.is_none() {
            install_git()?;
            git = accepted_git();
        }
        if node.is_none() {
            install_node(dependencies, environment.architecture).await?;
            node = accepted_node(
                dependencies.node_runtime_minimum,
                &dependencies.node.version,
            );
        }
        if cloudflared.is_none() {
            install_cloudflared(dependencies).await?;
            cloudflared = accepted_cloudflared(environment, &dependencies.cloudflared.version);
        }
    }

    let git = git.context("git is still missing after prerequisite installation")?;
    let node_bin = node.context(
        "an accepted Node with npm/npx is still missing after prerequisite installation",
    )?;
    let cloudflared =
        cloudflared.context("cloudflared is still missing after prerequisite installation")?;
    let git_bin = git
        .parent()
        .map(Path::to_path_buf)
        .context("cannot resolve the Git directory")?;
    Ok(Prerequisites {
        node_bin,
        git_bin,
        cloudflared,
    })
}

/// Termux dependencies are package-manager owned. Presence means the required commands are
/// actually executable; a broken/partial package install is treated exactly like absence.
fn termux_missing(dependencies: &Dependencies) -> Vec<&'static str> {
    let mut packages = Vec::new();
    if accepted_git().is_none() {
        packages.push("git");
    }
    if accepted_node(
        dependencies.node_runtime_minimum,
        &dependencies.node.version,
    )
    .is_none()
    {
        packages.push("nodejs");
        packages.push("npm");
    }
    let cloudflared = which("cloudflared")
        .filter(|binary| output(&binary.to_string_lossy(), &["--version"]).is_some());
    if cloudflared.is_none() {
        packages.push("cloudflared");
    }
    if !can_execute("sv", &[]) || !can_execute("service-daemon", &["--help"]) {
        packages.push("termux-services");
    }
    packages
}

/// Phase 0 for Termux. No root is used or expected, and cloudflared comes from the native
/// Termux package rather than a Linux glibc binary.
async fn ensure_termux(
    environment: &Environment,
    dependencies: &Dependencies,
    repair_mode: RepairMode,
) -> Result<Prerequisites> {
    let mut absent = termux_missing(dependencies);
    if !absent.is_empty() {
        terminal::line(&format!("Missing requirements: {}", absent.join(", ")));
        if !repair_approved(repair_mode)? {
            bail!("unresolved prerequisites: {}", absent.join(", "));
        }
        run("pkg", &["update"], "Termux package database")?;
        let mut arguments = vec!["install", "-y"];
        arguments.extend(absent.iter().copied());
        run("pkg", &arguments, "Termux prerequisite install")?;
        absent = termux_missing(dependencies);
    }
    if !absent.is_empty() {
        bail!(
            "unresolved prerequisites after installation: {}",
            absent.join(", ")
        );
    }

    start_service_daemon(environment)?;

    let node = accepted_node(
        dependencies.node_runtime_minimum,
        &dependencies.node.version,
    )
    .context("Termux Node/npm/npx are unavailable or incompatible after installation")?;
    let git = accepted_git().context("git is unavailable after prerequisite installation")?;
    let cloudflared = accepted_cloudflared(environment, &dependencies.cloudflared.version)
        .context("cloudflared is unavailable after prerequisite installation")?;
    let git_bin = git
        .parent()
        .map(Path::to_path_buf)
        .context("cannot resolve the Git directory")?;
    Ok(Prerequisites {
        node_bin: node,
        git_bin,
        cloudflared,
    })
}

/// Starts the official Termux service daemon with the environment `termux-services`
/// documents, so the owner is not asked to restart the shell to continue setup
/// (EVIDENCE `TERMUX-SERVICES`). An already-running daemon makes this a no-op.
fn start_service_daemon(environment: &Environment) -> Result<()> {
    let service_directory = environment.prefix.join("var").join("service");
    let log_directory = environment.prefix.join("var").join("log");
    let output = Command::new("service-daemon")
        .arg("start")
        .env("SVDIR", &service_directory)
        .env("LOGDIR", &log_directory)
        .output()
        .context("cannot start the Termux service daemon")?;
    if output.status.success() {
        return Ok(());
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    if stdout.contains("runsvdir already running") || stderr.contains("runsvdir already running") {
        return Ok(());
    }
    bail!(
        "Termux service-daemon start exited with {}: {}{}",
        output.status,
        stdout.trim(),
        stderr.trim()
    )
}

/// Phase 0. The returned paths are the exact absolute paths Phase 6 writes into the two
/// service definitions.
pub async fn ensure(environment: &Environment, repair_mode: RepairMode) -> Result<Prerequisites> {
    let dependencies = embedded::dependencies()?;
    match environment.platform {
        Platform::LinuxSystemd => ensure_linux(environment, &dependencies, repair_mode).await,
        Platform::Termux => ensure_termux(environment, &dependencies, repair_mode).await,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn automatic_update_repair_never_requires_terminal_confirmation() {
        assert!(repair_approved(RepairMode::Automatic).unwrap());
    }
}
