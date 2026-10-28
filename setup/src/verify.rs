//! Setup Phase 7 (LIFECYCLE.md §16): the eight ordered verifications, then the green
//! result block.
//!
//! Registration in this architecture is the verified deterministic route, not a registry
//! row, so every check below inspects the real installed path: the local Runner, the two
//! local services, the dedicated Tunnel, the DNS record, the Access boundary, the deployed
//! Worker route table and the stored observability credential. Activation stays browser-only.

use std::process::{Command, Stdio};

use anyhow::{Context, Result, bail};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::cloudflare::Cloudflare;
use crate::embedded;
use crate::install::Install;
use crate::plan::Plan;
use crate::prereq::{Environment, Platform};
use crate::services::{
    runner_service, termux_runner_service, termux_tunnel_service, tunnel_service,
};
use crate::terminal;

#[derive(Deserialize)]
struct Version {
    release_version: String,
    mcp_revision: String,
    contract_sha256: String,
}

fn local_client() -> Result<reqwest::Client> {
    // These probes are strictly loopback-only. Never let a user/system proxy intercept
    // Runner readiness checks; proxy policy belongs to outbound application/Tunnel traffic.
    reqwest::Client::builder()
        .no_proxy()
        .user_agent(concat!("repository-runtime/", env!("CARGO_PKG_VERSION")))
        .build()
        .context("cannot build the verification client")
}

/// Check 1. The loopback-only version endpoint must describe exactly this release and this
/// contract; anything else means the running Runner is not the one just installed.
async fn check_version(client: &reqwest::Client, listen: &str) -> Result<()> {
    let revision = embedded::mcp_revision()?;
    let contract = embedded::contract_sha256();
    match client.get(format!("http://{listen}/version")).send().await {
        Ok(response) if response.status().is_success() => {
            let version: Version = response
                .json()
                .await
                .context("local /version is not the contract version object")?;
            if version.release_version != embedded::RELEASE {
                bail!(
                    "local /version reports release {}, not {}",
                    version.release_version,
                    embedded::RELEASE
                );
            }
            if version.mcp_revision != revision {
                bail!(
                    "local /version reports MCP revision {}, not {revision}",
                    version.mcp_revision
                );
            }
            if version.contract_sha256 != contract {
                bail!(
                    "local /version reports CONTRACT {}, not {contract}",
                    version.contract_sha256
                );
            }
            Ok(())
        }
        Ok(response) => bail!("local version readiness failed: HTTP {}", response.status()),
        Err(error) => {
            Err(error).context("local Runner is not ready after service readiness notification")
        }
    }
}

fn local_request(method: &str, revision: &str) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": method,
        "params": {
            "_meta": {
                "io.modelcontextprotocol/protocolVersion": revision,
                "io.modelcontextprotocol/clientCapabilities": {},
            },
        },
    })
}

/// One local MCP POST with the mirrored routing headers CONTRACT.json requires of every
/// body processor, so a header/body mismatch cannot pass as a successful check.
async fn local_mcp(
    client: &reqwest::Client,
    listen: &str,
    slug: &str,
    method: &str,
    revision: &str,
) -> Result<()> {
    let body = local_request(method, revision);
    let response = client
        .post(format!("http://{listen}/r/{slug}"))
        .header("MCP-Protocol-Version", revision)
        .header("Mcp-Method", method)
        .header("Content-Type", "application/json")
        .header("Accept", "application/json, text/event-stream")
        .json(&body)
        .send()
        .await
        .with_context(|| format!("local {method} did not reach the Runner"))?;
    let status = response.status();
    let payload: Value = response
        .json()
        .await
        .with_context(|| format!("local {method} returned no JSON body"))?;
    if !status.is_success() || payload.get("result").is_none() {
        bail!("local {method} failed (HTTP {status}): {payload}");
    }
    Ok(())
}

/// Check 3. Both services must actually be running under the platform's own service
/// manager; setup does not infer this from having started them.
fn check_services(environment: &Environment, instance: &str) -> Result<()> {
    let services = match environment.platform {
        Platform::LinuxSystemd => [runner_service(instance), tunnel_service(instance)],
        Platform::Termux => [
            termux_runner_service(instance),
            termux_tunnel_service(instance),
        ],
    };
    for service in services {
        let running = match environment.platform {
            Platform::LinuxSystemd => Command::new("systemctl")
                .args(["is-active", "--quiet", &service])
                .status()
                .with_context(|| format!("cannot query {service}"))?
                .success(),
            Platform::Termux => {
                let output = Command::new("sv")
                    .args(["status", &service])
                    .env("SVDIR", environment.prefix.join("var").join("service"))
                    .env("LOGDIR", environment.prefix.join("var").join("log"))
                    .stdin(Stdio::null())
                    .output()
                    .with_context(|| format!("cannot query {service}"))?;
                output.status.success()
                    && String::from_utf8_lossy(&output.stdout).starts_with("run:")
            }
        };
        if !running {
            bail!("{service} is not running");
        }
    }
    Ok(())
}

