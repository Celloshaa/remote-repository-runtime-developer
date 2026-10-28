mod build_release;
mod checkpoint;
mod cloudflared;
mod contract_codegen;
#[path = "../../runner/src/engineering.rs"]
mod engineering;
mod gates;
mod pins;

use std::env;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use anyhow::{Context, Result, bail};
use semver::Version;
use serde_json::Value;

const XTASK_ENV: &str = "REPOSITORY_RUNTIME_XTASK";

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
        "build" => build(&rest),
        "edge-build" => edge_build(&rest),
        "test" => test(),
        "package" => package(&rest),
        "verify-release" => verify_release(&rest),
        "promote" => promote(&rest),
        "verify-deployment" => verify_deployment(&rest),
        other => bail!("unknown xtask command {other:?}; run `cargo xtask help`"),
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
           check                               run source/static/unit gates\n\
           build [--target TARGET]              build UI/Worker plus all or one supported Runner/setup target\n\
           edge-build [--target TARGET]        clean-source build of UI/Worker + Edge updater for host or one supported target; never builds Runner\n\
           test                                run repository verification gates\n\
           package [--target TARGET]            clean-snapshot build + universal or one target-scoped artifact\n\
           verify-release [--target TARGET]     verify universal or target-scoped package/provenance/parity\n\
           promote --artifact P --instance I [--wsl DISTRO] [--allow-release-rebase]\n\
                                               update an existing instance from exact bytes\n\
           verify-deployment --instance I [--wsl DISTRO]\n\
                                               verify installed release/contract/service state"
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

fn command(program: &str, args: &[&str]) -> Result<()> {
    let status = Command::new(program)
        .args(args)
        .env(XTASK_ENV, "1")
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

fn release_identity() -> Result<String> {
    let root = root()?;
    let text = fs::read_to_string(root.join("release.toml"))?;
    let value = text
        .lines()
        .find_map(|line| line.trim().strip_prefix("version = \"")?.strip_suffix('\"'))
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
    fn replace_strings(value: &mut Value, old: &str, new: &str) {
        match value {
            Value::String(text) => {
                if text.contains(old) {
                    *text = text.replace(old, new);
                }
            }
            Value::Array(items) => items
                .iter_mut()
                .for_each(|item| replace_strings(item, old, new)),
            Value::Object(map) => map
                .values_mut()
                .for_each(|item| replace_strings(item, old, new)),
            _ => {}
        }
    }
    replace_strings(&mut contract, &old, &new);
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

fn parse_optional_release_target<'a>(
    args: &'a [String],
    pins: &pins::Pins,
) -> Result<Option<&'a str>> {
    let target = match args {
        [] => None,
        [flag, target] if flag == "--target" => Some(target.as_str()),
        _ => bail!("usage: cargo xtask <build|package|verify-release> [--target TARGET]"),
    };
    if let Some(target) = target
        && !pins.targets.iter().any(|candidate| candidate == target)
    {
        bail!("release target {target:?} is not supported");
    }
    Ok(target)
}

fn build(args: &[String]) -> Result<()> {
    let root = root()?;
    let pins = pins::load(&root)?;
    match parse_optional_release_target(args, &pins)? {
        Some(target) => build_release::build_target(&root, &pins, target),
        None => build_release::build(&root, &pins),
    }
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
        let supported = pins.targets.iter().any(|candidate| candidate == target);
        let approved_helper = pins
            .conditional_targets
            .iter()
            .any(|candidate| candidate == target)
            && (target.ends_with("-pc-windows-msvc") || target.ends_with("-pc-windows-gnu"));
        if !supported && !approved_helper {
            bail!("Edge-only build target {target:?} is not an approved release/helper target");
        }
    }
    gates::verify_edge_recovery_boundaries(&root)?;
    let (commit, _) = build_release::verify_clean_source(&root)?;
    let helper = build_release::build_edge_only(&root, &pins, target)?;
    println!("edge-only source={commit} helper={}", helper.display());
    Ok(())
}

fn test() -> Result<()> {
    check()
}

fn verify_clean_release_source() -> Result<()> {
    let root = root()?;
    build_release::verify_clean_source(&root)?;
    Ok(())
}

