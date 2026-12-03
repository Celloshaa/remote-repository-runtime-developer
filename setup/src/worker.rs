//! Setup Phase 4 steps 3–6: deploy the stateless embedded Worker, its UI assets,
//! and the single Custom Domain ingress.
//!
//! Cloudflare's official direct-upload sequence is followed exactly and no Wrangler process
//! exists on the target. Before anything is replaced, the deployed main module is compared
//! with the embedded release, because an add-Runner install must never silently upgrade a
//! base deployment other Runners already depend on.

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::access::Access;
use crate::cloudflare::Cloudflare;
use crate::embedded;
use crate::plan::{Plan, exact_https_origin, valid_slug};

/// The module name the uploaded metadata points at; it is the only entry point.
const MAIN_MODULE: &str = "worker.mjs";
const RUNNERS_BINDING: &str = "RUNNERS";
const DEVELOPER_COLAB_BUNDLE_BINDING: &str = "DEVELOPER_COLAB_BUNDLE";
const DEVELOPER_RELEASE_DIGEST_BINDING: &str = "DEVELOPER_RELEASE_DIGEST";

/// `POST …/assets-upload-session` (EVIDENCE `CF-ASSET-UPLOAD`).
#[derive(Deserialize)]
struct UploadSession {
    #[serde(default)]
    jwt: String,
    /// Only the buckets Cloudflare is missing; an empty list means every asset is present
    /// and the session token is already the completion token.
    #[serde(default)]
    buckets: Vec<Vec<String>>,
}

