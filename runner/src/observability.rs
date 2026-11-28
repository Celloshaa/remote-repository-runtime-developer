//! Minimal instance metadata, current Cloudflare credential/quota probes and Git credential bridge.
//!
//! Historical Cloudflare observability/get_logs remains Edge-owned. The Runner reads install.json
//! for setup-derived identity, may perform bounded on-demand credential/quota reads for the owner
//! Usage view, and uses the protected machine credential endpoint for ordinary HTTPS Git. It owns
//! no Cloudflare telemetry history or usage counter.

use std::path::Path;
use std::time::Duration;

use anyhow::{Context, Result, bail};
use serde::Deserialize;

/// Non-secret installation identity written by setup.
/// Only the fields Runner startup and the Git credential helper consume are deserialized.
#[derive(Debug, Clone, Deserialize)]
pub struct Install {
    pub slug: String,
    pub lease_owner: String,
    #[serde(default)]
    pub public_origin: Option<String>,
    pub listen: String,
    #[serde(default)]
    pub release: String,
    #[serde(default)]
    pub account_id: Option<String>,
}

/// Reads the official-observability credential. The value is never printed or copied
/// anywhere else; failures are reported without it.
fn read_token(dir: &Path) -> Result<String> {
    #[cfg(windows)]
    {
        let protected_path = dir.join(crate::remote_access::CLOUDFLARE_SECRET_FILE);
        if protected_path.is_file() {
            let protected = std::fs::read(&protected_path)
                .with_context(|| format!("cannot read {}", protected_path.display()))?;
            let token = String::from_utf8(crate::platform::unprotect_secret(&protected)?)
                .context("Cloudflare API credential is not valid UTF-8")?
                .trim()
                .to_string();
            if token.is_empty() {
                bail!("Cloudflare API credential is empty");
            }
            return Ok(token);
        }
    }

    let path = dir.join("cloudflare.token");
    let token = std::fs::read_to_string(&path)
        .with_context(|| format!("cannot read {}", path.display()))?
        .trim()
        .to_string();
    if token.is_empty() {
        bail!("{} is empty", path.display());
    }
    Ok(token)
}

/// The non-secret installation identity on its own. `LIFECYCLE.md` §18 step 4 lets startup
/// read this to learn the setup-derived public origin it must accept; no credential is
/// opened and no Cloudflare API call is made. A machine installed for local use only still
/// has `install.json` for its native instance identity, but omits `public_origin` until remote
/// access is configured.
pub fn install(config_dir: &Path) -> Result<Install> {
    let metadata = config_dir.join("install.json");
    serde_json::from_str(
        &std::fs::read_to_string(&metadata)
            .with_context(|| format!("cannot read {}", metadata.display()))?,
    )
    .with_context(|| format!("{} is not valid installation metadata", metadata.display()))
}

pub(crate) fn machine_channel_configured(config_dir: &Path) -> bool {
    read_machine_token(config_dir).is_ok()
}

fn read_machine_token(config_dir: &Path) -> Result<String> {
    #[cfg(windows)]
    {
        read_token(config_dir)
    }
    #[cfg(target_os = "linux")]
    {
        let path = config_dir.join("server-channel.token");
        let metadata =
            std::fs::symlink_metadata(&path).context("Server machine channel is not configured")?;
        use std::os::unix::fs::PermissionsExt;
        if !metadata.is_file() || metadata.permissions().mode() & 0o077 != 0 {
            bail!("Server machine credential must be a private regular file");
        }
        let token = std::fs::read_to_string(path)?.trim().to_owned();
        if token.is_empty() {
            bail!("Server machine credential is empty");
        }
        Ok(token)
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        let _ = config_dir;
        bail!("Machine channels are not supported on this platform")
    }
}

