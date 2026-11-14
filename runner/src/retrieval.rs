//! Relevance only. Native identities, permissions and canonical corpora remain elsewhere.
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
    sync::OnceLock,
    time::{SystemTime, UNIX_EPOCH},
};
use tokio::sync::Mutex;

pub const MODEL: &str = "@cf/qwen/qwen3-embedding-0.6b";
const DIMENSIONS: usize = 1024; // Selected provider contract, qualified Phase1 geometry.
const RUNNER_MEMORY_VECTOR_INDEX_PREFIX: &str = "developer-rm-";
const FILE: &str = "workers-ai.json";
const USAGE_FILE: &str = "workers-ai-usage.json";
// Cloudflare REST Text Embeddings accepts up to 100 items per request, while
// the selected Qwen model has bounded input context. Partition transport by
// both item count and conservative UTF-8 text bytes; this never caps, drops or
// truncates the corpus. A single larger document is sent alone.
const PROVIDER_BATCH_MAX: usize = 100;
const PROVIDER_BATCH_TEXT_BYTES: usize = 8 * 1024;

// Deliberately no Debug: these values belong only in authenticated owner settings.
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Account {
    pub account_id: String,
    pub api_token: String,
}
impl Account {
    fn complete(&self) -> bool {
        !self.account_id.is_empty() && !self.api_token.is_empty()
    }
    fn validate(&self) -> Result<()> {
        if !self.account_id.is_empty()
            && (self.account_id.len() != 32
                || !self.account_id.bytes().all(|c| c.is_ascii_hexdigit()))
        {
            bail!("Workers AI Account ID must be a Cloudflare account identifier");
        }
        if self.api_token.chars().any(char::is_control) {
            bail!("Invalid Workers AI token");
        }
        Ok(())
    }
}
#[derive(Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum State {
    #[default]
    Draft,
    ActivePrimaryOnly,
    ActiveWithBackup,
}
fn deserialize_backups<'de, D>(deserializer: D) -> std::result::Result<Vec<Account>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let value = Option::<Value>::deserialize(deserializer)?;
    match value {
        None | Some(Value::Null) => Ok(Vec::new()),
        Some(Value::Array(values)) => values
            .into_iter()
            .map(|value| serde_json::from_value(value).map_err(serde::de::Error::custom))
            .collect(),
        Some(value) => serde_json::from_value(value)
            .map(|account| vec![account])
            .map_err(serde::de::Error::custom),
    }
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    pub primary: Account,
    #[serde(default, alias = "backup", deserialize_with = "deserialize_backups")]
    pub backups: Vec<Account>,
    pub state: State,
}
impl Settings {
    pub fn validate(&self) -> Result<()> {
        self.primary.validate()?;
        let mut seen = std::collections::BTreeSet::new();
        if !self.primary.account_id.is_empty() {
            seen.insert(self.primary.account_id.to_ascii_lowercase());
        }
        for backup in &self.backups {
            backup.validate()?;
            if !backup.account_id.is_empty() && !seen.insert(backup.account_id.to_ascii_lowercase())
            {
                bail!("Workers AI primary and backup accounts must be distinct");
            }
        }
        if self.state != State::Draft && !self.primary.complete() {
            bail!("Complete primary account/token required");
        }
        if self.state == State::ActiveWithBackup
            && (self.backups.is_empty() || self.backups.iter().any(|backup| !backup.complete()))
        {
            bail!("Every Workers AI backup requires a complete distinct account/token");
        }
        Ok(())
    }
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub(crate) struct ObservedProviderUsage {
    pub account_id: String,
    pub requests: u64,
    pub items: u64,
    pub metered_requests: u64,
    pub prompt_tokens: u64,
    pub neurons: f64,
    pub unmetered_requests: u64,
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub(crate) struct ObservedUsage {
    pub monitoring_started_unix_ms: u64,
    pub day_utc: u64,
    pub primary: ObservedProviderUsage,
    pub backup: ObservedProviderUsage,
}

#[derive(Clone, Copy)]
struct ProviderUsage {
    prompt_tokens: u64,
    neurons: f64,
}

static USAGE_LOCK: OnceLock<Mutex<()>> = OnceLock::new();

fn now_usage_clock() -> (u64, u64) {
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64;
    (millis, millis / 86_400_000)
}

fn normalize_usage_day(mut usage: ObservedUsage) -> ObservedUsage {
    let (now_ms, day) = now_usage_clock();
    if usage.monitoring_started_unix_ms == 0 {
        usage.monitoring_started_unix_ms = now_ms;
    }
    if usage.day_utc != day {
        usage.day_utc = day;
        usage.primary = ObservedProviderUsage::default();
        usage.backup = ObservedProviderUsage::default();
    }
    usage
}

pub(crate) fn observed_usage(config: &Path) -> ObservedUsage {
    let usage = fs::read(config.join(USAGE_FILE))
        .ok()
        .and_then(|bytes| serde_json::from_slice::<ObservedUsage>(&bytes).ok())
        .unwrap_or_default();
    normalize_usage_day(usage)
}

fn provider_usage(result: &Value) -> Option<ProviderUsage> {
    let usage = result.get("usage")?;
    let prompt_tokens = usage.get("prompt_tokens")?.as_u64()?;
    let neurons = usage.get("neurons")?.as_f64()?;
    if !neurons.is_finite() || neurons < 0.0 {
        return None;
    }
    Some(ProviderUsage {
        prompt_tokens,
        neurons,
    })
}

async fn record_usage(
    config: &Path,
    role: &'static str,
    account: &Account,
    items: usize,
    metering: Option<ProviderUsage>,
) -> Result<()> {
    let _guard = USAGE_LOCK.get_or_init(Default::default).lock().await;
    let mut usage = observed_usage(config);
    let target = if role == "backup" {
        &mut usage.backup
    } else {
        &mut usage.primary
    };
    if !target.account_id.eq_ignore_ascii_case(&account.account_id) {
        *target = ObservedProviderUsage {
            account_id: account.account_id.clone(),
            ..ObservedProviderUsage::default()
        };
    }
    target.requests = target.requests.saturating_add(1);
    target.items = target.items.saturating_add(items as u64);
    match metering {
        Some(metering) => {
            target.metered_requests = target.metered_requests.saturating_add(1);
            target.prompt_tokens = target.prompt_tokens.saturating_add(metering.prompt_tokens);
            target.neurons += metering.neurons;
        }
        None => target.unmetered_requests = target.unmetered_requests.saturating_add(1),
    }

    fs::create_dir_all(config)?;
    use std::io::Write;
    #[cfg(unix)]
    use std::os::unix::fs::OpenOptionsExt;
    let temporary = config.join(format!(".workers-ai-usage-{}.tmp", uuid::Uuid::new_v4()));
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    options.mode(0o600);
    let mut file = options.open(&temporary)?;
    file.write_all(&serde_json::to_vec_pretty(&usage)?)?;
    file.sync_all()?;
    drop(file);
    #[cfg(windows)]
    crate::platform::replace_file(&temporary, &config.join(USAGE_FILE))?;
    #[cfg(not(windows))]
    fs::rename(&temporary, config.join(USAGE_FILE))?;
    #[cfg(unix)]
    fs::File::open(config)?.sync_all()?;
    Ok(())
}

pub const PRIMARY_CREDENTIAL: &str = crate::core::CLOUDFLARE_CREDENTIAL_ID;
pub const BACKUP_CREDENTIAL: &str = "workers_ai.backup";
pub const BACKUP_CREDENTIAL_PREFIX: &str = "workers_ai.backup.";
const LEGACY_PRIMARY_CREDENTIAL: &str = "workers_ai.primary";

pub fn backup_credential_id(index: usize) -> String {
    if index == 0 {
        BACKUP_CREDENTIAL.into()
    } else {
        format!("{BACKUP_CREDENTIAL_PREFIX}{}", index + 1)
    }
}

fn migrate_primary_credential(config: &Path) -> Result<()> {
    if !crate::vault::contains(config, PRIMARY_CREDENTIAL)?
        && crate::vault::contains(config, LEGACY_PRIMARY_CREDENTIAL)?
    {
        let token = crate::vault::read(config, LEGACY_PRIMARY_CREDENTIAL)?;
        crate::vault::set_owner_value(
            config,
            PRIMARY_CREDENTIAL,
            "cloudflare",
            "Cloudflare main API token",
            token.as_bytes(),
        )?;
    }
    Ok(())
}

/// Upgrade legacy literal tokens without provider calls or token rotation.
/// Conflicts are retained for explicit owner resolution; the source is never overwritten first.
pub fn migrate_credentials(config: &Path) -> Result<()> {
    migrate_primary_credential(config)?;
    let path = config.join(FILE);
    let bytes = match fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(_) => bail!("Workers AI settings unavailable"),
    };
    let value: Value = serde_json::from_slice(&bytes).context("Invalid Workers AI settings")?;
    if matches!(value.get("schema"), Some(schema) if schema == &json!(2) || schema == &json!(3)) {
        return Ok(());
    }
    let settings: Settings =
        serde_json::from_value(value).context("Invalid legacy Workers AI settings")?;
    settings.validate()?;
    check_credential_import(config, &settings)?;
    persist_settings(config, &settings)
}

pub fn check_credential_import(config: &Path, settings: &Settings) -> Result<()> {
    if config.join(FILE).exists() {
        let current = load(config)?;
        let current_backups = current
            .backups
            .iter()
            .map(|account| &account.account_id)
            .collect::<Vec<_>>();
        let incoming_backups = settings
            .backups
            .iter()
            .map(|account| &account.account_id)
            .collect::<Vec<_>>();
        if (!current.primary.account_id.is_empty() || !current.backups.is_empty())
            && (current.primary.account_id != settings.primary.account_id
                || current_backups != incoming_backups
                || current.state != settings.state)
        {
            bail!(
                "Legacy Workers AI account order or activation metadata conflicts with existing settings"
            );
        }
    }
    if !settings.primary.api_token.is_empty()
        && crate::vault::contains(config, PRIMARY_CREDENTIAL)?
        && crate::vault::read(config, PRIMARY_CREDENTIAL)? != settings.primary.api_token
    {
        bail!(
            "Legacy Workers AI credential conflicts with the protected Vault; resolve it explicitly"
        );
    }
    for (index, account) in settings.backups.iter().enumerate() {
        let id = backup_credential_id(index);
        if !account.api_token.is_empty()
            && crate::vault::contains(config, &id)?
            && crate::vault::read(config, &id)? != account.api_token
        {
            bail!(
                "Legacy Workers AI credential conflicts with the protected Vault; resolve it explicitly"
            );
        }
    }
    Ok(())
}

pub fn import_settings(config: &Path, settings: &Settings) -> Result<()> {
    check_credential_import(config, settings)?;
    persist_settings(config, settings)
}

pub fn sync_legacy_accounts_exact(target: &Path, source: &Path) -> Result<bool> {
    if target == source {
        return Ok(false);
    }

    let legacy = load(source)?;
    if legacy.primary.account_id.is_empty() && legacy.backups.is_empty() {
        return Ok(false);
    }
    legacy.validate()?;

    let current = load(target)?;
    let desired_backup_ids = (0..legacy.backups.len())
        .map(backup_credential_id)
        .collect::<BTreeSet<_>>();
    let extra_backup_credentials = crate::vault::list(target)?.iter().any(|entry| {
        (entry.id == BACKUP_CREDENTIAL || entry.id.starts_with(BACKUP_CREDENTIAL_PREFIX))
            && !desired_backup_ids.contains(&entry.id)
    });
    let same_primary = current.primary.account_id == legacy.primary.account_id
        && current.primary.api_token == legacy.primary.api_token;
    let same_backups = current.backups.len() == legacy.backups.len()
        && current
            .backups
            .iter()
            .zip(legacy.backups.iter())
            .all(|(left, right)| {
                left.account_id == right.account_id && left.api_token == right.api_token
            });
    let changed =
        !same_primary || !same_backups || current.state != legacy.state || extra_backup_credentials;
    if !changed {
        return Ok(false);
    }

    persist_settings(target, &legacy)?;
    Ok(true)
}

pub fn import_legacy_accounts(
    target: &Path,
    source: &Path,
    preferred_primary_account_id: Option<&str>,
) -> Result<bool> {
    if target == source {
        return Ok(false);
    }

    let legacy = load(source)?;
    if legacy.primary.account_id.is_empty() && legacy.backups.is_empty() {
        return Ok(false);
    }

    let mut current = load(target)?;
    let before_primary = current.primary.account_id.clone();
    let before_backups = current
        .backups
        .iter()
        .map(|account| account.account_id.clone())
        .collect::<Vec<_>>();
    let before_state = current.state.clone();
    let was_active = before_state != State::Draft || legacy.state != State::Draft;

    let legacy_accounts = std::iter::once(&legacy.primary)
        .chain(legacy.backups.iter())
        .filter(|account| account.complete())
        .cloned()
        .collect::<Vec<_>>();

    if current.primary.account_id.is_empty() {
        if let Some(account_id) = preferred_primary_account_id
            .map(str::trim)
            .filter(|value| !value.is_empty())
        {
            let api_token = if crate::vault::contains(target, PRIMARY_CREDENTIAL)? {
                crate::vault::read(target, PRIMARY_CREDENTIAL)?
            } else {
                legacy_accounts
                    .iter()
                    .find(|account| account.account_id.eq_ignore_ascii_case(account_id))
                    .map(|account| account.api_token.clone())
                    .unwrap_or_default()
            };
            current.primary = Account {
                account_id: account_id.to_string(),
                api_token,
            };
        } else if legacy.primary.complete() {
            current.primary = legacy.primary.clone();
        }
    }

    if current.primary.api_token.is_empty() && crate::vault::contains(target, PRIMARY_CREDENTIAL)? {
        current.primary.api_token = crate::vault::read(target, PRIMARY_CREDENTIAL)?;
    }
    if current.primary.api_token.is_empty()
        && let Some(legacy_match) = legacy_accounts.iter().find(|account| {
            account
                .account_id
                .eq_ignore_ascii_case(&current.primary.account_id)
        })
    {
        current.primary.api_token = legacy_match.api_token.clone();
    }

    for existing in &mut current.backups {
        if existing.api_token.is_empty()
            && let Some(legacy_match) = legacy_accounts.iter().find(|account| {
                account
                    .account_id
                    .eq_ignore_ascii_case(&existing.account_id)
            })
        {
            existing.api_token = legacy_match.api_token.clone();
        }
    }

    for account in legacy_accounts {
        if account
            .account_id
            .eq_ignore_ascii_case(&current.primary.account_id)
            || current.backups.iter().any(|existing| {
                existing
                    .account_id
                    .eq_ignore_ascii_case(&account.account_id)
            })
        {
            continue;
        }
        current.backups.push(account);
    }

    current.state = if !was_active
        || !current.primary.complete()
        || current.backups.iter().any(|account| !account.complete())
    {
        State::Draft
    } else if current.backups.is_empty() {
        State::ActivePrimaryOnly
    } else {
        State::ActiveWithBackup
    };
    current.validate()?;
    let mut missing_backup_credential = false;
    for (index, account) in current.backups.iter().enumerate() {
        if !account.api_token.is_empty()
            && !crate::vault::contains(target, &backup_credential_id(index))?
        {
            missing_backup_credential = true;
            break;
        }
    }

    let changed = before_primary != current.primary.account_id
        || before_backups
            != current
                .backups
                .iter()
                .map(|account| account.account_id.clone())
                .collect::<Vec<_>>()
        || before_state != current.state
        || (!current.primary.account_id.is_empty()
            && !crate::vault::contains(target, PRIMARY_CREDENTIAL)?)
        || missing_backup_credential;
    if !changed {
        return Ok(false);
    }

    persist_settings(target, &current)?;
    Ok(true)
}

fn persist_settings(config: &Path, settings: &Settings) -> Result<()> {
    fs::create_dir_all(config)?;
    if !settings.primary.api_token.is_empty()
        && (!crate::vault::contains(config, PRIMARY_CREDENTIAL)?
            || crate::vault::read(config, PRIMARY_CREDENTIAL)? != settings.primary.api_token)
    {
        crate::vault::set_owner_value(
            config,
            PRIMARY_CREDENTIAL,
            "cloudflare",
            "Cloudflare main API token",
            settings.primary.api_token.as_bytes(),
        )?;
    }
    for (index, account) in settings.backups.iter().enumerate() {
        let id = backup_credential_id(index);
        if !account.api_token.is_empty()
            && (!crate::vault::contains(config, &id)?
                || crate::vault::read(config, &id)? != account.api_token)
        {
            crate::vault::set_owner_value(
                config,
                &id,
                "cloudflare",
                &format!("Workers AI backup token {}", index + 1),
                account.api_token.as_bytes(),
            )?;
        }
    }
    let metadata =
        |account: &Account, id: &str| json!({"account_id":account.account_id,"credential_id":id});
    let backups = settings
        .backups
        .iter()
        .enumerate()
        .map(|(index, account)| metadata(account, &backup_credential_id(index)))
        .collect::<Vec<_>>();
    let stored = json!({"schema":3,"primary":metadata(&settings.primary,PRIMARY_CREDENTIAL),
        "backups":backups,"state":settings.state});
    let temporary = config.join(format!(".workers-ai-{}.tmp", uuid::Uuid::new_v4()));
    use std::io::Write;
    #[cfg(unix)]
    use std::os::unix::fs::OpenOptionsExt;
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    options.mode(0o600);
    let mut file = options.open(&temporary)?;
    file.write_all(&serde_json::to_vec_pretty(&stored)?)?;
    file.sync_all()?;
    #[cfg(windows)]
    crate::platform::replace_file(&temporary, &config.join(FILE))?;
    #[cfg(not(windows))]
    fs::rename(&temporary, config.join(FILE))?;
    let desired_backup_ids = (0..settings.backups.len())
        .map(backup_credential_id)
        .collect::<BTreeSet<_>>();
    for entry in crate::vault::list(config)? {
        if (entry.id == BACKUP_CREDENTIAL || entry.id.starts_with(BACKUP_CREDENTIAL_PREFIX))
            && !desired_backup_ids.contains(&entry.id)
        {
            crate::vault::remove_owner_value(config, &entry.id)?;
        }
    }
    #[cfg(unix)]
    fs::File::open(config)?.sync_all()?;
    Ok(())
}

pub async fn replace_primary(config: &Path, primary: Account) -> Result<()> {
    if !primary.complete() {
        bail!("Complete primary account/token required");
    }
    primary.validate()?;
    let mut settings = load(config)?;
    settings.primary = primary;
    settings.state = match (settings.state, settings.backups.is_empty()) {
        (State::Draft, _) => State::Draft,
        (_, true) => State::ActivePrimaryOnly,
        (_, false) => State::ActiveWithBackup,
    };
    save(config, settings).await
}

pub async fn replace_backups(config: &Path, backups: Vec<Account>) -> Result<()> {
    let mut settings = load(config)?;
    settings.backups = backups;
    settings.state = match (settings.state, settings.backups.is_empty()) {
        (State::Draft, _) => State::Draft,
        (_, true) => State::ActivePrimaryOnly,
        (_, false) => State::ActiveWithBackup,
    };
    save(config, settings).await
}

pub async fn promote_remote_primary(
    config: &Path,
    account_id: &str,
    api_token: &str,
) -> Result<()> {
    let previous = load(config)?;
    let old_primary = previous.primary.clone();
    let mut settings = previous.clone();
    let mut backups = settings
        .backups
        .into_iter()
        .filter(|account| !account.account_id.eq_ignore_ascii_case(account_id))
        .collect::<Vec<_>>();
    if !old_primary.account_id.is_empty()
        && !old_primary.account_id.eq_ignore_ascii_case(account_id)
        && !backups.iter().any(|account| {
            account
                .account_id
                .eq_ignore_ascii_case(&old_primary.account_id)
        })
    {
        backups.insert(0, old_primary);
    }
    settings.primary = Account {
        account_id: account_id.to_string(),
        api_token: api_token.to_string(),
    };
    settings.backups = backups;
    settings.state = match (settings.state, settings.backups.is_empty()) {
        (State::Draft, _) => State::Draft,
        (_, true) => State::ActivePrimaryOnly,
        (_, false) => State::ActiveWithBackup,
    };
    match save(config, settings).await {
        Ok(()) => Ok(()),
        Err(error) => match persist_settings(config, &previous) {
            Ok(()) => Err(error),
            Err(rollback) => Err(anyhow::anyhow!(
                "Workers AI primary promotion failed: {error:#}; restoring the previous primary also failed: {rollback:#}"
            )),
        },
    }
}

pub fn load(config: &Path) -> Result<Settings> {
    match fs::read(config.join(FILE)) {
        Ok(b) => {
            let mut value: Value =
                serde_json::from_slice(&b).context("Invalid Workers AI settings")?;
            if matches!(value.get("schema"), Some(schema) if schema == &json!(2) || schema == &json!(3))
            {
                let schema = value
                    .get("schema")
                    .and_then(Value::as_u64)
                    .unwrap_or_default();
                value
                    .as_object_mut()
                    .expect("schema object")
                    .remove("schema");
                if schema == 2
                    && value.get("backups").is_none()
                    && let Some(backup) = value
                        .as_object_mut()
                        .expect("schema object")
                        .remove("backup")
                {
                    value.as_object_mut().expect("schema object").insert(
                        "backups".into(),
                        match backup {
                            Value::Null => Value::Array(Vec::new()),
                            value => Value::Array(vec![value]),
                        },
                    );
                }

                let hydrate =
                    |account: &mut serde_json::Map<String, Value>, primary: bool| -> Result<()> {
                        let id = account
                            .remove("credential_id")
                            .and_then(|value| value.as_str().map(str::to_owned))
                            .context("Workers AI credential reference is missing")?;
                        let credential_id = if primary
                            && id == LEGACY_PRIMARY_CREDENTIAL
                            && crate::vault::contains(config, PRIMARY_CREDENTIAL)?
                        {
                            PRIMARY_CREDENTIAL
                        } else {
                            id.as_str()
                        };
                        let token = if crate::vault::contains(config, credential_id)? {
                            crate::vault::read(config, credential_id)?
                        } else {
                            String::new()
                        };
                        account.insert("api_token".into(), json!(token));
                        Ok(())
                    };

                if let Some(primary) = value.get_mut("primary").and_then(Value::as_object_mut) {
                    hydrate(primary, true)?;
                }
                if let Some(backups) = value.get_mut("backups").and_then(Value::as_array_mut) {
                    for backup in backups {
                        let account = backup
                            .as_object_mut()
                            .context("Workers AI backup metadata is invalid")?;
                        hydrate(account, false)?;
                    }
                }
            }
            let s: Settings =
                serde_json::from_value(value).context("Invalid Workers AI settings")?;
            s.validate()?;
            Ok(s)
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Settings::default()),
        Err(_) => bail!("Workers AI settings unavailable"),
    }
}
pub async fn save(config: &Path, settings: Settings) -> Result<()> {
    save_using(config, settings, &Client::new(config)?).await
}
async fn save_using(config: &Path, settings: Settings, client: &Client) -> Result<()> {
    settings.validate()?;
    if settings.state != State::Draft {
        let primary = client
            .account(
                &settings.primary,
                &json!({"documents":["Developer capability discovery"]}),
                1,
            )
            .await;
        if let Ok((_, usage)) = &primary {
            let _ = record_usage(config, "primary", &settings.primary, 1, *usage).await;
        }
        if primary.is_err()
            && !(matches!(&primary, Err(Unavailable::Eligible))
                && settings.state == State::ActiveWithBackup
                && !settings.backups.is_empty())
        {
            bail!("Primary Workers AI capability verification failed");
        }
        if settings.state == State::ActiveWithBackup {
            for backup_account in &settings.backups {
                let backup = client
                    .account(
                        backup_account,
                        &json!({"documents":["Developer capability discovery"]}),
                        1,
                    )
                    .await;
                if let Ok((_, usage)) = &backup {
                    let _ = record_usage(config, "backup", backup_account, 1, *usage).await;
                }
                backup.map_err(|_| {
                    anyhow::anyhow!("Backup Workers AI capability verification failed")
                })?;
            }
        }
    }
    persist_settings(config, &settings)
}

struct Client {
    http: reqwest::Client,
    base: String,
}
#[derive(Clone, Copy)]
enum Unavailable {
    Eligible,
    Invalid,
}

#[derive(Clone, Copy)]
struct VectorizeFailure {
    availability: Unavailable,
    http_status: Option<u16>,
    error_code: Option<u64>,
}

impl VectorizeFailure {
    fn eligible() -> Self {
        Self {
            availability: Unavailable::Eligible,
            http_status: None,
            error_code: None,
        }
    }

