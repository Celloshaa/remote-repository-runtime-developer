use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom, Write};
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use anyhow::{Context, Result, bail};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::contract_codegen;

#[cfg(unix)]
fn set_executable(path: &Path, mode: u32) -> Result<()> {
    let mut permissions = fs::metadata(path)?.permissions();
    permissions.set_mode(mode);
    fs::set_permissions(path, permissions)?;
    Ok(())
}

#[cfg(windows)]
fn set_executable(path: &Path, _mode: u32) -> Result<()> {
    if !path.is_file() {
        bail!("executable artifact is missing: {}", path.display());
    }
    Ok(())
}

#[cfg(unix)]
fn is_executable(path: &Path) -> Result<bool> {
    Ok(fs::metadata(path)?.permissions().mode() & 0o111 != 0)
}

#[cfg(windows)]
fn is_executable(path: &Path) -> Result<bool> {
    Ok(path.is_file())
}

#[cfg(unix)]
fn recreate_symlink(source: &Path, target: &Path) -> Result<()> {
    std::os::unix::fs::symlink(source, target)?;
    Ok(())
}

#[cfg(windows)]
fn recreate_symlink(source: &Path, target: &Path) -> Result<()> {
    use std::os::windows::fs::{symlink_dir, symlink_file};

    let resolved = if source.is_absolute() {
        source.to_path_buf()
    } else {
        target
            .parent()
            .context("symlink destination has no parent")?
            .join(source)
    };
    if fs::metadata(&resolved).is_ok_and(|metadata| metadata.is_dir()) {
        symlink_dir(source, target)?;
    } else {
        symlink_file(source, target)?;
    }
    Ok(())
}
use crate::gates;
use crate::pins::{self, Pins};

pub const SUPPORTED_LINUX: &str = "x86_64-unknown-linux-gnu";
pub const SUPPORTED_TERMUX: &str = "armv7-linux-androideabi";
const ANDROID_API: u32 = 24;

fn executable(program: &str) -> &str {
    if cfg!(windows) && program == "pnpm" {
        "pnpm.cmd"
    } else {
        program
    }
}

fn command(root: &Path, program: &str, args: &[&str], env: &[(String, String)]) -> Result<()> {
    let mut child = Command::new(executable(program));
    child
        .args(args)
        .current_dir(root)
        .stdin(Stdio::inherit())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit());
    for (key, value) in env {
        child.env(key, value);
    }
    let status = child
        .status()
        .with_context(|| format!("cannot execute {program}"))?;
    if !status.success() {
        bail!("{program} {} exited with {status}", args.join(" "));
    }
    Ok(())
}

fn capture(root: &Path, program: &str, args: &[&str]) -> Result<String> {
    let output = Command::new(executable(program))
        .args(args)
        .current_dir(root)
        .output()
        .with_context(|| format!("cannot execute {program}"))?;
    if !output.status.success() {
        bail!(
            "{program} {} failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&output.stderr).trim()
        );
    }
    Ok(String::from_utf8(output.stdout)?.trim().to_string())
}

pub fn sha256_bytes(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

pub fn sha256_file(path: &Path) -> Result<String> {
    let mut file = File::open(path).with_context(|| format!("cannot open {}", path.display()))?;
    let mut hash = Sha256::new();
    let mut buffer = vec![0u8; 1024 * 1024];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hash.update(&buffer[..read]);
    }
    Ok(hash
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect())
}

fn range_sha256(path: &Path, offset: u64, bytes: u64) -> Result<String> {
    let mut file = File::open(path)?;
    file.seek(SeekFrom::Start(offset))?;
    let mut remaining = bytes;
    let mut buffer = vec![0u8; 1024 * 1024];
    let mut hash = Sha256::new();
    while remaining > 0 {
        let wanted = usize::try_from(remaining.min(buffer.len() as u64))?;
        let read = file.read(&mut buffer[..wanted])?;
        if read == 0 {
            bail!(
                "{} ended before {bytes} bytes from offset {offset}",
                path.display()
            );
        }
        hash.update(&buffer[..read]);
        remaining -= read as u64;
    }
    Ok(hash
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect())
}

fn copy_tree_excluding_root(
    source: &Path,
    destination: &Path,
    excluded_root_entries: &[&str],
) -> Result<()> {
    if destination.exists() {
        fs::remove_dir_all(destination)?;
    }
    fs::create_dir_all(destination)?;
    fn visit(
        source: &Path,
        destination: &Path,
        excluded_root_entries: &[&str],
        root: bool,
    ) -> Result<()> {
        let mut entries = fs::read_dir(source)?
            .flatten()
            .map(|entry| entry.path())
            .collect::<Vec<_>>();
        entries.sort();
        for path in entries {
            let name = path.file_name().context("path has no filename")?;
            if name == ".git"
                || (root
                    && excluded_root_entries
                        .iter()
                        .any(|excluded| name == std::ffi::OsStr::new(excluded)))
            {
                continue;
            }
            let out = destination.join(name);
            let metadata = fs::symlink_metadata(&path)?;
            if metadata.file_type().is_symlink() {
                let target = fs::read_link(&path)?;
                recreate_symlink(&target, &out)?;
            } else if metadata.is_dir() {
                fs::create_dir_all(&out)?;
                visit(&path, &out, excluded_root_entries, false)?;
            } else if metadata.is_file() {
                fs::copy(&path, &out)?;
                fs::set_permissions(&out, metadata.permissions())?;
            }
        }
        Ok(())
    }
    visit(source, destination, excluded_root_entries, true)
}

fn copy_tree(source: &Path, destination: &Path) -> Result<()> {
    copy_tree_excluding_root(source, destination, &[])
}

fn tree_sha256(directory: &Path, prefix: &str) -> Result<String> {
    let mut hash = Sha256::new();
    let mut entries = fs::read_dir(directory)?
        .flatten()
        .map(|entry| entry.path())
        .collect::<Vec<_>>();
    entries.sort();
    for path in entries {
        let name = path
            .file_name()
            .context("tree entry has no name")?
            .to_string_lossy();
        let key = if prefix.is_empty() {
            name.to_string()
        } else {
            format!("{prefix}/{name}")
        };
        if key == "prepared.json" {
            continue;
        }
        let metadata = fs::symlink_metadata(&path)?;
        if metadata.file_type().is_symlink() {
            hash.update(format!("{key}@ {}\n", fs::read_link(&path)?.display()).as_bytes());
        } else if metadata.is_dir() {
            hash.update(format!("{key}/ {}\n", tree_sha256(&path, &key)?).as_bytes());
        } else if metadata.is_file() {
            hash.update(format!("{key} {}\n", sha256_file(&path)?).as_bytes());
        }
    }
    Ok(hash
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect())
}

fn host_target() -> Result<String> {
    pins::host_target()
}

fn android_wrapper(root: &Path, real_cc: &Path) -> Result<PathBuf> {
    let directory = root.join("target/xtask");
    fs::create_dir_all(&directory)?;
    let wrapper = directory.join("android-cc-wrapper");
    let script = format!(
        "#!/bin/sh\nset -eu\nreal={}\nsys_info=false\nlinux_source=false\nfor arg in \"$@\"; do\n  case \"$arg\" in\n    */build/sys-info-*/out/*) sys_info=true ;;\n    c/linux.c|*/c/linux.c) linux_source=true ;;\n  esac\ndone\nif [ \"$sys_info\" = true ] && [ \"$linux_source\" = true ]; then exec \"$real\" -Dindex=strchr \"$@\"; fi\nexec \"$real\" \"$@\"\n",
        shell_quote(&real_cc.to_string_lossy())
    );
    fs::write(&wrapper, script)?;
    set_executable(&wrapper, 0o700)?;
    Ok(wrapper)
}

