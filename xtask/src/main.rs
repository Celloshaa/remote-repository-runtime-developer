mod build_release;
mod contract_codegen;
#[path = "../../runner/src/engineering.rs"]
mod engineering;
mod gates;
mod pins;

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, bail};
use semver::Version;
use serde_json::Value;

fn main() {
    if let Err(error) = run() {
        eprintln!("xtask failed: {error:#}");
        std::process::exit(1);
    }
}

fn run() -> Result<()> {
    let mut args = env::args().skip(1);
    let command = args.next().unwrap_or_else(|| "help".to_string());
    let rest = args.collect::<Vec<_>>();
    match command.as_str() {
        "help" | "-h" | "--help" => help(),
        "version" => version_command(&rest),
        "sync" => sync(),
        "check" => check(),
        "engineering-review" => engineering_review(&rest),
        "model-eval" => model_eval(),
        "edge-build" => edge_build(&rest),
        "test" => test(),
        other => bail!(
            "unknown xtask command {other:?}; this product is Windows-only; run `cargo xtask help`"
        ),
    }
}

fn help() -> Result<()> {
    println!(
        "cargo xtask <command>\n\n\
         commands:\n\
           version <X.Y.Z>                     set the next SemVer release across authorities\n\
           sync                                regenerate contract-derived wire types\n\
           engineering-review EVIDENCE.json    validate declared decision proof without storing state\n\
           model-eval                          run MCP model-comprehension golden selection gate\n\
           check                               run source/static gates without executable builds or full test suites\n\
           edge-build [--target TARGET]        build the Windows onboarding/Edge helper\n\
           test                                run full repository verification after source checks"
    );
    Ok(())
}

fn root() -> Result<PathBuf> {
    let output = Command::new("git")
        .args(["rev-parse", "--show-toplevel"])
        .output()
        .context("cannot locate Git worktree")?;
    if !output.status.success() {
        bail!("xtask must run inside the canonical Git worktree");
    }
    Ok(PathBuf::from(String::from_utf8(output.stdout)?.trim()))
}

fn release_identity() -> Result<String> {
    let root = root()?;
    let text = fs::read_to_string(root.join("release.toml"))?;
    let value = text
        .lines()
        .find_map(|line| line.trim().strip_prefix("version = \"")?.strip_suffix('"'))
        .context("release.toml has no release version")?;
    let parts = value.split('.').collect::<Vec<_>>();
    if !(parts.len() == 2 || parts.len() == 3)
        || parts
            .iter()
            .any(|part| part.is_empty() || !part.chars().all(|c| c.is_ascii_digit()))
    {
        bail!("release.toml version must be numeric X.Y or X.Y.Z");
    }
    Ok(value.to_owned())
}

fn release_version() -> Result<Version> {
    let identity = release_identity()?;
    let normalized = if identity.matches('.').count() == 1 {
        format!("{identity}.0")
    } else {
        identity
    };
    Version::parse(&normalized).context("release.toml version cannot be normalized to SemVer")
}

fn replace_once(path: &Path, before: &str, after: &str) -> Result<()> {
    let text =
        fs::read_to_string(path).with_context(|| format!("cannot read {}", path.display()))?;
    let count = text.matches(before).count();
    if count != 1 {
        bail!(
            "{} expected exactly one {:?}, found {count}",
            path.display(),
            before
        );
    }
    fs::write(path, text.replacen(before, after, 1))?;
    Ok(())
}

fn update_json_version(path: &Path, version: &Version) -> Result<()> {
    let mut json: Value = serde_json::from_str(&fs::read_to_string(path)?)?;
    json["version"] = Value::String(version.to_string());
    fs::write(path, format!("{}\n", serde_json::to_string_pretty(&json)?))?;
    Ok(())
}

fn replace_exact_version_strings(value: &mut Value, old: &str, new: &str) {
    match value {
        Value::String(text) => {
            if text == old {
                *text = new.to_string();
            }
        }
        Value::Array(items) => items
            .iter_mut()
            .for_each(|item| replace_exact_version_strings(item, old, new)),
        Value::Object(map) => map
            .values_mut()
            .for_each(|item| replace_exact_version_strings(item, old, new)),
        _ => {}
    }
}

