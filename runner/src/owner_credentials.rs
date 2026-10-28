//! Authenticated owner credential management only. Never registered as an MCP tool.
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::path::Path;

// No Debug: plaintext belongs only to the canonical authenticated owner surface.
#[derive(Serialize)]
pub struct OwnerCredential {
    pub id: String,
    pub provider: String,
    pub label: String,
    pub value: String,
}

pub fn snapshot(config: &Path) -> Result<Value> {
    crate::retrieval::migrate_credentials(config)?;
    let mut entries = crate::vault::list(config)?
        .into_iter()
        .map(|entry| {
            Ok(OwnerCredential {
                value: crate::vault::read(config, &entry.id)?,
                id: entry.id,
                provider: entry.provider,
                label: entry.label,
            })
        })
        .collect::<Result<Vec<_>>>()?;
    for (id, provider, label) in [
        (crate::core::GITHUB_CREDENTIAL_ID, "github", "GitHub token"),
        (
            crate::retrieval::PRIMARY_CREDENTIAL,
            "cloudflare",
            "Workers AI primary token",
        ),
        (
            crate::retrieval::BACKUP_CREDENTIAL,
            "cloudflare",
            "Workers AI backup token",
        ),
    ] {
        if !entries.iter().any(|entry| entry.id == id) {
            entries.push(OwnerCredential {
                id: id.into(),
                provider: provider.into(),
                label: label.into(),
                value: String::new(),
            });
        }
    }
    #[cfg(any(windows, test))]
    entries.extend(crate::remote_access::owner_credentials(config)?);
    Ok(json!({"entries":entries}))
}

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum Mutation {
    Save {
        id: String,
        provider: String,
        label: String,
        value: String,
    },
    ImportLegacy {
        directory: String,
    },
}

pub async fn mutate(config: &Path, mutation: Mutation) -> Result<()> {
    match mutation {
        Mutation::Save {
            id,
            provider,
            label,
            value,
        } => {
            if value.trim().is_empty() || value.chars().any(char::is_control) {
                bail!("Token must be nonempty and contain no control characters");
            }
            #[cfg(windows)]
            if id.starts_with("remote.") {
                return crate::remote_access::replace_owner_credential(config, &id, &value).await;
            }
            if id == crate::core::GITHUB_CREDENTIAL_ID {
                crate::core::set_github_credential(config, value.trim())
                    .await
                    .map_err(|_| anyhow::anyhow!("GitHub credential validation failed"))?;
            } else {
                if crate::vault::contains(config, &id)? {
                    crate::vault::replace_owner_value(config, &id, value.trim().as_bytes())?;
                } else {
                    crate::vault::set_owner_value(
                        config,
                        &id,
                        &provider,
                        &label,
                        value.trim().as_bytes(),
                    )?;
                }
            }
            Ok(())
        }
        Mutation::ImportLegacy { directory } => import_legacy(Path::new(&directory), config),
    }
}

fn legacy_token(provider: &str, value: String) -> Result<String> {
    if provider == "github" && value.trim().contains('\n') {
        let candidates = value
            .lines()
            .filter_map(|line| {
                let (key, value) = line.split_once(':').or_else(|| line.split_once('='))?;
                matches!(key.trim(), "password" | "token").then(|| value.trim().to_string())
            })
            .collect::<Vec<_>>();
        if candidates.len() != 1 {
            bail!("Legacy GitHub credential format requires explicit owner resolution");
        }
        return Ok(candidates[0].clone());
    }
    Ok(value.trim().to_string())
}

fn source_value(path: &Path) -> Result<String> {
    let bytes = std::fs::read(path).context("Legacy credential source unavailable")?;
    #[cfg(windows)]
    let bytes = if path.extension().is_some_and(|ext| ext == "dpapi") {
        crate::platform::unprotect_secret(&bytes)?
    } else {
        bytes
    };
    String::from_utf8(bytes).context("Legacy credential is not UTF-8")
}

fn source_path(directory: &Path, stored: &Path) -> std::path::PathBuf {
    #[cfg(windows)]
    {
        // WSL metadata contains native Linux absolute paths. Resolve them in the explicitly
        // selected WSL share, never against a Windows drive or a guessed distribution.
        let directory = directory.to_string_lossy();
        let share = directory
            .strip_prefix(r"\\wsl.localhost\")
            .or_else(|| directory.strip_prefix(r"\\?\UNC\wsl.localhost\"));
        if stored.to_string_lossy().starts_with('/') && share.is_some() {
            let prefix = share.unwrap().split('\\').next().unwrap_or_default();
            return std::path::PathBuf::from(format!(
                r"\\wsl.localhost\{}{}",
                prefix,
                stored.to_string_lossy().replace('/', r"\")
            ));
        }
    }
    let _ = directory;
    stored.to_path_buf()
}

/// Preflight every collision before writing. New DPAPI/private Vault copies preserve the old
/// source, identity order and values; rerunning is idempotent and never overwrites conflicts.
pub fn import_legacy(source: &Path, target: &Path) -> Result<()> {
    let source = std::fs::canonicalize(source).context("Legacy instance directory unavailable")?;
    if std::fs::canonicalize(target).ok().as_ref() == Some(&source) {
        bail!("Select a distinct legacy instance directory");
    }
    let mut values = Vec::new();
    for mut entry in crate::vault::list(&source)? {
        let token = legacy_token(
            &entry.provider,
            source_value(&source_path(&source, &entry.source_path))?,
        )?;
        if entry.id == "github.owner.git" && entry.provider == "github" {
            entry.id = crate::core::GITHUB_CREDENTIAL_ID.into();
        }
        if crate::vault::contains(target, &entry.id)?
            && crate::vault::read(target, &entry.id)? != token
        {
            bail!(
                "Legacy credential conflicts with an existing target credential; resolve it explicitly"
            );
        }
        if values
            .iter()
            .any(|(previous, value): &(crate::vault::Credential, String)| {
                previous.id == entry.id && value != &token
            })
        {
            bail!("Legacy credential aliases conflict; resolve them explicitly");
        }
        values.push((entry, token));
    }
    let ai = crate::retrieval::load(&source)?;
    for (id, account) in [
        (crate::retrieval::PRIMARY_CREDENTIAL, Some(&ai.primary)),
        (crate::retrieval::BACKUP_CREDENTIAL, ai.backup.as_ref()),
    ] {
        if let Some(account) = account.filter(|account| !account.api_token.is_empty()) {
            if values
                .iter()
                .any(|(entry, value)| entry.id == id && value != &account.api_token)
            {
                bail!("Legacy Workers AI source identities conflict; resolve them explicitly");
            }
        }
    }
    crate::retrieval::check_credential_import(target, &ai)?;
    #[cfg(any(windows, test))]
    crate::remote_access::check_profile_import(&source, target)?;
    for (entry, token) in values {
        if !crate::vault::contains(target, &entry.id)? {
            crate::vault::set_owner_value(
                target,
                &entry.id,
                &entry.provider,
                &entry.label,
                token.as_bytes(),
            )?;
        }
    }
    if source.join("workers-ai.json").exists() {
        crate::retrieval::import_settings(target, &ai)?;
    }
    #[cfg(any(windows, test))]
    crate::remote_access::import_profiles(&source, target)?;
    Ok(())
}