fn shell_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}

fn cross_env(root: &Path, pins: &Pins, target: &str) -> Result<Vec<(String, String)>> {
    if target == host_target()? || target.ends_with("-pc-windows-gnu") {
        return Ok(Vec::new());
    }
    if target.ends_with("-linux-android") || target.ends_with("-linux-androideabi") {
        let ndk = pins::find_ndk(&pins.legacy_android_ndk_revision).with_context(|| {
            format!(
                "Android NDK {} is unavailable",
                pins.legacy_android_ndk_revision
            )
        })?;
        let prebuilt = ndk.join("toolchains/llvm/prebuilt");
        let platform = fs::read_dir(&prebuilt)?
            .flatten()
            .map(|entry| entry.path())
            .min()
            .context("Android NDK has no prebuilt host")?;
        let bin = platform.join("bin");
        let compiler = if target == SUPPORTED_TERMUX {
            format!("armv7a-linux-androideabi{ANDROID_API}-clang")
        } else {
            let machine = target.split('-').next().unwrap_or_default();
            format!("{machine}-linux-android{ANDROID_API}-clang")
        };
        let cc = bin.join(compiler);
        let ar = bin.join("llvm-ar");
        if !cc.is_file() || !ar.is_file() {
            bail!("Android NDK lacks compiler/ar for {target}");
        }
        let wrapper = android_wrapper(root, &cc)?;
        let suffix = target.replace('-', "_");
        return Ok(vec![
            (
                format!(
                    "CARGO_TARGET_{}_LINKER",
                    target.replace('-', "_").to_ascii_uppercase()
                ),
                cc.to_string_lossy().into_owned(),
            ),
            (
                format!("CC_{suffix}"),
                wrapper.to_string_lossy().into_owned(),
            ),
            (format!("AR_{suffix}"), ar.to_string_lossy().into_owned()),
        ]);
    }
    bail!("no cross environment is defined for unsupported release target {target}")
}

fn dist_files(directory: &Path) -> Result<Vec<(String, PathBuf)>> {
    fn visit(root: &Path, directory: &Path, out: &mut Vec<(String, PathBuf)>) -> Result<()> {
        if !directory.is_dir() {
            return Ok(());
        }
        let mut entries = fs::read_dir(directory)?
            .flatten()
            .map(|entry| entry.path())
            .collect::<Vec<_>>();
        entries.sort();
        for path in entries {
            if path.is_dir() {
                visit(root, &path, out)?;
            } else if path.is_file() {
                let relative = path
                    .strip_prefix(root)?
                    .to_string_lossy()
                    .replace('\\', "/");
                out.push((format!("/{relative}"), path));
            }
        }
        Ok(())
    }
    let mut out = Vec::new();
    visit(directory, directory, &mut out)?;
    Ok(out)
}

fn dist_sha256(directory: &Path) -> Result<String> {
    let mut hash = Sha256::new();
    for (path, file) in dist_files(directory)? {
        hash.update(format!("{path} {}\n", sha256_file(&file)?).as_bytes());
    }
    Ok(hash
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect())
}

fn fetch(root: &Path, url: &str, destination: &Path, what: &str) -> Result<()> {
    println!("fetching {what}");
    let destination_text = destination.to_str().context("download path is not UTF-8")?;
    command(root, "curl", &["-sSfL", "-o", destination_text, url], &[])
}

fn dependency_table(root: &Path, pins: &Pins) -> Result<Vec<u8>> {
    let cache = root.join("dist/dependencies");
    fs::create_dir_all(&cache)?;
    let checksum_file = cache.join(format!("node-{}-SHASUMS256.txt", pins.node_build));
    if !checksum_file.is_file() {
        fetch(
            root,
            &format!(
                "https://nodejs.org/dist/v{0}/SHASUMS256.txt",
                pins.node_build
            ),
            &checksum_file,
            &format!("Node {} checksums", pins.node_build),
        )?;
    }
    let checksums = fs::read_to_string(&checksum_file)?;
    let mut node = serde_json::Map::new();
    for (arch, archive) in [("x86_64", "linux-x64"), ("aarch64", "linux-arm64")] {
        let name = format!("node-v{}-{archive}.tar.gz", pins.node_build);
        let digest = checksums
            .lines()
            .find_map(|line| {
                let mut parts = line.split_whitespace();
                let digest = parts.next()?;
                let file = parts.next()?;
                (file == name).then_some(digest.to_string())
            })
            .with_context(|| format!("Node {} publishes no {name}", pins.node_build))?;
        node.insert(
            arch.into(),
            json!({"url": format!("https://nodejs.org/dist/v{0}/{name}", pins.node_build), "sha256": digest}),
        );
    }
    let value = json!({
        "node": {"version": pins.node_build, "artifacts": Value::Object(node)},
        "node_runtime_minimum": pins.node_runtime_minimum.parse::<u64>()?,
        "browser": {
            "provider": "Chrome for Testing",
            "version": pins.chrome_for_testing,
            "artifacts": {
                "win64": {
                    "url": format!(
                        "https://storage.googleapis.com/chrome-for-testing-public/{0}/win64/chrome-win64.zip",
                        pins.chrome_for_testing
                    ),
                    "sha256": pins.chrome_for_testing_win64_sha256
                }
            }
        },
        "octofs": {
            "version": pins.octofs_release,
            "tag_commit": pins.octofs_tag_commit,
            "artifacts": {
                "windows_x86_64": {"sha256": pins.octofs_x64_windows_sha256},
                "windows_aarch64": {"sha256": pins.octofs_arm64_windows_sha256},
                "linux_x86_64": {"sha256": pins.octofs_x64_linux_sha256},
                "linux_aarch64": {"sha256": pins.octofs_arm64_linux_sha256}
            }
        },
        "terminal": {
            "provider": "@mako10k/mcp-shell-server",
            "version": pins.mcp_shell_server_release,
            "tag_commit": pins.mcp_shell_server_tag_commit,
            "tarball_sha256": pins.mcp_shell_server_sha256,
            "node_pty": pins.node_pty_release
        },
        "cloudflared": {"version": pins.cloudflared_linux_release},
    });
    Ok(format!("{}\n", serde_json::to_string_pretty(&value)?).into_bytes())
}

fn edge_compatibility_date(root: &Path) -> Result<String> {
    let text = fs::read_to_string(root.join("edge/wrangler.jsonc"))?;
    let marker = "\"compatibility_date\"";
    let start = text
        .find(marker)
        .context("wrangler.jsonc has no compatibility_date")?
        + marker.len();
    let after = &text[start..];
    let colon = after.find(':').context("compatibility_date has no value")?;
    let value = after[colon + 1..].trim_start();
    let value = value
        .strip_prefix('"')
        .context("compatibility_date is not quoted")?;
    Ok(value
        .split('"')
        .next()
        .context("compatibility_date is unterminated")?
        .to_string())
}

