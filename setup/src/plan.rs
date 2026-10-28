//! Installation planning: collect one explicit deployment-neutral desired state and
//! persist it before the first Cloudflare mutation.
//!
//! Suggestions are operator convenience only. Every concrete deployment identity is an
//! editable installation-time value and the accepted exact value becomes authoritative.

use std::net::{Ipv4Addr, SocketAddr, TcpListener};

use anyhow::{Context, Result, bail};
use reqwest::Url;
use serde::Deserialize;

use crate::cloudflare::{Cloudflare, Zone, active_zones};
use crate::embedded;
use crate::install::{self, Install, Paths};
use crate::prereq::Environment;
use crate::terminal;

const NAME_MAX: usize = 56;
const ZONE_ID_PREFIX: usize = 8;
const DEFAULT_PORT: u16 = 27_600;

#[derive(Debug, Clone)]
pub struct Plan {
    pub instance: String,
    pub zone: Zone,
    pub slug: String,
    pub public_origin: String,
    pub worker_script: String,
    pub runner_origin: String,
    pub tunnel_name: String,
    pub listen: String,
    pub network_namespace: Option<String>,
    pub network_namespace_unit: Option<String>,
}

impl Plan {
    pub fn public_hostname(&self) -> &str {
        origin_hostname(&self.public_origin).expect("validated public origin")
    }

    pub fn runner_hostname(&self) -> &str {
        origin_hostname(&self.runner_origin).expect("validated Runner origin")
    }

    pub fn mcp_endpoint(&self) -> &str {
        &self.public_origin
    }

    pub fn management_url(&self) -> String {
        format!("{}/r", self.public_origin)
    }

    fn display(&self) {
        terminal::heading("Deployment plan");
        terminal::line(&format!("local instance:    {}", self.instance));
        terminal::line(&format!("Cloudflare zone:   {}", self.zone.name));
        terminal::line(&format!("Runner slug:       {}", self.slug));
        terminal::line(&format!("public origin:     {}", self.public_origin));
        terminal::line(&format!("Worker script:     {}", self.worker_script));
        terminal::line(&format!("Runner origin:     {}", self.runner_origin));
        terminal::line(&format!("Tunnel name:       {}", self.tunnel_name));
        terminal::line(&format!("local listener:    {}", self.listen));
        if let Some(namespace) = &self.network_namespace {
            terminal::line(&format!("network namespace: {namespace}"));
        }
        terminal::line(&format!("owner URL:         {}", self.management_url()));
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

pub(crate) fn valid_instance(instance: &str) -> bool {
    valid_token(instance)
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
    let prefix = "https://";
    origin
        .strip_prefix(prefix)
        .filter(|hostname| !hostname.is_empty() && !hostname.contains('/'))
        .context("validated origin has no hostname")
}

fn valid_namespace(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'.'))
}

fn valid_service_unit(value: &str) -> bool {
    value.ends_with(".service")
        && value.len() <= 128
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'.' | b'@'))
}

pub(crate) fn exact_listener(value: &str) -> Result<String> {
    let address: SocketAddr = value
        .parse()
        .with_context(|| format!("{value:?} is not a socket address"))?;
    match address {
        SocketAddr::V4(v4) if *v4.ip() == Ipv4Addr::LOCALHOST && v4.port() != 0 => {
            Ok(address.to_string())
        }
        _ => bail!("listener must be exactly 127.0.0.1:<1..65535>"),
    }
}

fn prompt_token(question: &str, default: &str) -> Result<String> {
    loop {
        let value = terminal::prompt(question, Some(default))?.to_lowercase();
        if valid_token(&value) {
            return Ok(value);
        }
        terminal::line(&format!(
            "Use 1 to {NAME_MAX} characters of a-z, 0-9 and hyphens, starting and ending alphanumeric."
        ));
    }
}

fn prompt_nonempty(question: &str, default: &str) -> Result<String> {
    loop {
        let value = terminal::prompt(question, Some(default))?;
        let trimmed = value.trim();
        if !trimmed.is_empty() && !trimmed.chars().any(char::is_control) {
            return Ok(trimmed.to_string());
        }
        terminal::line("Value must be non-empty and contain no control characters.");
    }
}

fn prompt_origin(question: &str, default: &str) -> Result<String> {
    loop {
        let value = terminal::prompt(question, Some(default))?;
        match exact_https_origin(&value) {
            Ok(origin) => return Ok(origin),
            Err(error) => terminal::line(&format!("Invalid origin: {error}")),
        }
    }
}

fn prompt_listener(default: &str) -> Result<String> {
    loop {
        let value = terminal::prompt("Local Runner listener", Some(default))?;
        match exact_listener(&value) {
            Ok(listener) => return Ok(listener),
            Err(error) => terminal::line(&format!("Invalid listener: {error}")),
        }
    }
}

fn suggested_listener() -> String {
    for port in DEFAULT_PORT..=u16::MAX {
        if TcpListener::bind((Ipv4Addr::LOCALHOST, port)).is_ok() {
            return format!("127.0.0.1:{port}");
        }
    }
    format!("127.0.0.1:{DEFAULT_PORT}")
}

