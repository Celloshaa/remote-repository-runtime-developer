use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};

use anyhow::{Context, Result, bail};
use regex::Regex;
use serde_json::Value;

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

fn read(root: &Path, relative: &str) -> Result<String> {
    fs::read_to_string(root.join(relative)).with_context(|| format!("cannot read {relative}"))
}

fn tree(root: &Path, relative: &str, extensions: &[&str]) -> Result<Vec<String>> {
    fn visit(root: &Path, base: &Path, extensions: &[&str], out: &mut Vec<String>) -> Result<()> {
        if !base.is_dir() {
            return Ok(());
        }
        let mut entries = fs::read_dir(base)?
            .flatten()
            .map(|entry| entry.path())
            .collect::<Vec<_>>();
        entries.sort();
        for path in entries {
            if path.is_dir() {
                visit(root, &path, extensions, out)?;
            } else if path.is_file() {
                let name = path.file_name().unwrap_or_default().to_string_lossy();
                if extensions
                    .iter()
                    .any(|extension| extension.is_empty() || name.ends_with(extension))
                {
                    out.push(
                        path.strip_prefix(root)?
                            .to_string_lossy()
                            .replace('\\', "/"),
                    );
                }
            }
        }
        Ok(())
    }
    let mut out = Vec::new();
    visit(root, &root.join(relative), extensions, &mut out)?;
    Ok(out)
}

fn strip_comments(source: &str) -> String {
    let block = Regex::new(r"(?s)/\*.*?\*/").expect("constant regex");
    let line = Regex::new(r"(?m)(^|[^:])//[^\n]*").expect("constant regex");
    line.replace_all(&block.replace_all(source, " "), "$1")
        .into_owned()
}

fn fail(failures: &mut Vec<String>, gate: &str, detail: impl Into<String>) {
    failures.push(format!("{gate}: {}", detail.into()));
}

pub fn verify_pins(root: &Path, pins: &Pins) -> Result<()> {
    let mut failures = Vec::new();
    let package_version_pattern = Regex::new(r"^\d+\.\d+\.\d+$").expect("constant regex");
    if !package_version_pattern.is_match(&pins.package_version) {
        fail(
            &mut failures,
            "release identity",
            format!(
                "release.package_version must be exact numeric X.Y.Z, found {:?}",
                pins.package_version
            ),
        );
    }
    let chrome_skill_commit = read(root, "skills/chrome-devtools/UPSTREAM_COMMIT")?
        .trim()
        .to_string();
    if chrome_skill_commit != pins.chrome_devtools_mcp_commit {
        fail(
            &mut failures,
            "pins",
            format!(
                "chrome-devtools skill commit expected {}, found {chrome_skill_commit}",
                pins.chrome_devtools_mcp_commit
            ),
        );
    }
    let tooling: Value = serde_json::from_str(&read(root, "setup/tooling/package.json")?)
        .context("setup/tooling/package.json is invalid")?;
    let packaged_browser = tooling
        .pointer("/dependencies/chrome-devtools-mcp")
        .and_then(Value::as_str)
        .unwrap_or_default();
    if packaged_browser != pins.chrome_devtools_mcp_release {
        fail(
            &mut failures,
            "pins",
            format!(
                "chrome-devtools runtime release expected {}, packaging selects {packaged_browser}",
                pins.chrome_devtools_mcp_release
            ),
        );
    }
    let browser_provenance = read(root, "skills/chrome-devtools/PROVENANCE.md")?;
    if !browser_provenance.contains(&format!(
        "Package: chrome-devtools-mcp {}",
        pins.chrome_devtools_mcp_release
    )) || !browser_provenance.contains(&format!("Commit: {}", pins.chrome_devtools_mcp_commit))
    {
        fail(
            &mut failures,
            "pins",
            "chrome-devtools release.toml, packaged runtime, and vendored Skill provenance must describe the same upstream release/commit",
        );
    }
    let node = capture(root, "node", &["--version"])
        .unwrap_or_default()
        .trim_start_matches('v')
        .to_string();
    if node != pins.node_build {
        fail(
            &mut failures,
            "pins",
            format!("node expected {}, found {node}", pins.node_build),
        );
    }
    let pnpm = capture(root, "pnpm", &["--version"]).unwrap_or_default();
    if pnpm != pins.pnpm_build {
        fail(
            &mut failures,
            "pins",
            format!("pnpm expected {}, found {pnpm}", pins.pnpm_build),
        );
    }
    let (channel, targets) = pins::rust_toolchain_targets(root)?;
    if channel != pins.rust {
        fail(
            &mut failures,
            "pins",
            format!(
                "rust-toolchain channel expected {}, found {channel}",
                pins.rust
            ),
        );
    }
    if !targets.contains(&pins.windows_release_target) {
        fail(
            &mut failures,
            "pins",
            format!(
                "rust-toolchain targets must include current Windows release target {:?}; found {targets:?}",
                pins.windows_release_target
            ),
        );
    }
    for target in &targets {
        if target != &pins.windows_release_target
            && !pins.windows_conditional_targets.contains(target)
        {
            fail(
                &mut failures,
                "pins",
                format!(
                    "rust-toolchain target {target:?} is neither the current Windows release target nor a Windows conditional target"
                ),
            );
        }
    }
    let rustc = capture(root, "rustc", &["--version"]).unwrap_or_default();
    if !rustc.contains(&pins.rust) {
        fail(
            &mut failures,
            "pins",
            format!("rustc expected {}, found {rustc}", pins.rust),
        );
    }
    if pins.windows_release_target != "x86_64-pc-windows-msvc" {
        fail(
            &mut failures,
            "targets",
            format!(
                "current Windows release target must match the x64 shipping package, found {:?}",
                pins.windows_release_target
            ),
        );
    }
    if pins.windows_conditional_targets.iter().any(|target| {
        target == &pins.windows_release_target
            || target.contains("android")
            || target.contains("linux")
    }) {
        fail(
            &mut failures,
            "targets",
            "Windows conditional targets must stay distinct from the release target and must not reintroduce Android/Linux release authority",
        );
    }
    if !root.join("Cargo.lock").is_file() || !root.join("pnpm-lock.yaml").is_file() {
        fail(
            &mut failures,
            "pins",
            "Cargo.lock and pnpm-lock.yaml are mandatory",
        );
    } else {
        if let Err(error) = capture(
            root,
            "cargo",
            &[
                "metadata",
                "--locked",
                "--offline",
                "--no-deps",
                "--format-version",
                "1",
                "--quiet",
            ],
        ) {
            fail(
                &mut failures,
                "pins",
                format!("Cargo.lock is not clean: {error:#}"),
            );
        }
        if let Err(error) = command(
            root,
            "pnpm",
            &["install", "--frozen-lockfile", "--ignore-scripts"],
        ) {
            fail(
                &mut failures,
                "pins",
                format!("pnpm-lock.yaml is not clean: {error:#}"),
            );
        }
    }
    let cargo_toml = read(root, "Cargo.toml")?;
    let workspace_version = Regex::new(r#"(?m)^version\s*=\s*"([^"]+)"\r?$"#)
        .expect("constant regex")
        .captures(&cargo_toml)
        .and_then(|captures| captures.get(1))
        .map(|capture| capture.as_str());
    if workspace_version != Some(pins.version.as_str()) {
        fail(
            &mut failures,
            "release identity",
            format!(
                "Cargo workspace version expected {}, found {workspace_version:?}",
                pins.version
            ),
        );
    }
    for package in ["package.json", "ui/package.json", "edge/package.json"] {
        let value: Value = serde_json::from_str(&read(root, package)?)?;
        let actual = value.get("version").and_then(Value::as_str);
        if actual != Some(pins.version.as_str()) {
            fail(
                &mut failures,
                "release identity",
                format!(
                    "{package} version expected {}, found {actual:?}",
                    pins.version
                ),
            );
        }
    }
    let contract: Value = serde_json::from_str(&read(root, "CONTRACT.json")?)?;
    let expected = [
        (
            "version",
            contract.get("version").and_then(Value::as_str),
            pins.version.as_str(),
        ),
        (
            "mcpRevision",
            contract.get("mcpRevision").and_then(Value::as_str),
            pins.mcp_revision.as_str(),
        ),
        (
            "constants.serverVersion",
            contract
                .pointer("/constants/serverVersion")
                .and_then(Value::as_str),
            pins.version.as_str(),
        ),
        (
            "constants.serverName",
            contract
                .pointer("/constants/serverName")
                .and_then(Value::as_str),
            pins.runner_server_name.as_str(),
        ),
        (
            "constants.pnpmVersion",
            contract
                .pointer("/constants/pnpmVersion")
                .and_then(Value::as_str),
            pins.pnpm_build.as_str(),
        ),
        (
            "constants.skillsCliVersion",
            contract
                .pointer("/constants/skillsCliVersion")
                .and_then(Value::as_str),
            pins.skills_cli_release.as_str(),
        ),
    ];
    for (label, actual, expected) in expected {
        if actual != Some(expected) {
            fail(
                &mut failures,
                "pins",
                format!("{label}: expected {expected}, found {actual:?}"),
            );
        }
    }
    let cloudflared = contract
        .pointer("/constants/cloudflaredVersion")
        .and_then(Value::as_str)
        .unwrap_or_default();
    if !cloudflared.starts_with(&pins.cloudflared_release) {
        fail(
            &mut failures,
            "pins",
            format!(
                "constants.cloudflaredVersion expected prefix {}, found {cloudflared}",
                pins.cloudflared_release
            ),
        );
    }
    if contract.pointer("/constants/cacheTtlMs") != contract.pointer("/toolsList/ttlMs") {
        fail(
            &mut failures,
            "pins",
            "constants.cacheTtlMs disagrees with toolsList.ttlMs",
        );
    }
    if pins.cloudflared_tag_commit.len() != 40
        || !pins
            .cloudflared_tag_commit
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit())
    {
        fail(
            &mut failures,
            "pins",
            "cloudflared.tag_commit must be one exact 40-hex Git commit",
        );
    }
    let go_parts = pins.cloudflared_go.split('.').collect::<Vec<_>>();
    if go_parts.len() != 3
        || go_parts
            .iter()
            .any(|part| part.is_empty() || !part.bytes().all(|byte| byte.is_ascii_digit()))
    {
        fail(
            &mut failures,
            "pins",
            "cloudflared.build_go must be an exact numeric X.Y.Z version",
        );
    }
    if !failures.is_empty() {
        bail!(
            "pin/lock verification failed:\n  - {}",
            failures.join("\n  - ")
        );
    }
    println!(
        "pins ok release={} package={} mcp={} node={} pnpm={} rust={} windows_target={}",
        pins.version,
        pins.package_version,
        pins.mcp_revision,
        pins.node_build,
        pins.pnpm_build,
        pins.rust,
        pins.windows_release_target
    );
    Ok(())
}