fn package(args: &[String]) -> Result<()> {
    verify_clean_release_source()?;
    let root = root()?;
    let pins = pins::load(&root)?;
    match parse_optional_release_target(args, &pins)? {
        Some(target) => {
            build_release::package_target(&root, &pins, target)?;
            build_release::verify_release_target(&root, &pins, target)?;
        }
        None => {
            build_release::package(&root, &pins)?;
            build_release::verify_release(&root, &pins)?;
        }
    }
    Ok(())
}

fn verify_release(args: &[String]) -> Result<()> {
    let root = root()?;
    let pins = pins::load(&root)?;
    match parse_optional_release_target(args, &pins)? {
        Some(target) => {
            build_release::verify_release_target(&root, &pins, target)?;
        }
        None => {
            build_release::verify_release(&root, &pins)?;
        }
    }
    Ok(())
}

#[derive(Default)]
struct TargetArgs {
    artifact: Option<PathBuf>,
    instance: Option<String>,
    wsl: Option<String>,
    allow_release_rebase: bool,
}

fn parse_target_args(args: &[String], artifact_required: bool) -> Result<TargetArgs> {
    let mut parsed = TargetArgs::default();
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--artifact" => {
                index += 1;
                parsed.artifact = Some(PathBuf::from(
                    args.get(index).context("--artifact needs a path")?,
                ));
            }
            "--instance" => {
                index += 1;
                parsed.instance = Some(args.get(index).context("--instance needs a name")?.clone());
            }
            "--wsl" => {
                index += 1;
                parsed.wsl = Some(args.get(index).context("--wsl needs a distro")?.clone());
            }
            "--allow-release-rebase" => {
                parsed.allow_release_rebase = true;
            }
            other => bail!("unknown argument {other:?}"),
        }
        index += 1;
    }
    if artifact_required && parsed.artifact.is_none() {
        bail!("--artifact is required");
    }
    if parsed.instance.is_none() {
        bail!("--instance is required");
    }
    Ok(parsed)
}

fn sha256(path: &Path) -> Result<String> {
    build_release::sha256_file(path)
}

fn release_metadata() -> Result<Value> {
    let root = root()?;
    let path = root.join("dist/setup/release.json");
    serde_json::from_str(
        &fs::read_to_string(&path).with_context(|| format!("cannot read {}", path.display()))?,
    )
    .context("release metadata is invalid JSON")
}

fn canonical_distribution(artifact: &Path) -> Result<(String, String)> {
    let metadata = release_metadata()?;
    let version = release_identity()?;
    if metadata.get("version").and_then(Value::as_str) != Some(version.as_str()) {
        bail!("release metadata version is stale");
    }
    let distribution = metadata
        .get("distribution")
        .context("release metadata has no distribution")?;
    let expected_file = distribution
        .get("file")
        .and_then(Value::as_str)
        .context("distribution has no filename")?;
    let expected_sha = distribution
        .get("sha256")
        .and_then(Value::as_str)
        .context("distribution has no SHA-256")?;
    let actual_name = artifact
        .file_name()
        .context("artifact has no filename")?
        .to_string_lossy();
    let actual_sha = sha256(artifact)?;
    if actual_name != expected_file || actual_sha != expected_sha {
        bail!("artifact is not the canonical distribution recorded by this release");
    }
    Ok((version, actual_sha))
}