pub fn build_edge_only(root: &Path, pins: &Pins, target: Option<&str>) -> Result<PathBuf> {
    contract_codegen::sync(root, pins, false)?;
    gates::verify_edge_recovery_boundaries(root)?;
    let pnpm = capture(root, "pnpm", &["--version"])?;
    if pnpm != pins.pnpm_build {
        bail!(
            "Edge-only build requires pnpm {}, found {pnpm}",
            pins.pnpm_build
        );
    }
    let node = capture(root, "node", &["--version"])?;
    let node_major = node
        .trim_start_matches('v')
        .split('.')
        .next()
        .context("Node version has no major component")?
        .parse::<u64>()?;
    let node_runtime_minimum = pins.node_runtime_minimum.parse::<u64>()?;
    if node_major < node_runtime_minimum {
        bail!("Edge-only build requires Node >= {node_runtime_minimum}, found {node}");
    }
    command(
        root,
        "pnpm",
        &["install", "--frozen-lockfile", "--ignore-scripts"],
        &[],
    )?;
    command(
        root,
        "pnpm",
        &[
            "--filter",
            "repository-runtime-edge",
            "exec",
            "tsc",
            "--noEmit",
        ],
        &[],
    )?;
    command(
        root,
        "pnpm",
        &["--filter", "repository-runtime-ui", "exec", "vite", "build"],
        &[],
    )?;
    command(
        root,
        "pnpm",
        &[
            "--filter",
            "repository-runtime-edge",
            "exec",
            "esbuild",
            "src/worker.ts",
            "--bundle",
            "--format=esm",
            "--platform=browser",
            "--external:cloudflare:workers",
            "--target=es2023",
            "--outfile=dist/worker.js",
        ],
        &[],
    )?;

    let ui = root.join("ui/dist");
    if dist_files(&ui)?.is_empty() {
        bail!("ui/dist is empty after Edge-only UI build");
    }
    let worker_file = root.join("edge/dist/worker.js");
    if !worker_file.is_file() {
        bail!("edge/dist/worker.js is missing after Edge-only Worker build");
    }
    let contract_digest = sha256_file(&root.join("CONTRACT.json"))?;
    let mut worker = fs::read(&worker_file)?;
    worker.extend_from_slice(
        format!("\nvoid {};\n", serde_json::to_string(&contract_digest)?).as_bytes(),
    );

    let payload = root.join("setup/payload");
    if payload.exists() {
        fs::remove_dir_all(&payload)?;
    }
    fs::create_dir_all(&payload)?;
    copy_tree(&ui, &payload.join("assets"))?;
    fs::write(payload.join("worker.mjs"), &worker)?;
    fs::copy(root.join("CONTRACT.json"), payload.join("CONTRACT.json"))?;
    fs::write(
        payload.join("edge.json"),
        format!(
            "{}\n",
            serde_json::to_string_pretty(
                &json!({"compatibility_date": edge_compatibility_date(root)?})
            )?
        ),
    )?;

    let target = target.map(str::to_string).unwrap_or(host_target()?);
    let env = cross_env(root, pins, &target)?;
    let host = host_target()?;
    let helper = if target == host {
        command(
            root,
            "cargo",
            &["build", "--release", "--locked", "-p", "repository-setup"],
            &env,
        )?;
        root.join("target/release")
            .join(if target.contains("windows") {
                "repository-setup.exe"
            } else {
                "repository-setup"
            })
    } else {
        command(
            root,
            "cargo",
            &[
                "build",
                "--release",
                "--locked",
                "-p",
                "repository-setup",
                "--target",
                &target,
            ],
            &env,
        )?;
        let file = if target.contains("windows") {
            "repository-setup.exe"
        } else {
            "repository-setup"
        };
        root.join("target").join(&target).join("release").join(file)
    };
    if !helper.is_file() {
        bail!("Edge-only update helper was not built for target {target}");
    }
    println!(
        "edge-only build ok target={target} worker_sha256={} helper_sha256={}",
        sha256_bytes(&worker),
        sha256_file(&helper)?
    );
    Ok(helper)
}

fn checkpoint_store(root: &Path, pins: &Pins) -> Result<Option<crate::checkpoint::Store>> {
    let token = match std::env::var("GITHUB_TOKEN") {
        Ok(token) if !token.is_empty() => token,
        _ => {
            println!("release checkpoints disabled: GITHUB_TOKEN is unavailable");
            return Ok(None);
        }
    };
    let status = capture(
        root,
        "git",
        &["status", "--porcelain=v1", "--untracked-files=all"],
    )?;
    if !status.trim().is_empty() {
        println!("release checkpoints disabled: source worktree is not clean");
        return Ok(None);
    }
    Ok(Some(crate::checkpoint::Store::open(&pins.version, token)?))
}

fn checkpoint_provenance(
    root: &Path,
    pins: &Pins,
    stage: &str,
    target: &str,
    input_sha256: &str,
) -> Result<Value> {
    Ok(json!({
        "schema": 1,
        "release_version": pins.version,
        "stage": stage,
        "source_commit": capture(root, "git", &["rev-parse", "HEAD"] )?,
        "source_tree": capture(root, "git", &["rev-parse", "HEAD^{tree}"] )?,
        "contract_sha256": sha256_file(&root.join("CONTRACT.json"))?,
        "target": target,
        "input_sha256": input_sha256,
        "toolchain": {
            "rust": pins.rust,
            "node": pins.node_build,
            "pnpm": pins.pnpm_build,
            "android_ndk": pins.legacy_android_ndk_revision,
        },
    }))
}

fn runner_checkpoint_input(root: &Path, pins: &Pins, target: &str) -> Result<String> {
    Ok(sha256_bytes(
        format!(
            "stage=runner\nrust={}\ntarget={}\nandroid_ndk={}\ncargo_lock={}\n",
            pins.rust,
            target,
            pins.legacy_android_ndk_revision,
            sha256_file(&root.join("Cargo.lock"))?,
        )
        .as_bytes(),
    ))
}

pub fn build(root: &Path, pins: &Pins) -> Result<()> {
    build_selected(root, pins, &pins.legacy_targets)
}

pub fn build_target(root: &Path, pins: &Pins, target: &str) -> Result<()> {
    if !pins
        .legacy_targets
        .iter()
        .any(|candidate| candidate == target)
    {
        bail!("unsupported release target {target}");
    }
    build_selected(root, pins, &[target.to_string()])
}

fn developer_progress(stage: u8, label: &str, next: &str) {
    println!(
        "DEVELOPER_PROGRESS {}",
        json!({
            "stage": stage,
            "stages": 5,
            "label": label,
            "next": next,
        })
    );
}