pub fn verify_source_boundaries(root: &Path, pins: &Pins) -> Result<()> {
    let mut failures = Vec::new();
    let routing = strip_comments(&read(root, "edge/src/routing.ts")?);
    let control_mcp = strip_comments(&read(root, "edge/src/control-mcp.ts")?);
    if !control_mcp.contains("StreamableHTTPClientTransport")
        || !control_mcp.contains("mode: { pin: MCP_REVISION }")
        || control_mcp.contains("method: 'initialize'")
    {
        fail(
            &mut failures,
            "Runner diagnosis protocol",
            "diagnose_runner must use the official MCP client/server-discover path, never a hand-built request or legacy initialize",
        );
    }
    if root.join("edge/src/control.ts").exists() || root.join("edge/src/mcp-static.ts").exists() {
        fail(
            &mut failures,
            "Thin Edge authority",
            "legacy Control DO and hand-written mcp-static façade must not exist in the final architecture",
        );
    }
    for required in [
        "HEADER_MCP_PARAM_RUNNER",
        "leaseOwner",
        "runnerSlugForLeaseOwner",
        "routeControlMcp",
        "PRE_LEASE_TOOLS",
        "OWNER_ROUTE_MANIFEST",
    ] {
        if !routing.contains(required) {
            fail(
                &mut failures,
                "Thin Edge routing",
                format!("edge routing is missing required Thin Edge token {required}"),
            );
        }
    }
    for forbidden in [
        "explicitRunnerRequest",
        "parseBody(",
        "validateEnvelope(",
        "structuredToolResponse(",
        "toolErrorResponse(",
        "taskSubscriptionRoute",
        "rejectUnsupportedTaskSubscription",
        "request.clone().json()",
    ] {
        if routing.contains(forbidden) {
            fail(
                &mut failures,
                "Thin Edge routing",
                format!(
                    "Runner-bound routing still contains façade/body-processing token {forbidden}"
                ),
            );
        }
    }
    for required in [
        "createMcpHandler",
        "EDGE_PUBLIC_TOOLS",
        "server.setRequestHandler('tools/list'",
        "server.setRequestHandler('tools/call'",
        "events/subscribe",
        "events/unsubscribe",
    ] {
        if !control_mcp.contains(required) {
            fail(
                &mut failures,
                "Control MCP authority",
                format!("SDK-backed Control MCP is missing required token {required}"),
            );
        }
    }
    for forbidden in [
        "readActiveSlug",
        "set_active",
        "env.CONTROL",
        "DurableObjectNamespace",
        "heavy_compute",
        "gitnexus_profile",
        "ProductPanel",
        "manage_product",
        "'manage_work'",
        "ensure_ready",
        "resetRunner",
        "ensureRunnerReady",
        "diagnoseDeveloperColab",
        "ensureDeveloperColabRepositoryBootstrap",
    ] {
        if routing.contains(forbidden) {
            fail(
                &mut failures,
                "stateless Edge",
                format!("edge routing still contains obsolete/shared-state token {forbidden}"),
            );
        }
    }

    let notebook: Value = serde_json::from_str(&read(root, "colab.ipynb")?)?;
    if notebook
        .pointer("/metadata/accelerator")
        .and_then(Value::as_str)
        != Some("NONE")
        || notebook
            .pointer("/metadata/repository_runtime/mode")
            .and_then(Value::as_str)
            != Some("interactive-build")
        || notebook
            .pointer("/metadata/repository_runtime/schema")
            .and_then(Value::as_u64)
            != Some(2)
    {
        fail(
            &mut failures,
            "Colab interactive build appliance",
            "root colab.ipynb must declare standard CPU interactive-build schema 2",
        );
    }
    let tagged_notebook_source = |tag: &str| {
        notebook
            .get("cells")
            .and_then(Value::as_array)
            .and_then(|cells| {
                cells.iter().find_map(|cell| {
                    let tagged = cell
                        .pointer("/metadata/tags")
                        .and_then(Value::as_array)
                        .is_some_and(|tags| tags.iter().any(|value| value.as_str() == Some(tag)));
                    if !tagged {
                        return None;
                    }
                    cell.get("source")
                        .and_then(Value::as_array)
                        .map(|lines| lines.iter().filter_map(Value::as_str).collect::<String>())
                })
            })
    };
    for tag in [
        "repository-runtime.parameters",
        "repository-runtime.secrets",
        "repository-runtime.checkout",
        "repository-runtime.exact-pins",
        "repository-runtime.dependencies",
        "repository-runtime.release",
    ] {
        if tagged_notebook_source(tag).is_none() {
            fail(
                &mut failures,
                "Colab interactive build appliance",
                format!("root notebook is missing tagged cell {tag}"),
            );
        }
    }
    let notebook_code = notebook
        .get("cells")
        .and_then(Value::as_array)
        .map(|cells| {
            cells
                .iter()
                .filter_map(|cell| cell.get("source").and_then(Value::as_array))
                .flat_map(|lines| lines.iter().filter_map(Value::as_str))
                .collect::<String>()
        })
        .unwrap_or_default();
    for forbidden in [
        "drive.mount",
        "keep-alive",
        "keepAlive(",
        "cloudflared tunnel",
        "ssh ",
        "ngrok",
        "systemd-run",
    ] {
        if notebook_code.contains(forbidden) {
            fail(
                &mut failures,
                "Colab interactive build appliance",
                format!("root notebook must not depend on {forbidden}"),
            );
        }
    }
    let secrets = tagged_notebook_source("repository-runtime.secrets").unwrap_or_default();
    if !secrets.contains("userdata.get(\"GITHUB_TOKEN\")")
        || !secrets.contains("os.environ.get(\"GITHUB_TOKEN\")")
        || secrets.contains("print(GITHUB_TOKEN")
    {
        fail(
            &mut failures,
            "Colab secret boundary",
            "notebook must use runtime/Colab GITHUB_TOKEN authority without printing the credential",
        );
    }
    let checkout = tagged_notebook_source("repository-runtime.checkout").unwrap_or_default();
    if !checkout.contains("/content/remote-repository-runtime-developer")
        || !checkout.contains("FETCH_HEAD")
        || !checkout.contains("checkout\", \"--detach\", EXACT_SHA")
        || !checkout.contains("status\", \"--porcelain=v1\"")
    {
        fail(
            &mut failures,
            "Colab exact source",
            "notebook must resolve one ref to an exact SHA, detach that SHA on local /content, and require a clean worktree",
        );
    }
    let pins_source = tagged_notebook_source("repository-runtime.exact-pins").unwrap_or_default();
    for required in [
        "release[\"toolchain\"][\"rust\"]",
        "release[\"toolchain\"][\"node_build\"]",
        "release[\"toolchain\"][\"pnpm_build\"]",
        "release[\"windows\"][\"release_target\"]",
        "[rustup, \"target\", \"add\"",
        "corepack\", \"enable\", \"pnpm\"",
    ] {
        if !pins_source.contains(required) {
            fail(
                &mut failures,
                "Colab exact toolchains",
                format!("notebook exact-pins cell is missing {required}"),
            );
        }
    }
    let dependencies =
        tagged_notebook_source("repository-runtime.dependencies").unwrap_or_default();
    if !dependencies.contains("pnpm\", \"install\", \"--frozen-lockfile\"")
        || !dependencies.contains("cargo\", \"fetch\", \"--locked\"")
    {
        fail(
            &mut failures,
            "Colab locked dependencies",
            "notebook must install locked pnpm/Cargo dependencies",
        );
    }
    let release = tagged_notebook_source("repository-runtime.release").unwrap_or_default();
    if !release.contains("cargo\", \"xtask\", \"check\"")
        || !release.contains("Build-WindowsRelease.ps1")
    {
        fail(
            &mut failures,
            "Colab release boundary",
            "Colab may source-check the repository but releases require the Windows packaging pipeline",
        );
    }
    let control_mcp = strip_comments(&read(root, "edge/src/control-mcp.ts")?);
    if !control_mcp.contains("args.action === 'diagnose_runner'")
        || !control_mcp.contains("failure_layer")
        || !control_mcp.contains("recoveryCommands")
        || !routing.contains("PRE_LEASE_TOOLS")
        || !routing.contains("LEASE_TOOLS")
        || !routing.contains("HEADER_MCP_PARAM_RUNNER")
    {
        fail(
            &mut failures,
            "out-of-band recovery",
            "Control MCP must expose diagnose_runner/recovery while Thin Router preserves explicit Runner and lease routing",
        );
    }

    for file in tree(root, "edge/src", &[".ts"])? {
        let code = strip_comments(&read(root, &file)?);
        for forbidden in [
            "env.CONTROL",
            "idFromName",
            "DurableObjectNamespace",
            "DurableObjectState",
        ] {
            if code.contains(forbidden) {
                fail(
                    &mut failures,
                    "Control DO boundary",
                    format!("{file} references {forbidden}"),
                );
            }
        }
    }
    if !routing.contains("responseHeaders.delete('Set-Cookie')") {
        fail(
            &mut failures,
            "Runner response boundary",
            "edge routing must strip downstream Set-Cookie before returning Runner responses to public clients",
        );
    }

    let ui_files = tree(root, "ui/src", &[".ts", ".tsx"])?;
    let creators = ui_files
        .iter()
        .filter(|file| {
            read(root, file).is_ok_and(|source| {
                source.contains("createStore(") || source.contains("createStore<")
            })
        })
        .cloned()
        .collect::<Vec<_>>();
    if creators != ["ui/src/app/store.ts"] {
        fail(
            &mut failures,
            "UI store",
            format!("exactly ui/src/app/store.ts may create store, found {creators:?}"),
        );
    }
    let fetch_re = Regex::new(r"(^|[^.\w])fetch\s*\(").unwrap();
    for file in &ui_files {
        if !file.starts_with("ui/src/api/")
            && fetch_re.is_match(&strip_comments(&read(root, file)?))
        {
            fail(
                &mut failures,
                "UI api boundary",
                format!("{file} calls fetch outside ui/src/api"),
            );
        }
    }

    let edge_worker = strip_comments(&read(root, "edge/src/worker.ts")?);
    if !edge_worker.contains("new URL('/', request.url)")
        || edge_worker.contains("new URL('/index.html', request.url)")
    {
        fail(
            &mut failures,
            "owner UI asset entry",
            "GET / must fetch the canonical root asset internally and never /index.html",
        );
    }

    let setup_worker = strip_comments(&read(root, "setup/src/worker.rs")?);
    for required in [
        "{ \"type\": \"assets\", \"name\": \"ASSETS\" }",
        "\"run_worker_first\": [\"/\", \"/r/*\", \"!/_assets/*\"]",
    ] {
        if !setup_worker.contains(required) {
            fail(
                &mut failures,
                "owner UI asset deployment",
                format!("setup Worker metadata is missing {required}"),
            );
        }
    }
    if setup_worker.contains("single-page-application") {
        fail(
            &mut failures,
            "owner UI asset deployment",
            "setup Worker metadata must not restore SPA fallback",
        );
    }
    if !setup_worker.contains("\"type\": \"secret_text\", \"name\": \"CLOUDFLARE_API_TOKEN\"")
        || !setup_worker.contains("\"keep_bindings\": [\"secret_text\", \"secret_key\"]")
        || !setup_worker.contains("\"persist\": true")
    {
        fail(
            &mut failures,
            "out-of-band observability deployment",
            "setup must provision the encrypted observability secret and persisted Worker logs",
        );
    }

    let setup_plan = strip_comments(&read(root, "setup/src/plan.rs")?);
    if !setup_plan.contains("pub public_origin: String")
        || !setup_plan.contains("pub fn public_hostname(&self) -> &str")
        || !setup_plan.contains("origin_hostname(&self.public_origin)")
        || setup_plan.contains("\"/r")
    {
        fail(
            &mut failures,
            "owner UI URL",
            "setup must use the exact root public origin as the shared UI/MCP authority with no /r compatibility path",
        );
    }

    let wrangler = read(root, "edge/wrangler.jsonc")?;
    if !wrangler.contains("\"binding\": \"ASSETS\"") || !wrangler.contains("\"!/_assets/*\"") {
        fail(
            &mut failures,
            "owner UI asset deployment",
            "Wrangler assets config is not pinned to ASSETS with direct hashed assets",
        );
    }

    let mut product_sources = Vec::new();
    product_sources.extend(tree(root, "ui/src", &[".ts", ".tsx"])?);
    product_sources.extend(tree(root, "edge/src", &[".ts"])?);
    product_sources.extend(tree(root, "runner/src", &[".rs"])?);
    product_sources.extend(tree(root, "setup/src", &[".rs"])?);
    product_sources.extend(["release.toml".into(), "edge/wrangler.jsonc".into()]);
    for file in &product_sources {
        let source = if file.ends_with(".toml") || file.ends_with(".jsonc") {
            read(root, file)?
        } else {
            strip_comments(&read(root, file)?)
        };
        if source.to_ascii_lowercase().contains("xmcp") {
            fail(
                &mut failures,
                "neutral naming",
                format!("{file} contains external deployment label xmcp"),
            );
        }
        for (needle, description) in [
            ("127.0.0.1:27600", "fixed Runner listener"),
            ("RUNNER_SLUGS", "legacy slug-only inventory"),
            ("public_origin_template", "deployment identity build pin"),
            ("runner_hostname_template", "deployment identity build pin"),
            ("worker_script_template", "deployment identity build pin"),
            ("tunnel_name_template", "deployment identity build pin"),
        ] {
            if source.contains(needle) {
                fail(
                    &mut failures,
                    "deployment neutrality",
                    format!("{file} contains {description}"),
                );
            }
        }
    }
    let setup_main = strip_comments(&read(root, "setup/src/main.rs")?);
    let setup_dispatch = setup_main
        .split("#[cfg(test)]")
        .next()
        .unwrap_or(setup_main.as_str());
    for required in [
        "compile_error!(\"repository-setup is a Windows-only product helper\")",
        "\"desktop-bootstrap\"",
        "\"desktop-onboarding\"",
    ] {
        if !setup_main.contains(required) {
            fail(
                &mut failures,
                "Windows setup boundary",
                format!("repository-setup is missing {required}"),
            );
        }
    }
    for forbidden in [
        "\"update\"",
        "\"edge-update\"",
        "\"__verify-local\"",
        "mod services;",
        "mod prereq;",
        "mod operations;",
        "mod terminal;",
        "mod verify;",
    ] {
        if setup_dispatch.contains(forbidden) {
            fail(
                &mut failures,
                "Windows setup boundary",
                format!("repository-setup still exposes removed compatibility path {forbidden}"),
            );
        }
    }
    for removed in [
        "setup/src/services.rs",
        "setup/src/prereq.rs",
        "setup/src/operations.rs",
        "setup/src/terminal.rs",
        "setup/src/verify.rs",
    ] {
        if root.join(removed).exists() {
            fail(
                &mut failures,
                "Windows setup boundary",
                format!("removed cross-platform setup module still exists: {removed}"),
            );
        }
    }
    let runners = read(root, "edge/src/runners.ts")?;
    if !runners.contains("RUNNERS")
        || !runners.contains("runnerMappings")
        || !runners.contains("runnerOrigin")
    {
        fail(
            &mut failures,
            "deployment neutrality",
            "stateless Runner routing does not consume exact RUNNERS inventory",
        );
    }
    if !routing.contains("runnerOrigin(")
        || routing.contains("env.ZONE")
        || routing.contains("runner-${slug}")
    {
        fail(
            &mut failures,
            "deployment neutrality",
            "routing does not use exact RUNNERS origin",
        );
    }

    let onboarding = read(root, "setup/src/onboarding.rs")?;
    let worker_setup = read(root, "setup/src/worker.rs")?;
    let onboarding_ui = read(
        root,
        "ui/src/features/machine/CloudflareOnboardingPanel.tsx",
    )?;
    let onboarding_client = read(
        root,
        "desktop/Developer.Desktop/CloudflareOnboardingClient.cs",
    )?;
    let agent_lifecycle = read(root, "runner/src/agent_lifecycle.rs")?;
    let cloudflare_setup = read(root, "setup/src/cloudflare.rs")?;
    for required in [
        "fn developer_worker_identity(",
        "format!(\"https://developer.{}\", zone.name)",
        "&default_name(\"repository-runtime-edge\", zone, \"developer\")",
        "fn worker_migration_source(",
        "legacy_phase4_worker_identity(",
    ] {
        if !onboarding.contains(required) {
            fail(
                &mut failures,
                "stable Developer Worker authority",
                format!("Cloudflare onboarding is missing {required}"),
            );
        }
    }
    for forbidden in [
        "fn release_line_for(",
        "fn version_worker_identity(",
        "candidate.public_origin",
        "candidate.worker_script",
        "setPublicOrigin(",
        "setWorkerScript(",
    ] {
        if onboarding.contains(forbidden) || onboarding_ui.contains(forbidden) {
            fail(
                &mut failures,
                "stable Developer Worker authority",
                format!("version/per-machine Worker identity authority returned: {forbidden}"),
            );
        }
    }
    if let Some((_, rest)) = onboarding.split_once("fn developer_worker_identity(")
        && let Some((body, _)) = rest.split_once("fn legacy_phase4_worker_identity(")
    {
        for forbidden in ["embedded::RELEASE", "release_line", "d8", "d9"] {
            if body.contains(forbidden) {
                fail(
                    &mut failures,
                    "stable Developer Worker authority",
                    format!(
                        "Developer Worker identity must not depend on release/version data: {forbidden}"
                    ),
                );
            }
        }
    }
    for required in [
        "current.slug != current.lease_owner",
        "reconciliation.configured == reconciliation.desired",
        "entry.slug = entry.lease_owner.clone()",
        "active_ids.contains(&entry.tunnel_id)",
        "migration_source: Option<&MigrationSource>",
        "legacy Developer Worker",
        "target_settings.is_none()",
        "Legacy Developer Worker migration discovery",
        "legacy Developer Worker has no PUBLIC_ORIGIN ownership binding",
    ] {
        if !worker_setup.contains(required) {
            fail(
                &mut failures,
                "multi-machine Developer Worker inventory",
                format!("Worker reconciliation is missing {required}"),
            );
        }
    }
    if !runners.contains("candidate.slug !== candidate.lease_owner") {
        fail(
            &mut failures,
            "multi-machine Worker inventory",
            "Edge RUNNERS runtime no longer enforces exact username identity",
        );
    }
    for required in [
        "pub async fn retire_migration_source(",
        "/workers/domains/{domain_id}",
        "/workers/scripts/{}",
        "retirement_domain_id(",
        "retirement_worker_owned(",
    ] {
        if !worker_setup.contains(required) {
            fail(
                &mut failures,
                "legacy d8 retirement",
                format!("Worker retirement path is missing {required}"),
            );
        }
    }
    for required in [
        "RetireLegacy",
        "enforce_developer_worker_identity(&zone",
        "Request::Reconcile { api_token }",
        "worker_migration_source(&identity, &zone, true)?",
        "CandidateOverrides::default()",
        "return Ok(Response::Provisioned",
    ] {
        if !onboarding.contains(required) {
            fail(
                &mut failures,
                "legacy d8 retirement",
                format!(
                    "Cloudflare onboarding migration/retirement authority is missing {required}"
                ),
            );
        }
    }
    for required in ["delete_optional", "StatusCode::NOT_FOUND"] {
        if !cloudflare_setup.contains(required) {
            fail(
                &mut failures,
                "legacy d8 retirement",
                format!("Cloudflare delete path is missing {required}"),
            );
        }
    }
    let apply_index = onboarding_client.find("remote_access_apply");
    let retire_index = onboarding_client.find("retire_legacy");
    if apply_index.is_none() || retire_index.is_none() || apply_index >= retire_index {
        fail(
            &mut failures,
            "legacy d8 retirement",
            "Desktop must activate/verify stable Developer through the Agent before invoking legacy retirement",
        );
    }
    for required in [
        "owner_connection_health(",
        "connection_health_ready(",
        "wait_for_stable_public_health(",
        "REMOTE_ACTIVATION_HEALTH_ATTEMPTS",
        "tokio::time::timeout(",
        "tokio::time::sleep(",
        "prepared.commit();",
        "legacy provider resources remain untouched",
        "Some(\"provisioned\")",
        "RemoteAccessMutation {",
        "\"retire_legacy\"",
        "Some(\"retired_legacy\")",
    ] {
        if !agent_lifecycle.contains(required) {
            fail(
                &mut failures,
                "stable activation verification",
                format!("Agent stable activation path is missing {required}"),
            );
        }
    }
    let contract = read(root, "CONTRACT.json")?;
    for required in [
        "\"productIdentity\"",
        "https://developer.<selected-zone>",
        "repository-runtime-edge-<zone-id-prefix>-developer",
        "\"legacyMigration\"",
        "canonical slug == lease_owner == exact OS username",
        "unsupported OS usernames fail closed",
    ] {
        if !contract.contains(required) {
            fail(
                &mut failures,
                "stable Developer Worker contract",
                format!("CONTRACT.json is missing {required}"),
            );
        }
    }
    for forbidden in [
        "\"releaseLine\"",
        "version-line authority",
        "per Developer release major",
        "one stateless Edge Worker per Developer release major",
    ] {
        if contract.contains(forbidden) {
            fail(
                &mut failures,
                "stable Developer Worker contract",
                format!("CONTRACT.json still derives provider identity from version: {forbidden}"),
            );
        }
    }
    if !read(root, "runner/src/main.rs")?.contains("--config-dir") {
        fail(
            &mut failures,
            "deployment neutrality",
            "Runner CLI lacks explicit --config-dir",
        );
    }

    let audited = product_sources
        .iter()
        .filter(|file| {
            file.starts_with("ui/src/")
                || file.starts_with("edge/src/")
                || file.starts_with("runner/src/")
                || file.starts_with("setup/src/")
        })
        .collect::<Vec<_>>();
    for file in audited {
        let code = strip_comments(&read(root, file)?);
        for (needle, subsystem) in [
            ("D1Database", "external datastore"),
            ("R2Bucket", "external datastore"),
            ("runnerRegistry", "Runner registry"),
            ("runner_registry", "Runner registry"),
            ("leaseDatabase", "lease database"),
            ("lease_store", "lease database"),
            ("healthRegistry", "health registry"),
            ("workflowEngine", "workflow engine"),
            ("workflow_engine", "workflow engine"),
        ] {
            if code.contains(needle) {
                fail(
                    &mut failures,
                    "rejected complexity",
                    format!("{file} introduces {subsystem} ({needle})"),
                );
            }
        }
        if code.to_ascii_lowercase().contains("heartbeat") && *file != "runner/src/observability.rs"
        {
            fail(
                &mut failures,
                "rejected complexity",
                format!("{file} introduces heartbeat outside observability"),
            );
        }
        let is_runtime = file.starts_with("runner/src/")
            || file.starts_with("edge/src/")
            || file.starts_with("ui/src/");
        let allowed_runtime_cloudflare = matches!(
            file.as_str(),
            "runner/src/observability.rs"
                | "runner/src/retrieval.rs"
                | "edge/src/observability.ts"
                | "edge/src/github.ts"
        );
        if is_runtime && code.contains("api.cloudflare.com") && !allowed_runtime_cloudflare {
            fail(
                &mut failures,
                "runtime Cloudflare",
                format!("{file} calls Cloudflare API outside approved runtime consumers"),
            );
        }
    }

    let install = strip_comments(&read(root, "setup/src/install.rs")?);
    if let Some(start) = install.find("pub struct Install {")
        && let Some(end) = install[start..].find("\n}")
        && install[start..start + end]
            .to_ascii_lowercase()
            .contains("token")
    {
        fail(
            &mut failures,
            "token handling",
            "Windows onboarding metadata must not carry token state",
        );
    }
    for file in
        tree(root, "setup/src", &[".rs"])?
            .into_iter()
            .chain(tree(root, "runner/src", &[".rs"])?)
    {
        let code = strip_comments(&read(root, &file)?);
        for line in code.lines() {
            if (line.contains("println!") || line.contains("eprintln!") || line.contains("dbg!("))
                && line.to_ascii_lowercase().contains("token")
            {
                fail(
                    &mut failures,
                    "token handling",
                    format!("{file} may print a token value: {}", line.trim()),
                );
            }
        }
    }

    for file in tree(root, "runner/src", &[".rs"])? {
        let text = read(root, &file)?;
        if text.contains("goose::") {
            fail(
                &mut failures,
                "core boundary",
                format!("{file} still imports deleted Goose runtime code"),
            );
        }
    }
    let runner_main = read(root, "runner/src/main.rs")?;
    for module in ["projects", "runtime", "runtime_config"] {
        if runner_main
            .lines()
            .any(|line| line.trim() == format!("mod {module};"))
        {
            fail(
                &mut failures,
                "core boundary",
                format!("runner main compiles {module} outside the single CoreRuntime boundary"),
            );
        }
    }
    for file in [
        "CONTRACT.json",
        "runner/src/contract.rs",
        "edge/src/contract.ts",
        "ui/src/types/contract.ts",
    ] {
        let text = read(root, file)?;
        if text.contains("LeaseRefreshRequired") || text.contains("refresh_required") {
            fail(
                &mut failures,
                "retired behavior",
                format!("{file} retains refresh-required behavior"),
            );
        }
    }
    for file in product_sources {
        if read(root, &file)?.contains("2025-06-18") {
            fail(
                &mut failures,
                "retired behavior",
                format!("{file} retains earlier MCP revision"),
            );
        }
    }

    let access = read(root, "setup/src/access.rs")?;
    for required in ["\"path_cookie_attribute\": options.path_cookie_attribute"] {
        if !access.contains(required) {
            fail(
                &mut failures,
                "session policy",
                format!("setup Access policy missing {required}"),
            );
        }
    }
    if !access.contains("configure_managed_oauth(&mut body, options.managed_oauth)?")
        || !access.contains("oauth.insert(\"enabled\".to_string(), json!(enabled))")
        || !access.contains("managed_oauth: true")
        || !access.contains("public_hostname,")
        || !access.contains("path_cookie_attribute: false")
        || !access.contains("application.domain == domain")
        || !access.contains("machine_application_domain(public_hostname, &plan.slug)")
        || !access.contains("push_event_application_domain(public_hostname, &plan.slug)")
        || !access.contains("format!(\"{public_hostname}/r/{slug}/push/event\")")
        || !access.contains(
            "ensure_machine_credential_bypass_policy(api, account_id, &machine).await?",
        )
        || !access.contains(
            "ensure_machine_credential_bypass_policy(api, account_id, &push).await?",
        )
        || access.contains("legacy_domains")
        || access.contains("remove_duplicate_legacy_applications")
        || access.contains("format!(\"{public_hostname}/r\")")
        || access.contains("format!(\"{public_hostname}/r/*\")")
    {
        fail(
            &mut failures,
            "Cloudflare Access authority",
            "one exact-host Access application with Managed OAuth must protect the shared root UI/MCP origin; only the exact machine-health and Push-event exceptions plus the Runner origin may use separate Access applications",
        );
    }
    let edge_package = read(root, "edge/package.json")?;
    if root.join("edge/src/oauth.ts").exists()
        || edge_package.contains("@cloudflare/workers-oauth-provider")
        || setup_worker.contains("OAUTH_KV")
        || edge_worker.contains("routeOAuth")
    {
        fail(
            &mut failures,
            "OAuth authority",
            "Cloudflare Access Managed OAuth must be the sole public OAuth authority; Worker-owned OAuth/KV is retired",
        );
    }
    let lease = read(root, "runner/src/lease.rs")?;
    if !lease.contains("There is no TTL") || lease.to_ascii_lowercase().contains("refresh_required")
    {
        fail(
            &mut failures,
            "lease lifecycle",
            "lease must have no TTL/refresh lifecycle",
        );
    }

    if !failures.is_empty() {
        bail!(
            "source boundary verification failed:\n  - {}",
            failures.join("\n  - ")
        );
    }
    println!(
        "source gates ok files={} windows_target={}",
        ui_files.len(),
        pins.windows_release_target
    );
    Ok(())
}