fn promote(args: &[String]) -> Result<()> {
    let parsed = parse_target_args(args, true)?;
    let artifact = parsed.artifact.unwrap().canonicalize()?;
    let instance = parsed.instance.unwrap();
    let (version, digest) = canonical_distribution(&artifact)?;
    let cache = format!("/root/.cache/repository-runtime/releases/{version}");
    let name = artifact
        .file_name()
        .context("artifact has no filename")?
        .to_string_lossy();
    let unit = format!(
        "repository-runtime-update-{}",
        version.to_string().replace('.', "-")
    );
    let update_environment = format!(
        "--property=EnvironmentFile=-/root/.config/repository-runtime/instances/{instance}/connection.env"
    );
    if let Some(distro) = parsed.wsl {
        let bridge = PathBuf::from(format!(
            "/mnt/c/Windows/Temp/repository-runtime-{digest}.run"
        ));
        fs::copy(&artifact, &bridge)
            .context("cannot stage immutable artifact on the shared Windows filesystem")?;
        if sha256(&bridge)? != digest {
            bail!("shared-filesystem staging changed the artifact SHA-256");
        }
        let rebase = if parsed.allow_release_rebase {
            " --allow-release-rebase"
        } else {
            ""
        };
        let command_text = format!(
            "set -e; mkdir -p '{cache}'; cp '/mnt/c/Windows/Temp/repository-runtime-{digest}.run' '{cache}/{name}'; printf '%s  %s\\n' '{digest}' '{cache}/{name}' | sha256sum -c -; chmod 755 '{cache}/{name}'; systemd-run --wait --collect --unit '{unit}' '{update_environment}' '{cache}/{name}' update --instance '{instance}'{rebase}"
        );
        let result = command(
            "/mnt/c/Windows/System32/wsl.exe",
            &[
                "-d",
                &distro,
                "-u",
                "root",
                "--cd",
                "/root",
                "--",
                "bash",
                "-lc",
                &command_text,
            ],
        );
        let _ = fs::remove_file(&bridge);
        result?;
    } else {
        fs::create_dir_all(&cache)?;
        let destination = PathBuf::from(&cache).join(name.as_ref());
        fs::copy(&artifact, &destination)?;
        if sha256(&destination)? != digest {
            bail!("copied local artifact hash changed");
        }
        let destination = destination
            .to_str()
            .context("destination path is not UTF-8")?;
        let mut arguments = vec![
            "--wait",
            "--collect",
            "--unit",
            unit.as_str(),
            update_environment.as_str(),
            destination,
            "update",
            "--instance",
            instance.as_str(),
        ];
        if parsed.allow_release_rebase {
            arguments.push("--allow-release-rebase");
        }
        command("systemd-run", &arguments)?;
    }
    println!("promoted version={version} artifact_sha256={digest} instance={instance}");
    Ok(())
}

