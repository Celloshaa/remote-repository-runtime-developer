//! Structured, repeatable Cloudflare onboarding for the native Windows product.
//!
//! This reuses the existing setup provider implementation. The Desktop sends one JSON request on
//! stdin and receives one JSON response on stdout. Cloudflare credentials never enter command-line
//! arguments. Discovery/preview are read-only; provision mutates provider resources but does not
//! write local instance state. The running Agent is the only authority allowed to commit the new
//! local remote-access identity and DPAPI-protected credentials.

use std::fs;
use std::io::Read as _;
use std::path::Path;

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};

use crate::cloudflare::{self, Cloudflare, Zone};
use crate::install::{self, Install};
use crate::plan::{self, Plan};

#[derive(Debug, Clone, Deserialize)]
struct InstanceIdentity {
    #[serde(default)]
    instance: Option<String>,
    slug: String,
    lease_owner: String,
    listen: String,
    #[serde(default)]
    account_id: Option<String>,
    #[serde(default)]
    zone_id: Option<String>,
    #[serde(default)]
    zone_name: Option<String>,
    #[serde(default)]
    public_origin: Option<String>,
    #[serde(default)]
    worker_script: Option<String>,
    #[serde(default)]
    runner_origin: Option<String>,
    #[serde(default)]
    tunnel_name: Option<String>,
    #[serde(default)]
    tunnel_id: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Credentials {
    account_id: String,
    api_token: String,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct CandidateOverrides {
    #[serde(default)]
    runner_origin: Option<String>,
    #[serde(default)]
    tunnel_name: Option<String>,
    #[serde(default)]
    tunnel_id: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
enum Request {
    Status,
    Accounts {
        api_token: String,
    },
    Reconcile {
        api_token: String,
    },
    Discover {
        credentials: Credentials,
    },
    Preview {
        credentials: Credentials,
        zone_id: String,
        #[serde(default)]
        candidate: CandidateOverrides,
    },
    Provision {
        credentials: Credentials,
        zone_id: String,
        #[serde(default)]
        candidate: CandidateOverrides,
    },
    RetireLegacy {
        credentials: Credentials,
        zone_id: String,
    },
}

#[derive(Debug, Clone, Serialize)]
struct AccountSummary {
    id: String,
    name: String,
}

#[derive(Debug, Clone, Serialize)]
struct ZoneSummary {
    id: String,
    name: String,
}

#[derive(Debug, Clone, Serialize)]
struct CurrentRemote {
    configured: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    account_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    zone_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    zone_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    public_origin: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    runner_origin: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    worker_script: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tunnel_name: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
struct PlanSummary {
    public_origin: String,
    runner_origin: String,
    worker_script: String,
    tunnel_name: String,
    slug: String,
    listen: String,
}

#[derive(Debug, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum Response {
    Status {
        current: CurrentRemote,
    },
    Accounts {
        accounts: Vec<AccountSummary>,
        current: CurrentRemote,
    },
    Reconciled {
        changed: bool,
        release_digest: String,
        current: CurrentRemote,
    },
    Discover {
        account: AccountSummary,
        zones: Vec<ZoneSummary>,
        tunnels: Vec<crate::tunnel::TunnelSummary>,
        current: CurrentRemote,
    },
    Preview {
        account: AccountSummary,
        zone: ZoneSummary,
        plan: PlanSummary,
        current: CurrentRemote,
        permissions_verified: bool,
        previous_resources_preserved: bool,
    },
    Provisioned {
        account: AccountSummary,
        zone: ZoneSummary,
        plan: PlanSummary,
        install: Install,
        tunnel_token: String,
        previous_resources_preserved: bool,
        requires_agent_reload: bool,
    },
    RetiredLegacy {
        changed: bool,
    },
}

fn exact_provider_id(value: &str, label: &str) -> Result<String> {
    let value = value.trim();
    if value.len() != 32 || !value.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        bail!("{label} must be a 32-character Cloudflare identifier");
    }
    Ok(value.to_ascii_lowercase())
}

fn exact_tunnel_id(value: &str) -> Result<String> {
    let value = value.trim().to_ascii_lowercase();
    let bytes = value.as_bytes();
    let compact = bytes.len() == 32 && bytes.iter().all(u8::is_ascii_hexdigit);
    let hyphenated = bytes.len() == 36
        && bytes.iter().enumerate().all(|(index, byte)| {
            if matches!(index, 8 | 13 | 18 | 23) {
                *byte == b'-'
            } else {
                byte.is_ascii_hexdigit()
            }
        });
    if !compact && !hyphenated {
        bail!("Cloudflare Tunnel ID must be a valid Tunnel UUID");
    }
    Ok(value)
}

fn exact_token(value: &str) -> Result<String> {
    let value = value.trim();
    if value.is_empty() || value.len() > 4096 || value.chars().any(char::is_control) {
        bail!("Cloudflare API token is invalid");
    }
    Ok(value.to_string())
}

fn safe_provider_name(value: &str, label: &str) -> Result<String> {
    let value = value.trim();
    if value.is_empty() || value.len() > 128 || value.chars().any(char::is_control) {
        bail!("{label} is invalid");
    }
    Ok(value.to_string())
}

fn canonical_transport_slug(slug: &str) -> Result<&str> {
    let bytes = slug.as_bytes();
    if bytes.is_empty() || bytes.len() > 63 {
        bail!(
            "Developer Runner slug must be a DNS-safe label of 1-63 characters before Cloudflare provisioning"
        );
    }
    let alphanumeric = |byte: u8| byte.is_ascii_lowercase() || byte.is_ascii_digit();
    if !alphanumeric(bytes[0]) || !alphanumeric(bytes[bytes.len() - 1]) {
        bail!(
            "Developer Runner slug must start and end with a lowercase ASCII letter or digit for Cloudflare provisioning"
        );
    }
    if !bytes[1..bytes.len().saturating_sub(1)]
        .iter()
        .all(|&byte| alphanumeric(byte) || byte == b'-')
    {
        bail!(
            "Developer Runner slug may contain only lowercase ASCII letters, digits and internal hyphens for Cloudflare provisioning"
        );
    }
    Ok(slug)
}

fn read_instance(config_dir: &Path) -> Result<InstanceIdentity> {
    let path = config_dir.join("install.json");
    let bytes = fs::read(&path).with_context(|| {
        format!(
            "Developer local instance is not configured: {}",
            path.display()
        )
    })?;
    let identity: InstanceIdentity = serde_json::from_slice(&bytes).with_context(|| {
        format!(
            "{} is not valid Developer instance metadata",
            path.display()
        )
    })?;
    if !plan::valid_slug(&identity.slug) {
        bail!("Developer local instance slug is invalid");
    }
    if !plan::valid_lease_owner(&identity.lease_owner) {
        bail!("Developer local lease owner is invalid");
    }
    let listen = plan::exact_listener(&identity.listen)?;
    if listen != identity.listen {
        bail!("Developer local instance listener is not canonical");
    }
    Ok(identity)
}

fn current_remote(identity: &InstanceIdentity) -> CurrentRemote {
    CurrentRemote {
        configured: identity.public_origin.is_some()
            && identity.account_id.is_some()
            && identity.zone_id.is_some(),
        account_id: identity.account_id.clone(),
        zone_id: identity.zone_id.clone(),
        zone_name: identity.zone_name.clone(),
        public_origin: identity.public_origin.clone(),
        runner_origin: identity.runner_origin.clone(),
        worker_script: identity.worker_script.clone(),
        tunnel_name: identity.tunnel_name.clone(),
    }
}

fn configured_plan(identity: &InstanceIdentity) -> Result<(String, String, Plan, String)> {
    let account_id = exact_provider_id(
        identity
            .account_id
            .as_deref()
            .context("Developer remote access has no Cloudflare account")?,
        "Cloudflare Account ID",
    )?;
    let zone_id = exact_provider_id(
        identity
            .zone_id
            .as_deref()
            .context("Developer remote access has no Cloudflare zone")?,
        "Cloudflare Zone ID",
    )?;
    let zone_name = identity
        .zone_name
        .as_deref()
        .filter(|value| !value.trim().is_empty())
        .context("Developer remote access has no Cloudflare zone name")?
        .to_string();
    let zone = Zone {
        id: zone_id.clone(),
        name: zone_name.clone(),
    };
    let public_origin = origin_in_zone(
        identity
            .public_origin
            .as_deref()
            .context("Developer remote access has no public origin")?,
        &zone_name,
        "Public origin",
    )?;
    let runner_origin = origin_in_zone(
        identity
            .runner_origin
            .as_deref()
            .context("Developer remote access has no Runner origin")?,
        &zone_name,
        "Runner origin",
    )?;
    if public_origin == runner_origin {
        bail!("Public origin and Runner origin must be different hostnames");
    }
    let worker_script = safe_provider_name(
        identity
            .worker_script
            .as_deref()
            .context("Developer remote access has no Worker script")?,
        "Worker script name",
    )?;
    enforce_developer_worker_identity(&zone, &public_origin, &worker_script)?;
    let tunnel_name = safe_provider_name(
        identity
            .tunnel_name
            .as_deref()
            .context("Developer remote access has no Tunnel name")?,
        "Tunnel name",
    )?;
    let tunnel_id = exact_tunnel_id(
        identity
            .tunnel_id
            .as_deref()
            .context("Developer remote access has no Tunnel ID")?,
    )?;
    Ok((
        account_id,
        zone_id,
        Plan {
            instance: identity
                .instance
                .clone()
                .unwrap_or_else(|| identity.slug.clone()),
            zone,
            slug: identity.slug.clone(),
            lease_owner: identity.lease_owner.clone(),
            public_origin,
            worker_script,
            runner_origin,
            tunnel_name,
            listen: identity.listen.clone(),
        },
        tunnel_id,
    ))
}

fn origin_in_zone(origin: &str, zone: &str, label: &str) -> Result<String> {
    let origin = plan::exact_https_origin(origin)?;
    let url = reqwest::Url::parse(&origin).context("validated origin could not be parsed")?;
    let hostname = url.host_str().context("validated origin has no hostname")?;
    let belongs = hostname == zone || hostname.ends_with(&format!(".{zone}"));
    if !belongs {
        bail!("{label} must use the selected Cloudflare zone {zone}");
    }
    Ok(origin)
}

fn default_name(prefix: &str, zone: &Zone, slug: &str) -> String {
    let zone_prefix: String = zone.id.chars().take(8).collect();
    format!("{prefix}-{zone_prefix}-{slug}")
}

fn developer_worker_identity(zone: &Zone) -> Result<(String, String)> {
    let public_origin = origin_in_zone(
        &format!("https://developer.{}", zone.name),
        &zone.name,
        "Developer public origin",
    )?;
    let worker_script = safe_provider_name("developer", "Worker script name")?;
    Ok((public_origin, worker_script))
}

fn legacy_stable_worker_identity(zone: &Zone) -> Result<(String, String)> {
    let public_origin = origin_in_zone(
        &format!("https://developer.{}", zone.name),
        &zone.name,
        "Legacy stable Developer public origin",
    )?;
    let worker_script = safe_provider_name(
        &default_name("repository-runtime-edge", zone, "developer"),
        "Legacy stable Worker script name",
    )?;
    Ok((public_origin, worker_script))
}

fn legacy_phase4_worker_identity(zone: &Zone) -> Result<(String, String)> {
    let public_origin = origin_in_zone(
        &format!("https://d8.{}", zone.name),
        &zone.name,
        "Legacy Phase 4 public origin",
    )?;
    let worker_script = safe_provider_name(
        &default_name("repository-runtime-edge", zone, "d8"),
        "Legacy Phase 4 Worker script name",
    )?;
    Ok((public_origin, worker_script))
}

fn developer_runner_transport_identity(zone: &Zone, slug: &str) -> Result<(String, String)> {
    let slug = canonical_transport_slug(slug)?;
    let runner_origin = origin_in_zone(
        &format!("https://runner-{slug}.{}", zone.name),
        &zone.name,
        "Developer Runner origin",
    )?;
    let tunnel_name = safe_provider_name(slug, "Developer Tunnel name")?;
    Ok((runner_origin, tunnel_name))
}

fn legacy_stable_runner_transport_identity(zone: &Zone, slug: &str) -> Result<(String, String)> {
    let slug = canonical_transport_slug(slug)?;
    let runner_origin = origin_in_zone(
        &format!("https://runner-{slug}.{}", zone.name),
        &zone.name,
        "Legacy stable Runner origin",
    )?;
    let tunnel_name = safe_provider_name(
        &default_name("repository-runtime", zone, slug),
        "Legacy stable Tunnel name",
    )?;
    Ok((runner_origin, tunnel_name))
}

fn legacy_phase4_runner_transport_identity(zone: &Zone) -> Result<(String, String)> {
    let runner_origin = origin_in_zone(
        &format!("https://runner-d8.{}", zone.name),
        &zone.name,
        "Legacy Phase 4 Runner origin",
    )?;
    let tunnel_name = safe_provider_name(
        &default_name("repository-runtime", zone, "d8"),
        "Legacy Phase 4 Tunnel name",
    )?;
    Ok((runner_origin, tunnel_name))
}

fn legacy_runner_transport_active(
    identity: &InstanceIdentity,
    zone: &Zone,
    same_scope: bool,
) -> Result<bool> {
    if !same_scope {
        return Ok(false);
    }
    let Some(current_origin) = identity.runner_origin.as_deref() else {
        return Ok(false);
    };
    let Some(current_tunnel) = identity.tunnel_name.as_deref() else {
        return Ok(false);
    };
    if identity.tunnel_id.as_deref().is_none_or(|id| id.is_empty()) {
        return Ok(false);
    }

    let legacy_stable = legacy_stable_runner_transport_identity(zone, &identity.slug)?;
    let legacy_phase4 = legacy_phase4_runner_transport_identity(zone)?;
    Ok([legacy_stable, legacy_phase4]
        .into_iter()
        .any(|(origin, tunnel)| current_origin == origin && current_tunnel == tunnel))
}

fn enforce_developer_worker_identity(
    zone: &Zone,
    public_origin: &str,
    worker_script: &str,
) -> Result<()> {
    let (expected_origin, expected_worker) = developer_worker_identity(zone)?;
    if public_origin == expected_origin && worker_script == expected_worker {
        return Ok(());
    }
    let (stable_origin, stable_worker) = legacy_stable_worker_identity(zone)?;
    if public_origin == stable_origin && worker_script == stable_worker {
        bail!(
            "configured remote access still uses the 2.4.5 Developer Worker name {} / {}; run Developer Cloudflare onboarding once to migrate to {} / {} before remote release reconciliation",
            stable_origin,
            stable_worker,
            expected_origin,
            expected_worker
        );
    }
    let (legacy_origin, legacy_worker) = legacy_phase4_worker_identity(zone)?;
    if public_origin == legacy_origin && worker_script == legacy_worker {
        bail!(
            "configured remote access uses the retired Phase-4 Developer identity {} / {}; run Developer Cloudflare onboarding once to migrate to {} / {} before remote release reconciliation",
            legacy_origin,
            legacy_worker,
            expected_origin,
            expected_worker
        );
    }
    bail!(
        "configured remote access does not belong to the canonical Developer deployment: expected {} / {}, found {} / {}",
        expected_origin,
        expected_worker,
        public_origin,
        worker_script
    )
}

fn worker_migration_source(
    identity: &InstanceIdentity,
    zone: &Zone,
    same_scope: bool,
) -> Result<Option<crate::worker::MigrationSource>> {
    if !same_scope {
        return Ok(None);
    }
    let Some(public_origin) = identity.public_origin.as_deref() else {
        return Ok(None);
    };
    let Some(worker_script) = identity.worker_script.as_deref() else {
        return Ok(None);
    };
    let (expected_origin, expected_worker) = developer_worker_identity(zone)?;
    if public_origin == expected_origin && worker_script == expected_worker {
        return Ok(None);
    }
    let (stable_origin, stable_worker) = legacy_stable_worker_identity(zone)?;
    if public_origin == stable_origin && worker_script == stable_worker {
        return Ok(Some(crate::worker::MigrationSource {
            public_origin: stable_origin,
            worker_script: stable_worker,
            rename_in_place: true,
        }));
    }
    let (legacy_origin, legacy_worker) = legacy_phase4_worker_identity(zone)?;
    if public_origin == legacy_origin && worker_script == legacy_worker {
        return Ok(Some(crate::worker::MigrationSource {
            public_origin: legacy_origin,
            worker_script: legacy_worker,
            rename_in_place: false,
        }));
    }
    bail!(
        "existing Cloudflare resources are neither the canonical Developer deployment nor a known migratable Developer deployment; migration will not retarget them"
    )
}

fn plan_summary(plan: &Plan) -> PlanSummary {
    PlanSummary {
        public_origin: plan.public_origin.clone(),
        runner_origin: plan.runner_origin.clone(),
        worker_script: plan.worker_script.clone(),
        tunnel_name: plan.tunnel_name.clone(),
        slug: plan.slug.clone(),
        listen: plan.listen.clone(),
    }
}

async fn validated_account(
    credentials: &Credentials,
) -> Result<(Cloudflare, String, String, Vec<Zone>)> {
    let account_id = exact_provider_id(&credentials.account_id, "Cloudflare Account ID")?;
    let token = exact_token(&credentials.api_token)?;
    let api = Cloudflare::new(token)?;
    cloudflare::verify_token(&api, &account_id).await?;
    let account_name = cloudflare::account_name(&api, &account_id).await?;
    let zones = cloudflare::active_zones(&api, &account_id).await?;
    Ok((api, account_id, account_name, zones))
}

fn selected_zone(zones: &[Zone], zone_id: &str) -> Result<Zone> {
    let zone_id = exact_provider_id(zone_id, "Cloudflare Zone ID")?;
    zones
        .iter()
        .find(|zone| zone.id.eq_ignore_ascii_case(&zone_id))
        .cloned()
        .context("selected Cloudflare zone is not active or is not accessible with this token")
}

async fn candidate_plan(
    api: &Cloudflare,
    account_id: &str,
    identity: &InstanceIdentity,
    zone: Zone,
    candidate: CandidateOverrides,
) -> Result<(Plan, Option<String>, Option<crate::worker::MigrationSource>)> {
    cloudflare::preflight(api, account_id, &zone.id).await?;
    let selected_tunnel_id = candidate
        .tunnel_id
        .as_deref()
        .map(exact_tunnel_id)
        .transpose()?;

    let same_scope = identity
        .account_id
        .as_deref()
        .is_some_and(|current| current.eq_ignore_ascii_case(account_id))
        && identity
            .zone_id
            .as_deref()
            .is_some_and(|current| current.eq_ignore_ascii_case(&zone.id));

    let (public_origin, worker_script) = developer_worker_identity(&zone)?;
    let migration_source = worker_migration_source(identity, &zone, same_scope)?;
    let transport_migration = legacy_runner_transport_active(identity, &zone, same_scope)?;
    let (canonical_runner_origin, canonical_tunnel_name) =
        developer_runner_transport_identity(&zone, &identity.slug)?;

    if let Some(requested) = candidate
        .runner_origin
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        let requested = origin_in_zone(requested, &zone.name, "Runner origin")?;
        if requested != canonical_runner_origin {
            bail!(
                "Runner origin is canonical for this Runner: expected {}, found {}",
                canonical_runner_origin,
                requested
            );
        }
    }
    if let Some(requested) = candidate
        .tunnel_name
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        let requested = safe_provider_name(requested, "Tunnel name")?;
        if requested != canonical_tunnel_name {
            bail!(
                "Tunnel name is canonical for this Runner: expected {}, found {}",
                canonical_tunnel_name,
                requested
            );
        }
    }