fn suffix() -> String {
    const ALPHABET: &[u8; 36] = b"abcdefghijklmnopqrstuvwxyz0123456789";
    let mut text = String::with_capacity(4);
    while text.len() < 4 {
        for byte in uuid::Uuid::new_v4().as_bytes() {
            if text.len() == 4 {
                break;
            }
            if *byte < 252 {
                text.push(ALPHABET[usize::from(*byte % 36)] as char);
            }
        }
    }
    text
}

pub fn choose_instance(environment: &Environment) -> Result<String> {
    let proposal = environment.label().to_lowercase();
    let proposal = if valid_instance(&proposal) {
        proposal
    } else {
        format!("instance-{}", suffix())
    };
    prompt_token("Local instance name", &proposal)
}

pub async fn zone_for_install(
    api: &Cloudflare,
    account_id: &str,
    install: &Install,
) -> Result<Zone> {
    let zones = active_zones(api, account_id).await?;
    zones
        .into_iter()
        .find(|zone| zone.id == install.zone_id)
        .with_context(|| {
            format!(
                "stored zone {} is not active in this account",
                install.zone_id
            )
        })
}

pub fn from_install(install: &Install, zone: Zone) -> Result<Plan> {
    if !valid_instance(&install.instance) || !valid_slug(&install.slug) {
        bail!("stored instance or Runner slug is invalid");
    }
    if zone.id != install.zone_id {
        bail!("stored zone identity does not match the selected Cloudflare zone");
    }
    let public_origin = exact_https_origin(&install.public_origin)?;
    let runner_origin = exact_https_origin(&install.runner_origin)?;
    let listen = exact_listener(&install.listen)?;
    if public_origin != install.public_origin
        || runner_origin != install.runner_origin
        || listen != install.listen
    {
        bail!("stored installation identity is not canonical");
    }
    match (&install.network_namespace, &install.network_namespace_unit) {
        (None, None) => {}
        (Some(namespace), Some(unit)) if valid_namespace(namespace) && valid_service_unit(unit) => {
        }
        _ => bail!("stored network namespace state is incomplete or invalid"),
    }
    Ok(Plan {
        instance: install.instance.clone(),
        zone,
        slug: install.slug.clone(),
        public_origin,
        worker_script: install.worker_script.clone(),
        runner_origin,
        tunnel_name: install.tunnel_name.clone(),
        listen,
        network_namespace: install.network_namespace.clone(),
        network_namespace_unit: install.network_namespace_unit.clone(),
    })
}

