use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, bail};

#[derive(Debug, Clone)]
pub struct Pins {
    pub version: String,
    pub mcp_revision: String,
    pub gitnexus_acceptance_release: String,
    pub shrimp_release: String,
    pub mcpls_release: String,
    pub pyright_release: String,
    pub chrome_devtools_mcp_release: String,
    pub chrome_devtools_mcp_commit: String,
    pub octofs_release: String,
    pub octofs_tag_commit: String,
    pub mcp_shell_server_release: String,
    pub mcp_shell_server_tag_commit: String,
    pub node_pty_release: String,
    pub skills_cli_release: String,
    pub rust: String,
    pub node_build: String,
    pub node_runtime_minimum: String,
    pub pnpm_build: String,
    pub legacy_android_ndk_revision: String,
    pub windows_release_target: String,
    pub windows_conditional_targets: Vec<String>,
    #[expect(
        dead_code,
        reason = "validated here and consumed by the Windows PowerShell release pipeline"
    )]
    pub windows_app_sdk: String,
    #[expect(
        dead_code,
        reason = "validated here and consumed by the Windows PowerShell release pipeline"
    )]
    pub webview2_sdk: String,
    #[expect(
        dead_code,
        reason = "validated here and consumed by the Windows PowerShell release pipeline"
    )]
    pub git_for_windows: String,
    pub octofs_x64_windows_sha256: String,
    pub octofs_arm64_windows_sha256: String,
    pub mcp_shell_server_sha256: String,
    #[expect(
        dead_code,
        reason = "validated here and consumed by the Windows PowerShell release pipeline"
    )]
    pub inno_setup: String,
    #[expect(
        dead_code,
        reason = "validated here and consumed by the Windows PowerShell release pipeline"
    )]
    pub inno_setup_x64_sha256: String,
    pub octofs_x64_linux_sha256: String,
    pub octofs_arm64_linux_sha256: String,
    pub chrome_for_testing: String,
    pub chrome_for_testing_win64_sha256: String,
    pub cloudflared_linux_release: String,
    pub cloudflared_linux_tag_commit: String,
    pub cloudflared_go: String,
    pub cloudflared_termux_release: String,
    pub runner_server_name: String,
    pub runner_binary_name: String,
    pub legacy_targets: Vec<String>,
}

#[derive(Debug, Default)]
struct MiniToml {
    values: BTreeMap<String, String>,
    arrays: BTreeMap<String, Vec<String>>,
}

fn strip_comment(line: &str) -> String {
    let mut out = String::new();
    let mut quoted = false;
    let mut escaped = false;
    for ch in line.chars() {
        if escaped {
            out.push(ch);
            escaped = false;
            continue;
        }
        if ch == '\\' && quoted {
            escaped = true;
            out.push(ch);
            continue;
        }
        if ch == '"' {
            quoted = !quoted;
            out.push(ch);
            continue;
        }
        if ch == '#' && !quoted {
            break;
        }
        out.push(ch);
    }
    out.trim().to_string()
}

fn parse_string(value: &str, where_: &str) -> Result<String> {
    let value = value.trim();
    if value.len() >= 2 && value.starts_with('"') && value.ends_with('"') {
        return Ok(value[1..value.len() - 1].to_string());
    }
    if value == "true" || value == "false" || value.parse::<i64>().is_ok() {
        return Ok(value.to_string());
    }
    bail!("unsupported TOML scalar at {where_}: {value}")
}

fn parse_toml(path: &Path) -> Result<MiniToml> {
    let text =
        fs::read_to_string(path).with_context(|| format!("cannot read {}", path.display()))?;
    let mut parsed = MiniToml::default();
    let mut section = String::new();
    let lines = text.lines().collect::<Vec<_>>();
    let mut index = 0usize;
    while index < lines.len() {
        let line = strip_comment(lines[index]);
        index += 1;
        if line.is_empty() {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') && !line.starts_with("[[") {
            section = line[1..line.len() - 1].trim().to_string();
            continue;
        }
        let Some((key, raw)) = line.split_once('=') else {
            bail!("unparsable TOML line {}:{}", path.display(), index);
        };
        let key = key.trim();
        let full = if section.is_empty() {
            key.to_string()
        } else {
            format!("{section}.{key}")
        };
        let mut value = raw.trim().to_string();
        if value.starts_with('[') {
            while !value.contains(']') {
                let next = lines.get(index).context("unterminated TOML array")?;
                index += 1;
                value.push(' ');
                value.push_str(&strip_comment(next));
            }
            let start = value.find('[').unwrap_or(0) + 1;
            let end = value.rfind(']').context("unterminated TOML array")?;
            let inner = &value[start..end];
            let mut items = Vec::new();
            for item in inner
                .split(',')
                .map(str::trim)
                .filter(|item| !item.is_empty())
            {
                items.push(parse_string(item, &full)?);
            }
            parsed.arrays.insert(full, items);
        } else {
            parsed
                .values
                .insert(full.clone(), parse_string(&value, &full)?);
        }
    }
    Ok(parsed)
}

fn required(map: &MiniToml, key: &str) -> Result<String> {
    map.values
        .get(key)
        .cloned()
        .with_context(|| format!("release.toml is missing {key}"))
}

fn required_array(map: &MiniToml, key: &str) -> Result<Vec<String>> {
    map.arrays
        .get(key)
        .cloned()
        .with_context(|| format!("release.toml is missing {key}"))
}