    let public_origin = origin_in_zone(&public_origin, &zone.name, "Public origin")?;
    let runner_origin = origin_in_zone(&canonical_runner_origin, &zone.name, "Runner origin")?;
    if public_origin == runner_origin {
        bail!("Public origin and Runner origin must be different hostnames");
    }
    let tunnel_name = safe_provider_name(&canonical_tunnel_name, "Tunnel name")?;

    let plan = Plan {
        instance: identity
            .instance
            .clone()
            .unwrap_or_else(|| identity.slug.clone()),
        zone,
        slug: identity.slug.clone(),
        lease_owner: identity.lease_owner.clone(),
        public_origin,
        worker_script,
        runner_origin,
        tunnel_name,
        listen: identity.listen.clone(),
    };

    let canonical_transport = identity.tunnel_name.as_deref() == Some(plan.tunnel_name.as_str())
        && identity.runner_origin.as_deref() == Some(plan.runner_origin.as_str());
    let persisted_tunnel_id = identity.tunnel_id.clone().filter(|id| !id.is_empty());
    if same_scope && persisted_tunnel_id.is_some() && !transport_migration && !canonical_transport {
        bail!(
            "existing Runner transport is neither canonical nor a known migratable Developer transport; setup will not retarget its Tunnel"
        );
    }
    let existing_tunnel_id = if same_scope && (transport_migration || canonical_transport) {
        persisted_tunnel_id
    } else {
        None
    };

