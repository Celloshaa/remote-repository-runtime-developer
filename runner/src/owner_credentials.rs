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
    #[cfg(windows)]
    if !crate::vault::contains(config, crate::core::CLOUDFLARE_CREDENTIAL_ID)?
        && crate::remote_access::remote_configured(config)
        && let Ok(token) = crate::remote_access::active_api_credential(config)
    {
        crate::vault::set_owner_value(
            config,
            crate::core::CLOUDFLARE_CREDENTIAL_ID,
            "cloudflare",
            "Cloudflare main API token",
            token.as_bytes(),
        )?;
    }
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
        (
            crate::core::CLOUDFLARE_CREDENTIAL_ID,
            "cloudflare",
            "Cloudflare main API token",
        ),
        (
            crate::retrieval::BACKUP_CREDENTIAL,
            "cloudflare",
            "Workers AI backup token",
        ),
        (crate::core::GITHUB_CREDENTIAL_ID, "github", "GitHub token"),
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
    Remove {
        id: String,
    },
    SaveCloudflarePrimary {
        account_id: String,
        api_token: String,
    },
    ReplaceCloudflareBackups {
        backups: Vec<crate::retrieval::Account>,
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
                return Ok(());
            }
            if id == crate::core::CLOUDFLARE_CREDENTIAL_ID {
                bail!("Cloudflare primary changes require Account ID and API token together");
            }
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
            Ok(())
        }
        Mutation::Remove { id } => {
            if id != crate::retrieval::BACKUP_CREDENTIAL
                && !id.starts_with(crate::retrieval::BACKUP_CREDENTIAL_PREFIX)
            {
                bail!("Only Workers AI backup tokens can be removed");
            }
            if crate::vault::contains(config, &id)? {
                crate::vault::remove_owner_value(config, &id)?;
            }
            Ok(())
        }
        Mutation::SaveCloudflarePrimary {
            account_id,
            api_token,
        } => {
            let account_id = account_id.trim();
            let api_token = api_token.trim();
            if api_token.is_empty() || api_token.chars().any(char::is_control) {
                bail!("Token must be nonempty and contain no control characters");
            }
            let previous_remote = {
                #[cfg(windows)]
                {
                    if crate::remote_access::remote_configured(config) {
                        let configured_account = crate::observability::install(config)?
                            .account_id
                            .filter(|value| !value.trim().is_empty())
                            .context("Remote Cloudflare account is unavailable")?;
                        if !configured_account.eq_ignore_ascii_case(account_id) {
                            bail!(
                                "Changing the Primary Cloudflare account requires remote-access deployment"
                            );
                        }
                        Some(crate::remote_access::active_api_credential(config)?)
                    } else {
                        None
                    }
                }
                #[cfg(not(windows))]
                {
                    None::<String>
                }
            };

            #[cfg(windows)]
            if previous_remote.is_some() {
                crate::remote_access::replace_main_api_credential(config, api_token).await?;
            }

            let result = crate::retrieval::replace_primary(
                config,
                crate::retrieval::Account {
                    account_id: account_id.to_string(),
                    api_token: api_token.to_string(),
                },
            )
            .await;

            #[cfg(windows)]
            if let (Err(_), Some(previous)) = (&result, previous_remote.as_deref()) {
                let _ = crate::remote_access::replace_main_api_credential(config, previous).await;
            }
            result
        }
        Mutation::ReplaceCloudflareBackups { backups } => {
            crate::retrieval::replace_backups(config, backups).await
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
        let directory_text = directory.to_string_lossy();
        let share = directory_text
            .strip_prefix(r"\\wsl.localhost\")
            .or_else(|| directory_text.strip_prefix(r"\\?\UNC\wsl.localhost\"));
        if let Some(share) = share
            && stored.to_string_lossy().starts_with('/')
        {
            let prefix = share.split('\\').next().unwrap_or_default();
            return std::path::PathBuf::from(format!(
                r"\\wsl.localhost\{}{}",
                prefix,
                stored.to_string_lossy().replace('/', r"\")
            ));
        }

        // Older Windows installations can retain an absolute Vault metadata path after the
        // instance directory is moved. Never guess another directory: if that recorded path
        // is gone, rebase only the DPAPI backing filename into the explicitly selected legacy
        // instance's credentials directory. Existing recorded paths always win.
        if stored.is_file() {
            return stored.to_path_buf();
        }
        if stored
            .extension()
            .is_some_and(|extension| extension == "dpapi")
            && let Some(file_name) = stored.file_name()
        {
            let rebased = directory.join("credentials").join(file_name);
            if rebased.is_file() {
                return rebased;
            }
        }
    }
    let _ = directory;
    stored.to_path_buf()
}

pub fn sync_legacy_github_exact(source: &Path, target: &Path) -> Result<bool> {
    let source = std::fs::canonicalize(source).context("Legacy instance directory unavailable")?;
    if std::fs::canonicalize(target).ok().as_ref() == Some(&source) {
        return Ok(false);
    }

    let mut resolved: Option<String> = None;
    for entry in crate::vault::list(&source)? {
        if entry.provider != "github"
            || (entry.id != crate::core::GITHUB_CREDENTIAL_ID && entry.id != "github.owner.git")
        {
            continue;
        }
        let token = legacy_token(
            &entry.provider,
            source_value(&source_path(&source, &entry.source_path))?,
        )?;
        if let Some(previous) = resolved.as_ref()
            && previous != &token
        {
            bail!("Legacy GitHub credential aliases conflict; resolve them explicitly");
        }
        resolved = Some(token);
    }

    let Some(token) = resolved else {
        return Ok(false);
    };
    let changed = !crate::vault::contains(target, crate::core::GITHUB_CREDENTIAL_ID)?
        || crate::vault::read(target, crate::core::GITHUB_CREDENTIAL_ID)? != token;
    if !changed {
        return Ok(false);
    }

    crate::vault::set_owner_value(
        target,
        crate::core::GITHUB_CREDENTIAL_ID,
        "github",
        "Developer GitHub token",
        token.as_bytes(),
    )?;
    Ok(true)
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
    if !ai.primary.api_token.is_empty()
        && values.iter().any(|(entry, value)| {
            entry.id == crate::retrieval::PRIMARY_CREDENTIAL && value != &ai.primary.api_token
        })
    {
        bail!("Legacy Workers AI source identities conflict; resolve them explicitly");
    }
    for (index, account) in ai.backups.iter().enumerate() {
        let id = crate::retrieval::backup_credential_id(index);
        if !account.api_token.is_empty()
            && values
                .iter()
                .any(|(entry, value)| entry.id == id && value != &account.api_token)
        {
            bail!("Legacy Workers AI source identities conflict; resolve them explicitly");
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

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn legacy_source_path_rebases_only_missing_dpapi_backing_into_selected_instance() {
        let root = std::env::temp_dir().join(format!(
            "developer-owner-credential-rebase-{}",
            uuid::Uuid::new_v4()
        ));
        let source = root.join("selected");
        let stale = root
            .join("old-location")
            .join("credentials")
            .join("github.owner.dpapi");
        let rebased = source.join("credentials").join("github.owner.dpapi");
        std::fs::create_dir_all(rebased.parent().unwrap()).unwrap();
        std::fs::write(&rebased, b"protected-fixture").unwrap();

        assert_eq!(source_path(&source, &stale), rebased);

        std::fs::create_dir_all(stale.parent().unwrap()).unwrap();
        std::fs::write(&stale, b"existing-recorded-fixture").unwrap();
        assert_eq!(source_path(&source, &stale), stale);

        let missing_plain = root.join("old-location").join("credential.txt");
        assert_eq!(source_path(&source, &missing_plain), missing_plain);

        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn exact_legacy_github_sync_overwrites_target_and_preserves_source() {
        let root = std::env::temp_dir().join(format!(
            "developer-github-exact-sync-{}",
            uuid::Uuid::new_v4()
        ));
        let source = root.join("source");
        let target = root.join("target");
        std::fs::create_dir_all(&source).unwrap();
        std::fs::create_dir_all(&target).unwrap();

        crate::vault::set_owner_value(
            &source,
            crate::core::GITHUB_CREDENTIAL_ID,
            "github",
            "Developer GitHub token",
            b"v7-github-token",
        )
        .unwrap();
        crate::vault::set_owner_value(
            &target,
            crate::core::GITHUB_CREDENTIAL_ID,
            "github",
            "Developer GitHub token",
            b"stale-d8-github-token",
        )
        .unwrap();
        let source_vault_before = std::fs::read(source.join("vault.json")).unwrap();

        assert!(sync_legacy_github_exact(&source, &target).unwrap());
        assert_eq!(
            crate::vault::read(&target, crate::core::GITHUB_CREDENTIAL_ID).unwrap(),
            "v7-github-token"
        );
        assert!(!sync_legacy_github_exact(&source, &target).unwrap());
        assert_eq!(
            std::fs::read(source.join("vault.json")).unwrap(),
            source_vault_before
        );

        std::fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    async fn cloudflare_primary_mutation_persists_account_and_token_together() {
        let root = std::env::temp_dir().join(format!(
            "developer-owner-cloudflare-primary-{}",
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let account_id = "a".repeat(32);
        let api_token = "synthetic-primary-token".to_string();

        mutate(
            &root,
            Mutation::SaveCloudflarePrimary {
                account_id: account_id.clone(),
                api_token: api_token.clone(),
            },
        )
        .await
        .unwrap();

        let settings = crate::retrieval::load(&root).unwrap();
        assert_eq!(settings.primary.account_id, account_id);
        assert_eq!(settings.primary.api_token, api_token);
        assert_eq!(
            crate::vault::read(&root, crate::retrieval::PRIMARY_CREDENTIAL).unwrap(),
            "synthetic-primary-token"
        );
        assert!(
            crate::remote_access::owner_api_credential_configured(&root),
            "the canonical Vault credential must make first-run onboarding credential-ready before remote provisioning"
        );

        std::fs::remove_dir_all(root).unwrap();
    }
}