    fn invalid() -> Self {
        Self {
            availability: Unavailable::Invalid,
            http_status: None,
            error_code: None,
        }
    }

    fn transport(error: &reqwest::Error) -> Self {
        if error.is_connect() || error.is_timeout() {
            Self::eligible()
        } else {
            Self::invalid()
        }
    }

    fn is_eligible(self) -> bool {
        matches!(self.availability, Unavailable::Eligible)
    }
}
impl Client {
    fn new(config_dir: &Path) -> Result<Self> {
        Ok(Self {
            http: crate::network::client_builder(config_dir)?
                .redirect(reqwest::redirect::Policy::none())
                .build()?,
            base: "https://api.cloudflare.com/client/v4".into(),
        })
    }
    async fn account(
        &self,
        account: &Account,
        request: &Value,
        count: usize,
    ) -> std::result::Result<(Vec<Vec<f64>>, Option<ProviderUsage>), Unavailable> {
        let response = self
            .http
            .post(format!(
                "{}/accounts/{}/ai/run/{}",
                self.base, account.account_id, MODEL
            ))
            .bearer_auth(&account.api_token)
            .json(request)
            .send()
            .await
            .map_err(|e| {
                if e.is_connect() || e.is_timeout() {
                    Unavailable::Eligible
                } else {
                    Unavailable::Invalid
                }
            })?;
        let status = response.status();
        let body: Value = response.json().await.map_err(|_| {
            if status.is_server_error() || status.as_u16() == 401 || status.as_u16() == 429 {
                Unavailable::Eligible
            } else {
                Unavailable::Invalid
            }
        })?;
        if !status.is_success() || body["success"] == false {
            let codes = body["errors"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|e| e["code"].as_u64())
                .collect::<Vec<_>>();
            // Provider account/quota/capacity/timeout and native auth failures only.
            // Agreement/privacy/input/unsupported-model errors are never bypassed.
            let eligible = codes
                .iter()
                .any(|c| [3023, 3036, 3040, 3007, 5018, 3041, 5035, 10000, 9109].contains(c))
                || status.is_server_error()
                || (codes.is_empty() && (status.as_u16() == 401 || status.as_u16() == 429));
            return Err(if eligible {
                Unavailable::Eligible
            } else {
                Unavailable::Invalid
            });
        }
        let vectors = vectors(&body["result"], count).map_err(|_| Unavailable::Invalid)?;
        Ok((vectors, provider_usage(&body["result"])))
    }
    async fn embed(
        &self,
        settings: &Settings,
        request: &Value,
        count: usize,
    ) -> std::result::Result<(Vec<Vec<f64>>, usize, Option<ProviderUsage>), Unavailable> {
        match self.account(&settings.primary, request, count).await {
            Ok((vectors, usage)) => Ok((vectors, 0, usage)),
            Err(Unavailable::Eligible) if settings.state == State::ActiveWithBackup => {
                for (index, backup) in settings.backups.iter().enumerate() {
                    match self.account(backup, request, count).await {
                        Ok((vectors, usage)) => return Ok((vectors, index + 1, usage)),
                        Err(Unavailable::Eligible) => continue,
                        Err(error) => return Err(error),
                    }
                }
                Err(Unavailable::Eligible)
            }
            Err(error) => Err(error),
        }
    }
}

fn vectorize_failure(status: reqwest::StatusCode, body: &Value) -> VectorizeFailure {
    let codes = body["errors"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|error| error["code"].as_u64())
        .collect::<Vec<_>>();
    let availability = if status.is_server_error()
        || status.as_u16() == 401
        || status.as_u16() == 429
        || codes.iter().any(|code| [10000, 9109].contains(code))
    {
        Unavailable::Eligible
    } else {
        Unavailable::Invalid
    };
    VectorizeFailure {
        availability,
        http_status: Some(status.as_u16()),
        error_code: codes.first().copied(),
    }
}

fn runner_memory_index_name(runner: &str) -> String {
    let digest = crate::digest::sha256_hex(runner.as_bytes());
    format!("{RUNNER_MEMORY_VECTOR_INDEX_PREFIX}{}", &digest[..24])
}

fn runner_memory_vector_id(runner: &str, memory_id: &str) -> String {
    crate::digest::sha256_hex(format!("{runner}:{memory_id}").as_bytes())
}
#[derive(Clone)]
struct IndexedRunnerMemoryVector {
    content_hash: String,
    values: Option<Vec<f64>>,
}

fn valid_runner_memory_vector(values: &[f64]) -> bool {
    values.len() == DIMENSIONS
        && values.iter().all(|value| value.is_finite())
        && values
            .iter()
            .map(|value| value * value)
            .sum::<f64>()
            .is_finite()
        && values.iter().map(|value| value * value).sum::<f64>() > 0.0
}

impl Client {
    async fn ensure_runner_memory_index(
        &self,
        account: &Account,
        runner: &str,
    ) -> std::result::Result<(), VectorizeFailure> {
        let index = runner_memory_index_name(runner);
        let url = format!(
            "{}/accounts/{}/vectorize/v2/indexes/{}",
            self.base, account.account_id, index
        );
        let response = self
            .http
            .get(&url)
            .bearer_auth(&account.api_token)
            .send()
            .await
            .map_err(|error| VectorizeFailure::transport(&error))?;
        let status = response.status();
        let body: Value = response.json().await.unwrap_or_else(|_| json!({}));
        if status.is_success() && body["success"] != false {
            let dimensions = body["result"]["config"]["dimensions"]
                .as_u64()
                .or_else(|| body["result"]["dimensions"].as_u64());
            let metric = body["result"]["config"]["metric"]
                .as_str()
                .or_else(|| body["result"]["metric"].as_str());
            if dimensions == Some(DIMENSIONS as u64)
                && metric.is_none_or(|metric| metric == "cosine")
            {
                return Ok(());
            }
            return Err(VectorizeFailure::invalid());
        }
        if status.as_u16() != 404 {
            return Err(vectorize_failure(status, &body));
        }

        let response = self
            .http
            .post(format!(
                "{}/accounts/{}/vectorize/v2/indexes",
                self.base, account.account_id
            ))
            .bearer_auth(&account.api_token)
            .json(&json!({
                "name": index,
                "description": "Developer Runner Memory semantic index; vectors only, no memory text",
                "config": {"dimensions": DIMENSIONS, "metric": "cosine"}
            }))
            .send()
            .await
            .map_err(|error| VectorizeFailure::transport(&error))?;
        let status = response.status();
        let body: Value = response.json().await.unwrap_or_else(|_| json!({}));
        if status.is_success() && body["success"] != false {
            Ok(())
        } else {
            Err(vectorize_failure(status, &body))
        }
    }

