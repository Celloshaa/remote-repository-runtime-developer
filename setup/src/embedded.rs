//! The embedded artifact table and the pinned dependency download table.
//!
//! LIFECYCLE.md §7: one operator executable per target embeds the Runner binary, the
//! Worker main module, the UI asset bytes, CONTRACT.json, the release metadata and the
//! SHA-256 of every dependency it may download. Nothing here is fetched from the network
//! at build time; `cargo xtask package` stages `setup/payload/` and `build.rs` turns it into
//! the constants included below.

use std::collections::BTreeMap;

use anyhow::{Context, Result, bail};
use serde::Deserialize;
use serde_json::Value;
use sha2::{Digest, Sha256};

include!(concat!(env!("OUT_DIR"), "/embedded.rs"));

/// The public release identity carried by the embedded canonical contract. The Rust package
/// version may use a SemVer-normalized patch component (for example 20.5.0), while the
/// public runtime release remains exactly the owner-selected identity (for example 20.5).
pub const RELEASE: &str = RELEASE_IDENTITY;

/// One dependency binary setup may install: the official download for a detected
/// architecture plus the SHA-256 frozen at package time (LIFECYCLE.md §9.1).
#[derive(Debug, Clone, Deserialize)]
pub struct Artifact {
    pub url: String,
    pub sha256: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Dependency {
    pub version: String,
    /// Keyed by `uname -m` architecture (`x86_64`, `aarch64`).
    pub artifacts: BTreeMap<String, Artifact>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Dependencies {
    pub node: Dependency,
    /// The runtime floor of LIFECYCLE.md §9.1: an existing Node this new or newer is
    /// accepted instead of installing the packaged build.
    pub node_runtime_minimum: u64,
    pub cloudflared: Cloudflared,
}

/// Linux carries the native client in the operator payload; no second stock
/// binary download competes with the packaged implementation.
#[derive(Debug, Clone, Deserialize)]
pub struct Cloudflared {
    pub version: String,
}

impl Dependency {
    pub fn artifact(&self, architecture: &str) -> Result<&Artifact> {
        self.artifacts.get(architecture).with_context(|| {
            format!(
                "this release embeds no {architecture} download for version {}",
                self.version
            )
        })
    }
}

pub fn dependencies() -> Result<Dependencies> {
    serde_json::from_str(DEPENDENCIES_JSON).context("the embedded dependency table is not readable")
}

/// The Worker upload pins of the staged Edge bundle. The compatibility date must be the one
/// the bundle was built against, so it travels with the payload instead of being guessed at
/// deploy time (EVIDENCE `CF-WORKER-UPLOAD`).
#[derive(Debug, Clone, Deserialize)]
pub struct Edge {
    pub compatibility_date: String,
}

pub fn edge() -> Result<Edge> {
    serde_json::from_str(EDGE_JSON).context("the embedded Edge deployment pin is not readable")
}

/// The SHA-256 of the embedded CONTRACT.json, used by the `ReleaseMismatch` comparison of
/// LIFECYCLE.md §13 against the deployed Worker main module.
pub fn contract_sha256() -> String {
    hex(Sha256::digest(CONTRACT_JSON.as_bytes()).as_slice())
}

/// `CONTRACT.json.mcpRevision`, the one wire revision this release speaks. It is read from
/// the embedded contract rather than duplicated as a second constant.
pub fn mcp_revision() -> Result<String> {
    let contract: Value = serde_json::from_str(CONTRACT_JSON)
        .context("the embedded CONTRACT.json is not readable")?;
    contract
        .get("mcpRevision")
        .and_then(Value::as_str)
        .map(str::to_string)
        .context("the embedded CONTRACT.json declares no mcpRevision")
}

/// A packaged setup executable is required before any local or Cloudflare mutation; an
/// unpackaged workspace build must never pretend to install a release.
pub fn require_packaged() -> Result<()> {
    if !PACKAGED {
        bail!(
            "this repository-setup build carries no embedded release payload; \
             build the installer with cargo xtask package"
        );
    }
    Ok(())
}

/// Edge-only forward updates need the exact Worker module, contract, compatibility pin and
/// asset tree, but intentionally do not embed or replace Runner/dependency bytes.
pub fn require_edge_packaged() -> Result<()> {
    if !EDGE_PACKAGED {
        bail!(
            "this repository-setup build carries no embedded Edge payload; \
             build the Edge updater from a clean committed source snapshot"
        );
    }
    Ok(())
}

/// The Cloudflare Static Assets manifest entry hash: SHA-256 over the base64 file text
/// concatenated with the file extension, truncated to the documented 32 hex characters
/// (EVIDENCE `CF-ASSET-UPLOAD`).
pub fn asset_hash(path: &str, base64_bytes: &str) -> String {
    let extension = path
        .rsplit_once('.')
        .map(|(_, extension)| extension)
        .unwrap_or("");
    let mut hasher = Sha256::new();
    hasher.update(base64_bytes.as_bytes());
    hasher.update(extension.as_bytes());
    hex(hasher.finalize().as_slice())[..32].to_string()
}

pub fn hex(bytes: &[u8]) -> String {
    let mut text = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        text.push(char::from_digit((byte >> 4) as u32, 16).unwrap());
        text.push(char::from_digit((byte & 0x0f) as u32, 16).unwrap());
    }
    text
}

/// Standard padded base64. The asset upload endpoint requires `base64=true` bodies, and
/// this is the only place setup needs the encoding, so no dependency is introduced for it.
pub fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut text = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let bits = (u32::from(chunk[0]) << 16)
            | (chunk.get(1).map_or(0, |byte| u32::from(*byte)) << 8)
            | chunk.get(2).map_or(0, |byte| u32::from(*byte));
        text.push(ALPHABET[(bits >> 18) as usize & 0x3f] as char);
        text.push(ALPHABET[(bits >> 12) as usize & 0x3f] as char);
        text.push(if chunk.len() > 1 {
            ALPHABET[(bits >> 6) as usize & 0x3f] as char
        } else {
            '='
        });
        text.push(if chunk.len() > 2 {
            ALPHABET[bits as usize & 0x3f] as char
        } else {
            '='
        });
    }
    text
}
