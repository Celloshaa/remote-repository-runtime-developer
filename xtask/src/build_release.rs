use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use anyhow::{Context, Result, bail};
use serde_json::json;
use sha2::{Digest, Sha256};

use crate::contract_codegen;
use crate::gates;
use crate::pins::{self, Pins};

fn process(program: &str, args: &[&str]) -> Command {
    let mut command = if program == "pnpm" {
        let mut command = Command::new(if cfg!(windows) {
            "corepack.cmd"
        } else {
            "corepack"
        });
        command.arg("pnpm");
        command
    } else {
        Command::new(program)
    };
    command.args(args);
    command
}

fn command(root: &Path, program: &str, args: &[&str]) -> Result<()> {
    let status = process(program, args)
        .current_dir(root)
        .stdin(Stdio::inherit())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit())
        .status()
        .with_context(|| format!("cannot execute {program}"))?;
    if !status.success() {
        bail!("{program} {} exited with {status}", args.join(" "));
    }
    Ok(())
}

fn capture(root: &Path, program: &str, args: &[&str]) -> Result<String> {
    let output = process(program, args)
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

fn copy_tree(source: &Path, destination: &Path) -> Result<()> {
    if destination.exists() {
        fs::remove_dir_all(destination)?;
    }
    fs::create_dir_all(destination)?;

    fn visit(source: &Path, destination: &Path) -> Result<()> {
        let mut entries = fs::read_dir(source)?
            .flatten()
            .map(|entry| entry.path())
            .collect::<Vec<_>>();
        entries.sort();
        for path in entries {
            let name = path.file_name().context("path has no filename")?;
            let out = destination.join(name);
            let metadata = fs::symlink_metadata(&path)?;
            if metadata.file_type().is_symlink() {
                bail!(
                    "Windows release payload does not accept symbolic links: {}",
                    path.display()
                );
            }
            if metadata.is_dir() {
                fs::create_dir_all(&out)?;
                visit(&path, &out)?;
            } else if metadata.is_file() {
                fs::copy(&path, &out)?;
                fs::set_permissions(&out, metadata.permissions())?;
            }
        }
        Ok(())
    }

    visit(source, destination)
}

fn dist_files(directory: &Path) -> Result<Vec<PathBuf>> {
    fn visit(directory: &Path, out: &mut Vec<PathBuf>) -> Result<()> {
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
                visit(&path, out)?;
            } else if path.is_file() {
                out.push(path);
            }
        }
        Ok(())
    }

    let mut out = Vec::new();
    visit(directory, &mut out)?;
    Ok(out)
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

fn validate_windows_target(pins: &Pins, target: &str) -> Result<()> {
    let allowed = target == pins.windows_release_target
        || pins
            .windows_conditional_targets
            .iter()
            .any(|candidate| candidate == target);
    if !allowed || !target.ends_with("-pc-windows-msvc") {
        bail!("unsupported Windows release/helper target {target:?}");
    }
    Ok(())
}

pub fn build_edge_only(root: &Path, pins: &Pins, target: Option<&str>) -> Result<PathBuf> {
    contract_codegen::sync(root, pins, false)?;
    gates::verify_edge_recovery_boundaries(root)?;

    let pnpm = capture(root, "pnpm", &["--version"])?;
    if pnpm != pins.pnpm_build {
        bail!(
            "Windows Edge build requires pnpm {}, found {pnpm}",
            pins.pnpm_build
        );
    }
    let node = capture(root, "node", &["--version"])?
        .trim_start_matches('v')
        .to_string();
    if node != pins.node_build {
        bail!(
            "Windows Edge build requires Node {}, found {node}",
            pins.node_build
        );
    }

    command(
        root,
        "pnpm",
        &["install", "--frozen-lockfile", "--ignore-scripts"],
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
    )?;
    command(root, "node", &["ui/scripts/generate-pwa-icons.mjs"])?;
    command(
        root,
        "pnpm",
        &["--filter", "repository-runtime-ui", "exec", "vite", "build"],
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
    )?;

    let ui = root.join("ui/dist");
    if dist_files(&ui)?.is_empty() {
        bail!("ui/dist is empty after Windows UI build");
    }
    let worker_file = root.join("edge/dist/worker.js");
    if !worker_file.is_file() {
        bail!("edge/dist/worker.js is missing after Windows Worker build");
    }
    let contract_digest =
        contract_codegen::contract_digest(&fs::read(root.join("CONTRACT.json"))?)?;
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
    fs::write(
        payload.join("edge.json"),
        format!(
            "{}\n",
            serde_json::to_string_pretty(
                &json!({"compatibility_date": edge_compatibility_date(root)?})
            )?
        ),
    )?;

    let target = target.map(str::to_string).unwrap_or(pins::host_target()?);
    validate_windows_target(pins, &target)?;
    let host = pins::host_target()?;
    let helper = if target == host {
        command(
            root,
            "cargo",
            &["build", "--release", "--locked", "-p", "repository-setup"],
        )?;
        root.join("target/release/repository-setup.exe")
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
        )?;
        root.join("target")
            .join(&target)
            .join("release/repository-setup.exe")
    };
    if !helper.is_file() {
        bail!(
            "Windows onboarding helper was not built for target {target}: {}",
            helper.display()
        );
    }
    println!(
        "windows edge build ok target={target} worker_sha256={} helper_sha256={}",
        sha256_bytes(&worker),
        sha256_file(&helper)?
    );
    Ok(helper)
}

pub fn verify_clean_source(root: &Path) -> Result<(String, String)> {
    let status = capture(
        root,
        "git",
        &["status", "--porcelain=v1", "--untracked-files=all"],
    )?;
    if !status.trim().is_empty() {
        bail!(
            "installable Windows packaging requires one clean committed source snapshot:\n{status}"
        );
    }
    let commit = capture(root, "git", &["rev-parse", "HEAD"])?;
    let tree = capture(root, "git", &["rev-parse", "HEAD^{tree}"])?;
    println!("Windows release source ok commit={commit} tree={tree}");
    Ok((commit, tree))
}
