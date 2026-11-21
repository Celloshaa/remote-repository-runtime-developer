#![cfg(any(windows, test))]

//! Crash-safe local commit for a newly provisioned Cloudflare remote-access identity.
//!
//! Provider resources are created by the existing repository-setup provider implementation.
//! Only the running Agent may commit those results into the live Windows instance. Credentials
//! are DPAPI-protected at rest and are never returned by Agent IPC.

use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};

#[cfg(windows)]
use crate::platform::{protect_secret, unprotect_secret};
use anyhow::{Context, Result, bail};
// Portable tests execute migration/order logic with synthetic bytes only. Native DPAPI
// protection is the existing Windows boundary and is not claimed by this fixture codec.
#[cfg(all(test, not(windows)))]
fn protect_secret(value: &[u8]) -> Result<Vec<u8>> {
    Ok(value.to_vec())
}
#[cfg(all(test, not(windows)))]
fn unprotect_secret(value: &[u8]) -> Result<Vec<u8>> {
    Ok(value.to_vec())
}
fn default_activation_ready() -> bool {
    true
}

use serde::{Deserialize, Serialize};

pub(crate) const INSTALL_FILE: &str = "install.json";
pub(crate) const CLOUDFLARE_SECRET_FILE: &str = "cloudflare-api.dpapi";
pub(crate) const TUNNEL_SECRET_FILE: &str = "tunnel-token.dpapi";
pub(crate) const LEGACY_CLOUDFLARE_SECRET_FILE: &str = "cloudflare.token";
pub(crate) const LEGACY_TUNNEL_SECRET_FILE: &str = "tunnel.token";
const MARKER_FILE: &str = ".remote-access-transaction.json";
const INSTALL_BACKUP_FILE: &str = ".remote-access-install.rollback.json";
const CLOUDFLARE_BACKUP_FILE: &str = ".remote-access-cloudflare.rollback.dpapi";
const TUNNEL_BACKUP_FILE: &str = ".remote-access-tunnel.rollback.dpapi";
const INSTALL_STAGE_FILE: &str = ".remote-access-install.next.json";
const CLOUDFLARE_STAGE_FILE: &str = ".remote-access-cloudflare.next.dpapi";
const TUNNEL_STAGE_FILE: &str = ".remote-access-tunnel.next.dpapi";
const SECRET_LIMIT: usize = 16 * 1024;