    async fn runner_memory_indexed_vectors(
        &self,
        account: &Account,
        runner: &str,
        memory_ids: &[String],
    ) -> std::result::Result<BTreeMap<String, IndexedRunnerMemoryVector>, VectorizeFailure> {
        let mut indexed = BTreeMap::new();
        for chunk in memory_ids.chunks(100) {
            let vector_ids = chunk
                .iter()
                .map(|id| runner_memory_vector_id(runner, id))
                .collect::<Vec<_>>();
            let response = self
                .http
                .post(format!(
                    "{}/accounts/{}/vectorize/v2/indexes/{}/get_by_ids",
                    self.base,
                    account.account_id,
                    runner_memory_index_name(runner)
                ))
                .bearer_auth(&account.api_token)
                .json(&json!({"ids": vector_ids}))
                .send()
                .await
                .map_err(|error| VectorizeFailure::transport(&error))?;
            let status = response.status();
            let body: Value = response.json().await.unwrap_or_else(|_| json!({}));
            if !status.is_success() || body["success"] == false {
                return Err(vectorize_failure(status, &body));
            }
            for row in body["result"].as_array().into_iter().flatten() {
                let Some(memory_id) = row["metadata"]["memory_id"].as_str() else {
                    continue;
                };
                let Some(content_hash) = row["metadata"]["content_hash"].as_str() else {
                    continue;
                };
                let values = serde_json::from_value::<Vec<f64>>(row["values"].clone())
                    .ok()
                    .filter(|values| valid_runner_memory_vector(values));
                indexed.insert(
                    memory_id.to_string(),
                    IndexedRunnerMemoryVector {
                        content_hash: content_hash.to_string(),
                        values,
                    },
                );
            }
        }
        Ok(indexed)
    }