fn version_command(args: &[String]) -> Result<()> {
    if args.len() != 1 {
        bail!("usage: cargo xtask version <X.Y.Z>");
    }
    let next = Version::parse(&args[0]).context("new release version must be SemVer X.Y.Z")?;
    if !next.pre.is_empty() || !next.build.is_empty() {
        bail!("normal product releases use SemVer X.Y.Z without prerelease/build metadata");
    }
    let current_identity = release_identity()?;
    let current = release_version()?;
    if next <= current {
        bail!("new release {next} must be greater than current {current}");
    }
    let root = root()?;
    replace_once(
        &root.join("release.toml"),
        &format!("version = \"{current_identity}\""),
        &format!("version = \"{next}\""),
    )?;
    replace_once(
        &root.join("Cargo.toml"),
        &format!("version = \"{current}\""),
        &format!("version = \"{next}\""),
    )?;
    for path in ["package.json", "edge/package.json", "ui/package.json"] {
        update_json_version(&root.join(path), &next)?;
    }
    let contract_path = root.join("CONTRACT.json");
    let mut contract: Value = serde_json::from_str(&fs::read_to_string(&contract_path)?)?;
    contract["version"] = Value::String(next.to_string());
    contract["constants"]["serverVersion"] = Value::String(next.to_string());
    let old = current.to_string();
    let new = next.to_string();
    replace_exact_version_strings(&mut contract, &old, &new);
    fs::write(
        &contract_path,
        format!("{}\n", serde_json::to_string_pretty(&contract)?),
    )?;
    sync()?;
    println!("release version advanced {current} -> {next}");
    Ok(())
}

fn sync() -> Result<()> {
    let root = root()?;
    let pins = pins::load(&root)?;
    contract_codegen::sync(&root, &pins, true)?;
    Ok(())
}

fn engineering_review(args: &[String]) -> Result<()> {
    if args.len() != 1 {
        bail!("usage: cargo xtask engineering-review <evidence.json>");
    }
    let record: Value = serde_json::from_slice(&fs::read(&args[0])?)?;
    engineering::verify(&record)?;
    println!(
        "Declared engineering proof complete; semantic truth and omitted constraints require review"
    );
    Ok(())
}

fn model_eval() -> Result<()> {
    let root = root()?;
    gates::verify_model_comprehension_gate(&root)
}

fn check() -> Result<()> {
    let root = root()?;
    let pins = pins::load(&root)?;
    gates::verify_pins(&root, &pins)?;
    contract_codegen::sync(&root, &pins, false)?;
    gates::verify_source_boundaries(&root, &pins)?;
    gates::verify_edge_recovery_boundaries(&root)?;
    gates::verify_release_entrypoints(&root)?;
    gates::verify_architecture_oracles(&root)?;
    gates::verify_model_comprehension_gate(&root)?;
    gates::verify_engineering_evidence(&root)?;
    gates::run_static_toolchain(&root)?;
    Ok(())
}

fn edge_build(args: &[String]) -> Result<()> {
    let root = root()?;
    let pins = pins::load(&root)?;
    let target = match args {
        [] => None,
        [flag, target] if flag == "--target" => Some(target.as_str()),
        _ => bail!("usage: cargo xtask edge-build [--target TARGET]"),
    };
    if let Some(target) = target {
        let approved = target == pins.windows_release_target
            || pins
                .windows_conditional_targets
                .iter()
                .any(|candidate| candidate == target);
        if !approved || !target.ends_with("-pc-windows-msvc") {
            bail!("Windows helper target {target:?} is not approved");
        }
    }
    gates::verify_edge_recovery_boundaries(&root)?;
    let (commit, _) = build_release::verify_clean_source(&root)?;
    let helper = build_release::build_edge_only(&root, &pins, target)?;
    println!(
        "Windows edge helper source={commit} helper={}",
        helper.display()
    );
    Ok(())
}

fn test() -> Result<()> {
    check()?;
    let root = root()?;
    gates::run_full_verification(&root)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_rewrite_changes_only_exact_version_values() {
        let mut value = serde_json::json!({
            "version": "7.0.0",
            "loopback": "127.0.0.1",
            "sentence": "release 7.0.0 is historical"
        });
        replace_exact_version_strings(&mut value, "7.0.0", "8.0.0");
        assert_eq!(value["version"], "8.0.0");
        assert_eq!(value["loopback"], "127.0.0.1");
        assert_eq!(value["sentence"], "release 7.0.0 is historical");
    }
}
