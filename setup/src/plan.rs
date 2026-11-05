//! Windows remote-access plan shared by Desktop onboarding and Cloudflare providers.

use std::net::{Ipv4Addr, SocketAddr};

use anyhow::{Context, Result, bail};
use reqwest::Url;
use serde::Deserialize;

use crate::cloudflare::{Cloudflare, Zone};

const NAME_MAX: usize = 56;

#[derive(Debug, Clone)]
pub struct Plan {
    pub instance: String,
    pub zone: Zone,
    pub slug: String,
    pub lease_owner: String,
    pub public_origin: String,
    pub worker_script: String,
    pub runner_origin: String,
    pub tunnel_name: String,
    pub listen: String,
}

impl Plan {
    pub fn public_hostname(&self) -> &str {
        origin_hostname(&self.public_origin).expect("validated public origin")
    }

    pub fn runner_hostname(&self) -> &str {
        origin_hostname(&self.runner_origin).expect("validated Runner origin")
    }
}

fn valid_token(value: &str) -> bool {
    let bytes = value.as_bytes();
    let label = |byte: u8| byte.is_ascii_lowercase() || byte.is_ascii_digit();
    if bytes.is_empty() || bytes.len() > NAME_MAX {
        return false;
    }
    if !label(bytes[0]) || !label(bytes[bytes.len() - 1]) {
        return false;
    }
    bytes.iter().all(|byte| label(*byte) || *byte == b'-')
}

pub(crate) fn valid_slug(slug: &str) -> bool {
    valid_token(slug)
}

pub(crate) fn valid_lease_owner(value: &str) -> bool {
    let bytes = value.as_bytes();
    if bytes.is_empty() || bytes.len() > 64 {
        return false;
    }
    let alphanumeric = |byte: u8| byte.is_ascii_alphanumeric();
    if !alphanumeric(bytes[0]) || !alphanumeric(bytes[bytes.len() - 1]) {
        return false;
    }
    bytes[1..bytes.len().saturating_sub(1)]
        .iter()
        .all(|&byte| alphanumeric(byte) || matches!(byte, b'.' | b'_' | b'-'))
}

pub(crate) fn exact_https_origin(value: &str) -> Result<String> {
    let parsed = Url::parse(value).with_context(|| format!("{value:?} is not a valid URL"))?;
    if parsed.scheme() != "https"
        || parsed.host_str().is_none()
        || parsed.port().is_some()
        || parsed.username() != ""
        || parsed.password().is_some()
        || parsed.path() != "/"
        || parsed.query().is_some()
        || parsed.fragment().is_some()
    {
        bail!(
            "origin must be exactly https://<hostname> with no port, path, query, fragment or credentials"
        );
    }
    Ok(format!(
        "https://{}",
        parsed.host_str().expect("host checked above")
    ))
}

fn origin_hostname(origin: &str) -> Result<&str> {
    origin
        .strip_prefix("https://")
        .filter(|hostname| !hostname.is_empty() && !hostname.contains('/'))
        .context("validated origin has no hostname")
}

pub(crate) fn exact_listener(value: &str) -> Result<String> {
    let address: SocketAddr = value
        .parse()
        .with_context(|| format!("{value:?} is not a socket address"))?;
    match address {
        SocketAddr::V4(address) if *address.ip() == Ipv4Addr::LOCALHOST && address.port() != 0 => {
            Ok(value.to_string())
        }
        _ => bail!("Runner listener must be non-zero IPv4 loopback"),
    }
}

#[derive(Deserialize)]
struct Record {
    #[serde(rename = "type", default)]
    kind: String,
    #[serde(default)]
    content: String,
}

pub(crate) async fn dns_conflict(
    api: &Cloudflare,
    zone_id: &str,
    hostname: &str,
    owned_tunnel_id: Option<&str>,
) -> Result<Option<String>> {
    let records: Vec<Record> = api
        .get_optional(
            &format!("/zones/{zone_id}/dns_records?name={hostname}"),
            "Runner DNS collision discovery",
        )
        .await?
        .unwrap_or_default();
    let owned_target = owned_tunnel_id
        .filter(|id| !id.is_empty())
        .map(|id| format!("{id}.cfargotunnel.com"));
    Ok(records
        .into_iter()
        .find(|record| {
            record.kind != "CNAME"
                || owned_target
                    .as_deref()
                    .is_none_or(|expected| record.content != expected)
        })
        .map(|record| format!("{} {}", record.kind, record.content)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_onboarding_identity_is_strict() {
        assert!(valid_slug("mcp-dev"));
        assert!(!valid_slug("mcp_dev"));
        assert_eq!(
            exact_https_origin("https://mcp.example.test").unwrap(),
            "https://mcp.example.test"
        );
        assert!(exact_https_origin("http://mcp.example.test").is_err());
        assert_eq!(
            exact_listener("127.0.0.1:43123").unwrap(),
            "127.0.0.1:43123"
        );
        assert!(exact_listener("0.0.0.0:43123").is_err());
    }
}