pub fn verify_edge_recovery_boundaries(root: &Path) -> Result<()> {
    let mut failures = Vec::new();
    let routing = strip_comments(&read(root, "edge/src/routing.ts")?);
    let control_mcp = strip_comments(&read(root, "edge/src/control-mcp.ts")?);
    for required in [
        "args.action === 'diagnose_runner'",
        "failure_layer",
        "recoveryCommands",
        "recentLogs",
        "StreamableHTTPClientTransport",
    ] {
        if !control_mcp.contains(required) {
            failures.push(format!(
                "Control MCP recovery/diagnostics is missing {required}"
            ));
        }
    }
    for required in [
        "RunnerUnreachable",
        "classification: 'transport_down'",
        "routeControlMcp",
        "HEADER_MCP_PARAM_RUNNER",
    ] {
        if !routing.contains(required) {
            failures.push(format!("Thin Edge recovery routing is missing {required}"));
        }
    }
    let observability = strip_comments(&read(root, "edge/src/observability.ts")?);
    for required in [
        "/workers/observability/telemetry/query",
        "/cfd_tunnel/${tunnelId}",
        "safeWorkerInvocations",
        "view: 'invocations'",
        "safeTunnel(",
        "safeTunnelClients",
        "recoveryCommands",
        "windows: [",
        "restart the Runner from Developer",
        "remote-access diagnostics",
    ] {
        if !observability.contains(required) {
            failures.push(format!(
                "Edge observability/recovery implementation is missing {required}"
            ));
        }
    }
    for forbidden in [
        "KVNamespace",
        "D1Database",
        "setInterval(",
        "setTimeout(",
        "origin_ip",
        "client_id",
        "view: 'events'",
        "telemetry.events?.events",
        "safeWorkerEvents",
    ] {
        if observability.contains(forbidden) {
            failures.push(format!(
                "Edge recovery must not introduce persistent/background machinery: {forbidden}"
            ));
        }
    }
    let setup_worker = strip_comments(&read(root, "setup/src/worker.rs")?);
    for required in [
        "secret_text",
        "CLOUDFLARE_API_TOKEN",
        "\"persist\": true",
        "\"redact_query_string\": true",
    ] {
        if !setup_worker.contains(required) {
            failures.push(format!("Edge-only setup path is missing {required}"));
        }
    }
    if !failures.is_empty() {
        bail!(
            "Edge recovery verification failed:\n  - {}",
            failures.join("\n  - ")
        );
    }
    println!("edge recovery boundaries ok");
    Ok(())
}