// Cloudflare profiles are durable, inactive-until-selected identities. The live Runner still
// projects exactly one profile through install.json + the active DPAPI files, so existing runtime
// and recovery semantics remain unchanged. Profile secrets never appear in the metadata index.
pub(crate) const PROFILE_INDEX_FILE: &str = "cloudflare-profiles.json";
const PROFILE_DIR: &str = "cloudflare-profiles";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RemoteProfileInput {
    pub id: String,
    pub label: String,
    pub account_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct StoredProfile {
    id: String,
    label: String,
    account_name: String,
    install: RemoteInstall,
    updated_at: u64,
    #[serde(default = "default_activation_ready")]
    activation_ready: bool,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ProfileIndex {
    schema: u32,
    profiles: Vec<StoredProfile>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct CloudflareProfileSummary {
    pub id: String,
    pub label: String,
    pub account_id: String,
    pub account_name: String,
    pub zone_id: String,
    pub zone_name: String,
    pub public_origin: String,
    pub runner_origin: String,
    pub tunnel_name: String,
    pub tunnel_id: String,
    pub worker_script: String,
    pub active: bool,
    pub activation_ready: bool,
    pub updated_at: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct CloudflareProfilesSnapshot {
    pub kind: String,
    pub profiles: Vec<CloudflareProfileSummary>,
}

fn profile_id(value: &str) -> Result<String> {
    let value = value.trim().to_ascii_lowercase();
    if value.is_empty()
        || value.len() > 64
        || value.starts_with('-')
        || value.ends_with('-')
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
    {
        bail!("Cloudflare profile id must contain only lowercase letters, numbers and dashes");
    }
    Ok(value)
}

fn profile_label(value: &str) -> Result<String> {
    let value = value.trim();
    if value.is_empty() || value.len() > 80 || value.chars().any(char::is_control) {
        bail!("Cloudflare profile label is invalid");
    }
    Ok(value.to_string())
}

fn profile_account_name(value: &str) -> Result<String> {
    let value = value.trim();
    if value.is_empty() || value.len() > 128 || value.chars().any(char::is_control) {
        bail!("Cloudflare account name is invalid");
    }
    Ok(value.to_string())
}

fn profile_root(config_dir: &Path, id: &str) -> PathBuf {
    config_dir.join(PROFILE_DIR).join(id)
}

fn profile_api_path(config_dir: &Path, id: &str) -> PathBuf {
    profile_root(config_dir, id).join("api.dpapi")
}

fn profile_tunnel_path(config_dir: &Path, id: &str) -> PathBuf {
    profile_root(config_dir, id).join("tunnel.dpapi")
}

fn read_profile_index(config_dir: &Path) -> Result<ProfileIndex> {
    let index = config_dir.join(PROFILE_INDEX_FILE);
    let value: ProfileIndex = match fs::read(&index) {
        Ok(bytes) => {
            serde_json::from_slice(&bytes).context("Cloudflare profile index is invalid")?
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => ProfileIndex {
            schema: 1,
            profiles: Vec::new(),
        },
        Err(error) => return Err(error).context("cannot read Cloudflare profile index"),
    };
    if value.schema != 1 {
        bail!("Cloudflare profile index schema is unsupported");
    }
    Ok(value)
}

fn write_profile_index(config_dir: &Path, value: &ProfileIndex) -> Result<()> {
    let path = config_dir.join(PROFILE_INDEX_FILE);
    let temporary = config_dir.join(format!(
        ".cloudflare-profiles-{}.tmp",
        uuid::Uuid::new_v4().simple()
    ));
    let mut bytes = serde_json::to_vec_pretty(value)?;
    bytes.push(b'\n');
    write_sync(&temporary, &bytes)?;
    crate::platform::replace_file(&temporary, &path)
        .context("cannot replace Cloudflare profile index")
}

fn save_profile(
    config_dir: &Path,
    input: &RemoteProfileInput,
    mutation: &RemoteAccessMutation,
) -> Result<()> {
    let id = profile_id(&input.id)?;
    let label = profile_label(&input.label)?;
    let account_name = profile_account_name(&input.account_name)?;
    let root = profile_root(config_dir, &id);
    fs::create_dir_all(&root)
        .with_context(|| format!("cannot create Cloudflare profile {}", root.display()))?;

    let api = protect_secret(mutation.api_token.trim().as_bytes())
        .context("cannot protect Cloudflare profile API token")?;
    let tunnel = protect_secret(mutation.tunnel_token.trim().as_bytes())
        .context("cannot protect Cloudflare profile Tunnel token")?;
    let api_stage = root.join(format!(".api-{}.tmp", uuid::Uuid::new_v4().simple()));
    let tunnel_stage = root.join(format!(".tunnel-{}.tmp", uuid::Uuid::new_v4().simple()));
    write_sync(&api_stage, &api)?;
    write_sync(&tunnel_stage, &tunnel)?;
    crate::platform::replace_file(&api_stage, &profile_api_path(config_dir, &id))?;
    crate::platform::replace_file(&tunnel_stage, &profile_tunnel_path(config_dir, &id))?;

    let mut index = read_profile_index(config_dir)?;
    let record = StoredProfile {
        id: id.clone(),
        label,
        account_name,
        install: mutation.install.clone(),
        updated_at: now_millis(),
        activation_ready: true,
    };
    if let Some(existing) = index.profiles.iter_mut().find(|profile| profile.id == id) {
        *existing = record;
    } else {
        index.profiles.push(record);
    }
    write_profile_index(config_dir, &index)
}

fn now_millis() -> u64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
        .try_into()
        .unwrap_or(u64::MAX)
}

fn active_install(config_dir: &Path) -> Option<RemoteInstall> {
    fs::read(config_dir.join(INSTALL_FILE))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
}

pub(crate) fn owner_api_credential_configured(config_dir: &Path) -> bool {
    if crate::vault::contains(config_dir, crate::core::CLOUDFLARE_CREDENTIAL_ID).unwrap_or(false) {
        return true;
    }
    if config_dir.join(CLOUDFLARE_SECRET_FILE).is_file() {
        return true;
    }
    read_profile_index(config_dir)
        .map(|index| {
            index
                .profiles
                .iter()
                .any(|profile| profile_api_path(config_dir, &profile.id).is_file())
        })
        .unwrap_or(false)
}

pub(crate) fn remote_configured(config_dir: &Path) -> bool {
    active_install(config_dir).is_some()
        && config_dir.join(CLOUDFLARE_SECRET_FILE).is_file()
        && config_dir.join(TUNNEL_SECRET_FILE).is_file()
}

#[cfg(windows)]
pub(crate) fn active_api_credential(config_dir: &Path) -> Result<String> {
    let path = config_dir.join(CLOUDFLARE_SECRET_FILE);
    let protected = fs::read(&path).with_context(|| format!("cannot read {}", path.display()))?;
    let token = String::from_utf8(unprotect_secret(&protected)?)
        .context("Cloudflare API credential is not valid UTF-8")?
        .trim()
        .to_string();
    if token.is_empty() {
        bail!("Cloudflare API credential is empty");
    }
    Ok(token)
}

fn same_remote(left: &RemoteInstall, right: &RemoteInstall) -> bool {
    left.account_id == right.account_id
        && left.zone_id == right.zone_id
        && left.tunnel_id == right.tunnel_id
        && left.public_origin == right.public_origin
        && left.runner_origin == right.runner_origin
}

pub(crate) fn profiles(config_dir: &Path) -> Result<CloudflareProfilesSnapshot> {
    let active = active_install(config_dir);
    let index = read_profile_index(config_dir)?;
    let profiles = index
        .profiles
        .into_iter()
        .map(|profile| {
            let install = &profile.install;
            CloudflareProfileSummary {
                id: profile.id,
                label: profile.label,
                account_id: install.account_id.clone(),
                account_name: profile.account_name,
                zone_id: install.zone_id.clone(),
                zone_name: install.zone_name.clone(),
                public_origin: install.public_origin.clone(),
                runner_origin: install.runner_origin.clone(),
                tunnel_name: install.tunnel_name.clone(),
                tunnel_id: install.tunnel_id.clone(),
                worker_script: install.worker_script.clone(),
                activation_ready: profile.activation_ready,
                active: profile.activation_ready
                    && active
                        .as_ref()
                        .is_some_and(|current| same_remote(current, install)),
                updated_at: profile.updated_at,
            }
        })
        .collect();
    Ok(CloudflareProfilesSnapshot {
        kind: "cloudflare_profiles".into(),
        profiles,
    })
}

pub(crate) fn mutation_for_profile(
    config_dir: &Path,
    raw_id: &str,
) -> Result<RemoteAccessMutation> {
    let id = profile_id(raw_id)?;
    let index = read_profile_index(config_dir)?;
    let profile = index
        .profiles
        .into_iter()
        .find(|profile| profile.id == id)
        .with_context(|| format!("Cloudflare profile {id:?} is not configured"))?;
    if !profile.activation_ready {
        bail!(
            "Imported credentials require isolated provisioning on this instance before activation"
        );
    }
    let api = fs::read(profile_api_path(config_dir, &id))
        .context("Cloudflare profile API credential is missing")?;
    let tunnel = fs::read(profile_tunnel_path(config_dir, &id))
        .context("Cloudflare profile Tunnel credential is missing")?;
    let api_token = String::from_utf8(unprotect_secret(&api)?)
        .context("Cloudflare profile API credential is not UTF-8")?;
    let tunnel_token = String::from_utf8(unprotect_secret(&tunnel)?)
        .context("Cloudflare profile Tunnel credential is not UTF-8")?;
    Ok(RemoteAccessMutation {
        install: profile.install,
        api_token,
        tunnel_token,
        profile: Some(RemoteProfileInput {
            id: profile.id,
            label: profile.label,
            account_name: profile.account_name,
        }),
    })
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RemoteInstall {
    pub state_version: u32,
    pub instance: String,
    pub account_id: String,
    pub zone_id: String,
    pub zone_name: String,
    pub slug: String,
    pub lease_owner: String,
    pub public_origin: String,
    pub worker_script: String,
    pub runner_origin: String,
    pub tunnel_name: String,
    pub tunnel_id: String,
    pub listen: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub network_namespace: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub network_namespace_unit: Option<String>,
    pub release: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RemoteAccessMutation {
    pub install: RemoteInstall,
    pub api_token: String,
    pub tunnel_token: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile: Option<RemoteProfileInput>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Marker {
    had_cloudflare_secret: bool,
    had_tunnel_secret: bool,
}

pub(crate) struct PreparedCommit {
    config_dir: PathBuf,
    public_origin: String,
}

fn safe_token(value: &str, label: &str) -> Result<()> {
    let value = value.trim();
    if value.is_empty() || value.len() > SECRET_LIMIT || value.chars().any(char::is_control) {
        bail!("{label} is invalid");
    }
    Ok(())
}

fn cloudflare_id(value: &str, label: &str) -> Result<()> {
    if value.len() != 32 || !value.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        bail!("{label} is invalid");
    }
    Ok(())
}

fn safe_name(value: &str, label: &str, max: usize) -> Result<()> {
    if value.trim().is_empty() || value.len() > max || value.chars().any(char::is_control) {
        bail!("{label} is invalid");
    }
    Ok(())
}

fn canonical_origin(value: &str, zone: &str, label: &str) -> Result<()> {
    let parsed = reqwest::Url::parse(value).with_context(|| format!("{label} is invalid"))?;
    let host = parsed
        .host_str()
        .with_context(|| format!("{label} has no hostname"))?;
    if parsed.scheme() != "https"
        || parsed.port().is_some()
        || parsed.username() != ""
        || parsed.password().is_some()
        || parsed.path() != "/"
        || parsed.query().is_some()
        || parsed.fragment().is_some()
        || parsed.origin().ascii_serialization() != value
    {
        bail!("{label} must be an exact canonical HTTPS origin");
    }
    if host != zone && !host.ends_with(&format!(".{zone}")) {
        bail!("{label} does not belong to the selected Cloudflare zone");
    }
    Ok(())
}

impl RemoteAccessMutation {
    pub(crate) fn validate(
        &self,
        runner_slug: &str,
        runner_lease_owner: &str,
        runner_listen: &str,
    ) -> Result<()> {
        let install = &self.install;
        if install.slug != runner_slug || !crate::lease::is_slug(&install.slug) {
            bail!("remote-access setup cannot change the local Developer instance slug");
        }
        if install.lease_owner != runner_lease_owner
            || !crate::lease::is_owner(&install.lease_owner)
        {
            bail!("remote-access setup cannot change the local Developer lease owner");
        }
        if install.listen != runner_listen {
            bail!("remote-access setup cannot change the local Developer listener");
        }
        if install.release != crate::contract::RELEASE_VERSION {
            bail!("remote-access setup result was produced by a different Developer release");
        }
        if install.network_namespace.is_some() || install.network_namespace_unit.is_some() {
            bail!("Windows remote-access setup cannot install a Linux network namespace");
        }
        safe_name(&install.instance, "Developer instance", 64)?;
        cloudflare_id(&install.account_id, "Cloudflare Account ID")?;
        cloudflare_id(&install.zone_id, "Cloudflare Zone ID")?;
        safe_name(&install.zone_name, "Cloudflare zone name", 253)?;
        canonical_origin(&install.public_origin, &install.zone_name, "Public origin")?;
        canonical_origin(&install.runner_origin, &install.zone_name, "Runner origin")?;
        if install.public_origin == install.runner_origin {
            bail!("Public origin and Runner origin must be different");
        }
        safe_name(&install.worker_script, "Worker script", 128)?;
        safe_name(&install.tunnel_name, "Tunnel name", 128)?;
        uuid::Uuid::parse_str(&install.tunnel_id).context("Cloudflare Tunnel ID is invalid")?;
        safe_token(&self.api_token, "Cloudflare API token")?;
        safe_token(&self.tunnel_token, "Cloudflare Tunnel token")?;
        if let Some(profile) = &self.profile {
            profile_id(&profile.id)?;
            profile_label(&profile.label)?;
            profile_account_name(&profile.account_name)?;
        }
        Ok(())
    }
}

fn path(config_dir: &Path, name: &str) -> PathBuf {
    config_dir.join(name)
}

fn write_sync(path: &Path, bytes: &[u8]) -> Result<()> {
    let mut file = fs::OpenOptions::new()
        .create(true)
        .truncate(true)
        .write(true)
        .open(path)
        .with_context(|| format!("cannot write {}", path.display()))?;
    file.write_all(bytes)?;
    file.sync_all()
        .with_context(|| format!("cannot flush {}", path.display()))
}

fn copy_if_exists(source: &Path, destination: &Path) -> Result<bool> {
    if !source.is_file() {
        return Ok(false);
    }
    fs::copy(source, destination).with_context(|| {
        format!(
            "cannot preserve {} as {}",
            source.display(),
            destination.display()
        )
    })?;
    Ok(true)
}

fn restore_file(config_dir: &Path, backup: &str, destination: &str) -> Result<()> {
    let backup = path(config_dir, backup);
    if !backup.is_file() {
        bail!(
            "remote-access rollback backup {} is missing",
            backup.display()
        );
    }
    let restore = path(config_dir, &format!("{destination}.restore"));
    fs::copy(&backup, &restore)
        .with_context(|| format!("cannot stage rollback for {destination}"))?;
    crate::platform::replace_file(&restore, &path(config_dir, destination))
        .with_context(|| format!("cannot restore {destination}"))
}

fn cleanup(config_dir: &Path) {
    for name in [
        MARKER_FILE,
        INSTALL_BACKUP_FILE,
        CLOUDFLARE_BACKUP_FILE,
        TUNNEL_BACKUP_FILE,
        INSTALL_STAGE_FILE,
        CLOUDFLARE_STAGE_FILE,
        TUNNEL_STAGE_FILE,
        "install.json.restore",
        "cloudflare-api.dpapi.restore",
        "tunnel-token.dpapi.restore",
    ] {
        fs::remove_file(path(config_dir, name)).ok();
    }
}

pub(crate) fn recover(config_dir: &Path) -> Result<()> {
    let marker_path = path(config_dir, MARKER_FILE);
    if !marker_path.is_file() {
        return Ok(());
    }
    let marker: Marker = serde_json::from_slice(
        &fs::read(&marker_path)
            .with_context(|| format!("cannot read {}", marker_path.display()))?,
    )
    .context("remote-access recovery marker is invalid")?;

    restore_file(config_dir, INSTALL_BACKUP_FILE, INSTALL_FILE)?;
    if marker.had_cloudflare_secret {
        restore_file(config_dir, CLOUDFLARE_BACKUP_FILE, CLOUDFLARE_SECRET_FILE)?;
    } else {
        fs::remove_file(path(config_dir, CLOUDFLARE_SECRET_FILE)).ok();
    }
    if marker.had_tunnel_secret {
        restore_file(config_dir, TUNNEL_BACKUP_FILE, TUNNEL_SECRET_FILE)?;
    } else {
        fs::remove_file(path(config_dir, TUNNEL_SECRET_FILE)).ok();
    }
    cleanup(config_dir);
    Ok(())
}

pub(crate) fn prepare(
    config_dir: &Path,
    mutation: &RemoteAccessMutation,
    runner_slug: &str,
    runner_lease_owner: &str,
    runner_listen: &str,
) -> Result<PreparedCommit> {
    recover(config_dir)?;
    mutation.validate(runner_slug, runner_lease_owner, runner_listen)?;
    fs::create_dir_all(config_dir)
        .with_context(|| format!("cannot create {}", config_dir.display()))?;

    let install_path = path(config_dir, INSTALL_FILE);
    if !install_path.is_file() {
        bail!("Developer local instance metadata is missing");
    }

    cleanup(config_dir);
    if let Some(profile) = &mutation.profile {
        // Saving a profile does not make it active. It only persists a DPAPI-protected candidate
        // that can later be explicitly projected through the existing active remote-access transaction.
        save_profile(config_dir, profile, mutation)?;
    }
    fs::copy(&install_path, path(config_dir, INSTALL_BACKUP_FILE))
        .context("cannot preserve current Developer instance metadata")?;
    let had_cloudflare_secret = copy_if_exists(
        &path(config_dir, CLOUDFLARE_SECRET_FILE),
        &path(config_dir, CLOUDFLARE_BACKUP_FILE),
    )?;
    let had_tunnel_secret = copy_if_exists(
        &path(config_dir, TUNNEL_SECRET_FILE),
        &path(config_dir, TUNNEL_BACKUP_FILE),
    )?;

    let mut install_bytes = serde_json::to_vec_pretty(&mutation.install)?;
    install_bytes.push(b'\n');
    write_sync(&path(config_dir, INSTALL_STAGE_FILE), &install_bytes)?;
    let cloudflare = protect_secret(mutation.api_token.trim().as_bytes())
        .context("cannot protect Cloudflare API token")?;
    let tunnel = protect_secret(mutation.tunnel_token.trim().as_bytes())
        .context("cannot protect Cloudflare Tunnel token")?;
    write_sync(&path(config_dir, CLOUDFLARE_STAGE_FILE), &cloudflare)?;
    write_sync(&path(config_dir, TUNNEL_STAGE_FILE), &tunnel)?;

    let marker = serde_json::to_vec(&Marker {
        had_cloudflare_secret,
        had_tunnel_secret,
    })?;
    write_sync(&path(config_dir, MARKER_FILE), &marker)?;

    crate::platform::replace_file(
        &path(config_dir, CLOUDFLARE_STAGE_FILE),
        &path(config_dir, CLOUDFLARE_SECRET_FILE),
    )?;
    crate::platform::replace_file(
        &path(config_dir, TUNNEL_STAGE_FILE),
        &path(config_dir, TUNNEL_SECRET_FILE),
    )?;
    crate::platform::replace_file(&path(config_dir, INSTALL_STAGE_FILE), &install_path)?;

    Ok(PreparedCommit {
        config_dir: config_dir.to_path_buf(),
        public_origin: mutation.install.public_origin.clone(),
    })
}

impl PreparedCommit {
    pub(crate) fn public_origin(&self) -> &str {
        &self.public_origin
    }

    pub(crate) fn rollback(self) -> Result<()> {
        recover(&self.config_dir)
    }

    pub(crate) fn commit(self) {
        fs::remove_file(path(&self.config_dir, LEGACY_CLOUDFLARE_SECRET_FILE)).ok();
        fs::remove_file(path(&self.config_dir, LEGACY_TUNNEL_SECRET_FILE)).ok();
        cleanup(&self.config_dir);
    }
}

fn profile_tokens(config: &Path, id: &str) -> Result<(String, String)> {
    let id = profile_id(id)?;
    let api = unprotect_secret(&fs::read(profile_api_path(config, &id))?)?;
    let tunnel = unprotect_secret(&fs::read(profile_tunnel_path(config, &id))?)?;
    Ok((String::from_utf8(api)?, String::from_utf8(tunnel)?))
}

pub(crate) fn owner_credentials(
    config: &Path,
) -> Result<Vec<crate::owner_credentials::OwnerCredential>> {
    use crate::owner_credentials::OwnerCredential;
    let index = read_profile_index(config)?;
    let active = active_install(config);
    let mut entries = Vec::new();
    let mut active_in_index = false;
    for profile in index.profiles {
        active_in_index |= profile.activation_ready
            && active
                .as_ref()
                .is_some_and(|install| same_remote(install, &profile.install));
        let (api, tunnel) = profile_tokens(config, &profile.id)?;
        entries.push(OwnerCredential {
            id: format!("remote.profile.{}.api", profile.id),
            provider: "cloudflare".into(),
            label: format!("{} API token", profile.label),
            value: api,
        });
        entries.push(OwnerCredential {
            id: format!("remote.profile.{}.tunnel", profile.id),
            provider: "cloudflare_tunnel".into(),
            label: format!("{} Tunnel token", profile.label),
            value: tunnel,
        });
    }
    if !active_in_index {
        for (kind, file, label, provider) in [
            (
                "api",
                CLOUDFLARE_SECRET_FILE,
                "Active Cloudflare API token",
                "cloudflare",
            ),
            (
                "tunnel",
                TUNNEL_SECRET_FILE,
                "Active Cloudflare Tunnel token",
                "cloudflare_tunnel",
            ),
        ] {
            if config.join(file).exists() {
                entries.push(OwnerCredential {
                    id: format!("remote.active.{kind}"),
                    provider: provider.into(),
                    label: label.into(),
                    value: String::from_utf8(unprotect_secret(&fs::read(config.join(file))?)?)?,
                });
            }
        }
    }
    Ok(entries)
}

pub(crate) fn check_profile_import(source: &Path, target: &Path) -> Result<()> {
    let source_index = read_profile_index(source)?;
    let target_index = read_profile_index(target)?;
    for profile in source_index.profiles {
        profile_id(&profile.id)?;
        let tokens = profile_tokens(source, &profile.id)?;
        if let Some(existing) = target_index
            .profiles
            .iter()
            .find(|entry| entry.id == profile.id)
            && (existing.label != profile.label
                || existing.account_name != profile.account_name
                || serde_json::to_value(&existing.install)?
                    != serde_json::to_value(&profile.install)?
                || profile_tokens(target, &profile.id)? != tokens)
        {
            bail!(
                "Legacy Cloudflare profile conflicts with an existing target profile; resolve it explicitly"
            );
        }
    }
    Ok(())
}

pub(crate) fn import_profiles(source: &Path, target: &Path) -> Result<()> {
    check_profile_import(source, target)?;
    let source_index = read_profile_index(source)?;
    let mut target_index = read_profile_index(target)?;
    for mut profile in source_index.profiles {
        if target_index
            .profiles
            .iter()
            .any(|entry| entry.id == profile.id)
        {
            continue;
        }
        let (api, tunnel) = profile_tokens(source, &profile.id)?;
        fs::create_dir_all(profile_root(target, &profile.id))?;
        write_sync(
            &profile_api_path(target, &profile.id),
            &protect_secret(api.as_bytes())?,
        )?;
        write_sync(
            &profile_tunnel_path(target, &profile.id),
            &protect_secret(tunnel.as_bytes())?,
        )?;
        // A copied credential is not approval to reuse the source's public plane/resources.
        profile.activation_ready = false;
        target_index.profiles.push(profile);
    }
    if !target_index.profiles.is_empty() {
        write_profile_index(target, &target_index)?;
    }
    Ok(())
}

#[cfg(windows)]
pub(crate) async fn replace_main_api_credential(config: &Path, value: &str) -> Result<()> {
    if !remote_configured(config) {
        return Ok(());
    }
    let install = active_install(config).context("Remote identity unavailable")?;
    let index = read_profile_index(config)?;
    if let Some(profile) = index
        .profiles
        .iter()
        .find(|profile| profile.activation_ready && same_remote(&install, &profile.install))
    {
        return replace_owner_credential(
            config,
            &format!("remote.profile.{}.api", profile.id),
            value,
        )
        .await;
    }
    replace_owner_credential(config, "remote.active.api", value).await
}

#[cfg(windows)]
pub(crate) async fn replace_owner_credential(config: &Path, id: &str, value: &str) -> Result<()> {
    let (profile_id, kind) = if let Some(profile) = id.strip_prefix("remote.profile.") {
        let (id, kind) = profile
            .rsplit_once('.')
            .context("Invalid profile credential identity")?;
        (Some(profile_id(id)?), kind)
    } else if let Some(kind) = id.strip_prefix("remote.active.") {
        (None, kind)
    } else {
        bail!("Unknown remote credential");
    };
    if !matches!(kind, "api" | "tunnel") {
        bail!("Unknown remote credential kind");
    }
    safe_token(value, "Remote credential")?;
    let mut index = read_profile_index(config)?;
    if let Some(id) = profile_id {
        let record = index
            .profiles
            .iter_mut()
            .find(|profile| profile.id == id)
            .context("Profile unavailable")?;
        let active = record.activation_ready
            && active_install(config).is_some_and(|install| same_remote(&install, &record.install));
        if active {
            let mut remote = mutation_for_profile(config, &id)?;
            if kind == "api" {
                remote.api_token = value.into();
            } else {
                remote.tunnel_token = value.into();
            }
            return crate::agent_lifecycle::apply_owner_credentials(config, remote).await;
        }
        let destination = if kind == "api" {
            profile_api_path(config, &id)
        } else {
            profile_tunnel_path(config, &id)
        };
        let temporary =
            destination.with_extension(format!("{}.tmp", uuid::Uuid::new_v4().simple()));
        write_sync(&temporary, &protect_secret(value.as_bytes())?)?;
        crate::platform::replace_file(&temporary, &destination)?;
        record.updated_at = now_millis();
        return write_profile_index(config, &index);
    }
    let install = active_install(config).context("Remote identity unavailable")?;
    let api = String::from_utf8(unprotect_secret(&fs::read(
        config.join(CLOUDFLARE_SECRET_FILE),
    )?)?)?;
    let tunnel = String::from_utf8(unprotect_secret(&fs::read(
        config.join(TUNNEL_SECRET_FILE),
    )?)?)?;
    crate::agent_lifecycle::apply_owner_credentials(
        config,
        RemoteAccessMutation {
            install,
            api_token: if kind == "api" { value.into() } else { api },
            tunnel_token: if kind == "tunnel" {
                value.into()
            } else {
                tunnel
            },
            profile: None,
        },
    )
    .await
}

#[cfg(test)]
mod credential_migration_tests {
    use super::*;
    use serde_json::json;
    fn remote_install(worker_script: &str, tunnel_name: &str) -> RemoteInstall {
        RemoteInstall {
            state_version: 2,
            instance: "arsha".into(),
            account_id: "a".repeat(32),
            zone_id: "b".repeat(32),
            zone_name: "7x0.ir".into(),
            slug: "arsha".into(),
            lease_owner: "arsha".into(),
            public_origin: "https://developer.7x0.ir".into(),
            worker_script: worker_script.into(),
            runner_origin: "https://runner-arsha.7x0.ir".into(),
            tunnel_name: tunnel_name.into(),
            tunnel_id: "479f14e6-3c16-4126-8f9b-97cea833181f".into(),
            listen: "127.0.0.1:37600".into(),
            network_namespace: None,
            network_namespace_unit: None,
            release: crate::contract::RELEASE_VERSION.into(),
        }
    }

    #[test]
    fn prepared_remote_access_rollback_restores_previous_install_and_credentials() {
        let root = std::env::temp_dir().join(format!(
            "developer-remote-rollback-{}",
            uuid::Uuid::new_v4()
        ));
        fs::create_dir_all(&root).unwrap();

        let previous = remote_install(
            "repository-runtime-edge-8db45476-developer",
            "repository-runtime-8db45476-arsha",
        );
        let mut previous_bytes = serde_json::to_vec_pretty(&previous).unwrap();
        previous_bytes.push(b'\n');
        fs::write(root.join(INSTALL_FILE), &previous_bytes).unwrap();
        fs::write(
            root.join(CLOUDFLARE_SECRET_FILE),
            protect_secret(b"previous-api-token").unwrap(),
        )
        .unwrap();
        fs::write(
            root.join(TUNNEL_SECRET_FILE),
            protect_secret(b"previous-tunnel-token").unwrap(),
        )
        .unwrap();

        let mutation = RemoteAccessMutation {
            install: remote_install("developer", "arsha"),
            api_token: "next-api-token".into(),
            tunnel_token: "next-tunnel-token".into(),
            profile: None,
        };
        let prepared = prepare(&root, &mutation, "arsha", "arsha", "127.0.0.1:37600").unwrap();

        let promoted: RemoteInstall =
            serde_json::from_slice(&fs::read(root.join(INSTALL_FILE)).unwrap()).unwrap();
        assert_eq!(promoted.worker_script, "developer");
        assert_eq!(promoted.tunnel_name, "arsha");
        assert_eq!(
            unprotect_secret(&fs::read(root.join(CLOUDFLARE_SECRET_FILE)).unwrap()).unwrap(),
            b"next-api-token"
        );
        assert_eq!(
            unprotect_secret(&fs::read(root.join(TUNNEL_SECRET_FILE)).unwrap()).unwrap(),
            b"next-tunnel-token"
        );
        assert!(root.join(MARKER_FILE).is_file());

        prepared.rollback().unwrap();

        assert_eq!(fs::read(root.join(INSTALL_FILE)).unwrap(), previous_bytes);
        assert_eq!(
            unprotect_secret(&fs::read(root.join(CLOUDFLARE_SECRET_FILE)).unwrap()).unwrap(),
            b"previous-api-token"
        );
        assert_eq!(
            unprotect_secret(&fs::read(root.join(TUNNEL_SECRET_FILE)).unwrap()).unwrap(),
            b"previous-tunnel-token"
        );
        for transient in [
            MARKER_FILE,
            INSTALL_BACKUP_FILE,
            CLOUDFLARE_BACKUP_FILE,
            TUNNEL_BACKUP_FILE,
            INSTALL_STAGE_FILE,
            CLOUDFLARE_STAGE_FILE,
            TUNNEL_STAGE_FILE,
        ] {
            assert!(
                !root.join(transient).exists(),
                "stale transaction file: {transient}"
            );
        }

        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn legacy_credentials_migrate_in_order_without_activation_or_source_changes() {
        let root =
            std::env::temp_dir().join(format!("developer-p2-migration-{}", uuid::Uuid::new_v4()));
        let source = root.join("legacy");
        let target = root.join("preview");
        fs::create_dir_all(&source).unwrap();
        fs::create_dir_all(&target).unwrap();
        crate::vault::set_owner_value(
            &source,
            "github.owner.git",
            "github",
            "Legacy GitHub",
            b"username : fixture\npassword : synthetic-github\n",
        )
        .unwrap();
        let ai = json!({"primary":{"account_id":"a".repeat(32),"api_token":"synthetic-primary"},"backup":{"account_id":"b".repeat(32),"api_token":"synthetic-backup"},"state":"active_with_backup"});
        fs::write(
            source.join("workers-ai.json"),
            serde_json::to_vec(&ai).unwrap(),
        )
        .unwrap();
        let install:RemoteInstall=serde_json::from_value(json!({"state_version":2,"instance":"legacy","account_id":"a".repeat(32),"zone_id":"c".repeat(32),"zone_name":"example.test","slug":"legacy","lease_owner":"fixture-user","public_origin":"https://legacy.example.test","worker_script":"legacy-worker","runner_origin":"https://legacy-runner.example.test","tunnel_name":"legacy-tunnel","tunnel_id":uuid::Uuid::new_v4().to_string(),"listen":"127.0.0.1:57123","release":crate::contract::RELEASE_VERSION})).unwrap();
        for (id, label) in [("z-first", "Z primary"), ("a-second", "A backup")] {
            save_profile(
                &source,
                &RemoteProfileInput {
                    id: id.into(),
                    label: label.into(),
                    account_name: label.into(),
                },
                &RemoteAccessMutation {
                    install: install.clone(),
                    api_token: format!("synthetic-{id}-api"),
                    tunnel_token: format!("synthetic-{id}-tunnel"),
                    profile: None,
                },
            )
            .unwrap();
        }
        let source_index = fs::read(source.join(PROFILE_INDEX_FILE)).unwrap();
        let source_ai = fs::read(source.join("workers-ai.json")).unwrap();
        let source_vault = fs::read(source.join("vault.json")).unwrap();
        crate::owner_credentials::import_legacy(&source, &target).unwrap();
        crate::owner_credentials::import_legacy(&source, &target).unwrap();
        let target_index = read_profile_index(&target).unwrap();
        assert_eq!(
            target_index
                .profiles
                .iter()
                .map(|profile| profile.id.as_str())
                .collect::<Vec<_>>(),
            vec!["z-first", "a-second"]
        );
        assert!(
            target_index
                .profiles
                .iter()
                .all(|profile| !profile.activation_ready)
        );
        assert!(
            mutation_for_profile(&target, "z-first")
                .unwrap_err()
                .to_string()
                .contains("isolated provisioning")
        );
        assert!(!target.join(INSTALL_FILE).exists());
        assert!(!target.join(CLOUDFLARE_SECRET_FILE).exists());
        assert_eq!(
            crate::vault::read(&target, "github.owner").unwrap(),
            "synthetic-github"
        );
        let loaded = crate::retrieval::load(&target).unwrap();
        assert_eq!(loaded.primary.api_token, "synthetic-primary");
        assert_eq!(loaded.backups[0].api_token, "synthetic-backup");
        let stored = fs::read_to_string(target.join("workers-ai.json")).unwrap();
        assert!(!stored.contains("synthetic-"));
        assert!(
            !fs::read_to_string(target.join("vault.json"))
                .unwrap()
                .contains("synthetic-")
        );
        let owner = crate::owner_credentials::snapshot(&target).unwrap();
        assert!(
            owner["entries"]
                .as_array()
                .unwrap()
                .iter()
                .any(|entry| entry["value"] == "synthetic-z-first-api")
        );
        assert!(
            !serde_json::to_string(&profiles(&target).unwrap())
                .unwrap()
                .contains("synthetic-")
        );
        assert_eq!(
            fs::read(source.join(PROFILE_INDEX_FILE)).unwrap(),
            source_index
        );
        assert_eq!(fs::read(source.join("workers-ai.json")).unwrap(), source_ai);
        assert_eq!(fs::read(source.join("vault.json")).unwrap(), source_vault);
        crate::vault::replace_owner_value(&target, "github.owner", b"synthetic-owner-replacement")
            .unwrap();
        let before = fs::read(target.join(PROFILE_INDEX_FILE)).unwrap();
        assert!(crate::owner_credentials::import_legacy(&source, &target).is_err());
        assert_eq!(fs::read(target.join(PROFILE_INDEX_FILE)).unwrap(), before);
        assert_eq!(
            crate::vault::read(&target, "github.owner").unwrap(),
            "synthetic-owner-replacement"
        );
        fs::remove_dir_all(root).unwrap();
    }
}