    async fn upsert_runner_memory_vectors(
        &self,
        account: &Account,
        runner: &str,
        rows: &[(String, String, Vec<f64>)],
    ) -> std::result::Result<(), VectorizeFailure> {
        if rows.is_empty() {
            return Ok(());
        }
        let mut ndjson = String::new();
        for (memory_id, content_hash, values) in rows {
            let line = json!({
                "id": runner_memory_vector_id(runner, memory_id),
                "values": values,
                "metadata": {
                    "memory_id": memory_id,
                    "content_hash": content_hash
                }
            });
            ndjson.push_str(&line.to_string());
            ndjson.push('\n');
        }
        let response = self
            .http
            .post(format!(
                "{}/accounts/{}/vectorize/v2/indexes/{}/upsert",
                self.base,
                account.account_id,
                runner_memory_index_name(runner)
            ))
            .bearer_auth(&account.api_token)
            .header(reqwest::header::CONTENT_TYPE, "application/x-ndjson")
            .body(ndjson)
            .send()
            .await
            .map_err(|error| VectorizeFailure::transport(&error))?;
        let status = response.status();
        let body: Value = response.json().await.unwrap_or_else(|_| json!({}));
        if status.is_success() && body["success"] != false {
            Ok(())
        } else {
            Err(vectorize_failure(status, &body))
        }
    }