pub async fn choose_zone(
    api: &Cloudflare,
    account_id: &str,
    existing: Option<&Install>,
) -> Result<Zone> {
    let zones = active_zones(api, account_id).await?;
    if zones.is_empty() {
        bail!("this Cloudflare account has no active zone; add one before running setup");
    }
    let names: Vec<String> = zones.iter().map(|zone| zone.name.clone()).collect();
    let stored = existing
        .and_then(|install| zones.iter().position(|zone| zone.id == install.zone_id))
        .unwrap_or(0);
    let chosen = terminal::choose("Choose a Cloudflare zone:", "Zone", &names, stored)?;
    Ok(zones[chosen].clone())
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

pub async fn decide(
    api: &Cloudflare,
    environment: &Environment,
    zone: Zone,
    instance: String,
    existing: Option<&Install>,
) -> Result<Plan> {
    let prefix: String = zone.id.chars().take(ZONE_ID_PREFIX).collect();
    let slug_default = existing
        .map(|install| install.slug.as_str())
        .unwrap_or(instance.as_str());
    let slug = prompt_token("Runner slug", slug_default)?;

    let public_default = existing
        .map(|install| install.public_origin.clone())
        .unwrap_or_else(|| format!("https://{instance}.{}", zone.name));
    let public_origin = prompt_origin("Public origin", &public_default)?;

    let worker_default = existing
        .map(|install| install.worker_script.clone())
        .unwrap_or_else(|| format!("repository-runtime-edge-{prefix}-{instance}"));
    let worker_script = prompt_nonempty("Worker script", &worker_default)?;

    let runner_default = existing
        .map(|install| install.runner_origin.clone())
        .unwrap_or_else(|| format!("https://runner-{instance}.{}", zone.name));
    let runner_origin = prompt_origin("Runner origin", &runner_default)?;

    let tunnel_default = existing
        .map(|install| install.tunnel_name.clone())
        .unwrap_or_else(|| format!("repository-runtime-{prefix}-{instance}"));
    let tunnel_name = prompt_nonempty("Tunnel name", &tunnel_default)?;

    let listen_default = existing
        .map(|install| install.listen.clone())
        .unwrap_or_else(suggested_listener);
    let listen = prompt_listener(&listen_default)?;

    let plan = Plan {
        instance,
        zone,
        slug,
        public_origin,
        worker_script,
        runner_origin,
        tunnel_name,
        listen,
        network_namespace: existing.and_then(|install| install.network_namespace.clone()),
        network_namespace_unit: existing.and_then(|install| install.network_namespace_unit.clone()),
    };

    let owned_tunnel_id = existing.map(|install| install.tunnel_id.as_str());
    if let Some(conflict) =
        dns_conflict(api, &plan.zone.id, plan.runner_hostname(), owned_tunnel_id).await?
    {
        bail!(
            "{} already resolves to an unrelated record ({conflict}); setup will not overwrite it",
            plan.runner_hostname()
        );
    }

    // New instances must not start by choosing a socket already owned by another process.
    // Existing instances may legitimately have their own service listening during a rerun.
    if existing.is_none() {
        let address: SocketAddr = plan.listen.parse().expect("listener validated above");
        TcpListener::bind(address).with_context(|| {
            format!(
                "ListenerInUse: {} is already in use; choose another local listener",
                plan.listen
            )
        })?;
    }

    // `environment` is a current consumer of the suggestion path and remains explicit here so
    // future platform-specific prompting cannot silently become deployment authority.
    let _ = environment.platform;
    Ok(plan)
}

pub fn confirm(plan: &Plan) -> Result<bool> {
    plan.display();
    terminal::line("");
    terminal::confirm("Proceed?", true)
}

pub fn persist(
    paths: &Paths,
    plan: &Plan,
    account_id: &str,
    token: &str,
    existing: Option<&Install>,
) -> Result<Install> {
    let install = Install {
        state_version: install::current_state_version_value(),
        instance: plan.instance.clone(),
        account_id: account_id.to_string(),
        zone_id: plan.zone.id.clone(),
        zone_name: plan.zone.name.clone(),
        slug: plan.slug.clone(),
        public_origin: plan.public_origin.clone(),
        worker_script: plan.worker_script.clone(),
        runner_origin: plan.runner_origin.clone(),
        tunnel_name: plan.tunnel_name.clone(),
        tunnel_id: existing
            .map(|install| install.tunnel_id.clone())
            .unwrap_or_default(),
        listen: plan.listen.clone(),
        network_namespace: plan.network_namespace.clone(),
        network_namespace_unit: plan.network_namespace_unit.clone(),
        release: embedded::RELEASE.to_string(),
    };
    install::guard_existing(existing, &install)?;
    paths
        .write_install(&install)
        .context("cannot record the deployment identity")?;
    paths
        .write_secret(&paths.cloudflare_token, token)
        .context("cannot store the Cloudflare API token for get_logs/observe")?;
    Ok(install)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn instance_and_slug_share_safe_token_grammar() {
        assert!(valid_instance("mcp-dev"));
        assert!(valid_slug("runner-2"));
        assert!(!valid_instance("mcp_dev"));
        assert!(!valid_slug("-runner"));
    }

    #[test]
    fn exact_origin_rejects_address_templates_and_paths() {
        assert_eq!(
            exact_https_origin("https://dev.example.com").unwrap(),
            "https://dev.example.com"
        );
        assert!(exact_https_origin("http://dev.example.com").is_err());
        assert!(exact_https_origin("https://dev.example.com/r").is_err());
        assert!(exact_https_origin("https://dev.example.com:8443").is_err());
    }

    #[test]
    fn listener_is_exact_ipv4_loopback() {
        assert_eq!(
            exact_listener("127.0.0.1:27601").unwrap(),
            "127.0.0.1:27601"
        );
        assert!(exact_listener("0.0.0.0:27601").is_err());
        assert!(exact_listener("127.0.0.1:0").is_err());
    }
    #[test]
    fn update_plan_preserves_current_identity() {
        let install = Install {
            state_version: install::current_state_version_value(),
            instance: "developer".into(),
            account_id: "account".into(),
            zone_id: "zone".into(),
            zone_name: "example.test".into(),
            slug: "mcp-dev".into(),
            public_origin: "https://mcp.dev.example.test".into(),
            worker_script: "existing-worker".into(),
            runner_origin: "https://runner-existing.example.test".into(),
            tunnel_name: "existing-tunnel".into(),
            tunnel_id: "existing-id".into(),
            listen: "127.0.0.1:43123".into(),
            network_namespace: Some("isolatednet".into()),
            network_namespace_unit: Some("runtime-netns.service".into()),
            release: "16.0.0".into(),
        };
        let zone = Zone {
            id: "zone".into(),
            name: "example.test".into(),
        };
        let plan = from_install(&install, zone).unwrap();
        assert_eq!(plan.instance, install.instance);
        assert_eq!(plan.slug, install.slug);
        assert_eq!(plan.public_origin, install.public_origin);
        assert_eq!(plan.worker_script, install.worker_script);
        assert_eq!(plan.runner_origin, install.runner_origin);
        assert_eq!(plan.tunnel_name, install.tunnel_name);
        assert_eq!(plan.listen, install.listen);
        assert_eq!(plan.network_namespace, install.network_namespace);
        assert_eq!(plan.network_namespace_unit, install.network_namespace_unit);
    }
}