pub fn load(root: &Path) -> Result<Pins> {
    let raw = parse_toml(&root.join("release.toml"))?;
    Ok(Pins {
        version: required(&raw, "release.version")?,
        mcp_revision: required(&raw, "release.mcp_revision")?,
        gitnexus_acceptance_release: required(&raw, "upstream.gitnexus_acceptance_release")?,
        shrimp_release: required(&raw, "upstream.shrimp_release")?,
        mcpls_release: required(&raw, "upstream.mcpls_release")?,
        pyright_release: required(&raw, "upstream.pyright_release")?,
        chrome_devtools_mcp_release: required(&raw, "upstream.chrome_devtools_mcp_release")?,
        chrome_devtools_mcp_commit: required(&raw, "upstream.chrome_devtools_mcp_commit")?,
        octofs_release: required(&raw, "upstream.octofs_release")?,
        octofs_tag_commit: required(&raw, "upstream.octofs_tag_commit")?,
        mcp_shell_server_release: required(&raw, "upstream.mcp_shell_server_release")?,
        mcp_shell_server_tag_commit: required(&raw, "upstream.mcp_shell_server_tag_commit")?,
        node_pty_release: required(&raw, "upstream.node_pty_release")?,
        skills_cli_release: required(&raw, "upstream.skills_cli_release")?,
        rust: required(&raw, "toolchain.rust")?,
        node_build: required(&raw, "toolchain.node_build")?,
        node_runtime_minimum: required(&raw, "toolchain.node_runtime_minimum")?,
        pnpm_build: required(&raw, "toolchain.pnpm_build")?,
        legacy_android_ndk_revision: required(&raw, "legacy.android_ndk_revision")?,
        windows_release_target: required(&raw, "windows.release_target")?,
        windows_conditional_targets: raw
            .arrays
            .get("windows.conditional_targets")
            .cloned()
            .unwrap_or_default(),
        windows_app_sdk: required(&raw, "windows.windows_app_sdk")?,
        webview2_sdk: required(&raw, "windows.webview2_sdk")?,
        git_for_windows: required(&raw, "windows.git_for_windows")?,
        octofs_x64_windows_sha256: required(&raw, "windows.octofs_x64_sha256")?,
        octofs_arm64_windows_sha256: required(&raw, "windows.octofs_arm64_sha256")?,
        mcp_shell_server_sha256: required(&raw, "windows.mcp_shell_server_sha256")?,
        inno_setup: required(&raw, "windows.inno_setup")?,
        inno_setup_x64_sha256: required(&raw, "windows.inno_setup_x64_sha256")?,
        octofs_x64_linux_sha256: required(&raw, "linux.octofs_x64_sha256")?,
        octofs_arm64_linux_sha256: required(&raw, "linux.octofs_arm64_sha256")?,
        chrome_for_testing: required(&raw, "browser.chrome_for_testing")?,
        chrome_for_testing_win64_sha256: required(&raw, "browser.chrome_for_testing_win64_sha256")?,
        cloudflared_linux_release: required(&raw, "cloudflared.linux_release")?,
        cloudflared_linux_tag_commit: required(&raw, "cloudflared.linux_tag_commit")?,
        cloudflared_go: required(&raw, "cloudflared.build_go")?,
        cloudflared_termux_release: required(&raw, "cloudflared.termux_reviewed_release")?,
        runner_server_name: required(&raw, "runner.server_name")?,
        runner_binary_name: required(&raw, "runner.binary_name")?,
        legacy_targets: required_array(&raw, "legacy_targets.supported")?,
    })
}

pub fn rust_toolchain_targets(root: &Path) -> Result<(String, Vec<String>)> {
    let raw = parse_toml(&root.join("rust-toolchain.toml"))?;
    Ok((
        required(&raw, "toolchain.channel")?,
        required_array(&raw, "toolchain.targets")?,
    ))
}

pub fn host_target() -> Result<String> {
    let output = Command::new("rustc")
        .arg("-vV")
        .output()
        .context("cannot run rustc -vV")?;
    if !output.status.success() {
        bail!("rustc -vV failed")
    }
    let text = String::from_utf8(output.stdout)?;
    text.lines()
        .find_map(|line| line.strip_prefix("host: ").map(ToOwned::to_owned))
        .context("rustc -vV returned no host target")
}

pub fn find_ndk(revision: &str) -> Option<PathBuf> {
    let mut roots = Vec::new();
    for name in ["ANDROID_NDK_HOME", "ANDROID_NDK_ROOT"] {
        if let Some(value) = env::var_os(name) {
            roots.push(PathBuf::from(value));
        }
    }
    if let Some(home) = env::var_os("HOME") {
        roots.push(PathBuf::from(home).join(".local/opt"));
    }
    roots.extend([PathBuf::from("/opt"), PathBuf::from("/usr/lib")]);

    fn matches(path: &Path, revision: &str) -> bool {
        if !path.join("toolchains/llvm/prebuilt").is_dir() {
            return false;
        }
        let Ok(properties) = fs::read_to_string(path.join("source.properties")) else {
            return false;
        };
        properties.lines().any(|line| {
            line.strip_prefix("Pkg.Revision")
                .and_then(|rest| rest.split_once('=').map(|(_, value)| value.trim()))
                == Some(revision)
        })
    }

    for root in roots {
        if matches(&root, revision) {
            return Some(root);
        }
        let Ok(entries) = fs::read_dir(&root) else {
            continue;
        };
        let mut candidates = entries
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| {
                path.file_name()
                    .is_some_and(|name| name.to_string_lossy().starts_with("android-ndk"))
            })
            .collect::<Vec<_>>();
        candidates.sort();
        candidates.reverse();
        if let Some(path) = candidates.into_iter().find(|path| matches(path, revision)) {
            return Some(path);
        }
    }
    None
}