    async fn query_runner_memory_vectors(
        &self,
        account: &Account,
        runner: &str,
        vector: &[f64],
        top_k: usize,
    ) -> std::result::Result<Vec<String>, VectorizeFailure> {
        let response = self
            .http
            .post(format!(
                "{}/accounts/{}/vectorize/v2/indexes/{}/query",
                self.base,
                account.account_id,
                runner_memory_index_name(runner)
            ))
            .bearer_auth(&account.api_token)
            .json(&json!({
                "vector": vector,
                "topK": top_k.clamp(1, 50),
                "returnValues": false,
                "returnMetadata": "all"
            }))
            .send()
            .await
            .map_err(|error| VectorizeFailure::transport(&error))?;
        let status = response.status();
        let body: Value = response.json().await.unwrap_or_else(|_| json!({}));
        if !status.is_success() || body["success"] == false {
            return Err(vectorize_failure(status, &body));
        }
        Ok(body["result"]["matches"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|row| row["metadata"]["memory_id"].as_str().map(str::to_owned))
            .collect())
    }
    async fn query_runner_memory_indexes(
        &self,
        indexes: &[(&'static str, &Account)],
        runner: &str,
        vector: &[f64],
        top_k: usize,
    ) -> std::result::Result<(Vec<String>, &'static str), VectorizeFailure> {
        for (role, account) in indexes {
            match self
                .query_runner_memory_vectors(account, runner, vector, top_k)
                .await
            {
                Ok(ids) => return Ok((ids, *role)),
                Err(error) if error.is_eligible() => continue,
                Err(error) => return Err(error),
            }
        }
        Err(VectorizeFailure::eligible())
    }
    async fn delete_runner_memory_vectors(
        &self,
        account: &Account,
        runner: &str,
        memory_ids: &[String],
    ) -> std::result::Result<(), Unavailable> {
        if memory_ids.is_empty() {
            return Ok(());
        }
        for chunk in memory_ids.chunks(100) {
            let ids = chunk
                .iter()
                .map(|id| runner_memory_vector_id(runner, id))
                .collect::<Vec<_>>();
            let response = self
                .http
                .post(format!(
                    "{}/accounts/{}/vectorize/v2/indexes/{}/delete_by_ids",
                    self.base,
                    account.account_id,
                    runner_memory_index_name(runner)
                ))
                .bearer_auth(&account.api_token)
                .json(&json!({"ids": ids}))
                .send()
                .await
                .map_err(|error| {
                    if error.is_connect() || error.is_timeout() {
                        Unavailable::Eligible
                    } else {
                        Unavailable::Invalid
                    }
                })?;
            let status = response.status();
            let body: Value = response.json().await.unwrap_or_else(|_| json!({}));
            if !status.is_success() || body["success"] == false {
                return Err(vectorize_failure(status, &body).availability);
            }
        }
        Ok(())
    }
}
fn vectors(result: &Value, count: usize) -> Result<Vec<Vec<f64>>> {
    let data: Vec<Vec<f64>> = serde_json::from_value(result["data"].clone())?;
    if result["shape"] != json!([count, DIMENSIONS])
        || data.len() != count
        || data.iter().any(|v| {
            v.len() != DIMENSIONS
                || v.iter().any(|x| !x.is_finite())
                || !v.iter().map(|x| x * x).sum::<f64>().is_finite()
                || v.iter().map(|x| x * x).sum::<f64>() <= 0.0
        })
    {
        bail!("Incompatible embedding geometry");
    }
    Ok(data)
}

pub struct Document {
    pub id: String,
    pub text: String,
}

fn provider_document_batches<'a>(indices: &'a [usize], documents: &[Document]) -> Vec<&'a [usize]> {
    let mut batches = Vec::new();
    let mut start = 0;
    while start < indices.len() {
        let mut end = start;
        let mut bytes = 0usize;
        while end < indices.len() && end - start < PROVIDER_BATCH_MAX {
            let next = documents[indices[end]].text.len();
            if end > start && bytes.saturating_add(next) > PROVIDER_BATCH_TEXT_BYTES {
                break;
            }
            bytes = bytes.saturating_add(next);
            end += 1;
            if bytes >= PROVIDER_BATCH_TEXT_BYTES {
                break;
            }
        }
        batches.push(&indices[start..end]);
        start = end;
    }
    batches
}

// A current native disclosure check, not caller-supplied permission metadata.
#[derive(Default)]
pub struct Disclosure {
    pub primary: bool,
    pub backup: bool,
}
impl Disclosure {
    pub const NONSECRET: Self = Self {
        primary: true,
        backup: true,
    };
}
pub struct Ranking {
    pub order: Vec<usize>,
    pub state: Value,
}
#[derive(Clone, Default)]
struct Cache {
    contract: String,
    revision: String,
    vectors: BTreeMap<String, Vec<f64>>,
}
impl Cache {
    fn current(&mut self, contract: &str, revision: &str, keys: &[String]) {
        if self.contract != contract {
            self.vectors.clear();
            self.contract = contract.into();
        }
        if self.revision != revision {
            self.vectors.retain(|key, _| keys.contains(key));
            self.revision = revision.into();
        }
    }
}
type Caches = BTreeMap<(PathBuf, String), Cache>;
static CACHE: OnceLock<Mutex<Caches>> = OnceLock::new();

// Equal lexical/semantic candidate union, deterministic interleave and dedup.
// Each signal's first N candidates is retained within the first 2N; no cutoff.
pub fn fuse(lexical: &[usize], semantic: &[usize]) -> Vec<usize> {
    let mut seen = BTreeSet::new();
    let mut out = vec![];
    for i in 0..lexical.len().max(semantic.len()) {
        for x in [lexical.get(i), semantic.get(i)].into_iter().flatten() {
            if seen.insert(*x) {
                out.push(*x);
            }
        }
    }
    out
}
pub fn lexical(documents: &[Document], query: &str) -> Vec<(usize, f64)> {
    let tokenize = |text: &str| {
        text.to_ascii_lowercase()
            .split(|c: char| !c.is_ascii_alphanumeric())
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    let terms = tokenize(query).into_iter().collect::<BTreeSet<_>>();
    let docs = documents
        .iter()
        .map(|d| tokenize(&d.text))
        .collect::<Vec<_>>();
    let average = docs.iter().map(Vec::len).sum::<usize>() as f64 / docs.len().max(1) as f64;
    let mut ranked = docs
        .iter()
        .enumerate()
        .map(|(i, d)| {
            let mut score = 0.0;
            for term in &terms {
                let f = d.iter().filter(|x| *x == term).count() as f64;
                if f == 0.0 {
                    continue;
                }
                let df = docs.iter().filter(|x| x.contains(term)).count() as f64;
                score += (1.0 + (docs.len() as f64 - df + 0.5) / (df + 0.5)).ln() * f * 2.2
                    / (f + 1.2 * (0.25 + 0.75 * d.len() as f64 / average));
            }
            // Capability navigation documents use kind:name IDs. When the
            // caller explicitly says every token of a capability name, make
            // that identity a strong lexical signal without affecting other
            // retrieval corpora or exact-name authority.
            if let Some((_, name)) = documents[i].id.split_once(':') {
                let name_terms = tokenize(name);
                if !name_terms.is_empty() && name_terms.iter().all(|term| terms.contains(term)) {
                    score += 4.0;
                }
            }
            (i, score)
        })
        .collect::<Vec<_>>();
    ranked.sort_by(|(a, x), (b, y)| {
        y.total_cmp(x)
            .then_with(|| documents[*a].id.cmp(&documents[*b].id))
    });
    ranked
}
pub async fn rank(
    config: &Path,
    scope: &str,
    revision: &str,
    documents: &[Document],
    query: &str,
    lexical: Vec<usize>,
    disclosure: Disclosure,
) -> Ranking {
    let degraded = |reason: &str| Ranking {
        order: lexical.clone(),
        state: json!({"method":"lexical_only","semantic":"unavailable","reason":reason,"quality_equivalent":false}),
    };
    if !disclosure.primary {
        return degraded("disclosure_not_admitted");
    }
    let mut settings = match load(config) {
        Ok(s) if s.state != State::Draft => s,
        _ => return degraded("not_configured"),
    };
    if !disclosure.backup {
        settings.state = State::ActivePrimaryOnly;
    }
    if documents.is_empty() || query.trim().is_empty() {
        return degraded("empty_query_or_corpus");
    }
    let client = match Client::new(config) {
        Ok(c) => c,
        Err(_) => return degraded("client_unavailable"),
    };
    rank_using(
        (config, scope, revision),
        documents,
        query,
        lexical,
        &client,
        &settings,
    )
    .await
}

pub async fn rank_runner_memory(
    config: &Path,
    runner: &str,
    documents: &[Document],
    query: &str,
    lexical: Vec<usize>,
) -> Ranking {
    let degraded = |reason: &str| Ranking {
        order: lexical.clone(),
        state: json!({
            "method":"lexical_only",
            "semantic":"unavailable",
            "reason":reason,
            "quality_equivalent":false
        }),
    };
    let degraded_vectorize = |stage: &str, failure: VectorizeFailure| {
        let mut ranking = degraded("semantic_request_or_contract_error");
        ranking.state["vectorize_stage"] = json!(stage);
        if let Some(status) = failure.http_status {
            ranking.state["vectorize_http_status"] = json!(status);
        }
        if let Some(code) = failure.error_code {
            ranking.state["vectorize_error_code"] = json!(code);
        }
        ranking
    };
    if documents.is_empty() || query.trim().is_empty() {
        return degraded("empty_query_or_corpus");
    }
    let settings = match load(config) {
        Ok(settings) if settings.state != State::Draft => settings,
        _ => return degraded("not_configured"),
    };
    let client = match Client::new(config) {
        Ok(client) => client,
        Err(_) => return degraded("client_unavailable"),
    };
    let revision = crate::digest::sha256_hex(
        &serde_json::to_vec(
            &documents
                .iter()
                .map(|document| (&document.id, &document.text))
                .collect::<Vec<_>>(),
        )
        .unwrap_or_default(),
    );
    let scope = format!("runner-memory:{runner}");
    let local_recovery = || async {
        rank_using(
            (config, &scope, &revision),
            documents,
            query,
            lexical.clone(),
            &client,
            &settings,
        )
        .await
    };

    let memory_ids = documents
        .iter()
        .map(|document| document.id.clone())
        .collect::<Vec<_>>();
    let hashes = documents
        .iter()
        .map(|document| crate::digest::sha256_hex(document.text.as_bytes()))
        .collect::<Vec<_>>();

    let mut accounts = vec![("primary", &settings.primary)];
    if settings.state == State::ActiveWithBackup {
        accounts.extend(settings.backups.iter().map(|account| ("backup", account)));
    }

    struct IndexState<'a> {
        role: &'static str,
        account: &'a Account,
        indexed: BTreeMap<String, IndexedRunnerMemoryVector>,
        stale: Vec<usize>,
    }

    let mut indexes = Vec::new();
    for (role, account) in accounts {
        match client.ensure_runner_memory_index(account, runner).await {
            Ok(()) => {}
            Err(error) if error.is_eligible() => continue,
            Err(error) if role == "primary" => return degraded_vectorize("index", error),
            Err(_) => continue,
        }
        let indexed = match client
            .runner_memory_indexed_vectors(account, runner, &memory_ids)
            .await
        {
            Ok(indexed) => indexed,
            Err(error) if error.is_eligible() => continue,
            Err(error) if role == "primary" => return degraded_vectorize("get_by_ids", error),
            Err(_) => continue,
        };
        let stale = documents
            .iter()
            .enumerate()
            .filter_map(|(index, document)| {
                (indexed
                    .get(&document.id)
                    .is_none_or(|row| row.content_hash != hashes[index]))
                .then_some(index)
            })
            .collect::<Vec<_>>();
        indexes.push(IndexState {
            role,
            account,
            indexed,
            stale,
        });
    }

    if indexes.is_empty() {
        let mut recovery = local_recovery().await;
        recovery.state["storage"] = json!("local_semantic_recovery");
        recovery.state["vectorize"] = json!("unavailable");
        return recovery;
    }

    let stale_union = indexes
        .iter()
        .flat_map(|index| index.stale.iter().copied())
        .collect::<BTreeSet<_>>();
    let mut vectors_by_document = BTreeMap::<usize, Vec<f64>>::new();

    // Reuse a current vector from either account before spending Workers AI quota.
    // This keeps mirrors consistent while avoiding re-embedding solely for synchronization.
    for document_index in &stale_union {
        for index in &indexes {
            let document = &documents[*document_index];
            if let Some(row) = index.indexed.get(&document.id)
                && row.content_hash == hashes[*document_index]
                && let Some(values) = &row.values
            {
                vectors_by_document.insert(*document_index, values.clone());
                break;
            }
        }
    }

    let needs_embedding = stale_union
        .iter()
        .copied()
        .filter(|index| !vectors_by_document.contains_key(index))
        .collect::<Vec<_>>();
    let mut inference_account_role = "primary";
    for batch in provider_document_batches(&needs_embedding, documents) {
        let texts = batch
            .iter()
            .map(|index| documents[*index].text.as_str())
            .collect::<Vec<_>>();
        let (vectors, used, usage) = match client
            .embed(&settings, &json!({"documents":texts}), batch.len())
            .await
        {
            Ok(value) => value,
            Err(Unavailable::Eligible) => return degraded("provider_unavailable"),
            Err(Unavailable::Invalid) => {
                return degraded("semantic_request_or_contract_error");
            }
        };
        let (role, provider_account) = if used == 0 {
            ("primary", &settings.primary)
        } else {
            (
                "backup",
                settings
                    .backups
                    .get(used - 1)
                    .expect("backup result requires configured backup"),
            )
        };
        let _ = record_usage(config, role, provider_account, batch.len(), usage).await;
        if used > 0 {
            inference_account_role = "backup";
        }
        for (document_index, vector) in batch.iter().zip(vectors) {
            vectors_by_document.insert(*document_index, vector);
        }
    }

    let mut ready_indexes = Vec::new();
    let mut mirrored_vectors = 0usize;
    for index in indexes {
        let upserts = index
            .stale
            .iter()
            .filter_map(|document_index| {
                vectors_by_document.get(document_index).map(|vector| {
                    (
                        documents[*document_index].id.clone(),
                        hashes[*document_index].clone(),
                        vector.clone(),
                    )
                })
            })
            .collect::<Vec<_>>();
        match client
            .upsert_runner_memory_vectors(index.account, runner, &upserts)
            .await
        {
            Ok(()) => {
                mirrored_vectors = mirrored_vectors.saturating_add(upserts.len());
                ready_indexes.push((index.role, index.account));
            }
            Err(error) if error.is_eligible() => {}
            Err(error) if index.role == "primary" => return degraded_vectorize("upsert", error),
            Err(_) => {}
        }
    }

    if ready_indexes.is_empty() {
        let mut recovery = local_recovery().await;
        recovery.state["storage"] = json!("local_semantic_recovery");
        recovery.state["vectorize"] = json!("write_unavailable");
        return recovery;
    }

    let query_vector = match client
        .embed(&settings, &json!({"queries":[query]}), 1)
        .await
    {
        Ok((vectors, used, usage)) => {
            let (role, provider_account) = if used == 0 {
                ("primary", &settings.primary)
            } else {
                (
                    "backup",
                    settings
                        .backups
                        .get(used - 1)
                        .expect("backup result requires configured backup"),
                )
            };
            let _ = record_usage(config, role, provider_account, 1, usage).await;
            if used > 0 {
                inference_account_role = "backup";
            }
            vectors[0].clone()
        }
        Err(Unavailable::Eligible) => return degraded("provider_unavailable"),
        Err(Unavailable::Invalid) => return degraded("semantic_request_or_contract_error"),
    };

    let (semantic_ids, storage_account_role) = match client
        .query_runner_memory_indexes(
            &ready_indexes,
            runner,
            &query_vector,
            documents.len().saturating_add(10).clamp(1, 50),
        )
        .await
    {
        Ok(result) => result,
        Err(error) if error.is_eligible() => {
            let mut recovery = local_recovery().await;
            recovery.state["storage"] = json!("local_semantic_recovery");
            recovery.state["vectorize"] = json!("query_unavailable");
            return recovery;
        }
        Err(error) => return degraded_vectorize("query", error),
    };

    let known_ids = memory_ids.iter().collect::<BTreeSet<_>>();
    let stale_deleted = semantic_ids
        .iter()
        .filter(|id| !known_ids.contains(id))
        .cloned()
        .collect::<Vec<_>>();
    if !stale_deleted.is_empty() {
        for (_, account) in &ready_indexes {
            let _ = client
                .delete_runner_memory_vectors(account, runner, &stale_deleted)
                .await;
        }
    }

    let semantic = semantic_ids
        .iter()
        .filter_map(|id| documents.iter().position(|document| &document.id == id))
        .collect::<Vec<_>>();
    Ranking {
        order: fuse(&lexical, &semantic),
        state: json!({
            "method":"vectorize_hybrid",
            "semantic":"available",
            "model":MODEL,
            "account_role":inference_account_role,
            "storage_account_role":storage_account_role,
            "storage":"cloudflare_vectorize",
            "index":runner_memory_index_name(runner),
            "runner_partition":"per_runner_index",
            "mirror_accounts_ready":ready_indexes.len(),
            "mirrored_vectors":mirrored_vectors,
            "stale_deleted_vectors_pruned":stale_deleted.len(),
            "corpus_revision":revision,
            "memory_text_stored_in_cloud":false
        }),
    }
}
async fn rank_using(
    context: (&Path, &str, &str),
    documents: &[Document],
    query: &str,
    lexical: Vec<usize>,
    client: &Client,
    settings: &Settings,
) -> Ranking {
    let (config, scope, revision) = context;
    let degraded = |reason: &str| Ranking {
        order: lexical.clone(),
        state: json!({"method":"lexical_only","semantic":"unavailable","reason":reason,"quality_equivalent":false}),
    };
    let contract=json!({"model":MODEL,"dimensions":DIMENSIONS,"documents":"documents","queries":"queries","instruction":"Given a web search query, retrieve relevant passages that answer the query"}).to_string();
    let keys = documents
        .iter()
        .map(|d| crate::digest::sha256_hex(d.text.as_bytes()))
        .collect::<Vec<_>>();
    let cache_key = (config.to_owned(), scope.to_owned());
    let mut cache = {
        let mut caches = CACHE.get_or_init(Default::default).lock().await;
        let entry = caches.entry(cache_key.clone()).or_default();
        entry.current(&contract, revision, &keys);
        entry.clone()
    };
    let missing = keys
        .iter()
        .enumerate()
        .filter(|(_, k)| !cache.vectors.contains_key(*k))
        .map(|(i, _)| i)
        .collect::<Vec<_>>();
    let mut account = "primary";
    // Transport partition only: every missing document is still embedded.
    for missing in provider_document_batches(&missing, documents) {
        let texts = missing
            .iter()
            .map(|i| documents[*i].text.as_str())
            .collect::<Vec<_>>();
        match client
            .embed(settings, &json!({"documents":texts}), missing.len())
            .await
        {
            Ok((vectors, used, usage)) => {
                let (role, provider_account) = if used == 0 {
                    ("primary", &settings.primary)
                } else {
                    (
                        "backup",
                        settings
                            .backups
                            .get(used - 1)
                            .expect("backup result requires configured backup"),
                    )
                };
                let _ = record_usage(config, role, provider_account, missing.len(), usage).await;
                for (i, v) in missing.iter().zip(vectors) {
                    cache.vectors.insert(keys[*i].clone(), v);
                }
                account = role;
            }
            Err(Unavailable::Eligible) => return degraded("provider_unavailable"),
            Err(Unavailable::Invalid) => return degraded("semantic_request_or_contract_error"),
        }
    }
    // Never hold the shared cache lock across network I/O or serialize projects.
    {
        let mut caches = CACHE.get_or_init(Default::default).lock().await;
        if let Some(current) = caches.get_mut(&cache_key)
            && current.contract == contract
            && current.revision == revision
        {
            current.vectors = cache.vectors.clone();
        }
    }
    let q = match client.embed(settings, &json!({"queries":[query]}), 1).await {
        Ok((v, used, usage)) => {
            let (role, provider_account) = if used == 0 {
                ("primary", &settings.primary)
            } else {
                (
                    "backup",
                    settings
                        .backups
                        .get(used - 1)
                        .expect("backup result requires configured backup"),
                )
            };
            let _ = record_usage(config, role, provider_account, 1, usage).await;
            if used > 0 {
                account = role;
            }
            v[0].clone()
        }
        Err(Unavailable::Eligible) => return degraded("provider_unavailable"),
        Err(Unavailable::Invalid) => return degraded("semantic_request_or_contract_error"),
    };
    let norm = |v: &[f64]| v.iter().map(|x| x * x).sum::<f64>().sqrt();
    let mut semantic = keys
        .iter()
        .enumerate()
        .map(|(i, k)| {
            let d = &cache.vectors[k];
            (
                i,
                q.iter().zip(d).map(|(a, b)| a * b).sum::<f64>() / (norm(&q) * norm(d)),
            )
        })
        .collect::<Vec<_>>();
    semantic.sort_by(|(a, x), (b, y)| {
        y.total_cmp(x)
            .then_with(|| documents[*a].id.cmp(&documents[*b].id))
    });
    Ranking {
        order: fuse(
            &lexical,
            &semantic.iter().map(|(i, _)| *i).collect::<Vec<_>>(),
        ),
        state: json!({"method":"hybrid_candidate_union","semantic":"available","model":MODEL,"account_role":account,"corpus_revision":revision,"navigation_only":true}),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn runner_memory_vector_index_is_deterministic_and_runner_isolated() {
        let first = runner_memory_index_name("runner-a");
        assert_eq!(first, runner_memory_index_name("runner-a"));
        assert_ne!(first, runner_memory_index_name("runner-b"));
        assert!(first.starts_with(RUNNER_MEMORY_VECTOR_INDEX_PREFIX));
        assert_eq!(first.len(), RUNNER_MEMORY_VECTOR_INDEX_PREFIX.len() + 24);
    }
    use std::{
        io::{Read, Write},
        net::TcpListener,
        sync::{Arc, Mutex as StdMutex},
        thread,
    };
    fn account(id: char) -> Account {
        Account {
            account_id: id.to_string().repeat(32),
            api_token: "fixture-token".into(),
        }
    }
    fn settings(backup: bool) -> Settings {
        Settings {
            primary: account('a'),
            backups: if backup {
                vec![account('b')]
            } else {
                Vec::new()
            },
            state: if backup {
                State::ActiveWithBackup
            } else {
                State::ActivePrimaryOnly
            },
        }
    }
    fn response(v: Vec<Vec<f64>>) -> Value {
        json!({"success":true,"result":{"shape":[v.len(),DIMENSIONS],"data":v}})
    }
    fn vector(axis: usize) -> Vec<f64> {
        let mut v = vec![0.0; DIMENSIONS];
        v[axis] = 1.0;
        v
    }
    type CapturedCalls = Arc<StdMutex<Vec<(String, Value)>>>;
    fn peer(replies: Vec<(u16, Value)>) -> (Client, CapturedCalls, thread::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let calls = Arc::new(StdMutex::new(vec![]));
        let captured = calls.clone();
        let handle = thread::spawn(move || {
            for (status, value) in replies {
                let (mut stream, _) = listener.accept().unwrap();
                let mut bytes = vec![];
                let mut buf = [0u8; 4096];
                let (end, length) = loop {
                    let n = stream.read(&mut buf).unwrap();
                    assert_ne!(n, 0);
                    bytes.extend_from_slice(&buf[..n]);
                    if let Some(end) = bytes.windows(4).position(|x| x == b"\r\n\r\n") {
                        let header = String::from_utf8_lossy(&bytes[..end]);
                        let length = header
                            .lines()
                            .find_map(|l| {
                                l.to_ascii_lowercase()
                                    .strip_prefix("content-length: ")
                                    .map(|x| x.parse::<usize>().unwrap())
                            })
                            .unwrap();
                        break (end + 4, length);
                    }
                };
                while bytes.len() < end + length {
                    let n = stream.read(&mut buf).unwrap();
                    assert_ne!(n, 0);
                    bytes.extend_from_slice(&buf[..n]);
                }
                let path = String::from_utf8_lossy(&bytes[..end])
                    .lines()
                    .next()
                    .unwrap()
                    .split_whitespace()
                    .nth(1)
                    .unwrap()
                    .to_owned();
                let request_body = &bytes[end..end + length];
                captured.lock().unwrap().push((
                    path,
                    serde_json::from_slice(request_body).unwrap_or_else(
                        |_| json!({"__raw": String::from_utf8_lossy(request_body)}),
                    ),
                ));
                let body = value.to_string();
                write!(stream,"HTTP/1.1 {status} fixture\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",body.len()).unwrap();
            }
        });
        (
            Client {
                // Test fixtures must stay on loopback regardless of host/system proxy state.
                http: reqwest::Client::builder().no_proxy().build().unwrap(),
                base,
            },
            calls,
            handle,
        )
    }
    #[test]
    fn capability_name_terms_are_a_strong_lexical_signal() {
        let documents = vec![
            Document {
                id: "native_tool:edit".into(),
                text: "edit native_tool developer Edit a file after reading exact current text"
                    .into(),
            },
            Document {
                id: "native_tool:read".into(),
                text: "read native_tool developer Read file contents and bounded text ranges"
                    .into(),
            },
        ];
        let ranked = lexical(&documents, "read file contents");
        assert_eq!(documents[ranked[0].0].id, "native_tool:read");
    }

    #[test]
    fn retained_complementary_frontier() {
        let retained: Value = serde_json::from_str(include_str!(
            "../../docs/reassessment/2026-10-10/PHASE1_WORKERS_AI_QWEN_RANKS.json"
        ))
        .unwrap();
        let corpus = retained["request_fixture"]["corpus"].as_array().unwrap();
        let documents = corpus
            .iter()
            .map(|c| Document {
                id: c["id"].as_str().unwrap().into(),
                text: c["text"].as_str().unwrap().into(),
            })
            .collect::<Vec<_>>();
        let queries = retained["request_fixture"]["queries"].as_array().unwrap();
        let semantic = retained["result"]["rows"].as_array().unwrap();
        assert_eq!(queries.len(), 15);
        let mut hits = 0;
        for (query, row) in queries.iter().zip(semantic) {
            let lexical = lexical(&documents, query["query"].as_str().unwrap())
                .iter()
                .map(|(i, _)| *i)
                .collect::<Vec<_>>();
            let sem = row["top20"]
                .as_array()
                .unwrap()
                .iter()
                .map(|id| {
                    documents
                        .iter()
                        .position(|d| d.id == id.as_str().unwrap())
                        .unwrap()
                })
                .collect::<Vec<_>>();
            let fused = fuse(&lexical, &sem);
            let expected = query["expected_admissible"].as_array().unwrap();
            assert!(
                fused
                    .iter()
                    .take(10)
                    .any(|i| expected.contains(&json!(documents[*i].id))),
                "{}",
                query["query_id"]
            );
            hits += 1;
            assert_eq!(fused.len(), documents.len());
            for name in [
                "chrome-devtools__take_screenshot",
                "lsp__go_to_implementation",
            ] {
                if expected.contains(&json!(name)) {
                    assert!(!lexical.iter().take(5).any(|i| documents[*i].id == name));
                    assert_eq!(documents[sem[0]].id, name);
                }
            }
            if expected.contains(&json!("stitch__list_projects")) {
                assert!(
                    !sem.iter()
                        .take(5)
                        .any(|i| documents[*i].id == "stitch__list_projects")
                );
                assert!(
                    lexical
                        .iter()
                        .take(5)
                        .any(|i| documents[*i].id == "stitch__list_projects")
                );
            }
        }
        assert_eq!(hits, 15);
    }
    #[test]
    fn provider_batches_partition_transport_without_dropping_documents() {
        let documents = (0..105)
            .map(|i| Document {
                id: format!("doc-{i}"),
                text: "x".into(),
            })
            .collect::<Vec<_>>();
        let indices = (0..documents.len()).collect::<Vec<_>>();
        let batches = provider_document_batches(&indices, &documents);
        assert_eq!(
            batches.iter().map(|batch| batch.len()).collect::<Vec<_>>(),
            vec![100, 5]
        );
        assert_eq!(batches.concat(), indices);

        let documents = vec![
            Document {
                id: "large-a".into(),
                text: "a".repeat(5_000),
            },
            Document {
                id: "large-b".into(),
                text: "b".repeat(5_000),
            },
            Document {
                id: "small".into(),
                text: "c".repeat(1_000),
            },
            Document {
                id: "oversize".into(),
                text: "d".repeat(PROVIDER_BATCH_TEXT_BYTES + 1),
            },
        ];
        let indices = vec![0, 1, 2, 3];
        let batches = provider_document_batches(&indices, &documents);
        assert_eq!(
            batches
                .iter()
                .map(|batch| batch.to_vec())
                .collect::<Vec<_>>(),
            vec![vec![0], vec![1, 2], vec![3]]
        );
        assert_eq!(batches.concat(), indices);
    }

    #[test]
    fn selective_cache_and_geometry() {
        let mut cache = Cache::default();
        cache.current("qwen-contract", "rev1", &["a".into(), "b".into()]);
        cache.vectors.insert("a".into(), vector(0));
        cache.vectors.insert("b".into(), vector(1));
        cache.current("qwen-contract", "rev2", &["a".into(), "c".into()]);
        assert!(cache.vectors.contains_key("a"));
        assert!(!cache.vectors.contains_key("b"));
        cache.current("changed-model-contract", "rev2", &["a".into()]);
        assert!(cache.vectors.is_empty());
        assert!(vectors(&response(vec![vector(0)])["result"], 1).is_ok());
        assert!(vectors(&json!({"shape":[1,2],"data":[[1,0]]}), 1).is_err());
        assert!(vectors(&response(vec![vec![0.0; DIMENSIONS]])["result"], 1).is_err());
        let mut invalid = vector(0);
        invalid[0] = f64::MAX;
        assert!(vectors(&response(vec![invalid])["result"], 1).is_err());
    }
    #[test]
    fn exactly_one_optional_distinct_same_behavior_backup() {
        assert!(settings(false).validate().is_ok());
        let mut s = settings(true);
        assert!(s.validate().is_ok());
        s.backups = vec![account('a')];
        assert!(s.validate().is_err());
        assert!(serde_json::from_value::<Settings>(json!({"primary":account('a'),"backup":account('b'),"third":account('c'),"state":"active_with_backup"})).is_err());
        s.backups.clear();
        assert!(s.validate().is_err());
        s.state = State::Draft;
        assert!(s.validate().is_ok());
    }
    #[tokio::test]
    async fn owner_settings_activation_inspection_and_replacement() {
        let root =
            std::env::temp_dir().join(format!("workers-ai-settings-{}", uuid::Uuid::new_v4()));
        let (client, calls, handle) = peer(vec![
            (200, response(vec![vector(0)])),
            (429, json!({"success":false,"errors":[{"code":3036}]})),
            (200, response(vec![vector(0)])),
        ]);
        save_using(&root, settings(false), &client).await.unwrap();
        assert!(load(&root).unwrap().state == State::ActivePrimaryOnly);
        assert_eq!(
            load(&root).unwrap().primary.api_token,
            account('a').api_token
        );
        let mut replacement = settings(true);
        replacement.primary.api_token = "synthetic-replaced-primary".into();
        save_using(&root, replacement, &client).await.unwrap();
        let stored = load(&root).unwrap();
        assert!(stored.state == State::ActiveWithBackup);
        assert_eq!(stored.primary.api_token, "synthetic-replaced-primary");
        assert_eq!(stored.backups[0].api_token, account('b').api_token);
        handle.join().unwrap();
        assert_eq!(calls.lock().unwrap().len(), 3);
        // Draft edits need no external capability call and remain owner-readable.
        let mut draft = settings(false);
        draft.state = State::Draft;
        draft.primary.api_token = "synthetic-draft-edit".into();
        save_using(&root, draft, &client).await.unwrap();
        assert_eq!(
            load(&root).unwrap().primary.api_token,
            "synthetic-draft-edit"
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                fs::metadata(root.join(FILE)).unwrap().permissions().mode() & 0o777,
                0o600
            );
        }
        fs::remove_dir_all(root).unwrap();
    }
    #[tokio::test]
    async fn failover_only_eligible_same_native_request() {
        for (status, code, backup) in [
            (429, 3036, true),
            (403, 3023, true),
            (500, 0, true),
            (400, 5004, false),
            (403, 5016, false),
            (413, 3006, false),
        ] {
            let mut replies = vec![(status, json!({"success":false,"errors":[{"code":code}]}))];
            if backup {
                replies.push((200, response(vec![vector(0)])));
            }
            let (client, calls, handle) = peer(replies);
            let request = json!({"queries":["find screenshot capability"]});
            let result = client.embed(&settings(true), &request, 1).await;
            assert_eq!(result.is_ok(), backup, "status={status} code={code}");
            handle.join().unwrap();
            let calls = calls.lock().unwrap();
            assert_eq!(calls.len(), if backup { 2 } else { 1 });
            assert!(
                calls
                    .iter()
                    .all(|(path, body)| path.ends_with(MODEL) && body == &request)
            );
            if backup {
                assert!(calls[1].0.contains(&"b".repeat(32)));
            }
        }
        let (client, calls, h) = peer(vec![(200, response(vec![vector(0)]))]);
        assert_eq!(
            client
                .embed(&settings(false), &json!({"documents":["tool"]}), 1)
                .await
                .unwrap_or_else(|_| panic!("fixture primary"))
                .1,
            0
        );
        h.join().unwrap();
        assert_eq!(calls.lock().unwrap().len(), 1);
        let (client, calls, h) = peer(vec![
            (429, json!({"errors":[{"code":3036}]})),
            (429, json!({"errors":[{"code":3036}]})),
        ]);
        assert!(
            client
                .embed(&settings(true), &json!({"queries":["tool"]}), 1)
                .await
                .is_err()
        );
        h.join().unwrap();
        assert_eq!(calls.lock().unwrap().len(), 2);
    }
    #[tokio::test]
    async fn vectorize_query_failover_only_on_eligible_failure() {
        let success = json!({
            "success": true,
            "result": {
                "matches": [
                    {"metadata":{"memory_id":"memory-a"}}
                ]
            }
        });
        let primary = account('a');
        let backup = account('b');
        let indexes = [("primary", &primary), ("backup", &backup)];

        let (client, calls, handle) = peer(vec![
            (429, json!({"success":false,"errors":[{"code":10000}]})),
            (200, success.clone()),
        ]);
        let (ids, role) = match client
            .query_runner_memory_indexes(&indexes, "runner-a", &vector(0), 5)
            .await
        {
            Ok(result) => result,
            Err(_) => panic!("eligible primary failure should use backup Vectorize"),
        };
        handle.join().unwrap();
        assert_eq!(role, "backup");
        assert_eq!(ids, vec!["memory-a"]);
        {
            let calls = calls.lock().unwrap();
            assert_eq!(calls.len(), 2);
            assert!(calls[0].0.contains(&"a".repeat(32)));
            assert!(calls[1].0.contains(&"b".repeat(32)));
        }

        let (client, calls, handle) = peer(vec![(
            400,
            json!({"success":false,"errors":[{"code":5004}]}),
        )]);
        let failure = match client
            .query_runner_memory_indexes(&indexes, "runner-a", &vector(0), 5)
            .await
        {
            Err(failure) => failure,
            Ok(_) => panic!("invalid primary Vectorize request must not use backup"),
        };
        assert!(matches!(failure.availability, Unavailable::Invalid));
        assert_eq!(failure.http_status, Some(400));
        assert_eq!(failure.error_code, Some(5004));
        handle.join().unwrap();
        assert_eq!(calls.lock().unwrap().len(), 1);
    }

    #[tokio::test]
    async fn vectorize_upsert_uses_raw_ndjson_body() {
        let (client, calls, handle) = peer(vec![(
            200,
            json!({"success":true,"result":{"mutationId":"fixture-mutation"}}),
        )]);
        client
            .upsert_runner_memory_vectors(
                &account('a'),
                "runner-a",
                &[("memory-a".into(), "hash-a".into(), vector(0))],
            )
            .await
            .unwrap_or_else(|_| panic!("raw NDJSON upsert should succeed"));
        handle.join().unwrap();
        let calls = calls.lock().unwrap();
        assert_eq!(calls.len(), 1);
        assert!(calls[0].0.ends_with("/upsert"));
        assert!(
            calls[0].1.get("__raw").is_none(),
            "raw single-line NDJSON should be captured as its JSON row, not multipart bytes"
        );
        let row = &calls[0].1;
        assert_eq!(row["metadata"]["memory_id"], "memory-a");
        assert_eq!(row["metadata"]["content_hash"], "hash-a");
        assert_eq!(row["values"].as_array().map(Vec::len), Some(DIMENSIONS));
    }
    #[tokio::test]
    async fn native_paraphrase_and_unchanged_document_cache() {
        let docs = vec![
            Document {
                id: "lesson".into(),
                text: "Stop the daemon before removing its socket".into(),
            },
            Document {
                id: "other".into(),
                text: "Choose accessible colors".into(),
            },
        ];
        let lexical = lexical(&docs, "terminate service prior to unlinking endpoint");
        assert!(lexical.iter().all(|(_, s)| *s == 0.0));
        let (client, calls, h) = peer(vec![
            (200, response(vec![vector(0), vector(1)])),
            (200, response(vec![vector(0)])),
            (200, response(vec![vector(0)])),
        ]);
        let scope = uuid::Uuid::new_v4().to_string();
        let s = settings(false);
        for _ in 0..2 {
            let r = rank_using(
                (Path::new("/tmp/fixture"), &scope, "rev"),
                &docs,
                "terminate service prior to unlinking endpoint",
                vec![],
                &client,
                &s,
            )
            .await;
            assert_eq!(r.order[0], 0);
            assert_eq!(r.state["semantic"], "available");
        }
        h.join().unwrap();
        let c = calls.lock().unwrap();
        assert_eq!(c.len(), 3);
        assert!(c[0].1.get("documents").is_some());
        assert!(c[1].1.get("queries").is_some());
    }
    #[test]
    fn provider_usage_uses_cloudflare_metering_fields() {
        let usage = provider_usage(&json!({
            "usage": {
                "prompt_tokens": 23,
                "completion_tokens": 0,
                "total_tokens": 23,
                "neurons": 0.024715520981227323
            }
        }))
        .expect("provider usage");
        assert_eq!(usage.prompt_tokens, 23);
        assert!((usage.neurons - 0.024715520981227323).abs() < f64::EPSILON);
        assert!(provider_usage(&json!({"usage":{"prompt_tokens":23}})).is_none());
    }

    #[tokio::test]
    async fn usage_ledger_persists_exact_observed_metering_and_account_identity() {
        let root = std::env::temp_dir().join(format!("workers-ai-usage-{}", uuid::Uuid::new_v4()));
        let primary = account('a');
        record_usage(
            &root,
            "primary",
            &primary,
            3,
            Some(ProviderUsage {
                prompt_tokens: 42,
                neurons: 1.25,
            }),
        )
        .await
        .unwrap();
        record_usage(&root, "primary", &primary, 1, None)
            .await
            .unwrap();
        let usage = observed_usage(&root);
        assert!(usage.monitoring_started_unix_ms > 0);
        assert_eq!(usage.primary.account_id, primary.account_id);
        assert_eq!(usage.primary.requests, 2);
        assert_eq!(usage.primary.items, 4);
        assert_eq!(usage.primary.metered_requests, 1);
        assert_eq!(usage.primary.prompt_tokens, 42);
        assert_eq!(usage.primary.neurons, 1.25);
        assert_eq!(usage.primary.unmetered_requests, 1);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                fs::metadata(root.join(USAGE_FILE))
                    .unwrap()
                    .permissions()
                    .mode()
                    & 0o777,
                0o600
            );
        }