fn build_selected(root: &Path, pins: &Pins, targets: &[String]) -> Result<()> {
    developer_progress(
        1,
        "Release preflight",
        "UI + Edge build → Runner release build → setup/package → verify",
    );
    gates::verify_pins(root, pins)?;
    contract_codegen::sync(root, pins, false)?;
    let checkpoints = checkpoint_store(root, pins)?;
    developer_progress(
        2,
        "UI + Edge build",
        "Runner release build → setup/package → verify",
    );
    command(
        root,
        "pnpm",
        &["--filter", "repository-runtime-ui", "exec", "vite", "build"],
        &[],
    )?;
    command(
        root,
        "pnpm",
        &[
            "--filter",
            "repository-runtime-edge",
            "exec",
            "wrangler",
            "deploy",
            "--dry-run",
            "--outdir",
            "dist",
        ],
        &[],
    )?;
    let ui = root.join("ui/dist");
    if dist_files(&ui)?.is_empty() {
        bail!("ui/dist is empty after Vite build");
    }
    for target in targets {
        developer_progress(
            3,
            &format!("{target} Runner release build"),
            &format!("{target} setup/package → verify"),
        );
        let out = root
            .join("dist/runner")
            .join(target)
            .join(&pins.runner_binary_name);
        let checkpoint_input = runner_checkpoint_input(root, pins, target)?;
        let provenance = checkpoint_provenance(root, pins, "runner", target, &checkpoint_input)?;
        let restored = match checkpoints.as_ref() {
            Some(store) => matches!(
                store.restore(&provenance, &out)?,
                crate::checkpoint::Restore::Restored
            ),
            None => false,
        };
        if restored {
            println!(
                "runner checkpoint restored target={target} sha256={}",
                sha256_file(&out)?
            );
            continue;
        }

        let env = cross_env(root, pins, target)?;
        let mut args = vec![
            "build",
            "--release",
            "--locked",
            "-p",
            "repository-runner",
            "--target",
            target.as_str(),
        ];
        let shim_config;
        if target.ends_with("-linux-android") || target.ends_with("-linux-androideabi") {
            let shim = root.join("build-support/android-arboard-shim");
            if !shim.join("Cargo.toml").is_file() {
                bail!(
                    "Android arboard build shim is missing at {}",
                    shim.display()
                );
            }
            shim_config = format!(
                "paths=[{}]",
                serde_json::to_string(&shim.to_string_lossy().to_string())?
            );
            args.push("--config");
            args.push(&shim_config);
        }
        command(root, "cargo", &args, &env)?;
        let binary = root
            .join("target")
            .join(target)
            .join("release")
            .join(&pins.runner_binary_name);
        fs::create_dir_all(out.parent().context("runner output has no parent")?)?;
        fs::copy(&binary, &out).with_context(|| format!("cannot stage Runner for {target}"))?;
        set_executable(&out, 0o755)?;
        if let Some(store) = checkpoints.as_ref() {
            store.publish(&provenance, &out)?;
        }
        println!("runner ok target={target} sha256={}", sha256_file(&out)?);
    }

    let contract_digest = sha256_file(&root.join("CONTRACT.json"))?;
    let worker_file = root.join("edge/dist/worker.js");
    if !worker_file.is_file() {
        bail!("edge/dist/worker.js is missing after Worker build");
    }
    let worker_module = fs::read(&worker_file)?;
    let dependencies = dependency_table(root, pins)?;
    let compatibility_date = edge_compatibility_date(root)?;
    for target in targets {
        developer_progress(4, &format!("{target} setup/package"), "verify");
        stage_setup_payload(
            root,
            pins,
            target,
            &worker_module,
            &contract_digest,
            &dependencies,
            &compatibility_date,
        )?;
        let input_sha256 = tree_sha256(&root.join("setup/payload"), "")?;
        let provenance = checkpoint_provenance(root, pins, "setup", target, &input_sha256)?;
        let file_name = format!("repository-setup-{}-{}", pins.version, platform(target)?);
        let destination = root.join("dist/setup").join(target).join(&file_name);
        let restored = match checkpoints.as_ref() {
            Some(store) => matches!(
                store.restore(&provenance, &destination)?,
                crate::checkpoint::Restore::Restored
            ),
            None => false,
        };
        if restored {
            println!(
                "setup checkpoint restored target={target} sha256={}",
                sha256_file(&destination)?
            );
            continue;
        }

        let env = cross_env(root, pins, target)?;
        command(
            root,
            "cargo",
            &[
                "build",
                "--release",
                "--locked",
                "-p",
                "repository-setup",
                "--target",
                target,
            ],
            &env,
        )?;
        let built = root
            .join("target")
            .join(target)
            .join("release/repository-setup");
        fs::create_dir_all(
            destination
                .parent()
                .context("setup target output has no parent")?,
        )?;
        fs::copy(&built, &destination)?;
        set_executable(&destination, 0o755)?;
        if let Some(store) = checkpoints.as_ref() {
            store.publish(&provenance, &destination)?;
        }
        println!(
            "setup build ok target={target} sha256={}",
            sha256_file(&destination)?
        );
    }

    Ok(())
}

fn packaged_mcpls(root: &Path, pins: &Pins) -> Result<PathBuf> {
    let install_root = root
        .join("target/xtask")
        .join(format!("mcpls-{}", pins.mcpls_release));
    let binary = install_root.join("bin/mcpls");
    if binary.is_file() {
        return Ok(binary);
    }
    fs::create_dir_all(&install_root)?;
    let install_root_text = install_root
        .to_str()
        .context("mcpls install root is not UTF-8")?;
    command(
        root,
        "cargo",
        &[
            "install",
            "--locked",
            "--version",
            &pins.mcpls_release,
            "--root",
            install_root_text,
            "mcpls",
        ],
        &[],
    )?;
    if !binary.is_file() {
        bail!(
            "mcpls {} installation produced no binary",
            pins.mcpls_release
        );
    }
    Ok(binary)
}

fn verified_fetch(
    root: &Path,
    url: &str,
    destination: &Path,
    expected_sha256: &str,
    what: &str,
) -> Result<()> {
    if destination.is_file() {
        let actual = sha256_file(destination)?;
        if actual != expected_sha256 {
            bail!("cached {what} SHA-256 mismatch: expected {expected_sha256}, found {actual}");
        }
        return Ok(());
    }
    if let Some(parent) = destination.parent() {
        fs::create_dir_all(parent)?;
    }
    fetch(root, url, destination, what)?;
    let actual = sha256_file(destination)?;
    if actual != expected_sha256 {
        bail!("{what} SHA-256 mismatch: expected {expected_sha256}, found {actual}");
    }
    Ok(())
}

fn packaged_octofs_linux(root: &Path, pins: &Pins) -> Result<PathBuf> {
    let install_root = root
        .join("target/xtask")
        .join(format!("octofs-{}-linux-x64", pins.octofs_release));
    let binary = install_root.join("octofs");
    if binary.is_file() {
        return Ok(binary);
    }
    fs::create_dir_all(&install_root)?;
    let archive = root.join("dist/dependencies").join(format!(
        "octofs-{}-x86_64-unknown-linux-musl.tar.gz",
        pins.octofs_release
    ));
    let url = format!(
        "https://github.com/Muvon/octofs/releases/download/{0}/octofs-{0}-x86_64-unknown-linux-musl.tar.gz",
        pins.octofs_release
    );
    verified_fetch(
        root,
        &url,
        &archive,
        &pins.octofs_x64_linux_sha256,
        &format!("Octofs {}", pins.octofs_release),
    )?;
    let extract = install_root.join("extract");
    if extract.exists() {
        fs::remove_dir_all(&extract)?;
    }
    fs::create_dir_all(&extract)?;
    let archive_text = archive.to_string_lossy().into_owned();
    let extract_text = extract.to_string_lossy().into_owned();
    command(
        root,
        "tar",
        &["-xzf", &archive_text, "-C", &extract_text],
        &[],
    )?;
    let listing = capture(root, "tar", &["-tzf", &archive_text])?;
    let relative = listing
        .lines()
        .find(|line| *line == "octofs" || line.ends_with("/octofs"))
        .context("Octofs Linux archive contains no octofs binary")?;
    let source = extract.join(relative);
    if !source.is_file() {
        bail!("extracted Octofs binary is missing: {}", source.display());
    }
    fs::copy(&source, &binary)?;
    set_executable(&binary, 0o755)?;
    fs::remove_dir_all(&extract)?;
    Ok(binary)
}