#[derive(Deserialize)]
struct UploadResult {
    #[serde(default)]
    jwt: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct RunnerBinding {
    slug: String,
    #[serde(default)]
    lease_owner: String,
    origin: String,
    tunnel_id: String,
}

#[derive(Debug, Clone)]
struct RunnerReconciliation {
    configured: Vec<RunnerBinding>,
    desired: Vec<RunnerBinding>,
    developer_colab_bundle: Option<String>,
    release_digest: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct MigrationSource {
    pub(crate) worker_script: String,
    pub(crate) public_origin: String,
    pub(crate) rename_in_place: bool,
}

#[derive(Deserialize)]
struct WorkerSettings {
    #[serde(default)]
    bindings: Vec<WorkerSettingBinding>,
}

#[derive(Debug, Clone)]
struct WorkerAccess {
    team_domain: String,
    browser_aud: String,
    runner_service_client_id: String,
    runner_service_client_secret: Option<String>,
}

impl From<&Access> for WorkerAccess {
    fn from(access: &Access) -> Self {
        Self {
            team_domain: access.team_domain.clone(),
            browser_aud: access.browser_aud.clone(),
            runner_service_client_id: access.runner_service_client_id.clone(),
            runner_service_client_secret: access.runner_service_client_secret.clone(),
        }
    }
}

#[derive(Deserialize)]
struct WorkerSettingBinding {
    #[serde(default)]
    name: String,
    #[serde(rename = "type", default)]
    kind: String,
    #[serde(default)]
    text: String,
}

#[derive(Deserialize)]
struct ActiveTunnel {
    id: String,
    #[serde(default)]
    status: String,
    #[serde(default)]
    conns_active_at: Option<String>,
}

fn connected_tunnel_ids(
    tunnels: impl IntoIterator<Item = ActiveTunnel>,
) -> std::collections::HashSet<String> {
    tunnels
        .into_iter()
        .filter(|tunnel| {
            matches!(tunnel.status.as_str(), "healthy" | "degraded")
                && tunnel
                    .conns_active_at
                    .as_deref()
                    .is_some_and(|value| !value.is_empty())
        })
        .map(|tunnel| tunnel.id)
        .collect()
}

/// The asset content types this UI actually ships. An unknown extension is uploaded as
/// opaque bytes rather than guessed at.
fn content_type(path: &str) -> &'static str {
    match path
        .rsplit_once('.')
        .map(|(_, extension)| extension)
        .unwrap_or("")
    {
        "html" => "text/html",
        "js" | "mjs" => "text/javascript",
        "css" => "text/css",
        "json" | "map" => "application/json",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "ico" => "image/vnd.microsoft.icon",
        "woff2" => "font/woff2",
        "woff" => "font/woff",
        "ttf" => "font/ttf",
        "wasm" => "application/wasm",
        "txt" => "text/plain",
        _ => "application/octet-stream",
    }
}

/// One embedded asset prepared for both the manifest and the bucket upload.
struct Prepared {
    path: &'static str,
    hash: String,
    size: usize,
    base64: String,
}

fn prepare() -> Vec<Prepared> {
    embedded::ASSETS
        .iter()
        .map(|asset| {
            let base64 = embedded::base64(asset.bytes);
            Prepared {
                path: asset.path,
                hash: embedded::asset_hash(asset.path, &base64),
                size: asset.bytes.len(),
                base64,
            }
        })
        .collect()
}

#[derive(Deserialize)]
struct WorkerDomain {
    #[serde(default)]
    id: String,
    #[serde(default)]
    hostname: String,
    #[serde(default)]
    service: String,
}

#[derive(Debug, Clone, Deserialize)]
struct WorkerIdentity {
    id: String,
    name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum WorkerRenameDecision {
    Canonical,
    Rename { source_id: String },
}

fn worker_rename_decision(
    source: Option<&WorkerIdentity>,
    target: Option<&WorkerIdentity>,
    source_name: &str,
    target_name: &str,
) -> Result<WorkerRenameDecision> {
    match (source, target) {
        (Some(source), Some(target)) => {
            if source.id != target.id {
                bail!(
                    "resource collision: canonical Worker {target_name} already exists with immutable id {} while migration source {source_name} has immutable id {}",
                    target.id,
                    source.id
                );
            }
            if target.name != target_name {
                bail!("canonical Developer Worker identity returned an unexpected name");
            }
            Ok(WorkerRenameDecision::Canonical)
        }
        (None, Some(target)) => {
            if target.name != target_name {
                bail!("canonical Developer Worker identity returned an unexpected name");
            }
            Ok(WorkerRenameDecision::Canonical)
        }
        (Some(source), None) => {
            if source.name != source_name {
                bail!("legacy Developer Worker identity returned an unexpected name");
            }
            Ok(WorkerRenameDecision::Rename {
                source_id: source.id.clone(),
            })
        }
        (None, None) => bail!(
            "Developer Worker migration source {source_name} and canonical target {target_name} are both absent"
        ),
    }
}

/// Pre-mutation ownership guard for the exact Worker script and exact public custom domain.
/// During a known migration the same hostname may still point at the explicitly allowed source
/// service. Absence means HTTP 404 only; permission/network failures are never first install.
pub async fn guard_release(
    api: &Cloudflare,
    account_id: &str,
    plan: &Plan,
    allowed_domain_service: Option<&str>,
) -> Result<bool> {
    let script = &plan.worker_script;
    let domains: Vec<WorkerDomain> = api
        .get_all(
            &format!("/accounts/{account_id}/workers/domains"),
            "Worker custom-domain discovery",
        )
        .await?;
    if let Some(domain) = domains.iter().find(|domain| {
        domain.hostname == plan.public_hostname()
            && domain.service != *script
            && allowed_domain_service != Some(domain.service.as_str())
    }) {
        bail!(
            "resource collision: {} is already attached to Worker {}; setup will not take it over",
            domain.hostname,
            domain.service
        );
    }

    let service: Option<Value> = api
        .get_optional(
            &format!("/accounts/{account_id}/workers/services/{script}"),
            "Worker service discovery",
        )
        .await?;
    if service.is_none() {
        return Ok(false);
    }

    let settings: WorkerSettings = api
        .get(
            &format!("/accounts/{account_id}/workers/scripts/{script}/settings"),
            "Worker settings ownership verification",
        )
        .await?;
    let public_origin = settings
        .bindings
        .iter()
        .find(|binding| binding.name == "PUBLIC_ORIGIN" && binding.kind == "plain_text")
        .map(|binding| binding.text.as_str())
        .context("existing Developer Worker has no PUBLIC_ORIGIN ownership binding")?;
    if public_origin != plan.public_origin {
        bail!(
            "resource collision: Worker {script} belongs to public origin {public_origin}, not {}",
            plan.public_origin
        );
    }
    Ok(true)
}

fn retirement_domain_id(
    domains: &[WorkerDomain],
    hostname: &str,
    source: &MigrationSource,
) -> Result<Option<String>> {
    let matches = domains
        .iter()
        .filter(|domain| domain.hostname == hostname)
        .collect::<Vec<_>>();
    if matches.len() > 1 {
        bail!(
            "legacy Developer public hostname is attached more than once; retirement will not guess"
        );
    }
    let Some(domain) = matches.first() else {
        return Ok(None);
    };
    if domain.service != source.worker_script {
        bail!(
            "legacy Developer domain {} belongs to Worker {}, not {}; retirement will not retarget it",
            domain.hostname,
            domain.service,
            source.worker_script
        );
    }
    if domain.id.is_empty() {
        bail!(
            "legacy Developer custom domain has no immutable id; retirement cannot proceed safely"
        );
    }
    Ok(Some(domain.id.clone()))
}

fn retirement_worker_owned(
    settings: Option<&WorkerSettings>,
    source: &MigrationSource,
) -> Result<bool> {
    let Some(settings) = settings else {
        return Ok(false);
    };
    let public_origin = optional_text_binding(settings, "PUBLIC_ORIGIN")?
        .context("legacy Developer Worker has no PUBLIC_ORIGIN ownership binding")?;
    if public_origin != source.public_origin {
        bail!(
            "legacy Developer Worker {} belongs to {}, not {}; retirement will not delete it",
            source.worker_script,
            public_origin,
            source.public_origin
        );
    }
    Ok(true)
}

/// Retire only the exact ownership-verified legacy Developer Worker and its custom-domain ingress.
/// This is intentionally idempotent and must only be called after the stable Developer endpoint
/// has been activated locally and verified by the Agent.
pub async fn retire_migration_source(
    api: &Cloudflare,
    account_id: &str,
    source: &MigrationSource,
) -> Result<bool> {
    let parsed = reqwest::Url::parse(&source.public_origin)
        .context("legacy Developer public origin is invalid")?;
    let hostname = parsed
        .host_str()
        .context("legacy Developer public origin has no hostname")?;
    if parsed.scheme() != "https" || parsed.port().is_some() || parsed.path() != "/" {
        bail!("legacy Developer public origin is not a canonical HTTPS origin");
    }

    let domains: Vec<WorkerDomain> = api
        .get_all(
            &format!("/accounts/{account_id}/workers/domains"),
            "Legacy Developer Worker domain discovery",
        )
        .await?;
    let mut changed = false;
    if let Some(domain_id) = retirement_domain_id(&domains, hostname, source)? {
        changed |= api
            .delete_optional(
                &format!("/accounts/{account_id}/workers/domains/{domain_id}"),
                "Legacy Developer custom-domain retirement",
            )
            .await?;
    }

    let settings = read_worker_settings(
        api,
        account_id,
        &source.worker_script,
        "Legacy Developer Worker retirement discovery",
    )
    .await?;
    if retirement_worker_owned(settings.as_ref(), source)? {
        changed |= api
            .delete_optional(
                &format!(
                    "/accounts/{account_id}/workers/scripts/{}",
                    source.worker_script
                ),
                "Legacy Developer Worker retirement",
            )
            .await?;
    }

    let remaining_domains: Vec<WorkerDomain> = api
        .get_all(
            &format!("/accounts/{account_id}/workers/domains"),
            "Legacy Developer retirement verification",
        )
        .await?;
    if remaining_domains
        .iter()
        .any(|domain| domain.hostname == hostname)
    {
        bail!("legacy Developer custom-domain ingress still exists after retirement");
    }
    if read_worker_settings(
        api,
        account_id,
        &source.worker_script,
        "Legacy Developer Worker retirement verification",
    )
    .await?
    .is_some()
    {
        bail!("legacy Developer Worker still exists after retirement");
    }

    Ok(changed)
}

pub async fn release_current(
    api: &Cloudflare,
    account_id: &str,
    plan: &Plan,
    current_tunnel_id: &str,
) -> Result<bool> {
    let reconciliation = reconcile_runners(api, account_id, plan, current_tunnel_id, None).await?;
    Ok(
        reconciliation.release_digest.as_deref()
            == Some(embedded::online_surface_digest().as_str())
            && reconciliation.configured == reconciliation.desired,
    )
}

/// Cloudflare's official direct-assets sequence: submit the manifest, upload only the
/// buckets Cloudflare asks for with the temporary upload JWT, and return the completion
/// token that the script upload redeems (EVIDENCE `CF-ASSET-UPLOAD`).
async fn upload_assets(
    api: &Cloudflare,
    account_id: &str,
    script: &str,
    assets: &[Prepared],
) -> Result<String> {
    let mut manifest = serde_json::Map::new();
    for asset in assets {
        manifest.insert(
            asset.path.to_string(),
            json!({ "hash": asset.hash, "size": asset.size }),
        );
    }
    let session: UploadSession = api
        .post(
            &format!("/accounts/{account_id}/workers/scripts/{script}/assets-upload-session"),
            &json!({ "manifest": Value::Object(manifest) }),
            "asset upload session",
        )
        .await?;

    let mut completion = session.jwt.clone();
    for bucket in &session.buckets {
        let mut form = reqwest::multipart::Form::new();
        for hash in bucket {
            let asset = assets
                .iter()
                .find(|asset| &asset.hash == hash)
                .with_context(|| format!("Cloudflare asked for unknown asset {hash}"))?;
            let part = reqwest::multipart::Part::text(asset.base64.clone())
                .file_name(hash.clone())
                .mime_str(content_type(asset.path))
                .with_context(|| format!("{} has an unusable content type", asset.path))?;
            form = form.part(hash.clone(), part);
        }
        let uploaded: UploadResult = api
            .upload_with_jwt(
                &format!("/accounts/{account_id}/workers/assets/upload?base64=true"),
                &session.jwt,
                form,
                "asset bucket upload",
            )
            .await?;
        if let Some(jwt) = uploaded.jwt {
            completion = jwt;
        }
    }
    if completion.is_empty() {
        bail!("asset upload: Cloudflare returned no completion token");
    }
    Ok(completion)
}

fn validate_runner_binding(entry: &RunnerBinding) -> Result<()> {
    if !valid_slug(&entry.slug) {
        bail!("Worker RUNNERS contains invalid slug {:?}", entry.slug);
    }
    if !crate::plan::valid_lease_owner(&entry.lease_owner) {
        bail!(
            "Worker RUNNERS contains invalid lease_owner {:?} for {}",
            entry.lease_owner,
            entry.slug
        );
    }
    if entry.tunnel_id.is_empty() {
        bail!(
            "Worker RUNNERS contains an empty tunnel_id for {}",
            entry.slug
        );
    }
    if exact_https_origin(&entry.origin)? != entry.origin {
        bail!(
            "Worker RUNNERS contains a non-canonical origin for {}",
            entry.slug
        );
    }
    Ok(())
}

fn canonicalize_configured_runner(mut entry: RunnerBinding) -> Result<RunnerBinding> {
    validate_runner_binding(&entry)?;
    if entry.slug != entry.lease_owner {
        entry.slug = entry.lease_owner.clone();
    }
    Ok(entry)
}

fn merge_runners(
    configured: Vec<RunnerBinding>,
    active_ids: &std::collections::HashSet<String>,
    current: RunnerBinding,
) -> Result<Vec<RunnerBinding>> {
    validate_runner_binding(&current)?;
    if current.slug != current.lease_owner {
        bail!(
            "current Runner identity must use the exact OS username for both slug and lease_owner"
        );
    }

    let mut runners = Vec::new();
    for raw in configured {
        let entry = canonicalize_configured_runner(raw)?;

        if entry.slug == current.slug && entry.tunnel_id == current.tunnel_id {
            // Same machine identity: the canonical OS username plus immutable owned Tunnel ID.
            // This intentionally allows the Runner origin to normalize during transport migration
            // without permitting either username or Tunnel ownership to be retargeted.
            continue;
        }
        if !active_ids.contains(&entry.tunnel_id) {
            continue;
        }
        if runners
            .iter()
            .any(|known: &RunnerBinding| known.slug == entry.slug)
        {
            bail!("Worker RUNNERS contains duplicate username {}", entry.slug);
        }
        if runners
            .iter()
            .any(|known: &RunnerBinding| known.tunnel_id == entry.tunnel_id)
        {
            bail!(
                "Worker RUNNERS contains duplicate tunnel_id {}",
                entry.tunnel_id
            );
        }
        runners.push(entry);
    }

    if let Some(existing) = runners.iter().find(|entry| entry.slug == current.slug) {
        bail!(
            "Runner mapping collision: username {} already maps to {} / {}; setup will not retarget it",
            existing.slug,
            existing.origin,
            existing.tunnel_id
        );
    }
    if let Some(existing) = runners
        .iter()
        .find(|entry| entry.tunnel_id == current.tunnel_id)
    {
        bail!(
            "Runner mapping collision: Tunnel {} already belongs to username {}",
            current.tunnel_id,
            existing.slug
        );
    }

    runners.push(current);
    Ok(runners)
}

async fn read_worker_settings(
    api: &Cloudflare,
    account_id: &str,
    worker_script: &str,
    label: &str,
) -> Result<Option<WorkerSettings>> {
    api.get_optional(
        &format!("/accounts/{account_id}/workers/scripts/{worker_script}/settings"),
        label,
    )
    .await
}

async fn read_worker_identity(
    api: &Cloudflare,
    account_id: &str,
    worker: &str,
    label: &str,
) -> Result<Option<WorkerIdentity>> {
    api.get_optional(
        &format!("/accounts/{account_id}/workers/workers/{worker}"),
        label,
    )
    .await
}

async fn verify_worker_owner(
    api: &Cloudflare,
    account_id: &str,
    worker: &str,
    expected_public_origin: &str,
    label: &str,
) -> Result<()> {
    let settings = read_worker_settings(api, account_id, worker, label)
        .await?
        .with_context(|| format!("Developer Worker {worker} has no readable settings"))?;
    let public_origin = optional_text_binding(&settings, "PUBLIC_ORIGIN")?
        .context("Developer Worker has no PUBLIC_ORIGIN ownership binding")?;
    if public_origin != expected_public_origin {
        bail!(
            "resource collision: Worker {worker} belongs to {public_origin}, not {expected_public_origin}"
        );
    }
    Ok(())
}

async fn migrate_worker_name_in_place(
    api: &Cloudflare,
    account_id: &str,
    plan: &Plan,
    source: &MigrationSource,
) -> Result<()> {
    if !source.rename_in_place || source.worker_script == plan.worker_script {
        return Ok(());
    }

    let source_identity = read_worker_identity(
        api,
        account_id,
        &source.worker_script,
        "Legacy Developer Worker identity discovery",
    )
    .await?;
    let target_identity = read_worker_identity(
        api,
        account_id,
        &plan.worker_script,
        "Canonical Developer Worker identity discovery",
    )
    .await?;

    match worker_rename_decision(
        source_identity.as_ref(),
        target_identity.as_ref(),
        &source.worker_script,
        &plan.worker_script,
    )? {
        WorkerRenameDecision::Canonical => {
            verify_worker_owner(
                api,
                account_id,
                &plan.worker_script,
                &source.public_origin,
                "Canonical Developer Worker ownership verification",
            )
            .await?;
            Ok(())
        }
        WorkerRenameDecision::Rename { source_id } => {
            verify_worker_owner(
                api,
                account_id,
                &source.worker_script,
                &source.public_origin,
                "Legacy Developer Worker ownership verification",
            )
            .await?;
            let updated: WorkerIdentity = api
                .patch(
                    &format!("/accounts/{account_id}/workers/workers/{source_id}"),
                    &json!({ "name": plan.worker_script }),
                    "Canonical Developer Worker in-place rename",
                )
                .await?;
            if updated.id != source_id || updated.name != plan.worker_script {
                bail!(
                    "Cloudflare Worker rename did not preserve immutable identity {source_id} as {}",
                    plan.worker_script
                );
            }
            Ok(())
        }
    }
}

async fn reconcile_runners(
    api: &Cloudflare,
    account_id: &str,
    plan: &Plan,
    current_tunnel_id: &str,
    migration_source: Option<&MigrationSource>,
) -> Result<RunnerReconciliation> {
    let target_settings = read_worker_settings(
        api,
        account_id,
        &plan.worker_script,
        "Worker settings discovery",
    )
    .await?;
    let migrated_settings = if target_settings.is_none() {
        if let Some(source) = migration_source {
            let settings = read_worker_settings(
                api,
                account_id,
                &source.worker_script,
                "Legacy Developer Worker migration discovery",
            )
            .await?
            .with_context(|| {
                format!(
                    "legacy Developer Worker {} disappeared before migration",
                    source.worker_script
                )
            })?;
            let public_origin = optional_text_binding(&settings, "PUBLIC_ORIGIN")?
                .context("legacy Developer Worker has no PUBLIC_ORIGIN ownership binding")?;
            if public_origin != source.public_origin {
                bail!(
                    "legacy Developer Worker {} belongs to {}, not {}; migration will not copy it",
                    source.worker_script,
                    public_origin,
                    source.public_origin
                );
            }
            Some(settings)
        } else {
            None
        }
    } else {
        None
    };

    let seed_settings = target_settings.as_ref().or(migrated_settings.as_ref());
    let mut configured = Vec::new();
    let mut developer_colab_bundle = None;
    let mut release_digest = None;
    if let Some(settings) = seed_settings {
        developer_colab_bundle = optional_text_binding(settings, DEVELOPER_COLAB_BUNDLE_BINDING)?;
        if target_settings.is_some() {
            release_digest = optional_text_binding(settings, DEVELOPER_RELEASE_DIGEST_BINDING)?;
        }
        if let Some(binding) = settings
            .bindings
            .iter()
            .find(|binding| binding.name == RUNNERS_BINDING && binding.kind == "plain_text")
        {
            configured = serde_json::from_str::<Vec<RunnerBinding>>(&binding.text)
                .context("Worker RUNNERS binding is not valid JSON")?;
        } else {
            bail!("Worker RUNNERS binding is missing from an existing deployment");
        }
    }

    let active: Vec<ActiveTunnel> = api
        .get_all(
            &format!("/accounts/{account_id}/cfd_tunnel?is_deleted=false"),
            "Runner inventory Tunnel verification",
        )
        .await?;
    let connected_ids = connected_tunnel_ids(active);
    let desired = merge_runners(
        configured.clone(),
        &connected_ids,
        RunnerBinding {
            slug: plan.slug.clone(),
            lease_owner: plan.lease_owner.clone(),
            origin: plan.runner_origin.clone(),
            tunnel_id: current_tunnel_id.to_string(),
        },
    )?;
    Ok(RunnerReconciliation {
        configured,
        desired,
        developer_colab_bundle,
        release_digest,
    })
}

fn optional_text_binding(settings: &WorkerSettings, name: &str) -> Result<Option<String>> {
    let matches = settings
        .bindings
        .iter()
        .filter(|binding| binding.name == name && binding.kind == "plain_text")
        .collect::<Vec<_>>();
    match matches.as_slice() {
        [] => Ok(None),
        [binding] if !binding.text.is_empty() => Ok(Some(binding.text.clone())),
        [_] => bail!("Worker plain-text {name} binding is empty"),
        _ => bail!("Worker contains multiple plain-text {name} bindings"),
    }
}

/// The setup-owned exact Runner mapping the stateless Edge reads. Runtime never
/// reconstructs Runner origins from zone/slug conventions.
fn bindings(
    account_id: &str,
    cloudflare_token: &str,
    plan: &Plan,
    access: &WorkerAccess,
    runners: &[RunnerBinding],
    developer_colab_bundle: Option<&str>,
) -> Value {
    let text =
        |name: &str, value: &str| json!({ "type": "plain_text", "name": name, "text": value });
    let mut bindings = vec![
        json!({ "type": "version_metadata", "name": "CF_VERSION_METADATA" }),
        json!({ "type": "assets", "name": "ASSETS" }),
        text("ACCESS_TEAM_DOMAIN", &access.team_domain),
        text("ACCESS_AUD_BROWSER", &access.browser_aud),
        text("RUNNER_ACCESS_CLIENT_ID", &access.runner_service_client_id),
        text("PUBLIC_ORIGIN", &plan.public_origin),
        text("CLOUDFLARE_ACCOUNT_ID", account_id),
        text("WORKER_SCRIPT", &plan.worker_script),
        text(
            DEVELOPER_RELEASE_DIGEST_BINDING,
            &embedded::online_surface_digest(),
        ),
        json!({ "type": "secret_text", "name": "CLOUDFLARE_API_TOKEN", "text": cloudflare_token }),
        text(
            RUNNERS_BINDING,
            &serde_json::to_string(runners).expect("Runner mapping is JSON-serializable"),
        ),
    ];
    if let Some(secret) = &access.runner_service_client_secret {
        bindings.push(json!({
            "type": "secret_text",
            "name": "RUNNER_ACCESS_CLIENT_SECRET",
            "text": secret,
        }));
    }
    if let Some(bundle) = developer_colab_bundle {
        bindings.push(text(DEVELOPER_COLAB_BUNDLE_BINDING, bundle));
    }
    Value::Array(bindings)
}

/// Upload metadata for the stateless Worker and its assets.
#[allow(clippy::too_many_arguments)]
fn metadata(
    account_id: &str,
    cloudflare_token: &str,
    plan: &Plan,
    access: &WorkerAccess,
    runners: &[RunnerBinding],
    developer_colab_bundle: Option<&str>,
    assets_jwt: &str,
    compatibility_date: &str,
) -> Value {
    json!({
        "main_module": MAIN_MODULE,
        "compatibility_date": compatibility_date,
        "compatibility_flags": ["request_signal_passthrough", "global_fetch_strictly_public", "fetch_redirect_error"],
        "bindings": bindings(
            account_id,
            cloudflare_token,
            plan,
            access,
            runners,
            developer_colab_bundle,
        ),
        "keep_bindings": ["secret_text", "secret_key"],
        "observability": {
            "enabled": true,
            "head_sampling_rate": 1,
            "logs": { "enabled": true, "invocation_logs": true, "head_sampling_rate": 1, "persist": true, "redact_query_string": true },
        },
        "assets": {
            "jwt": assets_jwt,
            "config": {
                "run_worker_first": ["/", "/r/*", "!/_assets/*"],
            },
        },
    })
}

async fn upload_worker_module(
    api: &Cloudflare,
    account_id: &str,
    script: &str,
    metadata: &Value,
) -> Result<()> {
    let form = reqwest::multipart::Form::new()
        .text("metadata", serde_json::to_string(metadata)?)
        .part(
            MAIN_MODULE,
            reqwest::multipart::Part::text(embedded::WORKER_MODULE)
                .file_name(MAIN_MODULE)
                .mime_str("application/javascript+module")
                .context("the embedded Worker module has an unusable content type")?,
        );
    let _: Value = api
        .put_multipart(
            &format!("/accounts/{account_id}/workers/scripts/{script}"),
            form,
            "Worker upload",
        )
        .await?;
    Ok(())
}

/// Browser Integrity Check cannot distinguish ordinary MCP clients from browser bots.
/// Disable only that browser-specific check for this exact public host's protocol paths.
/// Access, OAuth, WAF and unrelated host rules remain authoritative.
async fn ensure_protocol_browser_check(api: &Cloudflare, plan: &Plan) -> Result<()> {
    let path = format!("/zones/{}/rulesets", plan.zone.id);
    let rulesets: Vec<Value> = api.get(&path, "MCP configuration rules discovery").await?;
    let rule = protocol_browser_rule(plan.public_hostname());
    let reference = rule["ref"].as_str().context("MCP rule ref missing")?;
    if let Some(ruleset) = rulesets
        .iter()
        .find(|set| set["phase"] == "http_config_settings" && set["kind"] == "zone")
    {
        let id = ruleset["id"]
            .as_str()
            .context("Configuration ruleset has no id")?;
        let detail: Value = api
            .get(
                &format!("{path}/{id}"),
                "MCP configuration rules inspection",
            )
            .await?;
        let rules = detail["rules"]
            .as_array()
            .context("Configuration ruleset has no rules")?;
        if let Some(existing) = rules.iter().find(|existing| existing["ref"] == reference) {
            if [
                "action",
                "action_parameters",
                "expression",
                "enabled",
                "description",
            ]
            .iter()
            .all(|key| existing[*key] == rule[*key])
            {
                return Ok(());
            }
            let rule_id = existing["id"]
                .as_str()
                .context("MCP configuration rule has no id")?;
            let _: Value = api
                .patch(
                    &format!("{path}/{id}/rules/{rule_id}"),
                    &rule,
                    "MCP browser check reconciliation",
                )
                .await?;
        } else {
            let _: Value = api
                .post(
                    &format!("{path}/{id}/rules"),
                    &rule,
                    "MCP browser check exception",
                )
                .await?;
        }
    } else {
        let _: Value = api.post(&path, &json!({
            "name":"MCP protocol configuration", "kind":"zone", "phase":"http_config_settings", "rules":[rule]
        }), "MCP configuration rules creation").await?;
    }
    Ok(())
}

fn protocol_browser_rule(hostname: &str) -> Value {
    json!({
        "ref": format!("developer_mcp_protocol_{}", hostname.replace(['.', '-'], "_")),
        "description": format!("Permit non-browser MCP clients on {hostname}; preserve all other checks"),
        "action": "set_config", "action_parameters": {"bic":false}, "enabled":true,
        "expression": format!("(http.host eq \"{hostname}\" and ((http.request.uri.path eq \"/\" and http.request.method eq \"POST\") or http.request.uri.path in {{\"/.well-known/oauth-protected-resource\" \"/.well-known/oauth-protected-resource/\" \"/.well-known/oauth-authorization-server\"}}))")
    })
}

/// Deploy/reconcile the exact owner-confirmed Worker identity and its one public custom domain.
/// `RUNNERS` preserves ordered multi-Runner selection while carrying exact downstream origins.
pub async fn ensure(
    api: &Cloudflare,
    account_id: &str,
    cloudflare_token: &str,
    plan: &Plan,
    access: &Access,
    current_tunnel_id: &str,
    migration_source: Option<&MigrationSource>,
) -> Result<()> {
    ensure_protocol_browser_check(api, plan).await?;
    if let Some(source) = migration_source {
        migrate_worker_name_in_place(api, account_id, plan, source).await?;
    }
    let script = &plan.worker_script;
    let edge = embedded::edge()?;
    let reconciliation =
        reconcile_runners(api, account_id, plan, current_tunnel_id, migration_source).await?;

    let assets = prepare();
    if assets.is_empty() {
        bail!("this setup executable embeds no UI assets");
    }
    let assets_jwt = upload_assets(api, account_id, script, &assets).await?;

    let access = WorkerAccess::from(access);
    let metadata = metadata(
        account_id,
        cloudflare_token,
        plan,
        &access,
        &reconciliation.desired,
        reconciliation.developer_colab_bundle.as_deref(),
        &assets_jwt,
        &edge.compatibility_date,
    );

    upload_worker_module(api, account_id, script, &metadata).await?;

    // §13.5: no workers.dev and no Preview URL ingress remains (EVIDENCE `CF-WORKER-SUBDOMAIN`).
    let _: Value = api
        .post(
            &format!("/accounts/{account_id}/workers/scripts/{script}/subdomain"),
            &json!({ "enabled": false, "previews_enabled": false }),
            "Worker subdomain",
        )
        .await?;

    // The idempotent attach of the one Custom Domain (EVIDENCE `CF-WORKER-DOMAIN`).
    let _: Value = api
        .put(
            &format!("/accounts/{account_id}/workers/domains"),
            &json!({
                "zone_id": plan.zone.id,
                "hostname": plan.public_hostname(),
                "service": script,
                "environment": "production",
            }),
            "Worker custom domain",
        )
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn runner(slug: &str, origin: &str, tunnel_id: &str) -> RunnerBinding {
        RunnerBinding {
            slug: slug.into(),
            lease_owner: slug.into(),
            origin: origin.into(),
            tunnel_id: tunnel_id.into(),
        }
    }

    fn plan() -> Plan {
        Plan {
            instance: "arsha".into(),
            zone: crate::cloudflare::Zone {
                id: "8db45476c51478c4790bc3ff8b372a93".into(),
                name: "7x0.ir".into(),
            },
            slug: "arsha".into(),
            lease_owner: "arsha".into(),
            public_origin: "https://developer.7x0.ir".into(),
            worker_script: "developer".into(),
            runner_origin: "https://runner-arsha.7x0.ir".into(),
            tunnel_name: "arsha".into(),
            listen: "127.0.0.1:37600".into(),
        }
    }

    fn access() -> Access {
        Access {
            team_domain: "team.cloudflareaccess.com".into(),
            team_name: "team".into(),
            browser_aud: "browser".into(),
            runner_service_client_id: "client-id".into(),
            runner_service_client_secret: None,
            runner_aud: "runner".into(),
        }
    }

    fn legacy_source() -> MigrationSource {
        MigrationSource {
            worker_script: "repository-runtime-edge-8db45476-d8".into(),
            public_origin: "https://d8.7x0.ir".into(),
            rename_in_place: false,
        }
    }

    fn worker_identity(id: &str, name: &str) -> WorkerIdentity {
        WorkerIdentity {
            id: id.into(),
            name: name.into(),
        }
    }

    fn legacy_settings(origin: &str) -> WorkerSettings {
        WorkerSettings {
            bindings: vec![WorkerSettingBinding {
                name: "PUBLIC_ORIGIN".into(),
                kind: "plain_text".into(),
                text: origin.into(),
            }],
        }
    }

    #[test]
    fn legacy_retirement_plan_is_exact_idempotent_and_ownership_checked() {
        let source = legacy_source();
        assert_eq!(
            retirement_domain_id(&[], "d8.7x0.ir", &source).unwrap(),
            None
        );
        assert!(!retirement_worker_owned(None, &source).unwrap());

        let domain = WorkerDomain {
            id: "domain-id".into(),
            hostname: "d8.7x0.ir".into(),
            service: source.worker_script.clone(),
        };
        assert_eq!(
            retirement_domain_id(&[domain], "d8.7x0.ir", &source).unwrap(),
            Some("domain-id".into())
        );
        assert!(
            retirement_worker_owned(Some(&legacy_settings(&source.public_origin)), &source)
                .unwrap()
        );

        let wrong_domain = WorkerDomain {
            id: "other-id".into(),
            hostname: "d8.7x0.ir".into(),
            service: "unrelated-worker".into(),
        };
        assert!(retirement_domain_id(&[wrong_domain], "d8.7x0.ir", &source).is_err());
        assert!(
            retirement_worker_owned(Some(&legacy_settings("https://v7.7x0.ir")), &source).is_err()
        );
    }

    #[test]
    fn worker_rename_decision_renames_only_the_exact_legacy_identity() {
        let source = worker_identity("worker-id", "repository-runtime-edge-8db45476-developer");
        assert_eq!(
            worker_rename_decision(
                Some(&source),
                None,
                "repository-runtime-edge-8db45476-developer",
                "developer",
            )
            .unwrap(),
            WorkerRenameDecision::Rename {
                source_id: "worker-id".into(),
            }
        );
    }

    #[test]
    fn worker_rename_decision_accepts_provider_ahead_canonical_identity() {
        let target = worker_identity("worker-id", "developer");
        assert_eq!(
            worker_rename_decision(
                None,
                Some(&target),
                "repository-runtime-edge-8db45476-developer",
                "developer",
            )
            .unwrap(),
            WorkerRenameDecision::Canonical
        );
    }

    #[test]
    fn worker_rename_decision_is_idempotent_when_both_names_resolve_same_object() {
        let source = worker_identity("worker-id", "repository-runtime-edge-8db45476-developer");
        let target = worker_identity("worker-id", "developer");
        assert_eq!(
            worker_rename_decision(
                Some(&source),
                Some(&target),
                "repository-runtime-edge-8db45476-developer",
                "developer",
            )
            .unwrap(),
            WorkerRenameDecision::Canonical
        );
    }

    #[test]
    fn worker_rename_decision_rejects_target_name_collision() {
        let source = worker_identity("old-id", "repository-runtime-edge-8db45476-developer");
        let target = worker_identity("other-id", "developer");
        let error = worker_rename_decision(
            Some(&source),
            Some(&target),
            "repository-runtime-edge-8db45476-developer",
            "developer",
        )
        .unwrap_err();
        assert!(error.to_string().contains("resource collision"));
        assert!(error.to_string().contains("old-id"));
        assert!(error.to_string().contains("other-id"));
    }

    #[test]
    fn worker_rename_decision_fails_when_source_and_target_are_missing() {
        let error = worker_rename_decision(
            None,
            None,
            "repository-runtime-edge-8db45476-developer",
            "developer",
        )
        .unwrap_err();
        assert!(error.to_string().contains("both absent"));
    }

    #[test]
    fn worker_metadata_carries_out_of_band_observability_secret_and_persisted_logs() {
        let metadata = metadata(
            "account",
            "fake-observability-token",
            &plan(),
            &WorkerAccess::from(&access()),
            &[runner("arsha", "https://runner-arsha.7x0.ir", "t1")],
            None,
            "assets-jwt",
            "2026-08-13",
        );
        assert_eq!(
            metadata["keep_bindings"],
            json!(["secret_text", "secret_key"])
        );
        assert_eq!(metadata["observability"]["logs"]["persist"], true);
        assert!(metadata["compatibility_flags"].as_array().unwrap().contains(&json!("fetch_redirect_error")));
        assert_eq!(
            metadata["observability"]["logs"]["redact_query_string"],
            true
        );
        let bindings = metadata["bindings"].as_array().unwrap();
        let binding = |name: &str| bindings.iter().find(|entry| entry["name"] == name).unwrap();
        assert_eq!(binding("CLOUDFLARE_ACCOUNT_ID")["text"], "account");
        assert_eq!(binding("WORKER_SCRIPT")["text"], "developer");
        assert_eq!(
            binding(DEVELOPER_RELEASE_DIGEST_BINDING)["text"],
            embedded::online_surface_digest()
        );
        assert_eq!(binding("CLOUDFLARE_API_TOKEN")["type"], "secret_text");
        assert_eq!(
            binding("CLOUDFLARE_API_TOKEN")["text"],
            "fake-observability-token"
        );
    }

    #[test]
    fn worker_metadata_preserves_central_github_secret_without_rebinding_it() {
        let metadata = metadata(
            "account",
            "fake-observability-token",
            &plan(),
            &WorkerAccess::from(&access()),
            &[runner("arsha", "https://runner-arsha.7x0.ir", "t1")],
            None,
            "assets-jwt",
            "2026-08-13",
        );
        assert_eq!(
            metadata["keep_bindings"],
            json!(["secret_text", "secret_key"])
        );
        let bindings = metadata["bindings"].as_array().unwrap();
        assert!(bindings.iter().all(|entry| entry["name"] != "GITHUB_TOKEN"));
    }

    #[test]
    fn worker_metadata_preserves_existing_developer_colab_bundle() {
        let bundle = r#"{"asset_id":1,"sha256":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","size":1}"#;
        let metadata = metadata(
            "account",
            "fake-observability-token",
            &plan(),
            &WorkerAccess::from(&access()),
            &[runner("arsha", "https://runner-arsha.7x0.ir", "t1")],
            Some(bundle),
            "assets-jwt",
            "2026-08-13",
        );
        let bindings = metadata["bindings"].as_array().unwrap();
        let matches = bindings
            .iter()
            .filter(|entry| entry["name"] == DEVELOPER_COLAB_BUNDLE_BINDING)
            .collect::<Vec<_>>();
        assert_eq!(matches.len(), 1);
        assert_eq!(matches[0]["type"], "plain_text");
        assert_eq!(matches[0]["text"], bundle);
    }

    #[test]
    fn connected_tunnel_ids_keep_only_live_provider_paths() {
        let ids = connected_tunnel_ids([
            ActiveTunnel {
                id: "healthy".into(),
                status: "healthy".into(),
                conns_active_at: Some("2026-11-19T00:00:00Z".into()),
            },
            ActiveTunnel {
                id: "degraded".into(),
                status: "degraded".into(),
                conns_active_at: Some("2026-11-19T00:00:00Z".into()),
            },
            ActiveTunnel {
                id: "inactive".into(),
                status: "inactive".into(),
                conns_active_at: Some("2026-11-18T00:00:00Z".into()),
            },
            ActiveTunnel {
                id: "down".into(),
                status: "down".into(),
                conns_active_at: Some("2026-11-18T00:00:00Z".into()),
            },
            ActiveTunnel {
                id: "never-connected".into(),
                status: "healthy".into(),
                conns_active_at: None,
            },
        ]);
        assert_eq!(
            ids,
            HashSet::from(["healthy".to_string(), "degraded".to_string()])
        );
    }

    #[test]
    fn mapping_preserves_order_drops_deleted_and_appends_current() {
        let active = HashSet::from(["t1".to_string(), "t3".to_string()]);
        let result = merge_runners(
            vec![
                runner("one", "https://one.example.com", "t1"),
                runner("deleted", "https://deleted.example.com", "t2"),
            ],
            &active,
            runner("three", "https://custom.example.net", "t3"),
        )
        .unwrap();
        assert_eq!(
            result,
            vec![
                runner("one", "https://one.example.com", "t1"),
                runner("three", "https://custom.example.net", "t3"),
            ]
        );
    }

    #[test]
    fn identical_rerun_is_idempotent() {
        let current = runner("dev", "https://arbitrary.example.com", "t1");
        let active = HashSet::from(["t1".to_string()]);
        assert_eq!(
            merge_runners(vec![current.clone()], &active, current.clone()).unwrap(),
            vec![current]
        );
    }

    #[test]
    fn same_physical_legacy_alias_migrates_to_exact_username() {
        let active = HashSet::from(["t1".to_string()]);
        let configured = RunnerBinding {
            slug: "d8".into(),
            lease_owner: "arsha".into(),
            origin: "https://runner-d8.7x0.ir".into(),
            tunnel_id: "t1".into(),
        };
        let current = runner("arsha", "https://runner-d8.7x0.ir", "t1");

        assert_eq!(
            merge_runners(vec![configured], &active, current.clone()).unwrap(),
            vec![current]
        );
    }

    #[test]
    fn same_username_same_tunnel_allows_owned_origin_migration() {
        let active = HashSet::from(["t1".to_string()]);
        let configured = RunnerBinding {
            slug: "d8".into(),
            lease_owner: "arsha".into(),
            origin: "https://runner-d8.7x0.ir".into(),
            tunnel_id: "t1".into(),
        };
        let current = runner("arsha", "https://runner-arsha.7x0.ir", "t1");

        assert_eq!(
            merge_runners(vec![configured], &active, current.clone()).unwrap(),
            vec![current]
        );
    }

    #[test]
    fn distinct_username_runners_share_one_worker_inventory() {
        let active = HashSet::from(["t1".to_string(), "t2".to_string()]);
        let alice = runner("alice", "https://runner-alice.example.com", "t1");
        let bob = runner("bob", "https://runner-bob.example.com", "t2");
        assert_eq!(
            merge_runners(vec![alice.clone()], &active, bob.clone()).unwrap(),
            vec![alice, bob]
        );
    }

    #[test]
    fn inactive_duplicate_username_is_pruned_before_current_registration() {
        let active = HashSet::from(["t2".to_string()]);
        let stale = runner("arsha", "https://old.example.com", "t1");
        let current = runner("arsha", "https://new.example.com", "t2");
        assert_eq!(
            merge_runners(vec![stale], &active, current.clone()).unwrap(),
            vec![current]
        );
    }

    #[test]
    fn slug_retarget_is_rejected() {
        let active = HashSet::from(["t1".to_string(), "t2".to_string()]);
        let error = merge_runners(
            vec![runner("dev", "https://old.example.com", "t1")],
            &active,
            runner("dev", "https://new.example.com", "t2"),
        )
        .unwrap_err();
        assert!(error.to_string().contains("will not retarget"));
    }

    #[test]
    fn active_duplicate_username_on_different_tunnel_is_rejected() {
        let active = HashSet::from(["t1".to_string(), "t2".to_string()]);
        let error = merge_runners(
            vec![runner("arsha", "https://old.example.com", "t1")],
            &active,
            runner("arsha", "https://new.example.com", "t2"),
        )
        .unwrap_err();
        assert!(error.to_string().contains("username arsha"));
        assert!(error.to_string().contains("will not retarget"));
    }
}