/// Verify against the live Control MCP generation using the existing authenticated
/// machine channel. Local-only installations have no remote compatibility boundary.
pub(crate) async fn verify_contract_generation(
    config_dir: &Path,
    release: &str,
    digest: &str,
    protocol: &str,
) -> Result<()> {
    let install = install(config_dir)?;
    let Some(origin) = install.public_origin.as_deref() else {
        return Ok(());
    };
    let response = crate::network::client_builder(config_dir)?
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(10))
        .build()?
        .get(format!(
            "{}/r/{}/connection-machine?contract=identity",
            origin.trim_end_matches('/'),
            install.slug
        ))
        .bearer_auth(read_machine_token(config_dir)?)
        .send()
        .await?
        .error_for_status()?;
    let actual: serde_json::Value = response.json().await?;
    if actual["release_version"] != release
        || actual["contract_sha256"] != digest
        || actual["mcp_revision"] != protocol
    {
        bail!(
            "ContractGenerationMismatch: candidate release={release} contract={digest} protocol={protocol}; live Edge identity={actual}"
        );
    }
    Ok(())
}

#[derive(Debug, Clone)]
pub(crate) struct ApiQuota {
    pub used: u64,
    pub remaining: u64,
    pub limit: u64,
    pub reset_seconds: u64,
    pub window_seconds: u64,
}