fn packaged_node_linux_x64(root: &Path, pins: &Pins) -> Result<PathBuf> {
    let install_root = root
        .join("target/xtask")
        .join(format!("node-{}-linux-x64", pins.node_build));
    let binary = install_root.join("node");
    if binary.is_file() {
        return Ok(binary);
    }
    fs::create_dir_all(&install_root)?;
    let checksum_file = root
        .join("dist/dependencies")
        .join(format!("node-{}-SHASUMS256.txt", pins.node_build));
    if !checksum_file.is_file() {
        fetch(
            root,
            &format!(
                "https://nodejs.org/dist/v{}/SHASUMS256.txt",
                pins.node_build
            ),
            &checksum_file,
            &format!("Node {} checksums", pins.node_build),
        )?;
    }
    let archive_name = format!("node-v{}-linux-x64.tar.gz", pins.node_build);
    let expected = fs::read_to_string(&checksum_file)?
        .lines()
        .find_map(|line| {
            let mut fields = line.split_whitespace();
            let digest = fields.next()?;
            let name = fields.next()?;
            (name == archive_name).then_some(digest.to_owned())
        })
        .with_context(|| format!("Node {} publishes no {archive_name}", pins.node_build))?;
    let archive = root.join("dist/dependencies").join(&archive_name);
    verified_fetch(
        root,
        &format!(
            "https://nodejs.org/dist/v{}/{}",
            pins.node_build, archive_name
        ),
        &archive,
        &expected,
        &format!("Node {}", pins.node_build),
    )?;
    let extract = install_root.join("extract");
    if extract.exists() {
        fs::remove_dir_all(&extract)?;
    }
    fs::create_dir_all(&extract)?;
    let archive_text = archive.to_string_lossy().into_owned();
    let extract_text = extract.to_string_lossy().into_owned();
    command(
        root,
        "tar",
        &["-xzf", &archive_text, "-C", &extract_text],
        &[],
    )?;
    let listing = capture(root, "tar", &["-tzf", &archive_text])?;
    let relative = listing
        .lines()
        .find(|line| line.ends_with("/bin/node"))
        .context("Node Linux archive contains no bin/node")?;
    let source = extract.join(relative);
    fs::copy(&source, &binary)?;
    set_executable(&binary, 0o755)?;
    fs::remove_dir_all(&extract)?;
    let binary_text = binary.to_string_lossy().into_owned();
    let version = capture(root, &binary_text, &["--version"])?;
    if version.trim_start_matches('v') != pins.node_build {
        bail!(
            "packaged Linux Node version mismatch: expected {}, found {}",
            pins.node_build,
            version
        );
    }
    Ok(binary)
}

fn packaged_terminal_linux(root: &Path, pins: &Pins) -> Result<PathBuf> {
    if !cfg!(target_os = "linux") {
        bail!("Linux interactive-terminal payload must be built on a Linux release host");
    }
    let lock_sha = sha256_file(&root.join("setup/terminal/package-lock.json"))?;
    let install_root = root.join("target/xtask").join(format!(
        "mcp-shell-server-{}-linux-{}",
        pins.mcp_shell_server_release,
        &lock_sha[..12]
    ));
    let bundle = install_root.join("terminal.tar.gz");
    if bundle.is_file() {
        return Ok(bundle);
    }
    fs::create_dir_all(&install_root)?;

    let build_node = capture(root, "node", &["--version"])?;
    if build_node.trim_start_matches('v') != pins.node_build {
        bail!(
            "terminal payload build requires Node {}, found {}",
            pins.node_build,
            build_node
        );
    }
    let runtime_node = packaged_node_linux_x64(root, pins)?;

    let archive = root.join("dist/dependencies").join(format!(
        "mcp-shell-server-{}.tgz",
        pins.mcp_shell_server_release
    ));
    let url = format!(
        "https://registry.npmjs.org/@mako10k/mcp-shell-server/-/mcp-shell-server-{}.tgz",
        pins.mcp_shell_server_release
    );
    verified_fetch(
        root,
        &url,
        &archive,
        &pins.mcp_shell_server_sha256,
        &format!("mcp-shell-server {}", pins.mcp_shell_server_release),
    )?;

    let source = install_root.join("source");
    if source.exists() {
        fs::remove_dir_all(&source)?;
    }
    fs::create_dir_all(&source)?;
    let archive_text = archive.to_string_lossy().into_owned();
    let source_text = source.to_string_lossy().into_owned();
    command(
        root,
        "tar",
        &[
            "-xzf",
            &archive_text,
            "--strip-components=1",
            "-C",
            &source_text,
        ],
        &[],
    )?;
    fs::copy(
        root.join("setup/terminal/package.json"),
        source.join("package.json"),
    )?;
    fs::copy(
        root.join("setup/terminal/package-lock.json"),
        source.join("package-lock.json"),
    )?;
    fs::copy(&runtime_node, source.join("developer-node"))?;
    set_executable(&source.join("developer-node"), 0o755)?;

    command(
        root,
        "npm",
        &[
            "ci",
            "--omit=dev",
            "--ignore-scripts",
            "--prefix",
            &source_text,
        ],
        &[],
    )?;
    command(
        root,
        "npm",
        &[
            "rebuild",
            "node-pty",
            "--build-from-source",
            "--prefix",
            &source_text,
        ],
        &[],
    )?;

    let pty_package = source.join("node_modules/node-pty/package.json");
    let expression = format!(
        "require({}).version",
        serde_json::to_string(&pty_package.to_string_lossy())?
    );
    let node_pty_version = capture(root, "node", &["-p", &expression])?;
    if node_pty_version != pins.node_pty_release {
        bail!(
            "node-pty payload version mismatch: expected {}, found {}",
            pins.node_pty_release,
            node_pty_version
        );
    }
    if !source.join("developer-node").is_file()
        || !source.join("dist/index.js").is_file()
        || !source
            .join("node_modules/node-pty/build/Release/pty.node")
            .is_file()
    {
        bail!("Linux terminal payload is incomplete after node-pty rebuild");
    }
    command(
        root,
        "npm",
        &["audit", "--omit=dev", "--prefix", &source_text],
        &[],
    )?;
    let bundle_text = bundle.to_string_lossy().into_owned();
    command(
        root,
        "tar",
        &["-czf", &bundle_text, "-C", &source_text, "."],
        &[],
    )?;
    Ok(bundle)
}

fn stage_setup_payload(
    root: &Path,
    pins: &Pins,
    target: &str,
    worker_module: &[u8],
    contract_digest: &str,
    dependencies: &[u8],
    compatibility_date: &str,
) -> Result<String> {
    let payload = root.join("setup/payload");
    if payload.exists() {
        fs::remove_dir_all(&payload)?;
    }
    fs::create_dir_all(&payload)?;
    let tooling: Value =
        serde_json::from_slice(&fs::read(root.join("setup/tooling/package.json"))?)?;
    let tooling_dependencies = tooling
        .get("dependencies")
        .and_then(Value::as_object)
        .context("setup/tooling/package.json has no dependencies object")?;
    if tooling_dependencies.get("gitnexus").and_then(Value::as_str)
        != Some(pins.gitnexus_acceptance_release.as_str())
        || tooling_dependencies
            .get("mcp-shrimp-task-manager")
            .and_then(Value::as_str)
            != Some(pins.shrimp_release.as_str())
        || tooling_dependencies.get("pyright").and_then(Value::as_str)
            != Some(pins.pyright_release.as_str())
        || tooling_dependencies
            .get("chrome-devtools-mcp")
            .and_then(Value::as_str)
            != Some(pins.chrome_devtools_mcp_release.as_str())
    {
        bail!("setup engineering tool package pins do not match release.toml");
    }
    copy_tree(&root.join("ui/dist"), &payload.join("assets"))?;
    copy_tree(&root.join("skills"), &payload.join("skills"))?;
    let tooling_payload = payload.join("tooling");
    fs::create_dir_all(&tooling_payload)?;
    fs::copy(
        root.join("setup/tooling/package.json"),
        tooling_payload.join("package.json"),
    )?;
    fs::copy(
        root.join("setup/tooling/package-lock.json"),
        tooling_payload.join("package-lock.json"),
    )?;
    fs::copy(
        root.join("setup/tooling/patch-shrimp-zod4.mjs"),
        tooling_payload.join("patch-shrimp-zod4.mjs"),
    )?;
    if target == SUPPORTED_LINUX {
        fs::copy(packaged_mcpls(root, pins)?, payload.join("mcpls"))?;
        fs::copy(packaged_octofs_linux(root, pins)?, payload.join("octofs"))?;
        fs::copy(
            packaged_terminal_linux(root, pins)?,
            payload.join("terminal.tar.gz"),
        )?;
        fs::copy(
            crate::cloudflared::package(root, pins)?,
            payload.join("cloudflared"),
        )?;
    }
    let mut worker = worker_module.to_vec();
    worker.extend_from_slice(
        format!("\nvoid {};\n", serde_json::to_string(contract_digest)?).as_bytes(),
    );
    fs::write(payload.join("worker.mjs"), &worker)?;
    fs::copy(root.join("CONTRACT.json"), payload.join("CONTRACT.json"))?;
    fs::write(payload.join("dependencies.json"), dependencies)?;
    fs::write(
        payload.join("edge.json"),
        format!(
            "{}\n",
            serde_json::to_string_pretty(&json!({"compatibility_date": compatibility_date}))?
        ),
    )?;
    let runner = root
        .join("dist/runner")
        .join(target)
        .join(&pins.runner_binary_name);
    fs::copy(&runner, payload.join("runner"))?;
    sha256_file(&runner)
}