fn verify_deployment(args: &[String]) -> Result<()> {
    let parsed = parse_target_args(args, false)?;
    let instance = parsed.instance.unwrap();
    let version = release_identity()?;
    let metadata = release_metadata()?;
    let runner_sha = metadata
        .pointer("/targets/x86_64-unknown-linux-gnu/runner_sha256")
        .and_then(Value::as_str)
        .context("release metadata has no x86_64 Runner SHA-256")?;
    let contract_sha = metadata
        .get("contract_sha256")
        .and_then(Value::as_str)
        .context("release metadata has no contract SHA-256")?;
    let artifact_sha = metadata
        .pointer("/distribution/sha256")
        .and_then(Value::as_str)
        .context("release metadata has no release artifact SHA-256")?;
    let artifact_file = metadata
        .pointer("/distribution/file")
        .and_then(Value::as_str)
        .context("release metadata has no release artifact filename")?;
    let command_text = format!(
        r#"set -e
p='/root/.config/repository-runtime/instances/{instance}/install.json'
dir=$(dirname "$p")
test -f "$p"
python3 - "$p" '{version}' <<'PYINSTALL'
import json,sys
p=sys.argv[1]; expected=sys.argv[2]
d=json.load(open(p))
assert d['release']==expected, (d['release'], expected)
assert d.get('state_version')==2, d.get('state_version')
print(d['instance'], d['slug'], d['listen'], d['release'])
PYINSTALL
listen=$(python3 - "$p" <<'PYLISTEN'
import json,sys
print(json.load(open(sys.argv[1]))['listen'])
PYLISTEN
)
namespace=$(python3 - "$p" <<'PYNAMESPACE'
import json,sys
print(json.load(open(sys.argv[1])).get('network_namespace') or '')
PYNAMESPACE
)
if [ -n "$namespace" ]; then
    v=$(ip netns exec "$namespace" curl -fsS "http://$listen/version")
else
    v=$(curl -fsS "http://$listen/version")
fi
python3 - "$v" '{version}' '{contract_sha}' <<'PYVERSION'
import json,sys
d=json.loads(sys.argv[1])
assert d['release_version']==sys.argv[2]
assert d['contract_sha256']==sys.argv[3]
print(d)
PYVERSION
printf '%s  %s\n' '{runner_sha}' "$dir/repository-runner" | sha256sum -c -
cache="/root/.cache/repository-runtime/releases/{version}/{artifact_file}"
test -f "$cache"
printf '%s  %s\n' '{artifact_sha}' "$cache" | sha256sum -c -
systemctl is-active --quiet 'repository-runner@{instance}.service'
systemctl is-active --quiet 'repository-tunnel@{instance}.service'
cf_tmp=$(mktemp)
cleanup_cf() {{ rm -f "$cf_tmp"; }}
trap cleanup_cf EXIT HUP INT TERM
account=$(python3 - "$p" <<'PYACCOUNT'
import json,sys
print(json.load(open(sys.argv[1]))['account_id'])
PYACCOUNT
)
cf_token=$(cat "$dir/cloudflare.token")
curl -fsS -H "Authorization: Bearer $cf_token" "https://api.cloudflare.com/client/v4/accounts/$account/access/apps" > "$cf_tmp"
unset cf_token
python3 - "$p" "$cf_tmp" <<'PYACCESS'
import json,sys
from urllib.parse import urlparse
install=json.load(open(sys.argv[1]))
payload=json.load(open(sys.argv[2]))
assert payload.get('success') is True, payload.get('errors')
apps=payload.get('result')
assert isinstance(apps,list)
# Inventory follows provider result_info; a first-page response is not a complete list.
import urllib.request
from pathlib import Path
page=1
def more_pages(payload, page, seen):
    info=payload.get('result_info') or {{}}
    if info.get('total_pages') is not None:
        return page < int(info['total_pages'])
    return seen < int(info.get('total_count') or seen)
while more_pages(payload, page, len(apps)):
    page += 1
    token=Path(sys.argv[1]).with_name('cloudflare.token').read_text().strip()
    request=urllib.request.Request(
        'https://api.cloudflare.com/client/v4/accounts/' + install['account_id'] + '/access/apps?page=' + str(page),
        headers={{'Authorization':'Bearer ' + token,'User-Agent':'repository-runtime/{version}'}})
    payload=json.load(urllib.request.urlopen(request))
    assert payload.get('success') is True, payload.get('errors')
    results=payload.get('result')
    assert isinstance(results,list)
    assert results, 'provider reported more pages but returned an empty page'
    apps.extend(results)
public=urlparse(install['public_origin']).hostname
runner=urlparse(install['runner_origin']).hostname
assert public and runner
wanted=[public + '/authorize', public + '/r', runner]
by_domain={{app.get('domain'): app for app in apps}}
for domain in wanted:
    app=by_domain.get(domain)
    assert app is not None, 'missing Access app ' + domain
browser=by_domain[public + '/r']
assert browser.get('path_cookie_attribute') is True, ('browser path_cookie_attribute', browser.get('path_cookie_attribute'))
authorize=by_domain[public + '/authorize']
assert (authorize.get('oauth_configuration') or {{}}).get('enabled') is not True
assert public not in by_domain, 'legacy root Access application shadows Worker OAuth'
import urllib.request
for path in ['/.well-known/oauth-protected-resource','/.well-known/oauth-authorization-server']:
    metadata=json.load(urllib.request.urlopen(urllib.request.Request(install['public_origin'] + path, headers={{'User-Agent':'repository-runtime/{version}'}})))
    if 'resource' in metadata:
        assert metadata['resource']==install['public_origin']
        assert metadata['authorization_servers']==[install['public_origin']]
    else:
        assert metadata['issuer']==install['public_origin']
        assert 'S256' in metadata['code_challenge_methods_supported']
print('access-oauth-ok', public, 'provider-managed-lifetimes')
PYACCESS
"#
    );
    if let Some(distro) = parsed.wsl {
        let mut child = Command::new("/mnt/c/Windows/System32/wsl.exe")
            .args([
                "-d", &distro, "-u", "root", "--cd", "/root", "--", "bash", "-se",
            ])
            .env(XTASK_ENV, "1")
            .stdin(Stdio::piped())
            .stdout(Stdio::inherit())
            .stderr(Stdio::inherit())
            .spawn()
            .context("cannot start WSL deployment verification")?;
        child
            .stdin
            .take()
            .context("WSL deployment verification has no stdin")?
            .write_all(command_text.as_bytes())
            .context("cannot send deployment verification to WSL")?;
        let status = child
            .wait()
            .context("cannot wait for WSL deployment verification")?;
        if !status.success() {
            bail!("WSL deployment verification exited with {status}");
        }
    } else {
        command("bash", &["-lc", &command_text])?;
    }
    println!(
        "deployment verified instance={instance} version={version} artifact_sha256={artifact_sha} contract_sha256={contract_sha} access=provider-managed"
    );
    Ok(())
}
