use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result, bail};

#[derive(Debug, Clone)]
pub struct Pins {
    pub version: String,
    pub package_version: String,
    pub mcp_revision: String,
    pub gitnexus_acceptance_release: String,
    pub chrome_devtools_mcp_commit: String,
    pub chrome_devtools_mcp_release: String,
    pub skills_cli_release: String,
    pub rust: String,
    pub node_build: String,
    pub pnpm_build: String,
    pub windows_release_target: String,
    pub windows_conditional_targets: Vec<String>,
    pub cloudflared_release: String,
    pub cloudflared_tag_commit: String,
    pub cloudflared_go: String,
    pub runner_server_name: String,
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
        package_version: required(&raw, "release.package_version")?,
        mcp_revision: required(&raw, "release.mcp_revision")?,
        gitnexus_acceptance_release: required(&raw, "upstream.gitnexus_acceptance_release")?,
        chrome_devtools_mcp_commit: required(&raw, "upstream.chrome_devtools_mcp_commit")?,
        chrome_devtools_mcp_release: required(&raw, "upstream.chrome_devtools_mcp_release")?,
        skills_cli_release: required(&raw, "upstream.skills_cli_release")?,
        rust: required(&raw, "toolchain.rust")?,
        node_build: required(&raw, "toolchain.node_build")?,
        pnpm_build: required(&raw, "toolchain.pnpm_build")?,
        windows_release_target: required(&raw, "windows.release_target")?,
        windows_conditional_targets: raw
            .arrays
            .get("windows.conditional_targets")
            .cloned()
            .unwrap_or_default(),
        cloudflared_release: required(&raw, "cloudflared.release")?,
        cloudflared_tag_commit: required(&raw, "cloudflared.tag_commit")?,
        cloudflared_go: required(&raw, "cloudflared.build_go")?,
        runner_server_name: required(&raw, "runner.server_name")?,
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