        let replacement = account('c');
        record_usage(
            &root,
            "primary",
            &replacement,
            1,
            Some(ProviderUsage {
                prompt_tokens: 7,
                neurons: 0.5,
            }),
        )
        .await
        .unwrap();
        let usage = observed_usage(&root);
        assert_eq!(usage.primary.account_id, replacement.account_id);
        assert_eq!(usage.primary.requests, 1);
        assert_eq!(usage.primary.prompt_tokens, 7);
        assert_eq!(usage.primary.neurons, 0.5);
        fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    async fn disclosure_refusal_does_not_read_settings_or_contact_backup() {
        let r = rank(
            Path::new("/nonexistent/fixture"),
            "private",
            "rev",
            &[Document {
                id: "private".into(),
                text: "secret fixture".into(),
            }],
            "query",
            vec![0],
            Disclosure::default(),
        )
        .await;
        assert_eq!(r.order, vec![0]);
        assert_eq!(r.state["reason"], "disclosure_not_admitted");
    }

    #[test]
    fn exact_legacy_sync_replaces_target_with_v7_registry_and_prunes_extras() {
        let root =
            std::env::temp_dir().join(format!("workers-ai-exact-sync-{}", uuid::Uuid::new_v4()));
        let source = root.join("source");
        let target = root.join("target");
        fs::create_dir_all(&source).unwrap();
        fs::create_dir_all(&target).unwrap();

        let source_settings = Settings {
            primary: Account {
                account_id: "a".repeat(32),
                api_token: "v7-primary".into(),
            },
            backups: vec![Account {
                account_id: "b".repeat(32),
                api_token: "v7-backup".into(),
            }],
            state: State::ActiveWithBackup,
        };
        persist_settings(&source, &source_settings).unwrap();
        let source_settings_before = fs::read(source.join(FILE)).unwrap();
        let source_vault_before = fs::read(source.join("vault.json")).unwrap();

        persist_settings(
            &target,
            &Settings {
                primary: Account {
                    account_id: "c".repeat(32),
                    api_token: "d8-primary".into(),
                },
                backups: vec![
                    Account {
                        account_id: "d".repeat(32),
                        api_token: "d8-backup-1".into(),
                    },
                    Account {
                        account_id: "e".repeat(32),
                        api_token: "d8-backup-2".into(),
                    },
                ],
                state: State::ActiveWithBackup,
            },
        )
        .unwrap();

        assert!(sync_legacy_accounts_exact(&target, &source).unwrap());
        let synced = load(&target).unwrap();
        assert_eq!(
            synced.primary.account_id,
            source_settings.primary.account_id
        );
        assert_eq!(synced.primary.api_token, source_settings.primary.api_token);
        assert_eq!(synced.backups.len(), 1);
        assert_eq!(
            synced.backups[0].account_id,
            source_settings.backups[0].account_id
        );
        assert_eq!(
            synced.backups[0].api_token,
            source_settings.backups[0].api_token
        );
        assert!(synced.state == source_settings.state);
        assert!(!crate::vault::contains(&target, &backup_credential_id(1)).unwrap());
        assert!(!sync_legacy_accounts_exact(&target, &source).unwrap());

        assert_eq!(fs::read(source.join(FILE)).unwrap(), source_settings_before);
        assert_eq!(
            fs::read(source.join("vault.json")).unwrap(),
            source_vault_before
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn legacy_account_import_preserves_active_primary_and_adds_missing_fallbacks_idempotently() {
        let root = std::env::temp_dir().join(format!("workers-ai-import-{}", uuid::Uuid::new_v4()));
        let source = root.join("source");
        let target = root.join("target");
        fs::create_dir_all(&source).unwrap();
        fs::create_dir_all(&target).unwrap();

        let primary_id = "a".repeat(32);
        let backup_id = "b".repeat(32);
        let source_settings = Settings {
            primary: Account {
                account_id: primary_id.clone(),
                api_token: "legacy-primary".into(),
            },
            backups: vec![Account {
                account_id: backup_id.clone(),
                api_token: "legacy-backup".into(),
            }],
            state: State::ActiveWithBackup,
        };
        persist_settings(&source, &source_settings).unwrap();
        let mut source_vault_entries = crate::vault::list(&source).unwrap();
        for entry in &mut source_vault_entries {
            entry.source_path = source
                .join("old-relocated-location")
                .join(entry.source_path.file_name().unwrap());
        }
        fs::write(
            source.join("vault.json"),
            serde_json::to_vec_pretty(&source_vault_entries).unwrap(),
        )
        .unwrap();
        let source_settings_before = fs::read(source.join(FILE)).unwrap();
        let source_vault_before = fs::read(source.join("vault.json")).unwrap();

        crate::vault::set_owner_value(
            &target,
            PRIMARY_CREDENTIAL,
            "cloudflare",
            "Cloudflare main API token",
            b"target-primary",
        )
        .unwrap();

        assert!(import_legacy_accounts(&target, &source, Some(&primary_id)).unwrap());
        let imported = load(&target).unwrap();
        assert_eq!(imported.primary.account_id, primary_id);
        assert_eq!(imported.primary.api_token, "target-primary");
        assert_eq!(imported.backups.len(), 1);
        assert_eq!(imported.backups[0].account_id, backup_id);
        assert_eq!(imported.backups[0].api_token, "legacy-backup");
        assert!(matches!(imported.state, State::ActiveWithBackup));
        assert!(
            !import_legacy_accounts(&target, &source, Some(&imported.primary.account_id)).unwrap()
        );
        assert_eq!(fs::read(source.join(FILE)).unwrap(), source_settings_before);
        assert_eq!(
            fs::read(source.join("vault.json")).unwrap(),
            source_vault_before
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn legacy_account_import_keeps_a_different_current_primary_and_appends_legacy_accounts() {
        let root = std::env::temp_dir().join(format!(
            "workers-ai-import-different-{}",
            uuid::Uuid::new_v4()
        ));
        let source = root.join("source");
        let target = root.join("target");
        fs::create_dir_all(&source).unwrap();
        fs::create_dir_all(&target).unwrap();

        persist_settings(
            &source,
            &Settings {
                primary: account('a'),
                backups: vec![account('b')],
                state: State::ActiveWithBackup,
            },
        )
        .unwrap();
        persist_settings(
            &target,
            &Settings {
                primary: Account {
                    account_id: "c".repeat(32),
                    api_token: "target-c".into(),
                },
                backups: Vec::new(),
                state: State::ActivePrimaryOnly,
            },
        )
        .unwrap();

        assert!(import_legacy_accounts(&target, &source, Some(&"c".repeat(32))).unwrap());
        let imported = load(&target).unwrap();
        assert_eq!(imported.primary.account_id, "c".repeat(32));
        assert_eq!(imported.primary.api_token, "target-c");
        assert_eq!(
            imported
                .backups
                .iter()
                .map(|entry| entry.account_id.clone())
                .collect::<Vec<_>>(),
            vec!["a".repeat(32), "b".repeat(32)]
        );
        assert!(matches!(imported.state, State::ActiveWithBackup));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn legacy_account_import_does_not_activate_a_draft_configuration() {
        let root =
            std::env::temp_dir().join(format!("workers-ai-import-draft-{}", uuid::Uuid::new_v4()));
        let source = root.join("source");
        let target = root.join("target");
        fs::create_dir_all(&source).unwrap();
        fs::create_dir_all(&target).unwrap();

        persist_settings(
            &source,
            &Settings {
                primary: account('a'),
                backups: vec![account('b')],
                state: State::Draft,
            },
        )
        .unwrap();

        assert!(import_legacy_accounts(&target, &source, None).unwrap());
        let imported = load(&target).unwrap();
        assert!(matches!(imported.state, State::Draft));
        assert_eq!(imported.primary.account_id, "a".repeat(32));
        assert_eq!(imported.backups[0].account_id, "b".repeat(32));
        fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    async fn remote_primary_promotion_reorders_accounts_and_vault_credentials() {
        let root =
            std::env::temp_dir().join(format!("workers-ai-promote-{}", uuid::Uuid::new_v4()));
        let mut initial = Settings {
            primary: Account {
                account_id: "a".repeat(32),
                api_token: "primary-a".into(),
            },
            backups: vec![
                Account {
                    account_id: "b".repeat(32),
                    api_token: "backup-b".into(),
                },
                Account {
                    account_id: "c".repeat(32),
                    api_token: "backup-c".into(),
                },
            ],
            state: State::Draft,
        };
        persist_settings(&root, &initial).unwrap();

        promote_remote_primary(&root, &"b".repeat(32), "backup-b-new")
            .await
            .unwrap();
        let promoted = load(&root).unwrap();
        assert_eq!(promoted.primary.account_id, "b".repeat(32));
        assert_eq!(promoted.primary.api_token, "backup-b-new");
        assert_eq!(
            promoted
                .backups
                .iter()
                .map(|account| account.account_id.clone())
                .collect::<Vec<_>>(),
            vec!["a".repeat(32), "c".repeat(32)]
        );
        assert_eq!(promoted.backups[0].api_token, "primary-a");
        assert_eq!(promoted.backups[1].api_token, "backup-c");

        initial = promoted;
        initial.backups.truncate(1);
        replace_backups(&root, initial.backups.clone())
            .await
            .unwrap();
        assert!(
            !crate::vault::contains(&root, &backup_credential_id(1)).unwrap(),
            "removed fallback credential must not remain in Vault"
        );
        fs::remove_dir_all(root).unwrap();
    }
}