/// Check 4. The dedicated Tunnel must have at least one live connector; a Tunnel with no
/// connector publishes a hostname nothing answers on.
async fn check_connector(api: &Cloudflare, account_id: &str, tunnel_id: &str) -> Result<()> {
    let path = format!("/accounts/{account_id}/cfd_tunnel/{tunnel_id}/connections");
    let connections: Vec<Value> = api.get(&path, "Tunnel connections").await?;
    let connected = connections.iter().any(|connection| {
        connection
            .get("conns")
            .and_then(Value::as_array)
            .is_some_and(|conns| {
                conns.iter().any(|conn| {
                    conn.get("is_pending_reconnect").and_then(Value::as_bool) != Some(true)
                })
            })
    });
    if connected {
        return Ok(());
    }
    bail!(
        "Tunnel reports no connected connector after service readiness notification; inspect native service/provider status"
    )
}

/// Check 5. The exact proxied CNAME, read back from the DNS API. Public resolution is a
/// separate check because a proxied record is flattened at the edge.
async fn check_dns(api: &Cloudflare, zone_id: &str, hostname: &str, tunnel_id: &str) -> Result<()> {
    #[derive(Deserialize)]
    struct Record {
        #[serde(rename = "type", default)]
        kind: String,
        #[serde(default)]
        content: String,
        #[serde(default)]
        proxied: bool,
    }
    let records: Vec<Record> = api
        .get_all(
            &format!("/zones/{zone_id}/dns_records?name={hostname}"),
            "Runner DNS verification",
        )
        .await?;
    let target = format!("{tunnel_id}.cfargotunnel.com");
    let exact = records
        .iter()
        .any(|record| record.kind == "CNAME" && record.content == target && record.proxied);
    if !exact {
        bail!("{hostname} is not the expected proxied CNAME to {target}");
    }
    Ok(())
}

/// Check 6. An unauthenticated public request must be challenged or denied by Access. A
/// redirect is not followed, because the challenge itself is the evidence.
async fn check_access_boundary(urls: &[String]) -> Result<()> {
    let client = reqwest::Client::builder()
        .user_agent(concat!("repository-runtime/", env!("CARGO_PKG_VERSION")))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .context("cannot build the Access verification client")?;
    for url in urls {
        let url = url.as_str();
        let response = client
            .post(url)
            .send()
            .await
            .with_context(|| format!("{url}: authentication boundary is unreachable"))?;
        match response.status().as_u16() {
            302 | 303 | 401 | 403 => {}
            status => bail!(
                "{url}: unexpected unauthenticated HTTP {status}; provider response is authoritative, no local retry policy"
            ),
        }
    }
    Ok(())
}

/// Check 7. The deployed Worker must contain current exact-map routing and its setup-owned
/// `RUNNERS` binding must contain this exact installation mapping.
async fn check_route_table(
    api: &Cloudflare,
    account_id: &str,
    plan: &Plan,
    install: &Install,
) -> Result<()> {
    let module = api
        .get_text(
            &format!(
                "/accounts/{account_id}/workers/scripts/{}/content/v2",
                plan.worker_script
            ),
            "deployed Worker route table",
        )
        .await?;
    if !module.contains("RUNNERS") || module.contains("runner-${slug}") {
        bail!("the deployed Worker does not contain current exact RUNNERS routing");
    }
    if !module.contains(embedded::RELEASE) || !module.contains(&embedded::contract_sha256()) {
        bail!("the deployed Worker is not the embedded release");
    }

    let settings: Value = api
        .get(
            &format!(
                "/accounts/{account_id}/workers/scripts/{}/settings",
                plan.worker_script
            ),
            "Worker RUNNERS verification",
        )
        .await?;
    let bindings = settings
        .get("bindings")
        .and_then(Value::as_array)
        .context("deployed Worker has no bindings array")?;
    if !bindings.iter().any(|binding| {
        binding.get("name").and_then(Value::as_str) == Some("ASSETS")
            && binding.get("type").and_then(Value::as_str) == Some("assets")
    }) {
        bail!("deployed Worker has no ASSETS binding");
    }

    let text = settings
        .get("bindings")
        .and_then(Value::as_array)
        .and_then(|bindings| {
            bindings.iter().find_map(|binding| {
                (binding.get("name").and_then(Value::as_str) == Some("RUNNERS")
                    && binding.get("type").and_then(Value::as_str) == Some("plain_text"))
                .then(|| binding.get("text").and_then(Value::as_str))
                .flatten()
            })
        })
        .context("deployed Worker has no plain-text RUNNERS binding")?;
    let runners: Vec<Value> =
        serde_json::from_str(text).context("deployed RUNNERS binding is not valid JSON")?;
    let exact = runners.iter().any(|entry| {
        entry.get("slug").and_then(Value::as_str) == Some(plan.slug.as_str())
            && entry.get("origin").and_then(Value::as_str) == Some(plan.runner_origin.as_str())
            && entry.get("tunnel_id").and_then(Value::as_str) == Some(install.tunnel_id.as_str())
    });
    if !exact {
        bail!("deployed RUNNERS binding does not contain this exact Runner mapping");
    }
    Ok(())
}