fn platform(target: &str) -> Result<&'static str> {
    match target {
        SUPPORTED_LINUX => Ok("linux-x86_64"),
        SUPPORTED_TERMUX => Ok("termux-armv7"),
        _ => bail!("unsupported release target {target}"),
    }
}

fn universal_header(pins: &Pins, payloads: &BTreeMap<String, Value>) -> Result<Vec<u8>> {
    let linux = payloads
        .get(SUPPORTED_LINUX)
        .context("universal installer missing Linux x86_64 payload")?;
    let termux = payloads
        .get(SUPPORTED_TERMUX)
        .context("universal installer missing Termux ARMv7 payload")?;
    if payloads.len() != 2 {
        bail!("universal installer must contain exactly two supported payloads");
    }
    fn branch(value: &Value) -> Result<String> {
        Ok(format!(
            "payload_offset='{:>20}'; payload_bytes='{:>20}'; payload_sha256='{}'",
            value
                .get("offset")
                .and_then(Value::as_u64)
                .context("payload offset missing")?,
            value
                .get("bytes")
                .and_then(Value::as_u64)
                .context("payload bytes missing")?,
            value
                .get("sha256")
                .and_then(Value::as_str)
                .context("payload sha256 missing")?,
        ))
    }
    let text = format!(
        "#!/bin/sh\nset -eu\numask 077\n\n# Remote Repository Runtime {} universal installer.\nrelease='{}'\nmachine=$(uname -m)\nis_termux=0\nif [ -n \"${{TERMUX_VERSION:-}}\" ]; then\n  is_termux=1\nelse\n  case \"${{PREFIX:-}}\" in\n    *com.termux*) is_termux=1 ;;\n  esac\nfi\n\ncase \"$is_termux:$machine\" in\n  0:x86_64) {} ;;\n  1:armv8l|1:armv7l|1:arm) {} ;;\n  *)\n    echo \"unsupported platform/architecture: termux=$is_termux machine=$machine\" >&2\n    echo \"supported: Linux x86_64, Termux/Android ARMv7\" >&2\n    exit 1\n    ;;\nesac\n\nfor command in tail head sha256sum chmod mktemp; do\n  command -v \"$command\" >/dev/null 2>&1 || {{ echo \"required base utility is missing: $command\" >&2; exit 1; }}\ndone\n\ntmp_root=${{TMPDIR:-}}\nif [ -z \"$tmp_root\" ]; then\n  if [ -n \"${{PREFIX:-}}\" ]; then tmp_root=\"$PREFIX/tmp\"; else tmp_root=/tmp; fi\nfi\nmkdir -p \"$tmp_root\"\ntmp=$(mktemp \"$tmp_root/repository-runtime-{}.XXXXXX\")\ncleanup() {{ rm -f \"$tmp\"; }}\ntrap cleanup EXIT HUP INT TERM\n\npayload_start=$((payload_offset + 1))\ntail -c +\"$payload_start\" \"$0\" | head -c \"$payload_bytes\" > \"$tmp\"\nactual=$(sha256sum \"$tmp\")\nactual=${{actual%% *}}\nif [ \"$actual\" != \"$payload_sha256\" ]; then echo \"embedded setup payload failed SHA-256 verification\" >&2; exit 1; fi\nchmod 700 \"$tmp\"\nset +e\n\"$tmp\" \"$@\"\nstatus=$?\nset -e\nexit \"$status\"\n",
        pins.version,
        pins.version,
        branch(linux)?,
        branch(termux)?,
        pins.version,
    );
    Ok(text.into_bytes())
}

pub fn verify_clean_source(root: &Path) -> Result<(String, String)> {
    let status = capture(
        root,
        "git",
        &["status", "--porcelain=v1", "--untracked-files=all"],
    )?;
    if !status.trim().is_empty() {
        bail!("installable packaging requires one clean committed source snapshot:\n{status}");
    }
    let commit = capture(root, "git", &["rev-parse", "HEAD"])?;
    let tree = capture(root, "git", &["rev-parse", "HEAD^{tree}"])?;
    println!("release source ok commit={commit} tree={tree}");
    Ok((commit, tree))
}

pub fn package_target(root: &Path, pins: &Pins, target: &str) -> Result<()> {
    let (source_commit, source_tree) = verify_clean_source(root)?;
    build_target(root, pins, target)?;
    let contract_digest = sha256_file(&root.join("CONTRACT.json"))?;
    let ui_digest = dist_sha256(&root.join("ui/dist"))?;
    let worker_file = root.join("edge/dist/worker.js");
    if !worker_file.is_file() {
        bail!("edge/dist/worker.js is missing after Worker build");
    }
    let worker_module = fs::read(&worker_file)?;
    let mut staged_worker = worker_module.clone();
    staged_worker.extend_from_slice(
        format!("\nvoid {};\n", serde_json::to_string(&contract_digest)?).as_bytes(),
    );
    let worker_digest = sha256_bytes(&staged_worker);
    let dependencies = dependency_table(root, pins)?;
    let dependencies_digest = sha256_bytes(&dependencies);
    let compatibility_date = edge_compatibility_date(root)?;

    let setup_file = format!("repository-setup-{}-{}", pins.version, platform(target)?);
    let setup = root.join("dist/setup").join(target).join(&setup_file);
    if !setup.is_file() {
        bail!("target-scoped build did not produce setup artifact for {target}");
    }
    let runner = root
        .join("dist/runner")
        .join(target)
        .join(&pins.runner_binary_name);
    let runner_digest = sha256_file(&runner)?;
    let setup_bytes = fs::metadata(&setup)?.len();
    let setup_digest = sha256_file(&setup)?;

    let release_dir = root.join("dist/release");
    fs::create_dir_all(&release_dir)?;
    let distribution_name = format!(
        "repository-runtime-{}-{}.run",
        pins.version,
        platform(target)?
    );
    let distribution = release_dir.join(&distribution_name);
    fs::copy(&setup, &distribution)?;
    set_executable(&distribution, 0o755)?;
    let distribution_bytes = fs::metadata(&distribution)?.len();
    let distribution_digest = sha256_file(&distribution)?;
    if distribution_bytes != setup_bytes || distribution_digest != setup_digest {
        bail!("target-scoped release artifact differs from its verified setup payload");
    }

    let metadata = json!({
        "version": pins.version,
        "source_commit": source_commit,
        "source_tree": source_tree,
        "contract_sha256": contract_digest,
        "ui_dist_sha256": ui_digest,
        "worker_sha256": worker_digest,
        "compatibility_date": compatibility_date,
        "dependencies_sha256": dependencies_digest,
        "release_target": target,
        "targets": {
            target: {
                "file": setup_file,
                "platform": platform(target)?,
                "bytes": setup_bytes,
                "sha256": setup_digest,
                "runner_sha256": runner_digest,
            }
        },
        "distribution": {
            "file": distribution_name,
            "target": target,
            "bytes": distribution_bytes,
            "sha256": distribution_digest,
        },
    });
    let metadata_path = root.join("dist/setup/release.json");
    fs::create_dir_all(
        metadata_path
            .parent()
            .context("release metadata path has no parent")?,
    )?;
    fs::write(
        &metadata_path,
        format!("{}\n", serde_json::to_string_pretty(&metadata)?),
    )?;
    println!(
        "package ok artifact={} sha256={distribution_digest} target={target}",
        distribution.display()
    );
    Ok(())
}