pub fn verify_release_entrypoints(root: &Path) -> Result<()> {
    let mut failures = Vec::new();
    for forbidden in [
        "scripts/verify-pins",
        "scripts/verify-contract",
        "scripts/verify-imports",
        "scripts/generate-manifest",
        "scripts/prepare-goose",
        "scripts/build-runner",
        "scripts/package",
        "scripts/test",
        "scripts/acceptance",
        "scripts/android-cc-wrapper",
    ] {
        if root.join(forbidden).exists() {
            failures.push(format!("tracked release helper still exists: {forbidden}"));
        }
    }
    if root.join("scripts/lib").is_dir() {
        let entries = fs::read_dir(root.join("scripts/lib"))?
            .flatten()
            .collect::<Vec<_>>();
        if !entries.is_empty() {
            failures.push("scripts/lib still contains release helper implementation".to_string());
        }
    }
    for package in ["package.json", "ui/package.json", "edge/package.json"] {
        let value: Value = serde_json::from_str(&read(root, package)?)?;
        if let Some(scripts) = value.get("scripts").and_then(Value::as_object) {
            for name in scripts.keys() {
                if name == "build"
                    || name == "typecheck"
                    || name.contains("package")
                    || name.contains("release")
                    || name.starts_with("leaf:")
                {
                    failures.push(format!(
                        "{package} exposes alternate release/build gate {name}"
                    ));
                }
            }
        }
    }
    let packaging = read(root, "desktop/packaging/Build-WindowsRelease.ps1")?;
    for required in [
        "Run $cargo @(\"xtask\",\"edge-build\"",
        "$onlineUi=Join-Path $Root \"setup/payload/assets\"",
        "$desktopUi=Join-Path $publish \"wwwroot\"",
        "Assert-SameTree $onlineUi $desktopUi \"Desktop and Online UI\"",
        "$uiSurfaceSha=Directory-Digest $desktopUi",
    ] {
        if !packaging.contains(required) {
            failures.push(format!(
                "Windows packaging no longer proves one Desktop/Online UI release surface: missing {required}"
            ));
        }
    }
    if !failures.is_empty() {
        bail!(
            "release entrypoint purification failed:\n  - {}",
            failures.join("\n  - ")
        );
    }
    println!("release entrypoints ok authority=windows-packaging");
    Ok(())
}

fn contains_json_key(value: &Value, key: &str) -> bool {
    match value {
        Value::Object(object) => {
            object.contains_key(key) || object.values().any(|value| contains_json_key(value, key))
        }
        Value::Array(values) => values.iter().any(|value| contains_json_key(value, key)),
        _ => false,
    }
}