    let target_worker_present = crate::worker::guard_release(
        api,
        account_id,
        &plan,
        migration_source
            .as_ref()
            .map(|source| source.worker_script.as_str()),
    )
    .await?;
    if let Some(source) = migration_source.as_ref() {
        let legacy_plan = Plan {
            public_origin: source.public_origin.clone(),
            worker_script: source.worker_script.clone(),
            ..plan.clone()
        };
        let source_worker_present = crate::worker::guard_release(
            api,
            account_id,
            &legacy_plan,
            Some(plan.worker_script.as_str()),
        )
        .await?;
        if !source_worker_present && !target_worker_present {
            bail!(
                "Developer Worker migration source {} and canonical target {} are both absent; migration will not guess or recreate inventory",
                source.worker_script,
                plan.worker_script
            );
        }
    }
    crate::tunnel::preflight(
        api,
        account_id,
        &plan,
        existing_tunnel_id.as_deref(),
        selected_tunnel_id.as_deref(),
    )
    .await?;
    let allowed_tunnel_id = selected_tunnel_id
        .as_deref()
        .or(existing_tunnel_id.as_deref());
    if let Some(conflict) = plan::dns_conflict(
        api,
        &plan.zone.id,
        plan.runner_hostname(),
        allowed_tunnel_id,
    )
    .await?
    {
        bail!(
            "{} already resolves to an unrelated record ({conflict}); Developer will not overwrite it",
            plan.runner_hostname()
        );
    }