#[derive(Debug, Clone)]
pub(crate) struct CloudflareCredentialProbe {
    pub provider_status: Option<String>,
    pub expires_on: Option<String>,
    pub not_before: Option<String>,
    pub token_reason: Option<&'static str>,
    pub quota: Option<ApiQuota>,
    pub quota_reason: Option<&'static str>,
    pub plan: Option<String>,
    pub plan_reason: Option<&'static str>,
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum QuotaProbe {
    Account,
    WorkersAiModels,
}

fn rate_parameter(value: &str, name: &str) -> Option<u64> {
    value
        .split(',')
        .next()?
        .split(';')
        .skip(1)
        .find_map(|part| {
            let (key, value) = part.trim().split_once('=')?;
            (key == name)
                .then(|| value.trim().parse::<u64>().ok())
                .flatten()
        })
}

fn quota_from_headers(headers: &reqwest::header::HeaderMap) -> Option<ApiQuota> {
    let rate = headers.get("ratelimit")?.to_str().ok()?;
    let policy = headers.get("ratelimit-policy")?.to_str().ok()?;
    let remaining = rate_parameter(rate, "r")?;
    let reset_seconds = rate_parameter(rate, "t")?;
    let limit = rate_parameter(policy, "q")?;
    let window_seconds = rate_parameter(policy, "w")?;
    Some(ApiQuota {
        used: limit.saturating_sub(remaining),
        remaining,
        limit,
        reset_seconds,
        window_seconds,
    })
}

async fn token_probe(
    client: &reqwest::Client,
    account_id: &str,
    token: &str,
) -> (
    Option<String>,
    Option<String>,
    Option<String>,
    Option<&'static str>,
) {
    let response = match client
        .get(format!(
            "https://api.cloudflare.com/client/v4/accounts/{account_id}/tokens/verify"
        ))
        .bearer_auth(token)
        .send()
        .await
    {
        Ok(response) => response,
        Err(_) => return (None, None, None, Some("provider_unreachable")),
    };
    if !response.status().is_success() {
        return (None, None, None, Some("provider_rejected"));
    }
    let body: serde_json::Value = match response.json().await {
        Ok(body) => body,
        Err(_) => return (None, None, None, Some("provider_response_invalid")),
    };
    let result = &body["result"];
    let status = result["status"].as_str().map(str::to_owned);
    let reason = status.is_none().then_some("provider_response_invalid");
    (
        status,
        result["expires_on"].as_str().map(str::to_owned),
        result["not_before"].as_str().map(str::to_owned),
        reason,
    )
}

async fn quota_probe(
    client: &reqwest::Client,
    account_id: &str,
    token: &str,
    probe: QuotaProbe,
) -> (Option<ApiQuota>, Option<&'static str>) {
    let url = match probe {
        QuotaProbe::Account => {
            format!("https://api.cloudflare.com/client/v4/accounts/{account_id}")
        }
        QuotaProbe::WorkersAiModels => format!(
            "https://api.cloudflare.com/client/v4/accounts/{account_id}/ai/models/search?per_page=1"
        ),
    };
    let response = match client.get(url).bearer_auth(token).send().await {
        Ok(response) => response,
        Err(_) => return (None, Some("provider_unreachable")),
    };
    if !response.status().is_success() {
        return (None, Some("provider_rejected"));
    }
    match quota_from_headers(response.headers()) {
        Some(quota) => (Some(quota), None),
        None => (None, Some("quota_headers_unavailable")),
    }
}

async fn plan_probe(
    client: &reqwest::Client,
    account_id: &str,
    token: &str,
) -> (Option<String>, Option<&'static str>) {
    let response = match client
        .get(format!(
            "https://api.cloudflare.com/client/v4/accounts/{account_id}/subscriptions"
        ))
        .bearer_auth(token)
        .send()
        .await
    {
        Ok(response) => response,
        Err(_) => return (None, Some("provider_unreachable")),
    };
    if !response.status().is_success() {
        return (None, Some("provider_rejected"));
    }
    let body: serde_json::Value = match response.json().await {
        Ok(body) => body,
        Err(_) => return (None, Some("provider_response_invalid")),
    };
    let plan = body["result"]
        .as_array()
        .into_iter()
        .flatten()
        .find_map(|subscription| {
            subscription["rate_plan"]["public_name"]
                .as_str()
                .or_else(|| subscription["rate_plan"]["id"].as_str())
                .map(str::to_owned)
        });
    let reason = plan.is_none().then_some("plan_unavailable");
    (plan, reason)
}

pub(crate) async fn cloudflare_credential_probe(
    config_dir: &Path,
    account_id: &str,
    token: &str,
    quota: QuotaProbe,
) -> CloudflareCredentialProbe {
    if account_id.is_empty() || token.is_empty() {
        return CloudflareCredentialProbe {
            provider_status: None,
            expires_on: None,
            not_before: None,
            token_reason: Some("not_configured"),
            quota: None,
            quota_reason: Some("not_configured"),
            plan: None,
            plan_reason: Some("not_configured"),
        };
    }
    let client = match crate::network::client_builder(config_dir).and_then(|builder| {
        builder
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(Into::into)
    }) {
        Ok(client) => client,
        Err(_) => {
            return CloudflareCredentialProbe {
                provider_status: None,
                expires_on: None,
                not_before: None,
                token_reason: Some("client_unavailable"),
                quota: None,
                quota_reason: Some("client_unavailable"),
                plan: None,
                plan_reason: Some("client_unavailable"),
            };
        }
    };
    let (token_result, quota_result, plan_result) = tokio::join!(
        token_probe(&client, account_id, token),
        quota_probe(&client, account_id, token, quota),
        plan_probe(&client, account_id, token)
    );
    CloudflareCredentialProbe {
        provider_status: token_result.0,
        expires_on: token_result.1,
        not_before: token_result.2,
        token_reason: token_result.3,
        quota: quota_result.0,
        quota_reason: quota_result.1,
        plan: plan_result.0,
        plan_reason: plan_result.1,
    }
}

pub(crate) fn owner_cloudflare_credential(config_dir: &Path) -> Option<(String, String)> {
    let install = install(config_dir).ok()?;
    let account_id = install.account_id?;
    let token = read_token(config_dir).ok()?;
    (!account_id.is_empty() && !token.is_empty()).then_some((account_id, token))
}

#[cfg(any(windows, target_os = "linux"))]
pub(crate) async fn owner_connection_health(
    config_dir: &Path,
    runner_slug: &str,
) -> Result<serde_json::Value> {
    let install = install(config_dir)?;
    let public_origin = install
        .public_origin
        .as_deref()
        .context("Developer remote access is not configured")?;
    let token = read_machine_token(config_dir)?;
    // Edge protocol health has an 8s probe budget. Keep the owner-facing round trip
    // bounded slightly above that so public health can never drift toward Cloudflare's
    // 125s connected-origin timeout.
    let client = crate::network::client_builder(config_dir)?
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(10))
        .build()
        .context("cannot construct Developer connection-health client")?;
    let response = client
        .get(format!(
            "{}/r/{}/connection-machine",
            public_origin.trim_end_matches('/'),
            runner_slug
        ))
        .bearer_auth(token)
        .send()
        .await;
    let response = match response {
        Ok(response) => response,
        Err(error) => {
            return Ok(local_control_health(
                runner_slug,
                &crate::network::classify_http_error(config_dir, &error),
            ));
        }
    };
    let status = response.status();
    if status.as_u16() == 407 {
        return Ok(local_control_health(
            runner_slug,
            &crate::network::transport_failure(config_dir, "proxy_authentication"),
        ));
    }
    if !status.is_success() {
        bail!(
            "Developer Edge connection-health request returned HTTP {}",
            status.as_u16()
        );
    }
    response
        .json::<serde_json::Value>()
        .await
        .context("Developer Edge connection-health response is invalid")
}