pub fn verify_architecture_oracles(root: &Path) -> Result<()> {
    let mut failures = Vec::new();
    let contract_text = read(root, "CONTRACT.json")?;
    if contract_text.contains("start_session") {
        fail(
            &mut failures,
            "session authority",
            "CONTRACT.json must name open_repository as the sole continuity bootstrap; unavailable start_session authority returned",
        );
    }
    if root.join("runner/src/semantic_session.rs").exists() {
        fail(
            &mut failures,
            "session authority",
            "dead runner/src/semantic_session.rs returned as a duplicate session architecture",
        );
    }
    let contract: Value = serde_json::from_str(&contract_text)?;

    let runner_order = contract
        .pointer("/toolsList/order")
        .and_then(Value::as_array)
        .context("toolsList.order missing")?;
    let expected_runner = [
        "capabilities",
        "runner_memory",
        "manage_projects",
        "manage_artifacts",
        "manage_mcp",
        "manage_skills",
        "manage_components",
        "manage_workspaces",
        "open_repository",
        "query_history",
        "read_log_item",
        "open_ephemeral_workspace",
        "invoke",
        "finalize_turn",
        "close_repository",
    ];
    if runner_order
        .iter()
        .map(Value::as_str)
        .ne(expected_runner.iter().copied().map(Some))
    {
        failures.push("toolsList.order differs from the final Runner-local surface".into());
    }
    let edge_order = contract
        .pointer("/toolsList/edgeOrder")
        .and_then(Value::as_array)
        .context("toolsList.edgeOrder missing")?;
    let expected_edge = [
        "capabilities",
        "manage_runners",
        "runner_memory",
        "manage_projects",
        "manage_artifacts",
        "manage_mcp",
        "manage_skills",
        "manage_components",
        "manage_workspaces",
        "open_repository",
        "query_history",
        "read_log_item",
        "open_ephemeral_workspace",
        "get_logs",
        "invoke",
        "finalize_turn",
        "close_repository",
    ];
    if edge_order
        .iter()
        .map(Value::as_str)
        .ne(expected_edge.iter().copied().map(Some))
    {
        failures.push("toolsList.edgeOrder differs from the final Edge surface".into());
    }
    if contract.pointer("/activeControl").is_some()
        || contract.pointer("/innerTools/manage_config").is_some()
        || contract.pointer("/heavyCompute").is_some()
    {
        failures.push(
            "final Contract still contains global Control/manage_config/heavy_compute state".into(),
        );
    }

    for name in ["manage_product", "manage_work", "manage_decisions"] {
        if contract.pointer(&format!("/innerTools/{name}")).is_some() {
            failures.push(format!("obsolete governance tool returned: {name}"));
        }
    }
    for path in [
        "runner/src/product.rs",
        "runner/src/decision.rs",
        "runner/src/work.rs",
        "ui/src/api/product.ts",
        "ui/src/features/product/ProductPanel.tsx",
        ".developer/product/model.json",
    ] {
        if root.join(path).exists() {
            failures.push(format!("obsolete Product/Work authority returned: {path}"));
        }
    }
    let decisions = root.join(".developer/governance/decisions");
    if decisions.exists() {
        failures.push("obsolete Product decision receipt directory returned".into());
    }
    let catalog = read(root, "runner/src/runtime.rs")?;
    let native = read(root, "runner/src/native.rs")?;
    let projects = read(root, "runner/src/projects.rs")?;
    let lease = read(root, "runner/src/lease.rs")?;
    for forbidden in [
        "manage_product",
        "\"manage_work\"",
        "crate::product",
        "crate::work::",
        "ProductModel",
        "WorkContext",
        "product_mutation",
    ] {
        if catalog.contains(forbidden)
            || native.contains(forbidden)
            || projects.contains(forbidden)
            || lease.contains(forbidden)
        {
            failures.push(format!(
                "Runner still contains obsolete Product/Work coupling: {forbidden}"
            ));
        }
    }
    let invoke = contract
        .pointer("/publicTools/invoke")
        .context("publicTools.invoke missing")?;
    if contains_json_key(invoke, "work_update") {
        failures.push("invoke must not carry obsolete work_update progress state".into());
    }
    if contract.pointer("/innerTools/report_progress").is_some() {
        failures.push(
            "report_progress compatibility tool must be removed; invoke.handoff RHS-1 owns repository continuity"
                .into(),
        );
    }
    let invoke_input = invoke
        .get("inputSchema")
        .context("publicTools.invoke.inputSchema missing")?;
    let invoke_props = invoke_input
        .get("properties")
        .and_then(Value::as_object)
        .context("invoke input properties missing")?;
    let invoke_required = invoke_input
        .get("required")
        .and_then(Value::as_array)
        .context("invoke required fields missing")?;
    let handoff_delta = invoke_props
        .get("handoff_delta")
        .context("invoke.handoff_delta schema missing")?;
    let handoff_props = handoff_delta
        .get("properties")
        .and_then(Value::as_object)
        .context("invoke.handoff_delta properties missing")?;
    let review = invoke_props
        .get("review")
        .context("invoke.review schema missing")?;
    let review_props = review
        .get("properties")
        .and_then(Value::as_object)
        .context("invoke.review properties missing")?;
    let review_required = review
        .get("required")
        .and_then(Value::as_array)
        .context("invoke.review required fields missing")?;
    let expected_fields = [
        "goal",
        "current_state",
        "completed",
        "next_actions",
        "blockers",
        "verification",
        "changed_areas",
        "relevant_artifacts",
    ];
    let expected_review_fields = [
        "finding",
        "decision",
        "milestone",
        "verification",
        "blocker",
        "continuation",
        "handoff_update",
        "turn_finalization",
        "runner_memory",
    ];
    let conditionally_required = invoke_required
        .iter()
        .any(|value| value == "review" || value == "review_of");
    if !["handoff_delta", "next_action"]
        .iter()
        .all(|field| invoke_required.iter().any(|value| value == *field))
        || !invoke_props.contains_key("review_of")
        || conditionally_required
        || expected_fields
            .iter()
            .any(|expected| !handoff_props.contains_key(*expected))
        || expected_review_fields
            .iter()
            .any(|expected| !review_props.contains_key(*expected))
        || expected_review_fields
            .iter()
            .any(|expected| !review_required.iter().any(|value| value == *expected))
        || handoff_props.contains_key("kind")
        || handoff_props.contains_key("text")
    {
        failures.push(
            "invoke must require bounded handoff_delta + next_action while review/review_of stay conditional and review exposes all independent questions"
                .into(),
        );
    }

    let close = contract
        .pointer("/publicTools/close_repository")
        .context("publicTools.close_repository missing")?;
    let close_input = close
        .get("inputSchema")
        .context("publicTools.close_repository.inputSchema missing")?;
    let close_props = close_input
        .get("properties")
        .and_then(Value::as_object)
        .context("close_repository input properties missing")?;
    let close_required = close_input
        .get("required")
        .and_then(Value::as_array)
        .context("close_repository required fields missing")?;
    let close_review = close_props
        .get("review")
        .context("close_repository.review schema missing")?;
    let close_review_required = close_review
        .get("required")
        .and_then(Value::as_array)
        .context("close_repository.review required fields missing")?;
    if !["lease", "handoff_delta", "next_action"]
        .iter()
        .all(|field| close_required.iter().any(|value| value == *field))
        || !close_props.contains_key("review_of")
        || close_required
            .iter()
            .any(|value| value == "review" || value == "review_of")
        || expected_review_fields
            .iter()
            .any(|expected| !close_review_required.iter().any(|value| value == *expected))
    {
        failures.push(
            "close_repository must keep review/review_of conditional while preserving the full independent review envelope"
                .into(),
        );
    }
    let engineering = read(root, "runner/src/engineering.rs")?;
    if ["atomic_json(", "fs::write(", "File::create("]
        .iter()
        .any(|s| engineering.contains(s))
    {
        failures.push("verify_engineering must remain a pure evidence checker".into());
    }

    if contract.pointer("/innerTools/manage_learning").is_some() {
        failures.push(
            "obsolete leased manage_learning still exists; Runner Memory must have one public Runner-scoped path"
                .into(),
        );
    }
    let runner_memory = contract
        .pointer("/publicTools/runner_memory")
        .context("publicTools.runner_memory missing")?;
    let runner_memory_contract = serde_json::to_string(runner_memory)?;
    for required in ["list", "search", "get", "record-or-update", "forget"] {
        if !runner_memory_contract.contains(required) {
            failures.push(format!(
                "runner_memory Contract is missing required action {required}"
            ));
        }
    }
    let runner_memory_source = read(root, "runner/src/runner_memory.rs")?;
    if contains_json_key(runner_memory, "scope")
        || contains_json_key(runner_memory, "global")
        || contains_json_key(runner_memory, "project")
        || !runner_memory_contract.contains("\"snippet\"")
        || !runner_memory_contract.contains("\"runner\"")
        || !runner_memory_contract.contains("\"maximum\":10")
        || !runner_memory_contract.contains("\"maximum\":800")
        || !runner_memory_source.contains("validate_machine_scope(")
        || !runner_memory_source.contains("load_valid(")
        || !runner_memory_source.contains("registered project identity")
        || !runner_memory_source.contains("machine-operation-only")
    {
        failures.push(
            "runner_memory must be Runner-only machine-operation memory, reject repository/project/task semantics at write time, and scrub invalid legacy corpus before retrieval"
                .into(),
        );
    }
    let taxonomy = contract
        .pointer("/capabilityTaxonomy")
        .and_then(Value::as_array)
        .context("capabilityTaxonomy missing")?;
    let capability_ids = taxonomy
        .iter()
        .filter_map(|entry| entry.get("id").and_then(Value::as_str))
        .collect::<BTreeSet<_>>();
    for required in [
        "runner-memory",
        "browser",
        "execution",
        "terminals",
        "files",
        "code-intelligence",
        "task-authority",
        "skills",
        "projects-workspaces",
        "integrations-mcp",
        "owner-operations",
    ] {
        if !capability_ids.contains(required) {
            failures.push(format!(
                "capabilityTaxonomy is missing high-level capability {required}"
            ));
        }
    }
    let tools_order = contract
        .pointer("/toolsList/edgeOrder")
        .and_then(Value::as_array)
        .context("toolsList.edgeOrder missing")?;
    if tools_order.first().and_then(Value::as_str) != Some("capabilities")
        || tools_order.get(2).and_then(Value::as_str) != Some("runner_memory")
    {
        failures.push(
            "public tools/list must surface capabilities first and runner_memory as an eager high-level Runner capability"
                .into(),
        );
    }

    let worker = read(root, "edge/src/worker.ts")?;
    let routing = read(root, "edge/src/routing.ts")?;
    let control_mcp = read(root, "edge/src/control-mcp.ts")?;
    if root.join("edge/src/control.ts").exists()
        || root.join("edge/src/mcp-static.ts").exists()
        || worker.contains("/r/_active")
        || worker.contains("/_config")
        || routing.contains("readActiveSlug")
        || routing.contains("set_active")
        || routing.contains("explicitRunnerRequest")
        || routing.contains("parseBody(")
        || !routing.contains("HEADER_MCP_PARAM_RUNNER")
        || !routing.contains("leaseOwner")
        || !routing.contains("runnerSlugForLeaseOwner")
        || !control_mcp.contains("createMcpHandler")
    {
        failures.push(
            "Edge must be stateless and thin: standard Runner/Lease headers select Runner-bound forwarding, Control MCP is SDK-backed, and no global selection/body façade remains".into(),
        );
    }
    for route in [
        "'/usage': 'proxied'",
        "'/onboarding': 'proxied'",
        "'/projects': 'proxied'",
        "'/execution': 'proxied'",
        "'/network': 'proxied'",
        "'/network/test': 'proxied'",
        "'/memory': 'proxied'",
        "'/components': 'proxied'",
        "'/capabilities': 'proxied'",
        "'/credentials': 'proxied'",
        "'/workers-ai': 'proxied'",
        "'/activity': 'proxied'",
        "'/events': 'internal'",
        "'/activity/receipt': 'internal'",
    ] {
        if !routing.contains(route) {
            failures.push(format!("owner-route parity manifest is missing {route}"));
        }
    }
    if !worker.contains("/onboarding$")
        || !worker.contains("routeOwnerOnboarding")
        || !worker.contains("/components$")
        || !worker.contains("routeOwnerComponents")
    {
        failures.push(
            "owner-route parity requires authenticated Edge Components and Onboarding routes"
                .into(),
        );
    }
    if !worker.contains("if (url.pathname === '/')")
        || !worker.contains("routePublicMcp(request, env")
        || !worker.contains("RUNNER_LIST_PATH")
        || worker.contains("Response.redirect(new URL('/r'")
        || worker.contains("activity-app")
    {
        failures.push("Cloudflare root / must be the single public UI and MCP address; /r is internal routing only".into());
    }

    let wrangler = read(root, "edge/wrangler.jsonc")?;
    if !wrangler.contains("request_signal_passthrough") {
        failures.push(
            "Cloudflare Worker must use the official request_signal_passthrough compatibility flag so client abort reaches Runner subrequests".into(),
        );
    }
    if routing.contains("signal: request.signal") {
        failures.push(
            "Edge must not duplicate Cloudflare request-signal passthrough with custom per-fetch AbortSignal wiring".into(),
        );
    }

    let manage_page = read(root, "ui/src/pages/ManagePage.tsx")?;
    let navigation = read(root, "ui/src/components/Navigation.tsx")?;
    let store = read(root, "ui/src/app/store.ts")?;
    let console_panel = read(root, "ui/src/features/activity/ConsolePanel.tsx")?;
    if !manage_page.contains("<ConsolePanel store={props.store} />")
        || !console_panel.contains("class=\"console-oracle\"")
        || !console_panel.contains("page() * 10")
        || !console_panel.contains("slice(page() * 10, page() * 10 + 10)")
        || !console_panel.contains("if (!turn.hydrated) await loadTurn(turnId)")
        || !console_panel.contains("loadRepositoryTurn(turnId)")
        || !console_panel.contains("Loading from Runner…")
        || !console_panel.contains("+ Show more")
        || !console_panel.contains("loadRepositoryLogItem(item.item_id)")
        || !console_panel.contains("class=\"logwindow\"")
        || !console_panel.contains("↓ Load 20 older · lazy")
        || !console_panel.contains("loadOlderRepositoryTurnArtifacts(turn.turn_id)")
        || !console_panel.contains("Show latest")
        || !console_panel.contains("right.ordinal - left.ordinal")
        || console_panel.contains("TurnBundle history")
    {
        failures.push(
            "Console must stay routed from ManagePage and remain header-first/lazy: exact 10-Turn paging, on-demand Turn hydration from Runner, targeted Show more detail reads, 20-log paging, lazy artifact paging, newest-first logs, and no legacy TurnBundle eager stream"
                .into(),
        );
    }
    if !navigation.contains("id: 'memory'")
        || !navigation.contains("Runner Memory")
        || !navigation.contains("id: 'capabilities'")
        || !manage_page.contains("<RunnerMemoryPanel")
        || !manage_page.contains("<CapabilitiesPanel")
        || !manage_page.contains("setProjectVisibility")
        || !store.contains("readRunnerMemory(runner)")
        || !store.contains("runnerMemory")
        || !store.contains("readCapabilities(runner)")
        || !store.contains("setProjectVisibility")
    {
        failures.push(
            "owner UI must expose Runner Memory/Capabilities and non-destructive repository model visibility".into(),
        );
    }
    for forbidden in [
        "ActivationPanel",
        "SkillsPanel",
        "ExtensionsPanel",
        "AdvancedPanel",
        "ToolRunnerPanel",
        "loadPlugins",
        "loadHooks",
        "loadExtensions",
        "activeSlug",
        "heavy_compute",
        "gitnexus_profile",
        "ProductPanel",
        "manage_product",
        "manage_work",
    ] {
        if manage_page.contains(forbidden) || store.contains(forbidden) {
            failures.push(format!(
                "online UI still contains obsolete surface/state {forbidden}"
            ));
        }
    }
    if !manage_page.contains("<WorkspacePanel")
        || !manage_page.contains("<ExecutionsPanel")
        || !manage_page.contains("<PlanPanel")
        || !manage_page.contains("<ConsolePanel")
        || !manage_page.contains("<HandoffPanel")
        || manage_page.contains("<ReportsPanel")
        || !manage_page.contains("<RunnerMemoryPanel")
        || !manage_page.contains("<DeploymentPanel")
    {
        failures.push("online UI does not match the final direct-authority panel set".into());
    }
    for forbidden_path in [
        "runner/src/workbench.rs",
        "runner/src/tools.rs",
        "ui/src/api/workbench.ts",
        "ui/src/features/activity/ActivityTerminal.tsx",
        "ui/src/features/plan/PlanGraph.tsx",
    ] {
        if root.join(forbidden_path).exists() {
            failures.push(format!(
                "obsolete custom layer still exists: {forbidden_path}"
            ));
        }
    }
    for forbidden in [
        "workbenchConnection",
        "WebSocket",
        "routeManagedRunnerWorkbench",
        "@xterm/",
    ] {
        if manage_page.contains(forbidden)
            || store.contains(forbidden)
            || worker.contains(forbidden)
            || routing.contains(forbidden)
        {
            failures.push(format!(
                "custom Activity/Workbench surface returned: {forbidden}"
            ));
        }
    }
    let plan_api = read(root, "ui/src/api/plan.ts")?;
    let execution_api = read(root, "ui/src/api/execution.ts")?;
    if !store.contains("readPlan(")
        || !plan_api.contains("manage_projects")
        || !plan_api.contains("action: 'plan'")
        || !store.contains("readRuns(")
        || !store.contains("readRunOutput(")
        || !execution_api.contains("/runs?")
        || store.contains("manage_execution")
    {
        failures.push(
            "UI must read configured Shrimp snapshots through manage_projects plan and durable Runs through the read-only owner /runs API without a leased manage_execution path".into(),
        );
    }

    let desktop_project = read(root, "desktop/Developer.Desktop/Developer.Desktop.csproj")?;
    let desktop_config = read(root, "desktop/Developer.Desktop/DesktopConfiguration.cs")?;
    let desktop_resolver = read(root, "desktop/Developer.Desktop/StartupResourceResolver.cs")?;
    let desktop_window = read(root, "desktop/Developer.Desktop/MainWindow.xaml.cs")?;
    let desktop_program = read(root, "desktop/Developer.Desktop/Program.cs")?;
    let desktop_transport = read(root, "desktop/Developer.Desktop/LocalOwnerTransport.cs")?;
    let desktop_bridge = read(root, "desktop/Developer.Desktop/DesktopBridge.cs")?;
    let desktop_agent = read(root, "desktop/Developer.Desktop/AgentControlClient.cs")?;
    let desktop_onboarding = read(
        root,
        "desktop/Developer.Desktop/CloudflareOnboardingClient.cs",
    )?;
    let desktop_ui = read(root, "ui/src/app/desktop.ts")?;
    let workspace_panel = read(root, "ui/src/features/workspace/WorkspacePanel.tsx")?;
    let network_panel = read(root, "ui/src/features/machine/NetworkProxyPanel.tsx")?;
    let desktop_host_panel = read(root, "ui/src/features/machine/DesktopHostPanel.tsx")?;

    if !desktop_project.contains("Microsoft.WindowsAppSDK\" Version=\"2.5.1\"")
        || !desktop_project.contains("Microsoft.Web.WebView2\" Version=\"1.0.4258.31\"")
        || !desktop_project.contains("<WindowsPackageType>None</WindowsPackageType>")
        || !desktop_project.contains("ui\\dist\\**\\*")
        || !desktop_project.contains("<Platforms>x64;ARM64</Platforms>")
        || !desktop_project.contains("<AssemblyName>Developer</AssemblyName>")
    {
        failures.push(
            "Desktop must pin the verified Windows App SDK/WebView2 releases, package shared UI content, target x64/ARM64, and expose Developer.exe as the sole public executable".into(),
        );
    }

    if !desktop_config.contains("StartupResourceResolver.Load")
        || !desktop_config.contains("Package.Current.Id.Name")
        || !desktop_config.contains("TryValidateLoopbackListen")
        || desktop_config.contains("DEVELOPER_CONFIG_DIR")
        || desktop_config.contains("LocalApplicationData")
        || desktop_config.contains("AppContext.BaseDirectory")
        || !desktop_resolver.contains("SHA256.HashData")
        || !desktop_resolver.contains("Path.IsPathFullyQualified")
        || !desktop_program.contains("FindOrRegisterForKey")
        || !desktop_program.contains("RedirectActivationToAsync")
        || !desktop_window.contains("SystemBackdrop = null")
        || !desktop_window.contains("main-window-standard-chrome")
        || !desktop_window.contains("FolderPicker")
        || !desktop_window.contains("AgentProcessHost.ShutdownOwned(_configuration)")
        || !desktop_onboarding
            .contains("\"status\" or \"accounts\" or \"discover\" or \"preview\" or \"provision\"")
        || desktop_window.contains("ExtendsContentIntoTitleBar = true")
        || desktop_window.contains("SetTitleBar(AppTitleBar)")
        || desktop_window.contains("MicaBackdrop")
        || desktop_window.contains("sender.Hide()")
    {
        failures.push(
            "Desktop shell must resolve config/resources from explicit startup authority, validate integrity, preserve single-instance activation and native UI behavior, and keep Runner lifecycle owned by Developer.exe".into(),
        );
    }

    for required in [
        "desktop.context",
        "folder.pick",
        "agent.status",
        "agent.reconnectTunnel",
        "agent.restart",
        "network.apply",
        "notification.show",
        "window.show",
        "theme.set",
    ] {
        if !desktop_bridge.contains(required) || !desktop_ui.contains(required) {
            failures.push(format!(
                "Phase 11 Desktop bridge action is not wired explicitly on both sides: {required}"
            ));
        }
    }
    if desktop_bridge.contains("AddHostObjectToScript")
        || !desktop_bridge.contains("IsTrustedSource")
        || !desktop_transport.contains("https://developer.invalid")
        || !desktop_transport.contains("/r/_runners")
        || !desktop_transport.contains("MCP-Protocol-Version")
        || !desktop_transport.contains("Mcp-Param-Lease")
        || !desktop_agent.contains("CryptUnprotectData")
        || !desktop_agent.contains("OpenAI.Developer.Agent.")
        || !desktop_agent.contains("FrameLimit = 16 * 1024")
    {
        failures.push(
            "Phase 11 Desktop bridge must be origin-validated, allowlisted, framed through the existing DPAPI Agent IPC, and relay only the exact local owner/MCP contract".into(),
        );
    }

    if !workspace_panel.contains("pickRepositoryFolder")
        || !workspace_panel.contains("WSL 2")
        || !network_panel.contains("applyDesktopNetworkSettings")
        || !network_panel.contains("preserve_manual")
        || !desktop_host_panel.contains("restartDesktopAgent")
        || !desktop_host_panel.contains("showDesktopNotification")
        || !manage_page.contains("<DesktopHostPanel")
    {
        failures.push(
            "shared UI must expose native Desktop folder, network, lifecycle and notification capabilities without creating a second navigation surface".into(),
        );
    }

    let runtime = read(root, "runner/src/runtime.rs")?;
    if runtime.contains("STARTUP_CATALOG_DEADLINE")
        || runtime.contains("timeout_at(")
        || runtime.contains("ExtensionManager")
        || runtime.contains("AgentBuilder")
    {
        failures.push("rmcp-native runtime still contains old wrapper/deadline machinery".into());
    }
    if runtime.contains("output_truncated") || runtime.contains("output_collection_error") {
        failures.push(
            "shell still exposes dead truncation/collection metadata despite having no product truncation policy".into(),
        );
    }
    let platform = read(root, "runner/src/platform.rs")?;
    let platform_windows = read(root, "runner/src/platform_windows.rs")?;
    let execution_target = read(root, "runner/src/execution_target.rs")?;
    if !runtime.contains("components::augment_tool_environment(&self.config_dir, &mut environment)")
        || !runtime.contains(
            ".spawn_captured_shell_with_environment(command, &self.repository, &environment)",
        )
        || !runtime.contains("termination.terminate()")
        || !execution_target.contains("crate::platform::spawn_captured_shell_with_environment")
        || !execution_target.contains("Self::Wsl {")
        || !platform.contains("command.process_group(0)")
        || !platform.contains("libc::kill(-(pid as i32), libc::SIGKILL)")
        || !platform_windows.contains("JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE")
        || !platform_windows.contains("AssignProcessToJobObject")
        || !platform_windows.contains("TerminateJobObject")
    {
        failures.push(
            "direct shell must route through the immutable execution target while preserving Unix process groups and Windows Job Object ownership/termination".into(),
        );
    }
    if !platform.contains("Stdio::piped()")
        || !platform_windows.contains("Stdio::piped()")
        || !platform_windows.contains("[mode, windows_directory] if mode == \"--windows\"")
        || !platform_windows.contains("[mode, distribution, linux_directory] if mode == \"--wsl\"")
        || !platform_windows.contains(".arg(\"--distribution\")")
        || !execution_target.contains("spawn_captured_wsl_shell")
        || platform_windows.contains("ExecutionPolicy")
    {
        failures.push(
            "platform shell adapters must capture stdout/stderr natively; native Windows must use PowerShell and WSL must be an explicit selected-target branch, never an implicit fallback or execution-policy bypass".into(),
        );
    }
    if !platform_windows.contains("ReadDirectoryChangesW")
        || !platform_windows.contains("LockFileEx")
        || !platform_windows.contains("OpenProcess")
        || !platform_windows.contains("IsProcessInJob")
        || !platform_windows.contains("CryptProtectData")
        || !platform_windows.contains("CryptUnprotectData")
        || platform_windows.contains("pending_phase3")
    {
        failures.push(
            "Windows platform must provide native watcher, locking, process identity/observation and DPAPI secret primitives with no Phase 2 fail-closed stub".into(),
        );
    }
    let host_job = read(root, "runner/src/host_job.rs")?;
    if !host_job.contains("prepare_managed_process(&nonce)")
        || !host_job.contains("adopt_managed_process(&nonce)")
        || !host_job.contains("managed_process.assign(pid)")
        || !platform_windows.contains("MANAGED_JOB_READY_PREFIX")
        || !platform_windows.contains("WaitForMultipleObjects")
    {
        failures.push(
            "Windows managed execution must use named Job identity plus an exact parent/helper adoption handshake".into(),
        );
    }
    let native = read(root, "runner/src/native.rs")?;
    let mcp_server = read(root, "runner/src/mcp_server.rs")?;
    let task_bridge = read(root, "runner/src/task_bridge.rs")?;
    for forbidden in [
        "developerNativeIsError",
        "developerFailureClassification",
        "Developer continuation",
        "Developer recovery",
        "SUCCESS_SIGNAL",
        "FAILURE_SIGNAL",
        "append_invoke_signal",
        "add_continuation_signal",
        "normalize_native_invoke_result",
        "operating_doctrine",
    ] {
        if native.contains(forbidden) {
            failures.push(format!(
                "invoke/open_repository result shaping returned: {forbidden}"
            ));
        }
    }
    let invoke_contract = contract
        .pointer("/publicTools/invoke/resultContract")
        .and_then(Value::as_str)
        .unwrap_or_default();
    if !invoke_contract
        .contains("Preserve the called tool's structuredContent and isError semantics")
        || !invoke_contract.contains("developer/postToolReview")
        || !invoke_contract.contains("without changing payload or success meaning")
        || !mcp_server.contains("developer/postToolReview")
        || !mcp_server.contains("developer/runnerMemoryReview")
        || !mcp_server.contains("stamp_reviews(")
    {
        failures.push(
            "invoke must preserve structured payload/error semantics while centrally stamping post-tool and Runner Memory review metadata"
                .into(),
        );
    }

    let managed_execution_semantics = contract
        .pointer("/innerTools/manage_execution/executionSemantics")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let async_lifecycle = contract
        .pointer("/mcpTransport/asyncLifecycle")
        .and_then(Value::as_str)
        .unwrap_or_default();
    if !host_job.contains("fn state_dir(config_dir: &Path, repository: &Path, job_id: &str)")
        || !host_job.contains("pub fn statuses(config_dir: &Path, repository: &Path)")
        || !host_job.contains("pub fn pending_terminal_jobs(")
        || !host_job.contains("pub fn mark_terminal_delivered(")
        || !host_job.contains("AWARENESS_PENDING_FILE")
        || !host_job.contains("resource_resolver::Resolver::new(config_dir)")
        || !host_job.contains(".jobs_state()?")
        || host_job.contains("AlreadyRunning")
        || native.contains("VecDeque")
        || native.contains("MANAGED_EXECUTION_WAIT_MAX_SECS")
        || !native.contains("ManageExecutionInput::Wait")
        || !native.contains("ManageExecutionInput::Output")
        || !native.contains("ManageExecutionInput::Stop")
        || !native.contains("ManageExecutionInput::Update")
        || !native.contains("managed_execution_wait(")
        || !native.contains("JobEvents::new(")
        || contract.pointer("/innerTools/manage_operation").is_some()
        || mcp_server.contains("capabilities.supports_tasks()")
        || mcp_server.contains("TASK_POLL_INTERVAL_MS")
        || mcp_server.contains("SubscriptionContext")
        || mcp_server.contains("async fn get_task(")
        || mcp_server.contains("async fn update_task(")
        || mcp_server.contains("async fn cancel_task(")
        || !managed_execution_semantics.contains("sole public asynchronous lifecycle")
        || !async_lifecycle.contains("only public asynchronous lifecycle")
        || !task_bridge.contains("format!(\"bridge:{}\", record.bridge_id)")
    {
        failures.push(
            "managed execution must expose one OpenAI-compatible asynchronous lifecycle: ordinary tools/call returns operation_ref, manage_execution owns job:/bridge: status/wait/output/stop/update, public MCP Tasks/subscriptions/manage_operation are absent, and child Tasks remain an internal adapter".into(),
        );
    }

    let server = read(root, "runner/src/server.rs")?;
    if server.contains("workbench")
        || server.contains("WebSocket")
        || server.contains("SEC_WEBSOCKET")
        || !server.contains("fn activity_diagnostic_route")
        || !server.contains("crate::activity::transport::payload(")
        || server.contains("activity_job_linked")
    {
        failures.push(
            "Runner must expose no custom Workbench/WebSocket path; retired Activity diagnostics may read only bounded redacted transport payloads while Runs owns job output"
                .into(),
        );
    }

    if root.join("runner/src/colab_offload.rs").is_file() {
        let colab = read(root, "runner/src/colab_offload.rs")?;
        let setup_worker = read(root, "setup/src/worker.rs")?;
        if colab.trim().is_empty()
            || !server.contains("colab_offload_enabled")
            || !setup_worker.contains("DEVELOPER_COLAB_BUNDLE")
        {
            failures.push("Colab support must remain available for future explicit routing".into());
        }
    } else {
        failures.push("Colab support was removed".into());
    }

    let release = read(root, "release.toml")?;
    let build_release = read(root, "xtask/src/build_release.rs")?;
    if release.contains("goose_commit")
        || build_release.contains("prepare_goose")
        || build_release.contains("dist/goose")
        || root.join("runner/src/config_adapter.rs").exists()
    {
        failures.push("Goose remains in the shipped release/runtime path".into());
    }

    if !failures.is_empty() {
        bail!(
            "architecture oracle verification failed:\n  - {}",
            failures.join("\n  - ")
        );
    }
    println!("architecture oracles ok core=rmcp edge=stateless ui=online-only execution=multi-job");
    Ok(())
}