    Ok((
        plan,
        selected_tunnel_id.or(existing_tunnel_id),
        migration_source,
    ))
}

async fn handle(config_dir: &Path, request: Request) -> Result<Response> {
    let identity = read_instance(config_dir)?;
    match request {
        Request::Status => Ok(Response::Status {
            current: current_remote(&identity),
        }),
        Request::Accounts { api_token } => {
            let token = exact_token(&api_token)?;
            let api = Cloudflare::new(token)?;
            let accounts = cloudflare::accounts(&api)
                .await?
                .into_iter()
                .map(|account| AccountSummary {
                    id: account.id,
                    name: account.name,
                })
                .collect();
            Ok(Response::Accounts {
                accounts,
                current: current_remote(&identity),
            })
        }
        Request::Reconcile { api_token } => {
            crate::embedded::require_edge_packaged()?;
            let token = exact_token(&api_token)?;
            let account_id = exact_provider_id(
                identity
                    .account_id
                    .as_deref()
                    .context("Developer remote access has no Cloudflare account")?,
                "Cloudflare Account ID",
            )?;
            let zone_id = exact_provider_id(
                identity
                    .zone_id
                    .as_deref()
                    .context("Developer remote access has no Cloudflare zone")?,
                "Cloudflare Zone ID",
            )?;
            let api = Cloudflare::new(token.clone())?;
            cloudflare::verify_token(&api, &account_id).await?;
            let account_name = cloudflare::account_name(&api, &account_id).await?;
            let zones = cloudflare::active_zones(&api, &account_id).await?;
            let zone = selected_zone(&zones, &zone_id)?;

            // Reconciliation is also the one-time normalization path for the known Phase-4
            // version-derived Worker and per-machine transport identities. The exact locally-owned
            // Tunnel is renamed in place so its ID/token remain stable; local activation still
            // happens only after the stable public path is provisioned.
            let worker_migration = worker_migration_source(&identity, &zone, true)?;
            let transport_migration = legacy_runner_transport_active(&identity, &zone, true)?;
            if worker_migration.is_some() || transport_migration {
                let (plan, _, migration_source) = candidate_plan(
                    &api,
                    &account_id,
                    &identity,
                    zone.clone(),
                    CandidateOverrides::default(),
                )
                .await?;
                let access = crate::access::ensure(&api, &account_id, &plan).await?;
                let tunnel = if transport_migration {
                    let current_tunnel_id = identity
                        .tunnel_id
                        .as_deref()
                        .context("legacy Runner transport has no Tunnel ID")?;
                    let current_tunnel_name = identity
                        .tunnel_name
                        .as_deref()
                        .context("legacy Runner transport has no Tunnel name")?;
                    let current_runner_origin = identity
                        .runner_origin
                        .as_deref()
                        .context("legacy Runner transport has no Runner origin")?;
                    let current_runner_hostname = current_runner_origin
                        .strip_prefix("https://")
                        .context("legacy Runner origin is not exact HTTPS")?;
                    crate::tunnel::migrate_owned(
                        &api,
                        &account_id,
                        &plan,
                        &access,
                        current_tunnel_id,
                        current_tunnel_name,
                        current_runner_hostname,
                    )
                    .await?
                } else {
                    crate::tunnel::ensure(&api, &account_id, &plan, &access, None).await?
                };
                crate::worker::ensure(
                    &api,
                    &account_id,
                    &token,
                    &plan,
                    &access,
                    &tunnel.tunnel_id,
                    migration_source.as_ref(),
                )
                .await?;
                let install = Install {
                    state_version: install::current_state_version_value(),
                    instance: plan.instance.clone(),
                    account_id: account_id.clone(),
                    zone_id: zone.id.clone(),
                    zone_name: zone.name.clone(),
                    slug: plan.slug.clone(),
                    lease_owner: plan.lease_owner.clone(),
                    public_origin: plan.public_origin.clone(),
                    worker_script: plan.worker_script.clone(),
                    runner_origin: plan.runner_origin.clone(),
                    tunnel_name: plan.tunnel_name.clone(),
                    tunnel_id: tunnel.tunnel_id,
                    listen: plan.listen.clone(),
                    release: crate::embedded::RELEASE.to_string(),
                };
                return Ok(Response::Provisioned {
                    account: AccountSummary {
                        id: account_id,
                        name: account_name,
                    },
                    zone: ZoneSummary {
                        id: zone.id,
                        name: zone.name,
                    },
                    plan: plan_summary(&plan),
                    install,
                    tunnel_token: tunnel.token,
                    previous_resources_preserved: true,
                    requires_agent_reload: true,
                });
            }

            let (_, _, plan, tunnel_id) = configured_plan(&identity)?;
            if zone.name != plan.zone.name {
                bail!("configured Cloudflare zone no longer matches the active zone name");
            }
            crate::worker::guard_release(&api, &account_id, &plan, None).await?;
            // Access policy can drift independently of Worker assets. Reconcile it even when
            // the installed Online release digest is already current.
            let access = crate::access::ensure(&api, &account_id, &plan).await?;
            let changed = if crate::worker::release_current(&api, &account_id, &plan, &tunnel_id)
                .await?
            {
                false
            } else {
                crate::worker::ensure(&api, &account_id, &token, &plan, &access, &tunnel_id, None)
                    .await?;
                true
            };
            Ok(Response::Reconciled {
                changed,
                release_digest: crate::embedded::online_surface_digest(),
                current: current_remote(&identity),
            })
        }
        Request::Discover { credentials } => {
            let (api, account_id, account_name, zones) = validated_account(&credentials).await?;
            let existing_tunnel_id = identity
                .account_id
                .as_deref()
                .filter(|current| current.eq_ignore_ascii_case(&account_id))
                .and(identity.tunnel_id.as_deref());
            let tunnels = crate::tunnel::inventory(&api, &account_id, existing_tunnel_id).await?;
            Ok(Response::Discover {
                account: AccountSummary {
                    id: account_id,
                    name: account_name,
                },
                zones: zones
                    .into_iter()
                    .map(|zone| ZoneSummary {
                        id: zone.id,
                        name: zone.name,
                    })
                    .collect(),
                tunnels,
                current: current_remote(&identity),
            })
        }
        Request::Preview {
            credentials,
            zone_id,
            candidate,
        } => {
            let (api, account_id, account_name, zones) = validated_account(&credentials).await?;
            let zone = selected_zone(&zones, &zone_id)?;
            let (plan, _, _) =
                candidate_plan(&api, &account_id, &identity, zone.clone(), candidate).await?;
            Ok(Response::Preview {
                account: AccountSummary {
                    id: account_id,
                    name: account_name,
                },
                zone: ZoneSummary {
                    id: zone.id,
                    name: zone.name,
                },
                plan: plan_summary(&plan),
                current: current_remote(&identity),
                permissions_verified: true,
                previous_resources_preserved: true,
            })
        }
        Request::Provision {
            credentials,
            zone_id,
            candidate,
        } => {
            crate::embedded::require_edge_packaged()?;
            let (api, account_id, account_name, zones) = validated_account(&credentials).await?;
            let zone = selected_zone(&zones, &zone_id)?;
            let (plan, _, migration_source) =
                candidate_plan(&api, &account_id, &identity, zone.clone(), candidate).await?;

            let access = crate::access::ensure(&api, &account_id, &plan).await?;
            let tunnel = crate::tunnel::ensure(&api, &account_id, &plan, &access, None).await?;
            crate::worker::ensure(
                &api,
                &account_id,
                &credentials.api_token,
                &plan,
                &access,
                &tunnel.tunnel_id,
                migration_source.as_ref(),
            )
            .await?;

            let install = Install {
                state_version: install::current_state_version_value(),
                instance: plan.instance.clone(),
                account_id: account_id.clone(),
                zone_id: zone.id.clone(),
                zone_name: zone.name.clone(),
                slug: plan.slug.clone(),
                lease_owner: plan.lease_owner.clone(),
                public_origin: plan.public_origin.clone(),
                worker_script: plan.worker_script.clone(),
                runner_origin: plan.runner_origin.clone(),
                tunnel_name: plan.tunnel_name.clone(),
                tunnel_id: tunnel.tunnel_id,
                listen: plan.listen.clone(),
                release: crate::embedded::RELEASE.to_string(),
            };

            Ok(Response::Provisioned {
                account: AccountSummary {
                    id: account_id,
                    name: account_name,
                },
                zone: ZoneSummary {
                    id: zone.id,
                    name: zone.name,
                },
                plan: plan_summary(&plan),
                install,
                tunnel_token: tunnel.token,
                previous_resources_preserved: true,
                requires_agent_reload: true,
            })
        }
        Request::RetireLegacy {
            credentials,
            zone_id,
        } => {
            let (api, account_id, _, zones) = validated_account(&credentials).await?;
            let zone = selected_zone(&zones, &zone_id)?;
            if identity.account_id.as_deref() != Some(account_id.as_str())
                || identity.zone_id.as_deref() != Some(zone.id.as_str())
            {
                bail!(
                    "stable Developer activation does not belong to the selected Cloudflare account/zone"
                );
            }
            let current_origin = identity
                .public_origin
                .as_deref()
                .context("stable Developer activation has no public origin")?;
            let current_worker = identity
                .worker_script
                .as_deref()
                .context("stable Developer activation has no Worker identity")?;
            enforce_developer_worker_identity(&zone, current_origin, current_worker)?;

            let (legacy_origin, legacy_worker) = legacy_phase4_worker_identity(&zone)?;
            let source = crate::worker::MigrationSource {
                public_origin: legacy_origin.clone(),
                worker_script: legacy_worker,
                rename_in_place: false,
            };
            let mut changed =
                crate::worker::retire_migration_source(&api, &account_id, &source).await?;

            let (legacy_runner_origin, _) = legacy_phase4_runner_transport_identity(&zone)?;
            let legacy_runner_hostname = legacy_runner_origin
                .strip_prefix("https://")
                .context("legacy Runner origin is not exact HTTPS")?;
            let current_tunnel_id = identity
                .tunnel_id
                .as_deref()
                .context("stable Developer activation has no Tunnel ID")?;
            changed |= crate::tunnel::retire_owned_runner_dns(
                &api,
                &zone.id,
                legacy_runner_hostname,
                current_tunnel_id,
            )
            .await?;
            changed |= crate::access::retire_exact_application(
                &api,
                &account_id,
                legacy_runner_hostname,
                &format!("Repository Runtime Runner {}", identity.slug),
            )
            .await?;
            changed |= crate::access::retire_exact_application(
                &api,
                &account_id,
                legacy_origin
                    .strip_prefix("https://")
                    .expect("legacy origin is exact HTTPS"),
                "Repository Runtime",
            )
            .await?;
            changed |= crate::access::retire_exact_application(
                &api,
                &account_id,
                &format!(
                    "{}/r/d8/connection-machine",
                    legacy_origin
                        .strip_prefix("https://")
                        .expect("legacy origin is exact HTTPS")
                ),
                "Repository Runtime Machine d8",
            )
            .await?;
            Ok(Response::RetiredLegacy { changed })
        }
    }
}

