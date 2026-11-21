//! Windows onboarding helper embedded Edge payload.

use anyhow::{Context, Result, bail};
use serde::Deserialize;
use sha2::{Digest, Sha256};

include!(concat!(env!("OUT_DIR"), "/embedded.rs"));

pub const RELEASE: &str = RELEASE_IDENTITY;

#[derive(Debug, Clone, Deserialize)]
pub struct Edge {
    pub compatibility_date: String,
}

pub fn edge() -> Result<Edge> {
    serde_json::from_str(EDGE_JSON).context("the embedded Edge deployment pin is not readable")
}

pub fn require_edge_packaged() -> Result<()> {
    if !EDGE_PACKAGED {
        bail!(
            "the Windows onboarding helper carries no embedded Edge payload; build it with cargo xtask edge-build"
        );
    }
    Ok(())
}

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

pub fn online_surface_digest() -> String {
    let mut hasher = Sha256::new();
    hasher.update((WORKER_MODULE.len() as u64).to_le_bytes());
    hasher.update(WORKER_MODULE.as_bytes());
    hasher.update((EDGE_JSON.len() as u64).to_le_bytes());
    hasher.update(EDGE_JSON.as_bytes());
    for asset in ASSETS {
        hasher.update((asset.path.len() as u64).to_le_bytes());
        hasher.update(asset.path.as_bytes());
        hasher.update((asset.bytes.len() as u64).to_le_bytes());
        hasher.update(asset.bytes);
    }
    hex(hasher.finalize().as_slice())
}

pub fn hex(bytes: &[u8]) -> String {
    let mut text = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        text.push(char::from_digit((byte >> 4) as u32, 16).unwrap());
        text.push(char::from_digit((byte & 0x0f) as u32, 16).unwrap());
    }
    text
}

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