/// Check 8. The persisted token can do exactly what `get_logs`/`observe` need later: read
/// this Tunnel, read its dedicated connections resource and prepare a Live Tail session.
/// Nothing is consumed and no event is retained.
async fn check_observability(api: &Cloudflare, account_id: &str, install: &Install) -> Result<()> {
    let tunnel_id = &install.tunnel_id;
    let _: Value = api
        .get(
            &format!("/accounts/{account_id}/cfd_tunnel/{tunnel_id}"),
            "Tunnel read",
        )
        .await?;
    let _: Vec<Value> = api
        .get(
            &format!("/accounts/{account_id}/cfd_tunnel/{tunnel_id}/connections"),
            "Tunnel connections read",
        )
        .await?;
    #[derive(Deserialize)]
    struct Prepared {
        #[serde(rename = "wsUrl")]
        ws_url: String,
    }
    let prepared: Prepared = api
        .post(
            &format!("/accounts/{account_id}/workers/observability/telemetry/live-tail"),
            &json!({ "scriptId": install.worker_script }),
            "Live Tail preparation",
        )
        .await?;
    if prepared.ws_url.is_empty() {
        bail!("Live Tail preparation returned no session URL");
    }
    Ok(())
}

pub async fn probe_local_runtime(listen: &str, slug: &str) -> Result<()> {
    let client = local_client()?;
    let revision = embedded::mcp_revision()?;
    check_version(&client, listen)
        .await
        .context("local verification 1 (/version)")?;
    local_mcp(&client, listen, slug, "server/discover", &revision)
        .await
        .context("local verification 2 (server/discover)")?;
    local_mcp(&client, listen, slug, "tools/list", &revision)
        .await
        .context("local verification 3 (tools/list)")
}

fn probe_network_namespace(plan: &Plan) -> Result<()> {
    let namespace = plan
        .network_namespace
        .as_deref()
        .context("network namespace probe requested without a namespace")?;
    let executable =
        std::env::current_exe().context("cannot resolve setup executable for namespace probe")?;
    let status = Command::new("/usr/bin/ip")
        .args(["netns", "exec", namespace])
        .arg(executable)
        .args([
            "__verify-local",
            "--listen",
            &plan.listen,
            "--slug",
            &plan.slug,
        ])
        .status()
        .context("cannot execute local verification inside the preserved network namespace")?;
    if !status.success() {
        bail!("local verification inside network namespace {namespace} exited with {status}");
    }
    Ok(())
}

pub async fn run_local(environment: &Environment, plan: &Plan) -> Result<()> {
    if plan.network_namespace.is_some() {
        probe_network_namespace(plan)?;
    } else {
        probe_local_runtime(&plan.listen, &plan.slug).await?;
    }
    check_services(environment, &plan.instance).context("local verification 4 (services)")
}

/// Phase 8 in the documented order, then the green result block. Every failure is reported
/// as itself; no check is skipped, softened or inferred from an earlier one.
pub async fn run(
    api: &Cloudflare,
    environment: &Environment,
    plan: &Plan,
    install: &Install,
) -> Result<()> {
    terminal::heading("Verifying the installation.");
    run_local(environment, plan).await?;
    check_connector(api, &install.account_id, &install.tunnel_id)
        .await
        .context("verification 4 (Tunnel connector)")?;
    check_dns(
        api,
        &plan.zone.id,
        plan.runner_hostname(),
        &install.tunnel_id,
    )
    .await
    .context("verification 5 (Runner DNS record)")?;
    check_access_boundary(&[
        plan.public_origin.clone(),
        format!("{}/r/{}", plan.runner_origin, plan.slug),
    ])
    .await
    .context("verification 6 (Access boundary)")?;
    check_route_table(api, &install.account_id, plan, install)
        .await
        .context("verification 7 (Worker route table)")?;
    check_observability(api, &install.account_id, install)
        .await
        .context("verification 8 (observability token)")?;

    terminal::line("");
    terminal::done(&[
        ("Instance:", plan.instance.clone()),
        ("Worker:", plan.public_origin.clone()),
        ("MCP:", plan.mcp_endpoint().to_string()),
        ("Runner:", plan.runner_origin.clone()),
        ("Manage:", plan.management_url()),
        (
            "Status:",
            "installed, tunnel connected, registered".to_string(),
        ),
        (
            "Next:",
            "open Manage to view Runners; the first registered Runner is the default active Runner"
                .to_string(),
        ),
    ]);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_request_puts_required_context_in_params_meta() {
        let request = local_request("server/discover", "2026-07-28");
        assert!(request.get("_meta").is_none());
        let meta = request
            .pointer("/params/_meta")
            .and_then(Value::as_object)
            .expect("request metadata belongs in params._meta");
        assert_eq!(
            meta.get("io.modelcontextprotocol/protocolVersion")
                .and_then(Value::as_str),
            Some("2026-07-28")
        );
        assert!(
            meta.get("io.modelcontextprotocol/clientCapabilities")
                .is_some_and(Value::is_object)
        );
    }
}
