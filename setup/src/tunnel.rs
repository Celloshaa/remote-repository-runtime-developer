//! Setup Phase 5 (LIFECYCLE.md §14): the one dedicated remotely-managed Tunnel of this
//! Runner, its ingress, its proxied DNS record and its credential.
//!
//! One Tunnel and one token belong to exactly one Runner machine; a shared Tunnel would
//! make two machines replicas of one identity, which this architecture forbids.

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::access::Access;
use crate::cloudflare::{Cloudflare, ingress};
use crate::plan::Plan;

/// `GET/POST …/cfd_tunnel` (EVIDENCE `CF-TUNNEL-CREATE`).
#[derive(Debug, Clone, Deserialize)]
struct Tunnel {
    id: String,
    #[serde(default)]
    name: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct TunnelSummary {
    pub id: String,
    pub name: String,
    pub owned: bool,
    pub empty: bool,
    pub reusable: bool,
}

/// One DNS record of the selected zone (EVIDENCE `CF-DNS-API`).
#[derive(Debug, Deserialize)]
struct Record {
    id: String,
    #[serde(rename = "type", default)]
    kind: String,
    #[serde(default)]
    content: String,
}

#[derive(Deserialize)]
struct TunnelToken(String);

fn configuration_empty(existing: Option<&Value>) -> bool {
    let Some(existing) = existing else {
        return true;
    };
    let rules = existing
        .pointer("/config/ingress")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    !rules.iter().any(|rule| {
        rule.get("hostname")
            .and_then(Value::as_str)
            .is_some_and(|hostname| !hostname.trim().is_empty())
    })
}

async fn tunnel_empty(api: &Cloudflare, account_id: &str, tunnel_id: &str) -> Result<bool> {
    let existing: Option<Value> = api
        .get_optional(
            &format!("/accounts/{account_id}/cfd_tunnel/{tunnel_id}/configurations"),
            "Tunnel configuration discovery",
        )
        .await?;
    Ok(configuration_empty(existing.as_ref()))
}

pub async fn inventory(
    api: &Cloudflare,
    account_id: &str,
    existing_tunnel_id: Option<&str>,
) -> Result<Vec<TunnelSummary>> {
    let mut tunnels: Vec<Tunnel> = api
        .get_all(
            &format!("/accounts/{account_id}/cfd_tunnel?is_deleted=false"),
            "Tunnel inventory discovery",
        )
        .await?;
    tunnels.sort_by(|left, right| {
        left.name
            .cmp(&right.name)
            .then_with(|| left.id.cmp(&right.id))
    });

    let mut result = Vec::with_capacity(tunnels.len());
    for tunnel in tunnels {
        let owned = existing_tunnel_id
            .filter(|id| !id.is_empty())
            .is_some_and(|id| id == tunnel.id);
        let empty = tunnel_empty(api, account_id, &tunnel.id).await?;
        result.push(TunnelSummary {
            id: tunnel.id,
            name: tunnel.name,
            owned,
            empty,
            reusable: owned || empty,
        });
    }
    Ok(result)
}

/// Pre-mutation ownership guard. A dedicated Tunnel may be reused only when this local
/// instance already records its exact Cloudflare identity. Name equality alone is not ownership.
pub async fn preflight(
    api: &Cloudflare,
    account_id: &str,
    plan: &Plan,
    existing_tunnel_id: Option<&str>,
    selected_tunnel_id: Option<&str>,
) -> Result<()> {
    let tunnels: Vec<Tunnel> = api
        .get_all(
            &format!(
                "/accounts/{account_id}/cfd_tunnel?is_deleted=false&name={}",
                plan.tunnel_name
            ),
            "Tunnel collision discovery",
        )
        .await?;
    let exact: Vec<&Tunnel> = tunnels
        .iter()
        .filter(|tunnel| tunnel.name == plan.tunnel_name)
        .collect();
    if exact.len() > 1 {
        bail!(
            "resource collision: multiple active Tunnels use name {}",
            plan.tunnel_name
        );
    }

    if let Some(selected) = selected_tunnel_id
        && exact.iter().all(|tunnel| tunnel.id != selected)
    {
        bail!(
            "selected Cloudflare Tunnel {selected} does not match the selected Tunnel name {}; refresh discovery before applying",
            plan.tunnel_name
        );
    }

    if let Some(tunnel) = exact.first() {
        let owned = existing_tunnel_id
            .filter(|id| !id.is_empty())
            .is_some_and(|id| id == tunnel.id);
        let selected_empty = selected_tunnel_id
            .filter(|id| !id.is_empty())
            .is_some_and(|id| id == tunnel.id)
            && tunnel_empty(api, account_id, &tunnel.id).await?;
        if !owned && !selected_empty {
            bail!(
                "resource collision: Tunnel name {} already belongs to Cloudflare Tunnel {}; explicitly select an empty Tunnel from discovery or choose a new name",
                plan.tunnel_name,
                tunnel.id
            );
        }
    }
    Ok(())
}

/// The dedicated Tunnel of this Runner: reused only at the exact owner-confirmed name,
/// created with `config_src=cloudflare` otherwise. `tunnel_secret` is
/// omitted because the official API defines it for locally-managed Tunnels only.
async fn ensure_tunnel(api: &Cloudflare, account_id: &str, name: &str) -> Result<Tunnel> {
    let existing: Vec<Tunnel> = api
        .get_all(
            &format!("/accounts/{account_id}/cfd_tunnel?is_deleted=false&name={name}"),
            "Tunnel discovery",
        )
        .await?;
    if let Some(tunnel) = existing.into_iter().find(|tunnel| tunnel.name == name) {
        return Ok(tunnel);
    }
    api.post(
        &format!("/accounts/{account_id}/cfd_tunnel"),
        &json!({ "name": name, "config_src": "cloudflare" }),
        "Tunnel creation",
    )
    .await
}

fn owned_tunnel_name_allowed(actual: &str, expected: &str, alternate: Option<&str>) -> bool {
    actual == expected || alternate == Some(actual)
}
async fn owned_tunnel(
    api: &Cloudflare,
    account_id: &str,
    tunnel_id: &str,
    expected_name: &str,
    alternate_name: Option<&str>,
) -> Result<Tunnel> {
    let tunnels: Vec<Tunnel> = api
        .get_all(
            &format!("/accounts/{account_id}/cfd_tunnel?is_deleted=false"),
            "owned Tunnel discovery",
        )
        .await?;
    let tunnel = tunnels
        .into_iter()
        .find(|tunnel| tunnel.id == tunnel_id)
        .with_context(|| format!("owned Cloudflare Tunnel {tunnel_id} is no longer active"))?;
    if !owned_tunnel_name_allowed(&tunnel.name, expected_name, alternate_name) {
        bail!(
            "owned Cloudflare Tunnel {tunnel_id} name changed unexpectedly: expected {expected_name}{}; found {}",
            alternate_name
                .map(|name| format!(" or canonical {name}"))
                .unwrap_or_default(),
            tunnel.name
        );
    }
    Ok(tunnel)
}

async fn rename_owned_tunnel(
    api: &Cloudflare,
    account_id: &str,
    tunnel: Tunnel,
    desired_name: &str,
) -> Result<Tunnel> {
    if tunnel.name == desired_name {
        return Ok(tunnel);
    }
    let collisions: Vec<Tunnel> = api
        .get_all(
            &format!("/accounts/{account_id}/cfd_tunnel?is_deleted=false&name={desired_name}"),
            "Tunnel rename collision discovery",
        )
        .await?;
    if collisions.iter().any(|other| other.id != tunnel.id) {
        bail!(
            "resource collision: Tunnel name {desired_name} already belongs to another active Tunnel"
        );
    }
    let updated: Tunnel = api
        .patch(
            &format!("/accounts/{account_id}/cfd_tunnel/{}", tunnel.id),
            &json!({"name": desired_name}),
            "owned Tunnel rename",
        )
        .await?;
    if updated.id != tunnel.id || updated.name != desired_name {
        bail!("Cloudflare Tunnel rename verification failed");
    }
    Ok(updated)
}

async fn guard_owned_previous_dns(
    api: &Cloudflare,
    zone_id: &str,
    hostname: &str,
    tunnel_id: &str,
) -> Result<()> {
    let target = format!("{tunnel_id}.cfargotunnel.com");
    let records: Vec<Record> = api
        .get_all(
            &format!("/zones/{zone_id}/dns_records?name={hostname}"),
            "legacy Runner DNS ownership verification",
        )
        .await?;
    if records
        .iter()
        .any(|record| record.kind != "CNAME" || record.content != target)
    {
        bail!("legacy Runner hostname {hostname} is no longer owned by the selected Tunnel");
    }
    Ok(())
}

pub async fn retire_owned_runner_dns(
    api: &Cloudflare,
    zone_id: &str,
    hostname: &str,
    tunnel_id: &str,
) -> Result<bool> {
    guard_owned_previous_dns(api, zone_id, hostname, tunnel_id).await?;
    let records: Vec<Record> = api
        .get_all(
            &format!("/zones/{zone_id}/dns_records?name={hostname}"),
            "legacy Runner DNS retirement discovery",
        )
        .await?;
    let mut changed = false;
    for record in records {
        changed |= api
            .delete_optional(
                &format!("/zones/{zone_id}/dns_records/{}", record.id),
                "legacy Runner DNS retirement",
            )
            .await?;
    }
    Ok(changed)
}

/// An owned existing Tunnel that serves a
/// different hostname is somebody else's; setup stops instead of taking it over.
async fn guard_configuration(
    api: &Cloudflare,
    account_id: &str,
    tunnel: &Tunnel,
    hostname: &str,
    previous_hostname: Option<&str>,
) -> Result<()> {
    let Some(existing): Option<Value> = api
        .get_optional(
            &format!(
                "/accounts/{account_id}/cfd_tunnel/{}/configurations",
                tunnel.id
            ),
            "Tunnel configuration discovery",
        )
        .await?
    else {
        return Ok(());
    };
    let rules = existing
        .pointer("/config/ingress")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let foreign = rules
        .iter()
        .filter_map(|rule| rule.get("hostname").and_then(Value::as_str))
        .find(|configured| {
            !configured.is_empty()
                && *configured != hostname
                && previous_hostname != Some(*configured)
        });
    if let Some(foreign) = foreign {
        bail!(
            "resource collision: Tunnel {} already serves {foreign}; \
             setup does not take ownership of another deployment's Tunnel",
            tunnel.name
        );
    }
    Ok(())
}

/// The exact Runner hostname → `<tunnel-uuid>.cfargotunnel.com` record. A record is reusable
/// only when it already points to this exact Tunnel; setup never takes over another CNAME.
async fn ensure_dns(
    api: &Cloudflare,
    zone_id: &str,
    hostname: &str,
    tunnel_id: &str,
) -> Result<()> {
    let target = format!("{tunnel_id}.cfargotunnel.com");
    let body = json!({
        "type": "CNAME",
        "name": hostname,
        "content": target,
        "proxied": true,
        "comment": "Remote Repository Runtime Runner ingress",
    });
    let records: Vec<Record> = api
        .get_all(
            &format!("/zones/{zone_id}/dns_records?name={hostname}"),
            "DNS discovery",
        )
        .await?;
    match records.into_iter().next() {
        Some(record) if record.kind == "CNAME" && record.content == target => Ok(()),
        Some(record) => bail!(
            "resource collision: {hostname} already has {} {}; setup does not take over another DNS record",
            record.kind,
            record.content
        ),
        None => {
            let _: Value = api
                .post(
                    &format!("/zones/{zone_id}/dns_records"),
                    &body,
                    "Runner DNS record",
                )
                .await?;
            Ok(())
        }
    }
}

/// The identity Phase 6 installs locally: the Tunnel this Runner alone runs, plus its
/// credential, fetched only after the Tunnel and its configuration were verified.
pub struct Credential {
    pub tunnel_id: String,
    pub token: String,
}

pub async fn ensure(
    api: &Cloudflare,
    account_id: &str,
    plan: &Plan,
    access: &Access,
    existing_token: Option<&str>,
) -> Result<Credential> {
    let tunnel = ensure_tunnel(api, account_id, &plan.tunnel_name).await?;
    let runner_hostname = plan.runner_hostname();
    guard_configuration(api, account_id, &tunnel, runner_hostname, None).await?;

    let configuration = ingress(
        runner_hostname,
        &plan.slug,
        &plan.listen,
        &access.team_name,
        &access.runner_aud,
    );
    let _: Value = api
        .put(
            &format!(
                "/accounts/{account_id}/cfd_tunnel/{}/configurations",
                tunnel.id
            ),
            &configuration,
            "Tunnel configuration",
        )
        .await?;

    ensure_dns(api, &plan.zone.id, runner_hostname, &tunnel.id).await?;

    // Verify the stored configuration before the credential is fetched and written.
    let stored: Value = api
        .get(
            &format!(
                "/accounts/{account_id}/cfd_tunnel/{}/configurations",
                tunnel.id
            ),
            "Tunnel configuration verification",
        )
        .await?;
    let serves = stored
        .pointer("/config/ingress")
        .and_then(Value::as_array)
        .is_some_and(|rules| {
            rules
                .iter()
                .any(|rule| rule.get("hostname").and_then(Value::as_str) == Some(runner_hostname))
        });
    if !serves {
        bail!(
            "Tunnel configuration verification: {} is not served by the Tunnel",
            runner_hostname
        );
    }

    let token = if let Some(existing) = existing_token {
        existing.to_string()
    } else {
        let token: TunnelToken = api
            .get(
                &format!("/accounts/{account_id}/cfd_tunnel/{}/token", tunnel.id),
                "Tunnel token",
            )
            .await
            .context("the dedicated Tunnel token could not be obtained")?;
        token.0
    };
    Ok(Credential {
        tunnel_id: tunnel.id,
        token,
    })
}

/// Migrate an exact locally-owned legacy Runner Tunnel in place. The Tunnel UUID and
/// credential remain stable; only the known legacy name/hostname are canonicalized. A retry may
/// observe the same UUID already renamed to the canonical name and resumes idempotently.
pub async fn migrate_owned(
    api: &Cloudflare,
    account_id: &str,
    plan: &Plan,
    access: &Access,
    current_tunnel_id: &str,
    current_tunnel_name: &str,
    current_runner_hostname: &str,
) -> Result<Credential> {
    let current = owned_tunnel(
        api,
        account_id,
        current_tunnel_id,
        current_tunnel_name,
        Some(&plan.tunnel_name),
    )
    .await?;
    guard_configuration(
        api,
        account_id,
        &current,
        plan.runner_hostname(),
        Some(current_runner_hostname),
    )
    .await?;
    guard_owned_previous_dns(
        api,
        &plan.zone.id,
        current_runner_hostname,
        current_tunnel_id,
    )
    .await?;

    let tunnel = rename_owned_tunnel(api, account_id, current, &plan.tunnel_name).await?;
    let runner_hostname = plan.runner_hostname();
    let configuration = ingress(
        runner_hostname,
        &plan.slug,
        &plan.listen,
        &access.team_name,
        &access.runner_aud,
    );
    let _: Value = api
        .put(
            &format!(
                "/accounts/{account_id}/cfd_tunnel/{}/configurations",
                tunnel.id
            ),
            &configuration,
            "normalized Tunnel configuration",
        )
        .await?;
    ensure_dns(api, &plan.zone.id, runner_hostname, &tunnel.id).await?;

    let stored: Value = api
        .get(
            &format!(
                "/accounts/{account_id}/cfd_tunnel/{}/configurations",
                tunnel.id
            ),
            "normalized Tunnel configuration verification",
        )
        .await?;
    let serves = stored
        .pointer("/config/ingress")
        .and_then(Value::as_array)
        .is_some_and(|rules| {
            rules
                .iter()
                .any(|rule| rule.get("hostname").and_then(Value::as_str) == Some(runner_hostname))
        });
    if !serves {
        bail!(
            "normalized Tunnel configuration does not serve {}",
            runner_hostname
        );
    }

    let token: TunnelToken = api
        .get(
            &format!("/accounts/{account_id}/cfd_tunnel/{}/token", tunnel.id),
            "normalized Tunnel token",
        )
        .await
        .context("the normalized dedicated Tunnel token could not be obtained")?;
    Ok(Credential {
        tunnel_id: tunnel.id,
        token: token.0,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tunnel_configuration_is_reusable_only_without_hostname_ingress() {
        assert!(configuration_empty(None));
        assert!(configuration_empty(Some(&json!({
            "config": { "ingress": [{ "service": "http_status:404" }] }
        }))));
        assert!(!configuration_empty(Some(&json!({
            "config": {
                "ingress": [
                    {
                        "hostname": "runner.example.com",
                        "service": "http://127.0.0.1:43123"
                    },
                    { "service": "http_status:404" }
                ]
            }
        }))));
    }

    #[test]
    fn owned_tunnel_retry_accepts_only_legacy_or_canonical_name() {
        let legacy = "repository-runtime-8db45476-arsha";
        assert!(owned_tunnel_name_allowed(legacy, legacy, Some("arsha")));
        assert!(owned_tunnel_name_allowed("arsha", legacy, Some("arsha")));
        assert!(!owned_tunnel_name_allowed("arsha", legacy, None));
        assert!(!owned_tunnel_name_allowed(
            "other-runner",
            legacy,
            Some("arsha")
        ));
    }
}