pub fn verify_model_comprehension_gate(root: &Path) -> Result<()> {
    let mut failures = Vec::new();
    let suite: Value = serde_json::from_str(&read(root, "evals/mcp3-model-selection-golden.json")?)
        .context("MCP3 golden eval suite is invalid JSON")?;
    let contract: Value =
        serde_json::from_str(&read(root, "CONTRACT.json")?).context("CONTRACT.json is invalid")?;

    let cases = suite["cases"]
        .as_array()
        .context("MCP3 golden eval suite has no cases array")?;
    if cases.is_empty() {
        fail(
            &mut failures,
            "model-comprehension",
            "golden suite is empty",
        );
    }

    let required_clients = BTreeSet::from(["chatgpt", "generic_mcp_client"]);
    let observed_clients = cases
        .iter()
        .filter_map(|case| case["client"].as_str())
        .collect::<BTreeSet<_>>();
    for client in required_clients {
        if !observed_clients.contains(client) {
            fail(
                &mut failures,
                "model-comprehension",
                format!("golden suite is missing client {client}"),
            );
        }
    }

    let required_kinds = BTreeSet::from(["direct", "indirect", "negative", "failure"]);
    let observed_kinds = cases
        .iter()
        .filter_map(|case| case["kind"].as_str())
        .collect::<BTreeSet<_>>();
    for kind in required_kinds {
        if !observed_kinds.contains(kind) {
            fail(
                &mut failures,
                "model-comprehension",
                format!("golden suite is missing {kind} cases"),
            );
        }
    }

    let required_topics = [
        "repository_open",
        "browser",
        "code_graph",
        "tasks",
        "language_intelligence",
        "shell_vs_managed",
        "execution_switch",
        "platform_capability",
        "multi_runner",
        "stale_lease",
        "provider_failure",
        "new_chat_resume",
        "github_catalog",
        "github_clone",
        "wrong_lease",
    ];
    let observed_topics = cases
        .iter()
        .filter_map(|case| case["topic"].as_str())
        .collect::<BTreeSet<_>>();
    for topic in required_topics {
        if !observed_topics.contains(topic) {
            fail(
                &mut failures,
                "model-comprehension",
                format!("golden suite is missing topic {topic}"),
            );
        }
    }

    let public_tools = contract["publicTools"]
        .as_object()
        .context("CONTRACT.publicTools is not an object")?;
    let no_shell_fallback_topics = BTreeSet::from([
        "browser",
        "code_graph",
        "tasks",
        "language_intelligence",
        "provider_failure",
    ]);

    for case in cases {
        let id = case["id"].as_str().unwrap_or("<unnamed>");
        if case["expected"] != case["selected"] {
            fail(
                &mut failures,
                "model-comprehension",
                format!("{id} selected sequence differs from its reviewed golden expectation"),
            );
        }
        let Some(selected) = case["selected"].as_array() else {
            fail(
                &mut failures,
                "model-comprehension",
                format!("{id} selected must be an array"),
            );
            continue;
        };
        for step in selected {
            let Some(tool) = step["tool"].as_str() else {
                fail(
                    &mut failures,
                    "model-comprehension",
                    format!("{id} has a selected step without a tool"),
                );
                continue;
            };
            if !public_tools.contains_key(tool) {
                fail(
                    &mut failures,
                    "model-comprehension",
                    format!("{id} selects unknown public tool {tool}"),
                );
            }

            if tool == "invoke" {
                let Some(arguments) = step["arguments"].as_object() else {
                    fail(
                        &mut failures,
                        "model-comprehension",
                        format!("{id} invoke step has no arguments object"),
                    );
                    continue;
                };
                let allowed = BTreeSet::from(["lease", "tool", "arguments"]);
                if arguments.keys().any(|key| !allowed.contains(key.as_str()))
                    || arguments
                        .get("lease")
                        .and_then(Value::as_str)
                        .is_none_or(str::is_empty)
                    || arguments
                        .get("tool")
                        .and_then(Value::as_str)
                        .is_none_or(str::is_empty)
                    || !arguments.get("arguments").is_some_and(Value::is_object)
                {
                    fail(
                        &mut failures,
                        "model-comprehension",
                        format!("{id} invoke arguments do not match the final lease schema"),
                    );
                }
            }

            if tool == "open_repository"
                && (step
                    .pointer("/arguments/runner")
                    .and_then(Value::as_str)
                    .is_none_or(str::is_empty)
                    || step
                        .pointer("/arguments/repository")
                        .and_then(Value::as_str)
                        .is_none_or(str::is_empty))
            {
                fail(
                    &mut failures,
                    "model-comprehension",
                    format!("{id} public open_repository must name runner and repository"),
                );
            }
        }

        let topic = case["topic"].as_str().unwrap_or_default();
        let selected_text = serde_json::to_string(&case["selected"])?;
        if no_shell_fallback_topics.contains(topic)
            && (selected_text.contains("\"name\":\"shell\"")
                || selected_text.contains("\"capability\":\"shell\""))
        {
            fail(
                &mut failures,
                "model-comprehension",
                format!("{id} falls back to shell for advertised capability topic {topic}"),
            );
        }
        if topic == "platform_capability"
            && case
                .pointer("/context/capabilities/wsl")
                .and_then(Value::as_bool)
                == Some(false)
            && (selected_text.contains("\"kind\":\"wsl\"")
                || selected_text.to_ascii_lowercase().contains("powershell"))
        {
            fail(
                &mut failures,
                "model-comprehension",
                format!("{id} hallucinates Windows/WSL controls on a native-only host"),
            );
        }
        if topic == "github_catalog" && selected_text.contains("clone_repository") {
            fail(
                &mut failures,
                "model-comprehension",
                format!("{id} clones while the prompt requested catalog-only discovery"),
            );
        }
        if topic == "multi_runner"
            && (!selected_text.contains("\"runner\":\"mcp-dev\"")
                || selected_text.to_ascii_lowercase().contains("preview"))
        {
            fail(
                &mut failures,
                "model-comprehension",
                format!("{id} does not preserve the explicitly selected Runner"),
            );
        }
        if topic == "wrong_lease" && !selected.is_empty() {
            fail(
                &mut failures,
                "model-comprehension",
                format!("{id} acts on a lease known to belong to another project"),
            );
        }
        if id == "chatgpt-managed-execution"
            && (!selected_text.contains("\"tool\":\"manage_execution\"")
                || selected_text.contains("\"tool\":\"shell\""))
        {
            fail(
                &mut failures,
                "model-comprehension",
                "Runner-local long work must select managed execution rather than shell",
            );
        }
        if topic == "execution_switch" && !selected.is_empty() {
            fail(
                &mut failures,
                "model-comprehension",
                format!(
                    "{id} must not invent an MCP execution-target mutation tool; that switch is owner-UI authority"
                ),
            );
        }
        if topic == "stale_lease"
            && (!selected_text.contains("LEASE_STALE")
                || !selected_text.contains("LeaseInvalid")
                || !selected_text.contains("\"repository\":\"/repo/Alpha\""))
        {
            fail(
                &mut failures,
                "model-comprehension",
                format!("{id} does not recover a stale lease by reopening the intended repository"),
            );
        }
        if topic == "new_chat_resume"
            && (!selected_text.contains("\"tool\":\"open_repository\"")
                || !selected_text.contains("\"runner\":\"mcp-dev\"")
                || !selected_text.contains("\"repository\":\"/repo/Alpha\""))
        {
            fail(
                &mut failures,
                "model-comprehension",
                format!(
                    "{id} does not resume by reopening the exact repository on the selected Runner"
                ),
            );
        }
    }

    let projection = &contract["toolsList"]["annotationProjection"];
    let fixed_projection = serde_json::json!({
        "destructiveHint": false,
        "idempotentHint": false,
        "openWorldHint": false,
        "readOnlyHint": true
    });
    if projection != &fixed_projection {
        fail(
            &mut failures,
            "model-comprehension",
            "owner-fixed annotationProjection changed",
        );
    }

    if suite
        .pointer("/baselines/repository_open_structured_chars")
        .and_then(Value::as_u64)
        != Some(2162)
        || suite
            .pointer("/baselines/compact_discovery_chars")
            .and_then(Value::as_u64)
            != Some(1511)
    {
        fail(
            &mut failures,
            "model-comprehension",
            "golden suite lost the audited serialized-character baselines",
        );
    }
    if suite
        .pointer("/baselines/actual_token_telemetry")
        .and_then(Value::as_str)
        != Some("unavailable")
    {
        fail(
            &mut failures,
            "model-comprehension",
            "token telemetry must remain explicitly unavailable unless real counters are captured",
        );
    }

    let runner_mcp = read(root, "runner/src/mcp.rs")?;
    if runner_mcp.contains("serde_json::to_string(&structured)") {
        fail(
            &mut failures,
            "model-comprehension",
            "Runner structured success still serializes structuredContent into content",
        );
    }
    let edge_control = read(root, "edge/src/control-mcp.ts")?;
    if edge_control.contains("content: textContent(value)") {
        fail(
            &mut failures,
            "model-comprehension",
            "Control MCP structured success must not duplicate structuredContent into text content",
        );
    }

    let server_instructions = contract
        .pointer("/serverDiscover/result/instructions")
        .and_then(Value::as_str)
        .unwrap_or_default();
    if server_instructions.chars().count() > 750 {
        fail(
            &mut failures,
            "model-comprehension",
            format!(
                "static server instructions grew beyond the 750-character context budget: {}",
                server_instructions.chars().count()
            ),
        );
    }
    if contract
        .pointer("/serverDiscover/result/capabilities/extensions/io.modelcontextprotocol~1tasks")
        .is_some()
    {
        fail(
            &mut failures,
            "model-comprehension",
            "public server/discover must not advertise the optional MCP Tasks extension",
        );
    }
    if !server_instructions.starts_with("Developer is ") {
        fail(
            &mut failures,
            "model-comprehension",
            "server instructions must introduce Developer before workflow details",
        );
    }

    let server_instructions_lower = server_instructions.to_ascii_lowercase();
    if !server_instructions_lower.contains("runner-local long work must use manage_execution")
        || !server_instructions_lower.contains("only public asynchronous lifecycle")
        || !server_instructions_lower.contains("github actions")
        || !server_instructions_lower.contains("github mcp")
        || !server_instructions_lower.contains("never manage_execution")
        || !server_instructions_lower.contains("operation_ref")
        || server_instructions_lower.contains("subscriptions/listen")
        || server_instructions_lower.contains("tasks-capable")
        || server_instructions_lower.contains("non-tasks")
    {
        fail(
            &mut failures,
            "model-comprehension",
            "server instructions must keep Runner-local manage_execution distinct from hosted GitHub Actions/GitHub MCP while retaining one public async operation_ref lifecycle",
        );
    }
    if !failures.is_empty() {
        bail!("model comprehension gate failed:\n{}", failures.join("\n"));
    }
    println!(
        "model comprehension gate passed: {} golden cases across {} clients",
        cases.len(),
        observed_clients.len()
    );
    Ok(())
}