pub fn package(root: &Path, pins: &Pins) -> Result<()> {
    let (source_commit, source_tree) = verify_clean_source(root)?;
    build(root, pins)?;
    let contract_digest = sha256_file(&root.join("CONTRACT.json"))?;
    let ui_digest = dist_sha256(&root.join("ui/dist"))?;
    let worker_file = root.join("edge/dist/worker.js");
    if !worker_file.is_file() {
        bail!("edge/dist/worker.js is missing after Worker build");
    }
    let worker_module = fs::read(&worker_file)?;
    let mut staged_worker = worker_module.clone();
    staged_worker.extend_from_slice(
        format!("\nvoid {};\n", serde_json::to_string(&contract_digest)?).as_bytes(),
    );
    let worker_digest = sha256_bytes(&staged_worker);
    let dependencies = dependency_table(root, pins)?;
    let dependencies_digest = sha256_bytes(&dependencies);
    let compatibility_date = edge_compatibility_date(root)?;
    let mut targets = serde_json::Map::new();
    for target in &pins.legacy_targets {
        let file_name = format!("repository-setup-{}-{}", pins.version, platform(target)?);
        let destination = root.join("dist/setup").join(target).join(&file_name);
        if !destination.is_file() {
            bail!("cargo xtask build did not produce setup artifact for {target}");
        }
        let runner = root
            .join("dist/runner")
            .join(target)
            .join(&pins.runner_binary_name);
        let runner_digest = sha256_file(&runner)?;
        let bytes = fs::metadata(&destination)?.len();
        let digest = sha256_file(&destination)?;
        targets.insert(
            target.clone(),
            json!({
                "file": file_name,
                "platform": platform(target)?,
                "bytes": bytes,
                "sha256": digest,
                "runner_sha256": runner_digest,
            }),
        );
    }
    if targets.len() != 2
        || !targets.contains_key(SUPPORTED_LINUX)
        || !targets.contains_key(SUPPORTED_TERMUX)
    {
        bail!("release metadata must contain exactly the two supported targets");
    }
    let mut payloads = BTreeMap::new();
    for target in &pins.legacy_targets {
        let entry = targets.get(target).context("target metadata missing")?;
        payloads.insert(
            target.clone(),
            json!({
                "offset": 0,
                "bytes": entry.get("bytes").and_then(Value::as_u64).context("setup bytes missing")?,
                "sha256": entry.get("sha256").and_then(Value::as_str).context("setup sha missing")?,
            }),
        );
    }
    let placeholder = universal_header(pins, &payloads)?;
    let mut offset = placeholder.len() as u64;
    for target in &pins.legacy_targets {
        let payload = payloads.get_mut(target).context("payload missing")?;
        payload["offset"] = Value::from(offset);
        offset += payload
            .get("bytes")
            .and_then(Value::as_u64)
            .context("payload bytes missing")?;
    }
    let header = universal_header(pins, &payloads)?;
    if header.len() != placeholder.len() {
        bail!("universal launcher changed length after offsets were materialized");
    }
    let release_dir = root.join("dist/release");
    fs::create_dir_all(&release_dir)?;
    let distribution_name = format!("repository-runtime-{}.run", pins.version);
    let distribution = release_dir.join(&distribution_name);
    let mut out = File::create(&distribution)?;
    out.write_all(&header)?;
    for target in &pins.legacy_targets {
        let entry = targets.get(target).context("target metadata missing")?;
        let file = root.join("dist/setup").join(target).join(
            entry
                .get("file")
                .and_then(Value::as_str)
                .context("setup file missing")?,
        );
        std::io::copy(&mut File::open(file)?, &mut out)?;
    }
    out.flush()?;
    set_executable(&distribution, 0o755)?;
    let distribution_bytes = fs::metadata(&distribution)?.len();
    if distribution_bytes != offset {
        bail!("universal distribution length {distribution_bytes} differs from expected {offset}");
    }
    let distribution_digest = sha256_file(&distribution)?;
    let metadata = json!({
        "version": pins.version,
        "source_commit": source_commit,
        "source_tree": source_tree,
        "contract_sha256": contract_digest,
        "ui_dist_sha256": ui_digest,
        "worker_sha256": worker_digest,
        "compatibility_date": compatibility_date,
        "dependencies_sha256": dependencies_digest,
        "targets": Value::Object(targets),
        "distribution": {
            "file": distribution_name,
            "bytes": distribution_bytes,
            "sha256": distribution_digest,
            "payloads": payloads,
        },
    });
    let metadata_path = root.join("dist/setup/release.json");
    fs::create_dir_all(
        metadata_path
            .parent()
            .context("release metadata path has no parent")?,
    )?;
    fs::write(
        &metadata_path,
        format!("{}\n", serde_json::to_string_pretty(&metadata)?),
    )?;
    println!(
        "package ok artifact={} sha256={distribution_digest} targets=2",
        distribution.display()
    );
    Ok(())
}