pub async fn run(config_dir: &Path) -> Result<()> {
    let mut input = String::new();
    std::io::stdin()
        .read_to_string(&mut input)
        .context("cannot read Developer onboarding request from stdin")?;
    if input.len() > 64 * 1024 {
        bail!("Developer onboarding request exceeds the allowed size");
    }
    let request: Request =
        serde_json::from_str(&input).context("Developer onboarding request is invalid JSON")?;
    let response = handle(config_dir, request).await?;
    println!("{}", serde_json::to_string(&response)?);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn provider_ids_are_exact_and_tokens_reject_controls() {
        assert!(exact_provider_id(&"a".repeat(32), "id").is_ok());
        assert!(exact_provider_id("abc", "id").is_err());
        assert!(exact_provider_id(&"g".repeat(32), "id").is_err());
        assert!(exact_tunnel_id("f70ff985-a4ef-4643-bbbc-4a0ed4fc8415").is_ok());
        assert!(exact_tunnel_id(&"a".repeat(32)).is_ok());
        assert!(exact_tunnel_id("not-a-tunnel-id").is_err());
        assert_eq!(exact_token("  token-value  ").unwrap(), "token-value");
        assert!(exact_token("bad\ntoken").is_err());
    }

    #[test]
    fn origins_must_belong_to_the_selected_zone() {
        assert_eq!(
            origin_in_zone("https://developer.example.com", "example.com", "origin").unwrap(),
            "https://developer.example.com"
        );
        assert!(origin_in_zone("https://example.net", "example.com", "origin").is_err());
        assert!(origin_in_zone("http://developer.example.com", "example.com", "origin").is_err());
    }

    #[test]
    fn developer_worker_identity_is_stable_product_namespace() {
        let zone = Zone {
            id: "8db45476c51478c4790bc3ff8b372a93".into(),
            name: "7x0.ir".into(),
        };
        let (origin, worker) = developer_worker_identity(&zone).unwrap();
        assert_eq!(origin, "https://developer.7x0.ir");
        assert_eq!(worker, "developer");
    }

    #[test]
    fn phase4_version_identity_is_recognized_only_as_legacy_migration_source() {
        let zone = Zone {
            id: "8db45476c51478c4790bc3ff8b372a93".into(),
            name: "7x0.ir".into(),
        };
        let identity = InstanceIdentity {
            instance: Some("arsha".into()),
            slug: "arsha".into(),
            lease_owner: "arsha".into(),
            listen: "127.0.0.1:37600".into(),
            account_id: Some("a".repeat(32)),
            zone_id: Some(zone.id.clone()),
            zone_name: Some(zone.name.clone()),
            public_origin: Some("https://d8.7x0.ir".into()),
            worker_script: Some("repository-runtime-edge-8db45476-d8".into()),
            runner_origin: Some("https://runner-arsha.7x0.ir".into()),
            tunnel_name: Some("repository-runtime-8db45476-arsha".into()),
            tunnel_id: Some("f70ff985-a4ef-4643-bbbc-4a0ed4fc8415".into()),
        };
        let source = worker_migration_source(&identity, &zone, true)
            .unwrap()
            .expect("legacy source");
        assert_eq!(source.public_origin, "https://d8.7x0.ir");
        assert_eq!(source.worker_script, "repository-runtime-edge-8db45476-d8");
        assert!(!source.rename_in_place);
        let (stable_origin, stable_worker) = developer_worker_identity(&zone).unwrap();
        assert_eq!(stable_origin, "https://developer.7x0.ir");
        assert_eq!(stable_worker, "developer");
    }

    #[test]
    fn stable_245_names_migrate_to_canonical_runner_scoped_names() {
        let zone = Zone {
            id: "8db45476c51478c4790bc3ff8b372a93".into(),
            name: "7x0.ir".into(),
        };
        let identity = InstanceIdentity {
            instance: Some("arsha".into()),
            slug: "arsha".into(),
            lease_owner: "arsha".into(),
            listen: "127.0.0.1:37600".into(),
            account_id: Some("a".repeat(32)),
            zone_id: Some(zone.id.clone()),
            zone_name: Some(zone.name.clone()),
            public_origin: Some("https://developer.7x0.ir".into()),
            worker_script: Some("repository-runtime-edge-8db45476-developer".into()),
            runner_origin: Some("https://runner-arsha.7x0.ir".into()),
            tunnel_name: Some("repository-runtime-8db45476-arsha".into()),
            tunnel_id: Some("f70ff985-a4ef-4643-bbbc-4a0ed4fc8415".into()),
        };

        let source = worker_migration_source(&identity, &zone, true)
            .unwrap()
            .expect("2.4.5 Worker source");
        assert_eq!(source.public_origin, "https://developer.7x0.ir");
        assert_eq!(
            source.worker_script,
            "repository-runtime-edge-8db45476-developer"
        );
        assert!(source.rename_in_place);
        assert!(legacy_runner_transport_active(&identity, &zone, true).unwrap());

        let (origin, tunnel) = developer_runner_transport_identity(&zone, "arsha").unwrap();
        assert_eq!(origin, "https://runner-arsha.7x0.ir");
        assert_eq!(tunnel, "arsha");
        let (origin, tunnel) = developer_runner_transport_identity(&zone, "office-pc").unwrap();
        assert_eq!(origin, "https://runner-office-pc.7x0.ir");
        assert_eq!(tunnel, "office-pc");
    }

    #[test]
    fn canonical_persisted_names_are_idempotent_on_restart_and_reconcile() {
        let zone = Zone {
            id: "8db45476c51478c4790bc3ff8b372a93".into(),
            name: "7x0.ir".into(),
        };
        let identity = InstanceIdentity {
            instance: Some("arsha".into()),
            slug: "arsha".into(),
            lease_owner: "arsha".into(),
            listen: "127.0.0.1:37600".into(),
            account_id: Some("a".repeat(32)),
            zone_id: Some(zone.id.clone()),
            zone_name: Some(zone.name.clone()),
            public_origin: Some("https://developer.7x0.ir".into()),
            worker_script: Some("developer".into()),
            runner_origin: Some("https://runner-arsha.7x0.ir".into()),
            tunnel_name: Some("arsha".into()),
            tunnel_id: Some("f70ff985-a4ef-4643-bbbc-4a0ed4fc8415".into()),
        };

        assert!(
            worker_migration_source(&identity, &zone, true)
                .unwrap()
                .is_none()
        );
        assert!(!legacy_runner_transport_active(&identity, &zone, true).unwrap());
        let (origin, worker) = developer_worker_identity(&zone).unwrap();
        assert_eq!(identity.public_origin.as_deref(), Some(origin.as_str()));
        assert_eq!(identity.worker_script.as_deref(), Some(worker.as_str()));
        let (runner_origin, tunnel) = developer_runner_transport_identity(&zone, "arsha").unwrap();
        assert_eq!(
            identity.runner_origin.as_deref(),
            Some(runner_origin.as_str())
        );
        assert_eq!(identity.tunnel_name.as_deref(), Some(tunnel.as_str()));
    }

    #[test]
    fn cloudflare_transport_slug_rejects_unsafe_or_ambiguous_names() {
        assert_eq!(canonical_transport_slug("arsha").unwrap(), "arsha");
        assert_eq!(canonical_transport_slug("office-pc").unwrap(), "office-pc");
        assert!(canonical_transport_slug("Office-PC").is_err());
        assert!(canonical_transport_slug("office_pc").is_err());
        assert!(canonical_transport_slug("office.pc").is_err());
        assert!(canonical_transport_slug("-office").is_err());
        assert!(canonical_transport_slug(&"a".repeat(64)).is_err());
    }
}
