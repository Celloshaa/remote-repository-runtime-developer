//! Commercial component/workload lifecycle for the Windows Developer product.
//!
//! The signed product package owns only the component trust root and baseline catalog.
//! Secondary runtimes are installed side-by-side under the instance configuration root.
//! Receipts are immutable per component/version; activation snapshots freeze the exact
//! dependency paths captured by a Runtime so an update cannot mutate an existing lease.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{Read, Write};
use std::path::{Component as PathComponent, Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, bail};
use base64::Engine as _;
use ring::signature;
use semver::Version;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

const COMPONENTS_DIR: &str = "components";
const CATALOG_CACHE_FILE: &str = "catalog.json";
const MAX_CATALOG_BYTES: usize = 2 * 1024 * 1024;
const CATALOG_ALGORITHM: &str = "ecdsa-p256-sha256-p1363";

#[derive(Clone, Debug, Deserialize, Serialize)]
pub(crate) struct SignedCatalog {
    pub schema: u32,
    pub algorithm: String,
    pub payload: String,
    pub signature: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub(crate) struct Catalog {
    pub schema: u32,
    pub catalog_version: String,
    pub core_min: String,
    pub core_max_exclusive: String,
    pub components: Vec<CatalogComponent>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum ComponentClass {
    Core,
    Recommended,
    Baseline,
    Optional,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub(crate) struct CatalogComponent {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub class: ComponentClass,
    pub version: String,
    #[serde(default = "developer_publisher")]
    pub publisher: String,
    #[serde(default)]
    pub upstream: Vec<String>,
    #[serde(default)]
    pub dependencies: Vec<String>,
    #[serde(default)]
    pub providers: Vec<String>,
    #[serde(default)]
    pub path_resources: Vec<String>,
    pub core_min: String,
    pub core_max_exclusive: String,
    #[serde(default)]
    pub assets: Vec<ComponentAsset>,
    #[serde(default)]
    pub remote_mcp: Option<RemoteMcp>,
    #[serde(default)]
    pub system_probe: Option<SystemProbe>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RemoteMcp {
    pub name: String,
    pub url: String,
    #[serde(default)]
    pub tools: Option<Vec<String>>,
}

fn developer_publisher() -> String {
    "Developer".into()
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub(crate) struct ComponentAsset {
    pub os: String,
    pub arch: String,
    pub file: String,
    #[serde(default)]
    pub url: Option<String>,
    pub sha256: String,
    #[serde(default)]
    pub signature: Option<String>,
    #[serde(default = "tar_gz")]
    pub archive: String,
    pub resources: BTreeMap<String, String>,
    #[serde(default)]
    pub health: Option<HealthCheck>,
}

fn tar_gz() -> String {
    "tar.gz".into()
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub(crate) struct HealthCheck {
    pub resource: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub contains: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub(crate) struct SystemProbe {
    pub resource: String,
    pub commands: Vec<String>,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub version_prefix: String,
    pub min_version: String,
    pub max_version_exclusive: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub(crate) struct Receipt {
    pub id: String,
    pub version: String,
    pub management: String,
    pub catalog_version: String,
    pub artifact_sha256: Option<String>,
    pub installed_at: u64,
    pub resources: BTreeMap<String, String>,
    #[serde(default)]
    pub path_resources: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ResourceRecord {
    pub path: PathBuf,
    pub management: String,
    pub version: String,
    pub artifact_sha256: Option<String>,
    pub catalog_version: String,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
struct Selection {
    #[serde(default)]
    overrides: BTreeMap<String, bool>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub(crate) struct ComponentRow {
    pub id: String,
    pub name: String,
    pub description: String,
    pub class: ComponentClass,
    pub publisher: String,
    pub upstream: Vec<String>,
    pub providers: Vec<String>,
    pub status: String,
    pub installed_version: Option<String>,
    pub available_version: String,
    pub management: Option<String>,
    pub source: String,
    pub update_available: bool,
    pub compatible: bool,
    pub selected: bool,
    pub in_use: bool,
    pub dependencies: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub(crate) struct Snapshot {
    pub kind: String,
    pub supported: bool,
    pub catalog_version: Option<String>,
    pub core_version: String,
    pub components: Vec<ComponentRow>,
    pub update_count: usize,
    pub recommended_selected: usize,
}

#[derive(Clone, Debug, Deserialize)]
pub(crate) struct MutationRequest {
    pub action: String,
    #[serde(default)]
    pub id: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct MutationResult {
    pub kind: String,
    pub action: String,
    pub changed: bool,
    pub downloaded: usize,
    pub reused: usize,
    pub activated: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub(crate) struct Activation {
    pub schema: u32,
    pub server: String,
    pub resources: BTreeMap<String, String>,
}

#[cfg(windows)]
#[derive(Clone, Debug, Deserialize)]
struct ChannelAuthority {
    component_catalog_public_key: String,
    component_catalog_uri: String,
}

fn components_root(config_dir: &Path) -> PathBuf {
    config_dir.join(COMPONENTS_DIR)
}

fn cache_path(config_dir: &Path, sha256: &str) -> PathBuf {
    components_root(config_dir)
        .join("cache")
        .join(format!("{sha256}.tar.gz"))
}

fn version_receipt_path(config_dir: &Path, id: &str, version: &str) -> PathBuf {
    components_root(config_dir)
        .join("receipts")
        .join(id)
        .join(format!("{version}.json"))
}

fn active_receipt_path(config_dir: &Path, id: &str) -> PathBuf {
    components_root(config_dir)
        .join("active")
        .join(format!("{id}.json"))
}

fn selection_path(config_dir: &Path) -> PathBuf {
    components_root(config_dir).join("selection.json")
}

fn catalog_cache_path(config_dir: &Path) -> PathBuf {
    components_root(config_dir).join(CATALOG_CACHE_FILE)
}

fn activation_path(config_dir: &Path, digest: &str) -> PathBuf {
    components_root(config_dir)
        .join("activations")
        .join(format!("{digest}.json"))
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

fn atomic_write(path: &Path, bytes: &[u8]) -> Result<()> {
    let parent = path
        .parent()
        .context("component state target has no parent")?;
    fs::create_dir_all(parent)?;
    let temporary = parent.join(format!(
        ".{}-{}.tmp",
        path.file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("component"),
        uuid::Uuid::new_v4().simple()
    ));
    fs::write(&temporary, bytes)
        .with_context(|| format!("cannot write {}", temporary.display()))?;
    crate::platform::replace_file(&temporary, path)
        .with_context(|| format!("cannot replace {}", path.display()))
}

fn read_json<T: for<'de> Deserialize<'de>>(path: &Path) -> Result<T> {
    let bytes = fs::read(path).with_context(|| format!("cannot read {}", path.display()))?;
    serde_json::from_slice(&bytes).with_context(|| format!("{} is invalid", path.display()))
}

fn write_json<T: Serialize>(path: &Path, value: &T) -> Result<()> {
    atomic_write(path, &serde_json::to_vec_pretty(value)?)
}

fn validate_id(value: &str, what: &str) -> Result<()> {
    if value.is_empty()
        || value.len() > 80
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
    {
        bail!("{what} {value:?} is invalid");
    }
    Ok(())
}

fn validate_relative_resource(value: &str) -> Result<()> {
    let path = Path::new(value);
    if path.is_absolute()
        || path.components().any(|part| {
            matches!(
                part,
                PathComponent::ParentDir | PathComponent::RootDir | PathComponent::Prefix(_)
            )
        })
    {
        bail!("component resource path {value:?} is unsafe");
    }
    Ok(())
}

fn validate_https_url(value: &str, what: &str) -> Result<reqwest::Url> {
    let url = reqwest::Url::parse(value).with_context(|| format!("{what} URL is invalid"))?;
    if url.scheme() != "https"
        || url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.fragment().is_some()
    {
        bail!("{what} must be an HTTPS URL without embedded credentials or a fragment");
    }
    Ok(url)
}

fn github_release_asset(url: &reqwest::Url) -> Option<(String, String, String, String)> {
    if url.host_str() != Some("github.com") {
        return None;
    }
    let mut segments = url.path_segments()?;
    let owner = segments.next()?.to_string();
    let repository = segments.next()?.to_string();
    if segments.next()? != "releases" || segments.next()? != "download" {
        return None;
    }
    let tag = segments.next()?.to_string();
    let asset = segments.next()?.to_string();
    if segments.next().is_some() {
        return None;
    }
    Some((owner, repository, tag, asset))
}

async fn marketplace_response(
    config_dir: &Path,
    client: &reqwest::Client,
    url: reqwest::Url,
) -> Result<reqwest::Response> {
    let github_token = if matches!(url.host_str(), Some("github.com" | "api.github.com"))
        && crate::vault::contains(config_dir, crate::core::GITHUB_CREDENTIAL_ID)?
    {
        Some(crate::vault::read(
            config_dir,
            crate::core::GITHUB_CREDENTIAL_ID,
        )?)
    } else {
        None
    };

    if let (Some(token), Some((owner, repository, tag, asset))) =
        (github_token.as_deref(), github_release_asset(&url))
    {
        let release_url = reqwest::Url::parse(&format!(
            "https://api.github.com/repos/{owner}/{repository}/releases/tags/{tag}"
        ))
        .context("GitHub release API URL is invalid")?;
        let release = client
            .get(release_url)
            .bearer_auth(token)
            .header(reqwest::header::USER_AGENT, "Developer")
            .header(reqwest::header::ACCEPT, "application/vnd.github+json")
            .send()
            .await
            .map_err(|error| {
                anyhow::Error::new(crate::network::classify_http_error(config_dir, &error))
            })?
            .error_for_status()
            .map_err(|error| {
                anyhow::Error::new(crate::network::classify_http_error(config_dir, &error))
            })?;
        let release: serde_json::Value = release
            .json()
            .await
            .context("GitHub release metadata is invalid")?;
        let asset_id = release
            .get("assets")
            .and_then(serde_json::Value::as_array)
            .and_then(|assets| {
                assets.iter().find_map(|candidate| {
                    (candidate.get("name").and_then(serde_json::Value::as_str) == Some(&asset))
                        .then(|| candidate.get("id").and_then(serde_json::Value::as_u64))
                        .flatten()
                })
            })
            .with_context(|| format!("GitHub release asset {asset:?} was not found"))?;
        let asset_url = reqwest::Url::parse(&format!(
            "https://api.github.com/repos/{owner}/{repository}/releases/assets/{asset_id}"
        ))
        .context("GitHub release asset API URL is invalid")?;
        return client
            .get(asset_url)
            .bearer_auth(token)
            .header(reqwest::header::USER_AGENT, "Developer")
            .header(reqwest::header::ACCEPT, "application/octet-stream")
            .send()
            .await
            .map_err(|error| {
                anyhow::Error::new(crate::network::classify_http_error(config_dir, &error))
            })?
            .error_for_status()
            .map_err(|error| {
                anyhow::Error::new(crate::network::classify_http_error(config_dir, &error))
            });
    }

    let mut request = client
        .get(url.clone())
        .header(reqwest::header::USER_AGENT, "Developer");
    if let Some(token) = github_token {
        request = request.bearer_auth(token);
    }
    request
        .send()
        .await
        .map_err(|error| {
            anyhow::Error::new(crate::network::classify_http_error(config_dir, &error))
        })?
        .error_for_status()
        .map_err(|error| {
            anyhow::Error::new(crate::network::classify_http_error(config_dir, &error))
        })
}

fn component_version(value: &str) -> Result<Version> {
    let value = value.trim_start_matches('v');
    if let Some((base, windows)) = value.split_once(".windows.") {
        return Version::parse(&format!("{base}-windows.{windows}"))
            .with_context(|| format!("component version {value:?} is invalid"));
    }
    Version::parse(value).with_context(|| format!("component version {value:?} is invalid"))
}

fn version_in_range(version: &str, minimum: &str, maximum: &str) -> bool {
    let Ok(version) = component_version(version) else {
        return false;
    };
    let Ok(minimum) = component_version(minimum) else {
        return false;
    };
    let Ok(maximum) = component_version(maximum) else {
        return false;
    };
    version >= minimum && version < maximum
}

fn compatible_with_core(component: &CatalogComponent) -> bool {
    version_in_range(
        env!("CARGO_PKG_VERSION"),
        &component.core_min,
        &component.core_max_exclusive,
    )
}

fn catalog_compatible(catalog: &Catalog) -> bool {
    version_in_range(
        env!("CARGO_PKG_VERSION"),
        &catalog.core_min,
        &catalog.core_max_exclusive,
    )
}

fn architecture() -> &'static str {
    match std::env::consts::ARCH {
        "x86_64" => "x64",
        "aarch64" => "arm64",
        other => other,
    }
}

fn current_asset(component: &CatalogComponent) -> Option<&ComponentAsset> {
    component
        .assets
        .iter()
        .find(|asset| asset.os == "windows" && asset.arch == architecture())
}

fn verify_catalog_bytes(bytes: &[u8], public_key: &[u8]) -> Result<Catalog> {
    if bytes.len() > MAX_CATALOG_BYTES {
        bail!("component catalog exceeds the owner safety limit");
    }
    let envelope: SignedCatalog =
        serde_json::from_slice(bytes).context("component catalog envelope is invalid")?;
    if envelope.schema != 1 || envelope.algorithm != CATALOG_ALGORITHM {
        bail!("component catalog signature policy is unsupported");
    }
    let payload = base64::engine::general_purpose::STANDARD
        .decode(envelope.payload)
        .context("component catalog payload is not valid base64")?;
    let signature_bytes = base64::engine::general_purpose::STANDARD
        .decode(envelope.signature)
        .context("component catalog signature is not valid base64")?;
    signature::UnparsedPublicKey::new(&signature::ECDSA_P256_SHA256_FIXED, public_key)
        .verify(&payload, &signature_bytes)
        .map_err(|_| anyhow::anyhow!("component catalog signature verification failed"))?;
    let catalog: Catalog =
        serde_json::from_slice(&payload).context("signed component catalog payload is invalid")?;
    validate_catalog(&catalog)?;
    Ok(catalog)
}

fn validate_catalog(catalog: &Catalog) -> Result<()> {
    if catalog.schema != 1 {
        bail!("component catalog schema {} is unsupported", catalog.schema);
    }
    Version::parse(&catalog.catalog_version).context("component catalog version is invalid")?;
    if !catalog_compatible(catalog) {
        bail!(
            "component catalog {} is incompatible with Developer core {}",
            catalog.catalog_version,
            env!("CARGO_PKG_VERSION")
        );
    }
    let mut ids = BTreeSet::new();
    for component in &catalog.components {
        validate_id(&component.id, "component id")?;
        component_version(&component.version)
            .with_context(|| format!("component {} carries an invalid version", component.id))?;
        if !ids.insert(component.id.clone()) {
            bail!("component catalog contains duplicate id {:?}", component.id);
        }
        if component.publisher.trim().is_empty()
            || component.publisher.chars().any(char::is_control)
        {
            bail!("component {} publisher is invalid", component.id);
        }
        for upstream in &component.upstream {
            validate_https_url(upstream, "component upstream")?;
        }
        if let Some(remote) = &component.remote_mcp {
            validate_id(&remote.name, "remote MCP name")?;
            validate_https_url(&remote.url, "remote MCP")?;
            if !component.assets.is_empty() || component.system_probe.is_some() {
                bail!(
                    "remote MCP component {} cannot also define a local artifact or system probe",
                    component.id
                );
            }
        }
        for dependency in &component.dependencies {
            validate_id(dependency, "component dependency")?;
        }
        for asset in &component.assets {
            if asset.archive != "tar.gz" {
                bail!(
                    "component {} uses unsupported archive format {:?}",
                    component.id,
                    asset.archive
                );
            }
            validate_relative_resource(&asset.file)?;
            if asset.file.is_empty() || asset.file.contains(['/', '\\', ':']) {
                bail!("component {} bundle must be a local filename", component.id);
            }
            if let Some(url) = asset.url.as_deref() {
                validate_https_url(url, "component artifact")?;
            }
            if asset.sha256.len() != 64
                || !asset.sha256.bytes().all(|byte| byte.is_ascii_hexdigit())
            {
                bail!("component {} SHA-256 is invalid", component.id);
            }
            if asset.signature.as_deref() != Some("catalog:ecdsa-p256-sha256-p1363") {
                bail!(
                    "component {} artifact is not bound to the signed catalog",
                    component.id
                );
            }
            for relative in asset.resources.values() {
                validate_relative_resource(relative)?;
            }
            if let Some(health) = &asset.health
                && !asset.resources.contains_key(&health.resource)
            {
                bail!(
                    "component {} health resource {:?} is not declared",
                    component.id,
                    health.resource
                );
            }
        }
    }
    for component in &catalog.components {
        for dependency in &component.dependencies {
            if !ids.contains(dependency) {
                bail!(
                    "component {} depends on unknown component {dependency:?}",
                    component.id
                );
            }
        }
    }
    Ok(())
}

#[cfg(windows)]
fn channel_authority(config_dir: &Path) -> Result<(ChannelAuthority, Vec<u8>)> {
    let channel_path = crate::resource_resolver::Resolver::new(config_dir)
        .startup("core.channel")?
        .path;
    let channel: ChannelAuthority = read_json(&channel_path)?;
    let public_key = base64::engine::general_purpose::STANDARD
        .decode(&channel.component_catalog_public_key)
        .context("component catalog public key is not valid base64")?;
    if public_key.len() != 65 || public_key.first() != Some(&4) {
        bail!("component catalog public key is not an uncompressed P-256 key");
    }
    Ok((channel, public_key))
}

#[cfg(windows)]
fn load_catalog(config_dir: &Path) -> Result<Catalog> {
    let (_, public_key) = channel_authority(config_dir)?;
    let cached = catalog_cache_path(config_dir);
    let bytes = if cached.is_file() {
        fs::read(&cached).with_context(|| format!("cannot read {}", cached.display()))?
    } else {
        let baseline = crate::resource_resolver::Resolver::new(config_dir)
            .startup("core.component-catalog")?
            .path;
        fs::read(&baseline).with_context(|| format!("cannot read {}", baseline.display()))?
    };
    verify_catalog_bytes(&bytes, &public_key)
}

#[cfg(not(windows))]
fn load_catalog(_config_dir: &Path) -> Result<Catalog> {
    bail!("Developer-managed components are available on Windows packaged installations")
}

#[cfg(windows)]
async fn refresh_catalog(config_dir: &Path) -> Result<bool> {
    let (authority, public_key) = channel_authority(config_dir)?;
    let url = validate_https_url(&authority.component_catalog_uri, "component catalog")?;
    let client = crate::network::client_builder(config_dir)?.build()?;
    let response = marketplace_response(config_dir, &client, url).await?;
    let bytes = response
        .bytes()
        .await
        .map_err(|error| crate::network::classify_http_error(config_dir, &error))?;
    let catalog = verify_catalog_bytes(&bytes, &public_key)?;
    let current = load_catalog(config_dir)?;
    let current_version = Version::parse(&current.catalog_version)
        .context("current component catalog version is invalid")?;
    let next_version = Version::parse(&catalog.catalog_version)
        .context("downloaded component catalog version is invalid")?;
    if next_version < current_version {
        bail!(
            "component catalog rollback rejected: current {}, downloaded {}",
            current.catalog_version,
            catalog.catalog_version
        );
    }
    let target = catalog_cache_path(config_dir);
    let changed = fs::read(&target).ok().as_deref() != Some(bytes.as_ref());
    if changed {
        atomic_write(&target, &bytes)?;
    }
    let _ = catalog;
    Ok(changed)
}

#[cfg(not(windows))]
async fn refresh_catalog(config_dir: &Path) -> Result<bool> {
    let _ = config_dir;
    bail!("Developer-managed components are available on Windows packaged installations")
}

fn read_receipt(path: &Path) -> Option<Receipt> {
    read_json(path).ok()
}

pub(crate) fn active_receipt(config_dir: &Path, id: &str) -> Option<Receipt> {
    read_receipt(&active_receipt_path(config_dir, id))
}

fn version_receipt(config_dir: &Path, id: &str, version: &str) -> Option<Receipt> {
    read_receipt(&version_receipt_path(config_dir, id, version))
}

fn resource_exists(receipt: &Receipt) -> bool {
    receipt
        .resources
        .values()
        .all(|resource| Path::new(resource).is_file())
}

pub(crate) fn resource_record(
    config_dir: &Path,
    id: &str,
    version: Option<&str>,
    key: &str,
) -> Option<ResourceRecord> {
    let receipt = match version {
        Some(version) => version_receipt(config_dir, id, version)?,
        None => active_receipt(config_dir, id)?,
    };
    let path = PathBuf::from(receipt.resources.get(key)?);
    if !path.is_file() {
        return None;
    }
    Some(ResourceRecord {
        path,
        management: receipt.management,
        version: receipt.version,
        artifact_sha256: receipt.artifact_sha256,
        catalog_version: receipt.catalog_version,
    })
}

pub(crate) fn resource(
    config_dir: &Path,
    id: &str,
    version: Option<&str>,
    key: &str,
) -> Option<PathBuf> {
    resource_record(config_dir, id, version, key).map(|record| record.path)
}

fn read_selection(config_dir: &Path) -> Selection {
    read_json(&selection_path(config_dir)).unwrap_or_default()
}

fn selected(selection: &Selection, component: &CatalogComponent) -> bool {
    if component.class == ComponentClass::Core {
        return true;
    }
    selection
        .overrides
        .get(&component.id)
        .copied()
        .unwrap_or(matches!(
            component.class,
            ComponentClass::Core | ComponentClass::Baseline | ComponentClass::Recommended
        ))
}

fn component<'a>(catalog: &'a Catalog, id: &str) -> Result<&'a CatalogComponent> {
    catalog
        .components
        .iter()
        .find(|component| component.id == id)
        .with_context(|| format!("component {id:?} is not present in the signed catalog"))
}

fn provider_in_use(component: &CatalogComponent, active_providers: &BTreeSet<String>) -> bool {
    component
        .providers
        .iter()
        .any(|provider| active_providers.contains(provider))
}

fn system_executable(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    let extension = if cfg!(windows) && Path::new(name).extension().is_none() {
        ".exe"
    } else {
        ""
    };
    std::env::split_paths(&path)
        .map(|root| root.join(format!("{name}{extension}")))
        .find(|candidate| candidate.is_file())
}

fn parsed_probe_version(text: &str, prefix: &str) -> Option<Version> {
    let trimmed = text.trim();
    let value = if prefix.is_empty() {
        trimmed.split_whitespace().last()?
    } else {
        trimmed.strip_prefix(prefix)?.trim()
    };
    component_version(value).ok()
}

fn system_receipt(catalog_version: &str, component: &CatalogComponent) -> Result<Option<Receipt>> {
    let Some(probe) = &component.system_probe else {
        return Ok(None);
    };
    for command in &probe.commands {
        let Some(executable) = system_executable(command) else {
            continue;
        };
        let output = Command::new(&executable).args(&probe.args).output();
        let Ok(output) = output else {
            continue;
        };
        if !output.status.success() {
            continue;
        }
        let text = format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        let Some(version) = parsed_probe_version(&text, &probe.version_prefix) else {
            continue;
        };
        if version < component_version(&probe.min_version)?
            || version >= component_version(&probe.max_version_exclusive)?
        {
            continue;
        }
        return Ok(Some(Receipt {
            id: component.id.clone(),
            version: version.to_string(),
            management: "system".into(),
            catalog_version: catalog_version.into(),
            artifact_sha256: None,
            installed_at: now_millis(),
            resources: BTreeMap::from([(
                probe.resource.clone(),
                executable.to_string_lossy().into_owned(),
            )]),
            path_resources: component.path_resources.clone(),
        }));
    }
    Ok(None)
}

fn digest_hex(bytes: impl AsRef<[u8]>) -> String {
    bytes
        .as_ref()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn sha256_file(path: &Path) -> Result<String> {
    let mut file = fs::File::open(path)?;
    let mut digest = Sha256::new();
    let mut buffer = [0_u8; 128 * 1024];
    loop {
        let count = file.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        digest.update(&buffer[..count]);
    }
    Ok(digest_hex(digest.finalize()))
}

async fn download_artifact(
    config_dir: &Path,
    component: &CatalogComponent,
    asset: &ComponentAsset,
) -> Result<(PathBuf, bool)> {
    let expected = asset.sha256.to_ascii_lowercase();
    let cache = cache_path(config_dir, &expected);
    if cache.is_file() {
        if sha256_file(&cache)? == expected {
            return Ok((cache, false));
        }
        fs::remove_file(&cache)?;
    }

    validate_relative_resource(&asset.file)?;
    let offline = components_root(config_dir)
        .join("bundles")
        .join(&asset.file);
    let parent = cache.parent().context("component cache has no parent")?;
    fs::create_dir_all(parent)?;
    let partial = parent.join(format!(".{}.partial", uuid::Uuid::new_v4().simple()));
    let package_type = format!("component/{}", asset.archive);

    let reusable = crate::artifacts::find_named_exact(config_dir, &asset.file, &expected)
        .or_else(|| offline.is_file().then_some(offline.clone()));
    if let Some(source) = reusable {
        fs::copy(&source, &partial).with_context(|| {
            format!("cannot reuse local component artifact {}", source.display())
        })?;
        let actual = sha256_file(&partial)?;
        if actual != expected {
            let _ = fs::remove_file(&partial);
            bail!("component asset SHA-256 mismatch: expected {expected}, received {actual}");
        }
        crate::platform::replace_file(&partial, &cache)?;
        crate::artifacts::register_download(
            config_dir,
            &component.id,
            Some(&component.version),
            &cache,
            &expected,
            "local-reuse",
            &package_type,
        )?;
        return Ok((cache, false));
    }

    let mut downloaded = false;
    let mut network_error = None;
    if let Some(url) = asset.url.as_deref() {
        let url = validate_https_url(url, "component artifact")?;
        let attempt = async {
            let client = crate::network::client_builder(config_dir)?.build()?;
            let mut response = marketplace_response(config_dir, &client, url).await?;
            let mut file = fs::File::create(&partial)
                .with_context(|| format!("cannot create {}", partial.display()))?;
            while let Some(chunk) = response.chunk().await.map_err(|error| {
                anyhow::Error::new(crate::network::classify_http_error(config_dir, &error))
            })? {
                file.write_all(&chunk)?;
            }
            file.sync_all()?;
            Ok::<_, anyhow::Error>(())
        }
        .await;
        match attempt {
            Ok(()) => downloaded = true,
            Err(error) => {
                let _ = fs::remove_file(&partial);
                network_error = Some(error);
            }
        }
    }

    if !downloaded {
        if !offline.is_file() {
            if let Some(error) = network_error {
                return Err(error).context(
                    "component download failed and no verified offline fallback is available",
                );
            }
            bail!(
                "Component artifact is unavailable online and no offline fallback exists. Place {} in {} and retry installation.",
                asset.file,
                components_root(config_dir).join("bundles").display()
            );
        }
        fs::copy(&offline, &partial).context("cannot read offline component bundle")?;
    }

    let actual = sha256_file(&partial)?;
    if actual != expected {
        let _ = fs::remove_file(&partial);
        bail!("component asset SHA-256 mismatch: expected {expected}, received {actual}");
    }
    crate::platform::replace_file(&partial, &cache)?;
    let provenance = if downloaded {
        asset.url.as_deref().unwrap_or("network")
    } else {
        "offline-bundle"
    };
    crate::artifacts::register_download(
        config_dir,
        &component.id,
        Some(&component.version),
        &cache,
        &expected,
        provenance,
        &package_type,
    )?;
    Ok((cache, downloaded))
}

fn extract_tar_gz(archive: &Path, destination: &Path) -> Result<()> {
    fs::create_dir_all(destination)?;
    let file = fs::File::open(archive)?;
    let decoder = flate2::read::GzDecoder::new(file);
    let mut archive = tar::Archive::new(decoder);
    for entry in archive.entries()? {
        let mut entry = entry?;
        if !entry.unpack_in(destination)? {
            bail!("component archive contains a path outside its staging root");
        }
    }
    Ok(())
}

fn resolve_resources(root: &Path, asset: &ComponentAsset) -> Result<BTreeMap<String, String>> {
    let mut resources = BTreeMap::new();
    for (key, relative) in &asset.resources {
        validate_relative_resource(relative)?;
        let path = root.join(relative);
        if !path.is_file() {
            bail!(
                "installed component resource {key:?} is missing: {}",
                path.display()
            );
        }
        resources.insert(key.clone(), path.to_string_lossy().into_owned());
    }
    Ok(resources)
}

fn health_check(asset: &ComponentAsset, resources: &BTreeMap<String, String>) -> Result<()> {
    let Some(health) = &asset.health else {
        return Ok(());
    };
    let executable = resources
        .get(&health.resource)
        .context("component health resource is missing")?;
    let output = Command::new(executable)
        .args(&health.args)
        .output()
        .with_context(|| format!("cannot execute component health check {executable}"))?;
    if !output.status.success() {
        bail!("component health check failed for {executable}");
    }
    if !health.contains.is_empty() {
        let text = format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        if !text.contains(&health.contains) {
            bail!(
                "component health check output did not contain {:?}",
                health.contains
            );
        }
    }
    Ok(())
}

fn persist_receipt(config_dir: &Path, receipt: &Receipt) -> Result<()> {
    write_json(
        &version_receipt_path(config_dir, &receipt.id, &receipt.version),
        receipt,
    )?;
    write_json(&active_receipt_path(config_dir, &receipt.id), receipt)
}

fn install_remote_mcp(
    config_dir: &Path,
    catalog: &Catalog,
    item: &CatalogComponent,
    remote: &RemoteMcp,
) -> Result<()> {
    use crate::core::runtime_config::{
        RuntimeConfig, ServerConfig, ServerExecutionBinding, ServerLifecycle,
    };

    let mut config = RuntimeConfig::load_or_default(config_dir)?;
    let existing = config.servers.get(&remote.name).cloned();
    if existing
        .as_ref()
        .is_some_and(|server| server.lifecycle != ServerLifecycle::Release)
    {
        bail!(
            "marketplace MCP {:?} conflicts with an owner/unmanaged definition of the same name",
            remote.name
        );
    }
    let enabled = existing.as_ref().is_none_or(|server| server.enabled);
    let http_headers = existing
        .as_ref()
        .map(|server| server.http_headers.clone())
        .unwrap_or_default();
    let http_header_credentials = existing
        .as_ref()
        .map(|server| server.http_header_credentials.clone())
        .unwrap_or_default();
    let tools = existing
        .as_ref()
        .and_then(|server| server.tools.clone())
        .or_else(|| remote.tools.clone());
    config.servers.insert(
        remote.name.clone(),
        ServerConfig {
            enabled,
            lifecycle: ServerLifecycle::Release,
            provisioning: None,
            execution_binding: Some(ServerExecutionBinding::Remote),
            command: None,
            args: Vec::new(),
            env: BTreeMap::new(),
            url: Some(remote.url.clone()),
            http_headers,
            http_header_credentials,
            env_credentials: BTreeMap::new(),
            tools,
        },
    );
    config.save(config_dir)?;

    persist_receipt(
        config_dir,
        &Receipt {
            id: item.id.clone(),
            version: item.version.clone(),
            management: "developer".into(),
            catalog_version: catalog.catalog_version.clone(),
            artifact_sha256: None,
            installed_at: now_millis(),
            resources: BTreeMap::new(),
            path_resources: item.path_resources.clone(),
        },
    )
}

async fn install_component(
    config_dir: &Path,
    catalog: &Catalog,
    id: &str,
    visited: &mut BTreeSet<String>,
    downloaded: &mut usize,
    reused: &mut usize,
    activated: &mut Vec<String>,
) -> Result<()> {
    if !visited.insert(id.to_owned()) {
        return Ok(());
    }
    let item = component(catalog, id)?;
    if !compatible_with_core(item) {
        bail!(
            "component {} {} is incompatible with Developer core {}",
            item.name,
            item.version,
            env!("CARGO_PKG_VERSION")
        );
    }
    for dependency in &item.dependencies {
        Box::pin(install_component(
            config_dir, catalog, dependency, visited, downloaded, reused, activated,
        ))
        .await?;
    }

    if let Some(remote) = item.remote_mcp.as_ref() {
        let already_current =
            active_receipt(config_dir, id).is_some_and(|receipt| receipt.version == item.version);
        install_remote_mcp(config_dir, catalog, item, remote)?;
        if already_current {
            *reused += 1;
        } else {
            activated.push(id.to_owned());
        }
        return Ok(());
    }

    if let Some(receipt) = active_receipt(config_dir, id)
        && receipt.version == item.version
        && resource_exists(&receipt)
    {
        *reused += 1;
        return Ok(());
    }

    if let Some(receipt) = system_receipt(&catalog.catalog_version, item)? {
        persist_receipt(config_dir, &receipt)?;
        activated.push(id.to_owned());
        *reused += 1;
        return Ok(());
    }

    let asset = current_asset(item).with_context(|| {
        format!(
            "component {} has no Windows {} asset",
            item.name,
            architecture()
        )
    })?;
    let (archive, was_downloaded) = download_artifact(config_dir, item, asset).await?;
    if was_downloaded {
        *downloaded += 1;
    } else {
        *reused += 1;
    }

    let installed = components_root(config_dir)
        .join("installed")
        .join(&item.id)
        .join(&item.version);
    if installed.exists() {
        let resources = resolve_resources(&installed, asset)?;
        health_check(asset, &resources)?;
        let receipt = Receipt {
            id: item.id.clone(),
            version: item.version.clone(),
            management: "developer".into(),
            catalog_version: catalog.catalog_version.clone(),
            artifact_sha256: Some(asset.sha256.to_ascii_lowercase()),
            installed_at: now_millis(),
            resources,
            path_resources: item.path_resources.clone(),
        };
        persist_receipt(config_dir, &receipt)?;
        activated.push(id.to_owned());
        return Ok(());
    }

    let staging = components_root(config_dir).join("staging").join(format!(
        "{}-{}-{}",
        item.id,
        item.version,
        uuid::Uuid::new_v4().simple()
    ));
    if staging.exists() {
        fs::remove_dir_all(&staging)?;
    }
    extract_tar_gz(&archive, &staging)?;
    let staging_resources = resolve_resources(&staging, asset)?;
    health_check(asset, &staging_resources)?;

    let parent = installed
        .parent()
        .context("component install target has no parent")?;
    fs::create_dir_all(parent)?;
    fs::rename(&staging, &installed)
        .with_context(|| format!("cannot activate component {} {}", item.id, item.version))?;
    let resources = resolve_resources(&installed, asset)?;
    let receipt = Receipt {
        id: item.id.clone(),
        version: item.version.clone(),
        management: "developer".into(),
        catalog_version: catalog.catalog_version.clone(),
        artifact_sha256: Some(asset.sha256.to_ascii_lowercase()),
        installed_at: now_millis(),
        resources,
        path_resources: item.path_resources.clone(),
    };
    persist_receipt(config_dir, &receipt)?;
    activated.push(id.to_owned());
    Ok(())
}

fn component_source(component: &CatalogComponent) -> String {
    if let Some(asset) = current_asset(component)
        && let Some(url) = asset.url.as_deref()
    {
        return url.to_string();
    }
    if component.system_probe.is_some() {
        "Compatible system installation or verified offline fallback".into()
    } else {
        "Verified offline fallback".into()
    }
}

pub(crate) fn snapshot(config_dir: &Path, active_providers: &BTreeSet<String>) -> Result<Snapshot> {
    let catalog = match load_catalog(config_dir) {
        Ok(catalog) => catalog,
        Err(error) if !cfg!(windows) => {
            let _ = error;
            return Ok(Snapshot {
                kind: "component_snapshot".into(),
                supported: false,
                catalog_version: None,
                core_version: env!("CARGO_PKG_VERSION").into(),
                components: Vec::new(),
                update_count: 0,
                recommended_selected: 0,
            });
        }
        Err(error) => return Err(error),
    };
    let selection = read_selection(config_dir);
    let mut rows = Vec::new();
    for item in &catalog.components {
        let receipt = active_receipt(config_dir, &item.id)
            .filter(resource_exists)
            .or_else(|| {
                system_receipt(&catalog.catalog_version, item)
                    .ok()
                    .flatten()
            });
        let compatible = compatible_with_core(item)
            && (item.remote_mcp.is_some() || current_asset(item).is_some())
            || receipt
                .as_ref()
                .is_some_and(|receipt| receipt.management == "system");
        let installed_version = receipt.as_ref().map(|receipt| receipt.version.clone());
        let update_available = receipt.as_ref().is_some_and(|receipt| {
            receipt.management != "system" && item.version != receipt.version
        });
        let in_use = provider_in_use(item, active_providers);
        let status = if !compatible {
            "incompatible"
        } else if in_use {
            "in_use"
        } else if update_available {
            "update_available"
        } else if receipt
            .as_ref()
            .is_some_and(|receipt| receipt.management == "system")
        {
            "provided_by_system"
        } else if receipt.is_some() {
            "installed"
        } else {
            "not_installed"
        };
        rows.push(ComponentRow {
            id: item.id.clone(),
            name: item.name.clone(),
            description: item.description.clone(),
            class: item.class.clone(),
            publisher: item.publisher.clone(),
            upstream: item.upstream.clone(),
            providers: item.providers.clone(),
            status: status.into(),
            installed_version,
            available_version: item.version.clone(),
            management: receipt.as_ref().map(|receipt| receipt.management.clone()),
            source: component_source(item),
            update_available,
            compatible,
            selected: selected(&selection, item),
            in_use,
            dependencies: item.dependencies.clone(),
        });
    }
    rows.sort_by(|left, right| {
        let rank = |class: &ComponentClass| match class {
            ComponentClass::Core => 0,
            ComponentClass::Baseline => 1,
            ComponentClass::Recommended => 2,
            ComponentClass::Optional => 3,
        };
        rank(&left.class)
            .cmp(&rank(&right.class))
            .then_with(|| left.name.cmp(&right.name))
    });
    Ok(Snapshot {
        kind: "component_snapshot".into(),
        supported: true,
        catalog_version: Some(catalog.catalog_version),
        core_version: env!("CARGO_PKG_VERSION").into(),
        update_count: rows.iter().filter(|row| row.update_available).count(),
        recommended_selected: rows
            .iter()
            .filter(|row| row.class == ComponentClass::Recommended && row.selected)
            .count(),
        components: rows,
    })
}

pub(crate) fn required_ready(config_dir: &Path) -> bool {
    snapshot(config_dir, &BTreeSet::new())
        .map(|snapshot| {
            !snapshot.supported
                || snapshot
                    .components
                    .iter()
                    .filter(|item| item.class == ComponentClass::Core)
                    .all(|item| {
                        item.compatible
                            && matches!(
                                item.status.as_str(),
                                "installed" | "provided_by_system" | "in_use" | "update_available"
                            )
                    })
        })
        .unwrap_or(false)
}

pub(crate) async fn mutate(
    config_dir: &Path,
    request: MutationRequest,
    active_providers: &BTreeSet<String>,
) -> Result<MutationResult> {
    let mut changed: bool;
    let mut downloaded = 0;
    let mut reused = 0;
    let mut activated = Vec::new();

    if request.action == "refresh" {
        let changed = refresh_catalog(config_dir).await?;
        return Ok(MutationResult {
            kind: "component_mutation".into(),
            action: request.action,
            changed,
            downloaded,
            reused,
            activated,
        });
    }

    let catalog = load_catalog(config_dir)?;
    let mut selection = read_selection(config_dir);
    match request.action.as_str() {
        "select" | "deselect" => {
            let id = request.id.as_deref().context("component id is required")?;
            let item = component(&catalog, id)?;
            if item.class == ComponentClass::Core && request.action == "deselect" {
                bail!("core components cannot be deselected");
            }
            let value = request.action == "select";
            changed = selected(&selection, item) != value;
            selection.overrides.insert(id.to_owned(), value);
            if changed {
                write_json(&selection_path(config_dir), &selection)?;
            }
        }
        "install" => {
            let id = request.id.as_deref().context("component id is required")?;
            let before = active_receipt(config_dir, id).map(|receipt| receipt.version);
            install_component(
                config_dir,
                &catalog,
                id,
                &mut BTreeSet::new(),
                &mut downloaded,
                &mut reused,
                &mut activated,
            )
            .await?;
            let after = active_receipt(config_dir, id).map(|receipt| receipt.version);
            changed = before != after || !activated.is_empty();
        }
        "install-selected" => {
            for item in &catalog.components {
                if selected(&selection, item) {
                    install_component(
                        config_dir,
                        &catalog,
                        &item.id,
                        &mut BTreeSet::new(),
                        &mut downloaded,
                        &mut reused,
                        &mut activated,
                    )
                    .await?;
                }
            }
            changed = !activated.is_empty();
        }
        "install-baseline" => {
            for item in &catalog.components {
                if item.class == ComponentClass::Baseline {
                    install_component(
                        config_dir,
                        &catalog,
                        &item.id,
                        &mut BTreeSet::new(),
                        &mut downloaded,
                        &mut reused,
                        &mut activated,
                    )
                    .await?;
                }
            }
            changed = !activated.is_empty();
        }
        "update-all" => {
            for item in &catalog.components {
                let update = active_receipt(config_dir, &item.id).is_some_and(|receipt| {
                    receipt.management != "system" && receipt.version != item.version
                });
                if update {
                    install_component(
                        config_dir,
                        &catalog,
                        &item.id,
                        &mut BTreeSet::new(),
                        &mut downloaded,
                        &mut reused,
                        &mut activated,
                    )
                    .await?;
                }
            }
            changed = !activated.is_empty();
        }
        "repair" => {
            let id = request.id.as_deref().context("component id is required")?;
            let item = component(&catalog, id)?;
            if provider_in_use(item, active_providers) {
                bail!("component is in use by active work; close that work before repair");
            }
            if let Some(receipt) = active_receipt(config_dir, id)
                && receipt.management == "developer"
            {
                let installed = components_root(config_dir)
                    .join("installed")
                    .join(id)
                    .join(&receipt.version);
                let active = active_receipt_path(config_dir, id);
                if active.exists() {
                    fs::remove_file(active)?;
                }
                if installed.exists() {
                    fs::remove_dir_all(installed)?;
                }
            }
            install_component(
                config_dir,
                &catalog,
                id,
                &mut BTreeSet::new(),
                &mut downloaded,
                &mut reused,
                &mut activated,
            )
            .await?;
            changed = true;
        }
        "remove" => {
            let id = request.id.as_deref().context("component id is required")?;
            let item = component(&catalog, id)?;
            if matches!(item.class, ComponentClass::Core | ComponentClass::Baseline) {
                bail!("core and baseline components cannot be removed");
            }
            if provider_in_use(item, active_providers) {
                bail!("component is in use by active work; close that work before removal");
            }
            let active = active_receipt_path(config_dir, id);
            let installed = components_root(config_dir).join("installed").join(id);
            let receipts = components_root(config_dir).join("receipts").join(id);
            changed = active.exists() || installed.exists() || receipts.exists();
            if active.exists() {
                fs::remove_file(active)?;
            }
            if installed.exists() {
                fs::remove_dir_all(installed)?;
            }
            if receipts.exists() {
                fs::remove_dir_all(receipts)?;
            }
            if let Some(remote) = item.remote_mcp.as_ref() {
                use crate::core::runtime_config::{RuntimeConfig, ServerLifecycle};
                let mut runtime = RuntimeConfig::load_or_default(config_dir)?;
                if runtime
                    .servers
                    .get(&remote.name)
                    .is_some_and(|server| server.lifecycle == ServerLifecycle::Release)
                {
                    runtime.servers.remove(&remote.name);
                    runtime.save(config_dir)?;
                    changed = true;
                }
            }
        }
        other => bail!("unsupported component action {other:?}"),
    }

    Ok(MutationResult {
        kind: "component_mutation".into(),
        action: request.action,
        changed,
        downloaded,
        reused,
        activated,
    })
}

pub(crate) fn write_activation(
    config_dir: &Path,
    server: &str,
    resources: BTreeMap<String, PathBuf>,
) -> Result<String> {
    validate_id(server, "activation server")?;
    let activation = Activation {
        schema: 1,
        server: server.into(),
        resources: resources
            .into_iter()
            .map(|(key, value)| (key, value.to_string_lossy().into_owned()))
            .collect(),
    };
    let bytes = serde_json::to_vec(&activation)?;
    let digest = digest_hex(Sha256::digest(&bytes));
    let path = activation_path(config_dir, &digest);
    if !path.is_file() {
        write_json(&path, &activation)?;
    }
    Ok(digest)
}

pub(crate) fn read_activation(config_dir: &Path, digest: &str) -> Result<Activation> {
    if digest.len() != 64 || !digest.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        bail!("component activation digest is invalid");
    }
    let activation: Activation = read_json(&activation_path(config_dir, digest))?;
    let bytes = serde_json::to_vec(&activation)?;
    let actual = digest_hex(Sha256::digest(&bytes));
    if actual != digest.to_ascii_lowercase() {
        bail!("component activation receipt digest does not match its content");
    }
    for path in activation.resources.values() {
        if !Path::new(path).is_file() {
            bail!("component activation resource is missing: {path}");
        }
    }
    Ok(activation)
}

fn provider_component_id_from_catalog(catalog: &Catalog, provider: &str) -> Option<String> {
    if let Some(exact) = catalog
        .components
        .iter()
        .find(|component| component.id == provider)
    {
        return Some(exact.id.clone());
    }

    let release_owner = match provider {
        "chrome-devtools" => Some("browser"),
        "lsp" => Some("lsp-core"),
        _ => None,
    };
    if let Some(owner) = release_owner
        && let Some(component) = catalog.components.iter().find(|component| {
            component.id == owner
                && component
                    .providers
                    .iter()
                    .any(|candidate| candidate == provider)
        })
    {
        return Some(component.id.clone());
    }

    let mut candidates = catalog.components.iter().filter(|component| {
        component.class != ComponentClass::Baseline
            && component
                .providers
                .iter()
                .any(|candidate| candidate == provider)
    });
    let first = candidates.next()?;
    if candidates.next().is_some() {
        return None;
    }
    Some(first.id.clone())
}

pub(crate) fn provider_component_id(config_dir: &Path, provider: &str) -> Result<Option<String>> {
    let catalog = load_catalog(config_dir)?;
    Ok(provider_component_id_from_catalog(&catalog, provider))
}

pub(crate) fn augment_tool_environment(
    config_dir: &Path,
    environment: &mut BTreeMap<String, String>,
) -> Result<()> {
    let selection = read_selection(config_dir);
    let mut directories = Vec::<PathBuf>::new();
    let active_dir = components_root(config_dir).join("active");
    if active_dir.is_dir() {
        for entry in fs::read_dir(&active_dir)
            .with_context(|| format!("cannot read {}", active_dir.display()))?
        {
            let entry = entry?;
            if !entry.file_type()?.is_file() {
                continue;
            }
            let Some(receipt) = read_receipt(&entry.path()) else {
                continue;
            };
            if selection.overrides.get(&receipt.id) == Some(&false) {
                continue;
            }
            for key in &receipt.path_resources {
                let Some(resource) = receipt.resources.get(key) else {
                    continue;
                };
                let path = PathBuf::from(resource);
                if let Some(parent) = path.parent()
                    && !directories.iter().any(|existing| existing == parent)
                {
                    directories.push(parent.to_path_buf());
                }
            }
        }
    }
    let existing = environment
        .get("PATH")
        .cloned()
        .or_else(|| std::env::var("PATH").ok())
        .unwrap_or_default();
    directories.extend(std::env::split_paths(&existing));
    let joined = std::env::join_paths(directories)
        .map_err(|error| anyhow::anyhow!("cannot construct Developer component PATH: {error}"))?;
    environment.insert("PATH".into(), joined.to_string_lossy().into_owned());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ring::rand::SystemRandom;
    use ring::signature::{ECDSA_P256_SHA256_FIXED_SIGNING, EcdsaKeyPair, KeyPair};

    fn signed_catalog(catalog: &Catalog) -> (Vec<u8>, Vec<u8>) {
        let rng = SystemRandom::new();
        let pkcs8 = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, &rng).unwrap();
        let key = EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, pkcs8.as_ref(), &rng)
            .unwrap();
        let payload = serde_json::to_vec(catalog).unwrap();
        let signature = key.sign(&rng, &payload).unwrap();
        let envelope = SignedCatalog {
            schema: 1,
            algorithm: CATALOG_ALGORITHM.into(),
            payload: base64::engine::general_purpose::STANDARD.encode(&payload),
            signature: base64::engine::general_purpose::STANDARD.encode(signature.as_ref()),
        };
        (
            serde_json::to_vec(&envelope).unwrap(),
            key.public_key().as_ref().to_vec(),
        )
    }

    fn fixture_catalog(version: &str) -> Catalog {
        Catalog {
            schema: 1,
            catalog_version: "1.0.0".into(),
            core_min: "0.1.0".into(),
            core_max_exclusive: "99.0.0".into(),
            components: vec![
                CatalogComponent {
                    id: "node-runtime".into(),
                    name: "Node runtime".into(),
                    description: "Shared runtime".into(),
                    class: ComponentClass::Recommended,
                    version: version.into(),
                    publisher: "Developer".into(),
                    upstream: vec!["https://nodejs.org/dist/".into()],
                    dependencies: vec![],
                    providers: vec![],
                    core_min: "0.1.0".into(),
                    path_resources: vec![],
                    core_max_exclusive: "99.0.0".into(),
                    assets: vec![ComponentAsset {
                        os: "windows".into(),
                        arch: architecture().into(),
                        file: "node.tar.gz".into(),
                        url: Some("https://example.com/node.tar.gz".into()),
                        sha256: "0".repeat(64),
                        signature: Some("catalog:ecdsa-p256-sha256-p1363".into()),
                        archive: "tar.gz".into(),
                        resources: BTreeMap::from([("node".into(), "node.exe".into())]),
                        health: None,
                    }],
                    remote_mcp: None,
                    system_probe: None,
                },
                CatalogComponent {
                    id: "gitnexus".into(),
                    name: "GitNexus".into(),
                    description: "Repository graph".into(),
                    class: ComponentClass::Optional,
                    version: version.into(),
                    publisher: "Developer".into(),
                    upstream: vec!["https://registry.npmjs.org/gitnexus".into()],
                    dependencies: vec!["node-runtime".into()],
                    providers: vec!["gitnexus".into()],
                    core_min: "0.1.0".into(),
                    path_resources: vec![],
                    core_max_exclusive: "99.0.0".into(),
                    assets: vec![],
                    remote_mcp: Some(RemoteMcp {
                        name: "gitnexus-remote".into(),
                        url: "https://example.com/mcp".into(),
                        tools: None,
                    }),
                    system_probe: None,
                },
            ],
        }
    }

    #[test]
    fn provider_component_owner_ignores_shared_runtime_provider_advertising() {
        let mut exact = fixture_catalog("1.0.0");
        exact.components[0].providers = vec!["gitnexus".into()];
        assert_eq!(
            provider_component_id_from_catalog(&exact, "gitnexus").as_deref(),
            Some("gitnexus"),
            "an exact component id owns its release MCP even when a shared runtime advertises the provider"
        );

        let mut lsp = fixture_catalog("1.0.0");
        lsp.components[0].providers = vec!["lsp".into()];
        lsp.components[1].id = "lsp-core".into();
        lsp.components[1].providers = vec!["lsp".into()];
        assert_eq!(
            provider_component_id_from_catalog(&lsp, "lsp").as_deref(),
            Some("lsp-core"),
            "LSP repair targets the broker component, not node-runtime"
        );

        let mut browser = fixture_catalog("1.0.0");
        browser.components[0].providers = vec!["chrome-devtools".into()];
        browser.components[1].id = "browser".into();
        browser.components[1].providers = vec!["chrome-devtools".into()];
        assert_eq!(
            provider_component_id_from_catalog(&browser, "chrome-devtools").as_deref(),
            Some("browser"),
            "Browser repair targets the Browser component, not node-runtime"
        );
    }

    #[test]
    fn signed_catalog_rejects_tampering_and_keeps_recommended_selection_deselectable() {
        let root = std::env::temp_dir().join(format!(
            "developer-components-{}",
            uuid::Uuid::new_v4().simple()
        ));
        fs::create_dir_all(&root).unwrap();
        let catalog = fixture_catalog("1.0.0");
        let (bytes, public_key) = signed_catalog(&catalog);
        let verified = verify_catalog_bytes(&bytes, &public_key).unwrap();
        assert_eq!(verified.catalog_version, "1.0.0");

        let mut tampered: SignedCatalog = serde_json::from_slice(&bytes).unwrap();
        let mut payload = base64::engine::general_purpose::STANDARD
            .decode(&tampered.payload)
            .unwrap();
        payload.push(b' ');
        tampered.payload = base64::engine::general_purpose::STANDARD.encode(payload);
        assert!(
            verify_catalog_bytes(&serde_json::to_vec(&tampered).unwrap(), &public_key).is_err()
        );

        let mut selection = Selection::default();
        let recommended = &catalog.components[0];
        assert!(selected(&selection, recommended));
        selection.overrides.insert(recommended.id.clone(), false);
        assert!(!selected(&selection, recommended));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn signed_catalog_keeps_local_bundle_names_and_requires_safe_https_sources() {
        let mut catalog = fixture_catalog("1.0.0");
        validate_catalog(&catalog).unwrap();
        for file in [
            "https://example.com/tool.tar.gz",
            "../tool.tar.gz",
            "C:\\tool.tar.gz",
        ] {
            let mut invalid = catalog.clone();
            invalid.components[0].assets[0].file = file.into();
            assert!(validate_catalog(&invalid).is_err(), "accepted {file}");
        }
        for url in [
            "http://example.com/tool.tar.gz",
            "https://user:secret@example.com/tool.tar.gz",
            "https://example.com/tool.tar.gz#fragment",
        ] {
            let mut invalid = catalog.clone();
            invalid.components[0].assets[0].url = Some(url.into());
            assert!(validate_catalog(&invalid).is_err(), "accepted {url}");
        }
        catalog.components[0].assets[0].url = Some("https://example.com/tool.tar.gz".into());
        validate_catalog(&catalog).unwrap();
    }

    #[test]
    fn required_components_cannot_be_opted_out_by_legacy_selection() {
        let mut core = fixture_catalog("1.0.0").components.remove(0);
        core.class = ComponentClass::Core;
        let mut selection = Selection::default();
        selection.overrides.insert(core.id.clone(), false);
        assert!(selected(&selection, &core));
        core.class = ComponentClass::Recommended;
        assert!(!selected(&selection, &core));
    }

    #[test]
    fn remote_marketplace_component_registers_release_owned_http_mcp() {
        let root = std::env::temp_dir().join(format!(
            "developer-remote-component-{}",
            uuid::Uuid::new_v4().simple()
        ));
        fs::create_dir_all(&root).unwrap();
        let catalog = fixture_catalog("1.0.0");
        let item = &catalog.components[1];
        let remote = item.remote_mcp.as_ref().unwrap();

        install_remote_mcp(&root, &catalog, item, remote).unwrap();
        let runtime = crate::core::runtime_config::RuntimeConfig::load(&root).unwrap();
        let server = &runtime.servers[&remote.name];
        assert_eq!(
            server.lifecycle,
            crate::core::runtime_config::ServerLifecycle::Release
        );
        assert_eq!(
            server.execution_binding,
            Some(crate::core::runtime_config::ServerExecutionBinding::Remote)
        );
        assert_eq!(server.url.as_deref(), Some("https://example.com/mcp"));
        assert!(server.command.is_none());
        assert_eq!(
            active_receipt(&root, &item.id).unwrap().version,
            item.version
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn activation_digest_freezes_exact_dependency_paths_across_updates() {
        let root = std::env::temp_dir().join(format!(
            "developer-activation-{}",
            uuid::Uuid::new_v4().simple()
        ));
        fs::create_dir_all(&root).unwrap();
        let old = root.join("node-1.exe");
        let new = root.join("node-2.exe");
        fs::write(&old, b"old").unwrap();
        fs::write(&new, b"new").unwrap();

        let first = write_activation(
            &root,
            "gitnexus",
            BTreeMap::from([("node".into(), old.clone())]),
        )
        .unwrap();
        let second = write_activation(
            &root,
            "gitnexus",
            BTreeMap::from([("node".into(), new.clone())]),
        )
        .unwrap();
        assert_ne!(first, second);
        assert_eq!(
            read_activation(&root, &first).unwrap().resources["node"],
            old.to_string_lossy()
        );
        assert_eq!(
            read_activation(&root, &second).unwrap().resources["node"],
            new.to_string_lossy()
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn cache_identity_reuse_is_exact_sha_not_latest() {
        let root =
            std::env::temp_dir().join(format!("developer-cache-{}", uuid::Uuid::new_v4().simple()));
        fs::create_dir_all(&root).unwrap();
        let bytes = b"exact component bytes";
        let sha = digest_hex(Sha256::digest(bytes));
        let cache = cache_path(&root, &sha);
        fs::create_dir_all(cache.parent().unwrap()).unwrap();
        fs::write(&cache, bytes).unwrap();
        assert_eq!(sha256_file(&cache).unwrap(), sha);
        assert_ne!(sha256_file(&cache).unwrap(), "f".repeat(64));
        fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    async fn offline_fallback_is_verified_and_exact_cache_is_reused() {
        let root = std::env::temp_dir().join(format!(
            "developer-offline-{}",
            uuid::Uuid::new_v4().simple()
        ));
        let bundles = components_root(&root).join("bundles");
        fs::create_dir_all(&bundles).unwrap();
        let bytes = b"verified offline component";
        let catalog = fixture_catalog("1.0.0");
        let component = &catalog.components[0];
        let asset = ComponentAsset {
            os: "windows".into(),
            arch: architecture().into(),
            file: "tool.tar.gz".into(),
            url: None,
            sha256: digest_hex(Sha256::digest(bytes)),
            signature: Some("catalog:ecdsa-p256-sha256-p1363".into()),
            archive: "tar.gz".into(),
            resources: BTreeMap::new(),
            health: None,
        };
        assert!(
            download_artifact(&root, component, &asset)
                .await
                .unwrap_err()
                .to_string()
                .contains("no offline fallback exists")
        );
        fs::write(bundles.join(&asset.file), b"tampered").unwrap();
        assert!(
            download_artifact(&root, component, &asset)
                .await
                .unwrap_err()
                .to_string()
                .contains("SHA-256 mismatch")
        );
        fs::write(bundles.join(&asset.file), bytes).unwrap();
        let (first, network) = download_artifact(&root, component, &asset).await.unwrap();
        assert!(!network);
        fs::remove_file(bundles.join(&asset.file)).unwrap();
        let (second, network) = download_artifact(&root, component, &asset).await.unwrap();
        assert!(!network);
        assert_eq!(first, second);
        assert_eq!(sha256_file(&second).unwrap(), asset.sha256);
        fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    async fn selected_artifact_root_is_reused_before_network() {
        let root = std::env::temp_dir().join(format!(
            "developer-artifact-first-{}",
            uuid::Uuid::new_v4().simple()
        ));
        let media = root.join("media");
        let components = media.join("components");
        fs::create_dir_all(&components).unwrap();
        let bytes = b"artifact-first component";
        let digest = digest_hex(Sha256::digest(bytes));
        let file = components.join("tool.tar.gz");
        fs::write(&file, bytes).unwrap();

        crate::artifacts::manage(
            &root,
            &serde_json::json!({"action":"index-root","root":media})
                .as_object()
                .unwrap()
                .clone(),
        )
        .unwrap();

        let catalog = fixture_catalog("1.0.0");
        let component = &catalog.components[0];
        let asset = ComponentAsset {
            os: "windows".into(),
            arch: architecture().into(),
            file: "tool.tar.gz".into(),
            url: Some("https://127.0.0.1:1/never-opened".into()),
            sha256: digest,
            signature: Some("catalog:ecdsa-p256-sha256-p1363".into()),
            archive: "tar.gz".into(),
            resources: BTreeMap::new(),
            health: None,
        };

        let (path, downloaded) = download_artifact(&root, component, &asset).await.unwrap();
        assert!(!downloaded);
        assert_eq!(sha256_file(&path).unwrap(), asset.sha256);
        fs::remove_dir_all(root).unwrap();
    }

    fn cached_tool_component(root: &Path, version: &str, content: &[u8]) -> Catalog {
        let source = root.join(format!("source-{version}"));
        fs::create_dir_all(&source).unwrap();
        fs::write(source.join("tool.exe"), content).unwrap();
        let archive = root.join(format!("{version}.tar.gz"));
        let file = fs::File::create(&archive).unwrap();
        let encoder = flate2::write::GzEncoder::new(file, flate2::Compression::default());
        let mut archive_builder = tar::Builder::new(encoder);
        archive_builder.append_dir_all(".", &source).unwrap();
        let encoder = archive_builder.into_inner().unwrap();
        encoder.finish().unwrap();
        let sha = sha256_file(&archive).unwrap();
        let cache = cache_path(root, &sha);
        fs::create_dir_all(cache.parent().unwrap()).unwrap();
        fs::copy(&archive, &cache).unwrap();

        Catalog {
            schema: 1,
            catalog_version: version.into(),
            core_min: "0.1.0".into(),
            core_max_exclusive: "99.0.0".into(),
            components: vec![CatalogComponent {
                id: "fixture-tool".into(),
                name: "Fixture tool".into(),
                description: "Side-by-side activation fixture".into(),
                class: ComponentClass::Optional,
                version: version.into(),
                publisher: "Developer".into(),
                upstream: vec!["https://example.com/fixture".into()],
                dependencies: Vec::new(),
                providers: vec!["fixture".into()],
                core_min: "0.1.0".into(),
                path_resources: vec![],
                core_max_exclusive: "99.0.0".into(),
                assets: vec![ComponentAsset {
                    os: "windows".into(),
                    arch: architecture().into(),
                    file: "fixture.tar.gz".into(),
                    url: None,
                    sha256: sha,
                    signature: Some("catalog:ecdsa-p256-sha256-p1363".into()),
                    archive: "tar.gz".into(),
                    resources: BTreeMap::from([("exe".into(), "tool.exe".into())]),
                    health: None,
                }],
                remote_mcp: None,
                system_probe: None,
            }],
        }
    }

    #[tokio::test]
    async fn update_stages_side_by_side_and_old_activation_keeps_old_bytes() {
        let root = std::env::temp_dir().join(format!(
            "developer-side-by-side-{}",
            uuid::Uuid::new_v4().simple()
        ));
        fs::create_dir_all(&root).unwrap();

        let first_catalog = cached_tool_component(&root, "1.0.0", b"version-one");
        let mut downloaded = 0;
        let mut reused = 0;
        let mut activated = Vec::new();
        install_component(
            &root,
            &first_catalog,
            "fixture-tool",
            &mut BTreeSet::new(),
            &mut downloaded,
            &mut reused,
            &mut activated,
        )
        .await
        .unwrap();
        let first_path = resource(&root, "fixture-tool", None, "exe").unwrap();
        let first_activation = write_activation(
            &root,
            "fixture",
            BTreeMap::from([("exe".into(), first_path.clone())]),
        )
        .unwrap();

        let second_catalog = cached_tool_component(&root, "1.1.0", b"version-two");
        install_component(
            &root,
            &second_catalog,
            "fixture-tool",
            &mut BTreeSet::new(),
            &mut downloaded,
            &mut reused,
            &mut activated,
        )
        .await
        .unwrap();
        let second_path = resource(&root, "fixture-tool", None, "exe").unwrap();
        let second_activation = write_activation(
            &root,
            "fixture",
            BTreeMap::from([("exe".into(), second_path.clone())]),
        )
        .unwrap();

        assert_ne!(first_path, second_path);
        assert_ne!(first_activation, second_activation);
        assert_eq!(fs::read(&first_path).unwrap(), b"version-one");
        assert_eq!(fs::read(&second_path).unwrap(), b"version-two");
        assert_eq!(
            read_activation(&root, &first_activation).unwrap().resources["exe"],
            first_path.to_string_lossy()
        );
        assert_eq!(
            read_activation(&root, &second_activation)
                .unwrap()
                .resources["exe"],
            second_path.to_string_lossy()
        );
        fs::remove_dir_all(root).unwrap();
    }
}