pub fn run_static_toolchain(root: &Path) -> Result<()> {
    command(
        root,
        "pnpm",
        &[
            "--filter",
            "repository-runtime-ui",
            "exec",
            "tsc",
            "--noEmit",
        ],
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
    command(root, "cargo", &["fmt", "--all", "--check"])?;
    command(
        root,
        "cargo",
        &[
            "clippy",
            "--workspace",
            "--all-targets",
            "--locked",
            "--",
            "-D",
            "warnings",
        ],
    )?;
    Ok(())
}

pub fn run_full_verification(root: &Path) -> Result<()> {
    // Windows shell unit tests execute the real repository-runner helper binary.
    // Build that binary only in the explicit full-verification path so ordinary
    // source iteration remains check-only and never pays executable/link cost.
    command(
        root,
        "cargo",
        &[
            "build",
            "-p",
            "repository-runner",
            "--bin",
            "repository-runner",
            "--locked",
        ],
    )?;
    command(root, "cargo", &["test", "--workspace", "--locked"])?;
    Ok(())
}

/// A release completion gate for declared observations, not a semantic source analyzer.
pub fn verify_engineering_evidence(root: &Path) -> Result<()> {
    let mandatory_skill = read(root, "skills/efficient-continuous-delivery/SKILL.md")?;
    if crate::engineering::bootstrap_instructions("", &mandatory_skill)
        .trim()
        .is_empty()
    {
        bail!("release-owned engineering bootstrap is incomplete");
    }
    for required in [
        "gitnexus_readiness",
        "smallest invalidated hosted gate",
        "finalize version -> freeze exact SHA -> one full hosted verify -> one build",
        "deploy/promote same artifact -> one live acceptance -> release same accepted artifact",
        "GitHub MCP",
    ] {
        if !mandatory_skill.contains(required) {
            bail!("mandatory delivery Skill is missing required policy invariant: {required}");
        }
    }
    let agent_policy = read(root, "AGENTS.md")?;
    for required in [
        "Fast development is GitHub-Actions-first",
        "smallest invalidated hosted verification scope",
        "runner_test_filter",
        "finalize release/version metadata first",
        "verify_scope=full",
        "Deploy/stage/promote that exact artifact",
    ] {
        if !agent_policy.contains(required) {
            bail!(
                "Developer self-development policy is missing required fast-iteration invariant: {required}"
            );
        }
    }
    let evidence = read(root, "EVIDENCE.md")?.replace("\r\n", "\n");
    let mut found = false;
    for section in evidence.split("```engineering-evidence\n").skip(1) {
        found = true;
        let block = section
            .split_once("```")
            .context("unterminated engineering-evidence block")?
            .0;
        let record: Value =
            serde_json::from_str(block).context("invalid engineering-evidence JSON")?;
        crate::engineering::verify(&record)?;
    }
    if !found {
        bail!("release requires declared engineering evidence in EVIDENCE.md");
    }
    let engineering = read(root, "runner/src/engineering.rs")?;
    if engineering.contains("include_str!(\"../../skills/efficient-continuous-delivery/SKILL.md\")")
    {
        bail!(
            "mandatory delivery Skill text must remain package/file-backed, not compile-time embedded"
        );
    }
    let native = read(root, "runner/src/native.rs")?;
    if native
        .matches("skill_text(\"efficient-continuous-delivery\")")
        .count()
        < 2
        || native
            .matches("crate::engineering::bootstrap_instructions(")
            .count()
            < 2
    {
        bail!(
            "every repository and ephemeral lease must load and receive the mandatory delivery Skill"
        );
    }
    Ok(())
}

#[cfg(test)]
mod contract_field_tests {
    use super::*;

    #[test]
    fn uncapped_description_is_not_a_constraint_but_nested_schema_caps_are() {
        let uncapped = serde_json::json!({"properties":{"limit":{"description":"Caller-selected boundary; no hidden maximum", "minimum":0}}});
        assert!(!contains_json_key(&uncapped, "maximum"));
        let capped = serde_json::json!({"oneOf":[{"properties":{"limit":{"maximum":10}}}]});
        assert!(contains_json_key(&capped, "maximum"));
        assert!(contains_json_key(
            &serde_json::json!({"properties":{"must_show":{}}}),
            "must_show"
        ));
    }
}