pub fn verify_release_target(root: &Path, pins: &Pins, target: &str) -> Result<Value> {
    developer_progress(5, &format!("{target} verify release"), "");
    gates::verify_pins(root, pins)?;
    contract_codegen::sync(root, pins, false)?;
    gates::verify_source_boundaries(root, pins)?;
    gates::verify_architecture_oracles(root)?;
    let metadata_path = root.join("dist/setup/release.json");
    let metadata: Value = serde_json::from_str(
        &fs::read_to_string(&metadata_path)
            .with_context(|| format!("cannot read {}", metadata_path.display()))?,
    )?;
    if metadata.get("version").and_then(Value::as_str) != Some(pins.version.as_str()) {
        bail!("release metadata version differs from release.toml");
    }
    if metadata.get("release_target").and_then(Value::as_str) != Some(target) {
        bail!("release metadata target differs from requested target");
    }
    let commit = capture(root, "git", &["rev-parse", "HEAD"])?;
    let tree = capture(root, "git", &["rev-parse", "HEAD^{tree}"])?;
    if metadata.get("source_commit").and_then(Value::as_str) != Some(commit.as_str())
        || metadata.get("source_tree").and_then(Value::as_str) != Some(tree.as_str())
    {
        bail!("release metadata does not identify the exact committed source snapshot");
    }
    let contract_digest = sha256_file(&root.join("CONTRACT.json"))?;
    if metadata.get("contract_sha256").and_then(Value::as_str) != Some(contract_digest.as_str()) {
        bail!("release contract SHA-256 is stale");
    }
    let targets = metadata
        .get("targets")
        .and_then(Value::as_object)
        .context("release targets missing")?;
    if targets.len() != 1 || !targets.contains_key(target) {
        bail!("target-scoped release metadata must contain exactly the selected target");
    }
    let entry = targets
        .get(target)
        .context("selected target absent from metadata")?;
    let setup = root.join("dist/setup").join(target).join(
        entry
            .get("file")
            .and_then(Value::as_str)
            .context("setup file missing")?,
    );
    let setup_bytes = entry
        .get("bytes")
        .and_then(Value::as_u64)
        .context("setup bytes missing")?;
    let setup_sha = entry
        .get("sha256")
        .and_then(Value::as_str)
        .context("setup sha missing")?;
    if fs::metadata(&setup)?.len() != setup_bytes || sha256_file(&setup)? != setup_sha {
        bail!("native setup artifact for {target} does not match release metadata");
    }
    let runner = root
        .join("dist/runner")
        .join(target)
        .join(&pins.runner_binary_name);
    if sha256_file(&runner)?
        != entry
            .get("runner_sha256")
            .and_then(Value::as_str)
            .context("runner sha missing")?
    {
        bail!("Runner artifact for {target} does not match release metadata");
    }
    let distribution = metadata
        .get("distribution")
        .context("distribution missing")?;
    if distribution.get("target").and_then(Value::as_str) != Some(target) {
        bail!("distribution target differs from requested target");
    }
    let artifact = root.join("dist/release").join(
        distribution
            .get("file")
            .and_then(Value::as_str)
            .context("distribution file missing")?,
    );
    let artifact_bytes = distribution
        .get("bytes")
        .and_then(Value::as_u64)
        .context("distribution bytes missing")?;
    let artifact_sha = distribution
        .get("sha256")
        .and_then(Value::as_str)
        .context("distribution sha missing")?;
    if fs::metadata(&artifact)?.len() != artifact_bytes
        || sha256_file(&artifact)? != artifact_sha
        || artifact_bytes != setup_bytes
        || artifact_sha != setup_sha
    {
        bail!("target-scoped distribution differs from its verified setup artifact");
    }
    if !is_executable(&artifact)? {
        bail!("target-scoped distribution is not executable");
    }
    println!(
        "release verified version={} commit={} tree={} artifact_sha256={} target={target}",
        pins.version, commit, tree, artifact_sha
    );
    Ok(metadata)
}

pub fn verify_release(root: &Path, pins: &Pins) -> Result<Value> {
    gates::verify_pins(root, pins)?;
    contract_codegen::sync(root, pins, false)?;
    gates::verify_source_boundaries(root, pins)?;
    gates::verify_architecture_oracles(root)?;
    let metadata_path = root.join("dist/setup/release.json");
    let metadata: Value = serde_json::from_str(
        &fs::read_to_string(&metadata_path)
            .with_context(|| format!("cannot read {}", metadata_path.display()))?,
    )?;
    if metadata.get("version").and_then(Value::as_str) != Some(pins.version.as_str()) {
        bail!("release metadata version differs from release.toml");
    }
    let commit = capture(root, "git", &["rev-parse", "HEAD"])?;
    let tree = capture(root, "git", &["rev-parse", "HEAD^{tree}"])?;
    if metadata.get("source_commit").and_then(Value::as_str) != Some(commit.as_str())
        || metadata.get("source_tree").and_then(Value::as_str) != Some(tree.as_str())
    {
        bail!("release metadata does not identify the exact committed source snapshot");
    }
    let contract_digest = sha256_file(&root.join("CONTRACT.json"))?;
    if metadata.get("contract_sha256").and_then(Value::as_str) != Some(contract_digest.as_str()) {
        bail!("release contract SHA-256 is stale");
    }
    let targets = metadata
        .get("targets")
        .and_then(Value::as_object)
        .context("release targets missing")?;
    if targets.len() != 2
        || !targets.contains_key(SUPPORTED_LINUX)
        || !targets.contains_key(SUPPORTED_TERMUX)
    {
        bail!("release metadata does not contain exactly the two supported targets");
    }
    for target in &pins.legacy_targets {
        let entry = targets
            .get(target)
            .context("supported target absent from metadata")?;
        let file = root.join("dist/setup").join(target).join(
            entry
                .get("file")
                .and_then(Value::as_str)
                .context("setup file missing")?,
        );
        if fs::metadata(&file)?.len()
            != entry
                .get("bytes")
                .and_then(Value::as_u64)
                .context("setup bytes missing")?
            || sha256_file(&file)?
                != entry
                    .get("sha256")
                    .and_then(Value::as_str)
                    .context("setup sha missing")?
        {
            bail!("native setup artifact for {target} does not match release metadata");
        }
    }
    let distribution = metadata
        .get("distribution")
        .context("universal distribution missing")?;
    let universal = root.join("dist/release").join(
        distribution
            .get("file")
            .and_then(Value::as_str)
            .context("distribution file missing")?,
    );
    let bytes = fs::metadata(&universal)?.len();
    if bytes
        != distribution
            .get("bytes")
            .and_then(Value::as_u64)
            .context("distribution bytes missing")?
        || sha256_file(&universal)?
            != distribution
                .get("sha256")
                .and_then(Value::as_str)
                .context("distribution sha missing")?
    {
        bail!("universal distribution differs from release metadata");
    }
    if !is_executable(&universal)? {
        bail!("universal distribution is not executable");
    }
    let payloads = distribution
        .get("payloads")
        .and_then(Value::as_object)
        .context("distribution payloads missing")?;
    if payloads.len() != 2 {
        bail!("universal distribution has an extra/missing payload");
    }
    let mut expected_offset = None;
    for target in &pins.legacy_targets {
        let setup = targets.get(target).unwrap();
        let payload = payloads
            .get(target)
            .context("distribution missing target payload")?;
        let offset = payload
            .get("offset")
            .and_then(Value::as_u64)
            .context("payload offset missing")?;
        let length = payload
            .get("bytes")
            .and_then(Value::as_u64)
            .context("payload bytes missing")?;
        let digest = payload
            .get("sha256")
            .and_then(Value::as_str)
            .context("payload sha missing")?;
        if length
            != setup
                .get("bytes")
                .and_then(Value::as_u64)
                .unwrap_or_default()
            || digest
                != setup
                    .get("sha256")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
            || range_sha256(&universal, offset, length)? != digest
        {
            bail!("embedded payload for {target} differs from native setup artifact");
        }
        if expected_offset.is_some_and(|expected| expected != offset) {
            bail!("embedded payload for {target} is not contiguous");
        }
        expected_offset = Some(offset + length);
    }
    if expected_offset != Some(bytes) {
        bail!("universal distribution has trailing/missing payload bytes");
    }
    let first_offset = payloads
        .get(&pins.legacy_targets[0])
        .and_then(|value| value.get("offset"))
        .and_then(Value::as_u64)
        .context("first payload offset missing")?;
    let mut header = vec![0u8; usize::try_from(first_offset)?];
    File::open(&universal)?.read_exact(&mut header)?;
    let header = String::from_utf8(header).context("universal launcher is not UTF-8")?;
    if !header.starts_with("#!/bin/sh\n")
        || !header.contains(&format!(
            "Remote Repository Runtime {} universal installer",
            pins.version
        ))
        || header.contains("Linux aarch64")
    {
        bail!("universal launcher is stale or advertises an unsupported third target");
    }
    println!(
        "release verified version={} commit={} tree={} artifact_sha256={} targets=2",
        pins.version,
        commit,
        tree,
        distribution
            .get("sha256")
            .and_then(Value::as_str)
            .unwrap_or_default()
    );
    Ok(metadata)
}