// The local control channel is proven by this request; remote layers remain UNKNOWN.
// This is recovery evidence, never an alternative operational Ready mode.
fn local_control_health(
    runner: &str,
    diagnostic: &crate::network::TransportFailure,
) -> serde_json::Value {
    use serde_json::json;
    let unknown = json!({"state":"unknown", "message":"Public path could not be verified from local control."});
    json!({
        "kind":"connection_health", "runner":runner, "state":"degraded",
        "summary":diagnostic.message, "remote_configured":true,
        "layers":{
            "host":{"state":"ready","message":"Authenticated local Agent/host control answered."},
            "agent":{"state":"ready","message":"Local Agent control is available for recovery."},
            "runner":unknown, "edge":unknown, "auth":unknown, "tunnel":unknown,
            "mcp":{"state":"offline","message":"Public MCP reachability is not verified."},
            "network":{"state":"degraded","message":diagnostic.message}
        },
        "actions":["retry","diagnose"],
        "evidence":{"cloudflare_observability":"unavailable", "network_diagnostic":diagnostic}
    })
}

/// Git credential-helper read path for ordinary HTTPS Git. The owner GitHub token lives only in
/// the local Runner Vault (DPAPI-protected on Windows). Git receives it through the credential
/// protocol on stdin/stdout; the token is never written into remotes, process arguments or config.
pub async fn github_git_credential(config_dir: &Path, request: &str) -> Result<String> {
    let mut protocol = None;
    let mut host = None;
    for line in request.lines() {
        if let Some(value) = line.strip_prefix("protocol=") {
            protocol = Some(value);
        } else if let Some(value) = line.strip_prefix("host=") {
            host = Some(value);
        }
    }
    if protocol != Some("https") || host != Some("github.com") {
        return Ok(String::new());
    }

    let token = match crate::vault::read(config_dir, crate::core::GITHUB_CREDENTIAL_ID) {
        Ok(token) => token,
        Err(_) => return Ok(String::new()),
    };
    if token.trim().is_empty() {
        bail!("GitHub credential authority returned an empty token");
    }
    Ok(format!(
        "username=x-access-token\npassword={}\n",
        token.trim()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn contract_readiness_checks_live_edge_identity_over_machine_channel() {
        use std::io::{Read, Write};
        let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
        let root = std::env::temp_dir().join(format!(
            "developer-contract-readiness-{}",
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("cloudflare.token"), "fixture-token").unwrap();
        #[cfg(target_os = "linux")]
        {
            use std::os::unix::fs::PermissionsExt;
            let token = root.join("server-channel.token");
            std::fs::write(&token, "fixture-token").unwrap();
            std::fs::set_permissions(&token, std::fs::Permissions::from_mode(0o600)).unwrap();
        }
        let mut settings = crate::execution_target::InstanceSettings::default();
        settings.network.mode = crate::network::NetworkMode::Direct;
        settings.save(&root).unwrap();
        for (digest, expected_ok) in [(crate::contract::CONTRACT_SHA256, true), ("stale", false)] {
            let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            listener.set_nonblocking(true).unwrap();
            std::fs::write(
                root.join("install.json"),
                serde_json::to_vec(&serde_json::json!({
                    "slug":"fixture","lease_owner":"fixture","listen":"127.0.0.1:1",
                    "public_origin":format!("http://{}", listener.local_addr().unwrap()),
                }))
                .unwrap(),
            )
            .unwrap();
            let body = serde_json::json!({"release_version":crate::contract::RELEASE_VERSION,
                "contract_sha256":digest,"mcp_revision":crate::contract::MCP_REVISION})
            .to_string();
            let responder = std::thread::spawn(move || {
                let deadline = std::time::Instant::now() + Duration::from_secs(5);
                let (mut stream, _) = loop {
                    match listener.accept() {
                        Ok(connection) => break connection,
                        Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                            assert!(
                                std::time::Instant::now() < deadline,
                                "contract readiness fixture did not receive the local request"
                            );
                            std::thread::sleep(Duration::from_millis(10));
                        }
                        Err(error) => panic!("contract readiness fixture accept failed: {error}"),
                    }
                };
                let mut bytes = [0; 4096];
                let count = stream.read(&mut bytes).unwrap();
                let request = String::from_utf8_lossy(&bytes[..count]).to_lowercase();
                assert!(
                    request.starts_with("get /r/fixture/connection-machine?contract=identity ")
                );
                assert!(request.contains("authorization: bearer fixture-token"));
                write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", body.len(), body).unwrap();
            });
            let result = verify_contract_generation(
                &root,
                crate::contract::RELEASE_VERSION,
                crate::contract::CONTRACT_SHA256,
                crate::contract::MCP_REVISION,
            )
            .await;
            responder.join().unwrap();
            if expected_ok {
                result.unwrap();
            } else {
                assert!(
                    result
                        .unwrap_err()
                        .to_string()
                        .contains("ContractGenerationMismatch")
                );
            }
        }
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn parses_cloudflare_rate_limit_headers() {
        let mut headers = reqwest::header::HeaderMap::new();
        headers.insert("ratelimit", "\"default\";r=1199;t=1".parse().unwrap());
        headers.insert(
            "ratelimit-policy",
            "\"default\";q=1200;w=300".parse().unwrap(),
        );
        let quota = quota_from_headers(&headers).unwrap();
        assert_eq!(quota.used, 1);
        assert_eq!(quota.remaining, 1199);
        assert_eq!(quota.limit, 1200);
        assert_eq!(quota.reset_seconds, 1);
        assert_eq!(quota.window_seconds, 300);
    }
}

#[cfg(test)]
mod connection_health_tests {
    #[test]
    fn local_control_is_recovery_and_cannot_certify_remote_layers() {
        let diagnostic = crate::network::TransportFailure {
            layer: "application_http",
            kind: "proxy_authentication",
            proxy_mode: crate::network::NetworkMode::Manual,
            message: "The configured HTTP proxy rejected authentication.",
        };
        let health = super::local_control_health("fixture", &diagnostic);
        assert_eq!(health["state"], "degraded");
        assert_eq!(health["layers"]["host"]["state"], "ready");
        for layer in ["runner", "edge", "auth", "tunnel"] {
            assert_eq!(health["layers"][layer]["state"], "unknown");
        }
        assert!(health["layers"].get("runtime").is_none());
        assert_eq!(
            health["evidence"]["network_diagnostic"]["kind"],
            "proxy_authentication"
        );
    }
}
