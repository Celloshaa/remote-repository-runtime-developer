//! Stable credential identities with platform-native local secret protection.
//! Unix preserves owner-private source-file references. Windows imports values into a
//! user-bound DPAPI-protected Vault file. Values never enter tool results or Vault metadata.
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
#[cfg(unix)]
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};

const INDEX: &str = "vault.json";

pub fn credential_header(name: &str) -> bool {
    matches!(
        name.to_ascii_lowercase().as_str(),
        "authorization" | "proxy-authorization" | "cookie" | "x-api-key" | "x-goog-api-key"
    )
}

pub fn credential_environment(name: &str) -> bool {
    let segment_secret = name
        .split(|character: char| !character.is_ascii_alphanumeric())
        .filter(|segment| !segment.is_empty())
        .any(|segment| {
            matches!(
                segment.to_ascii_uppercase().as_str(),
                "KEY"
                    | "TOKEN"
                    | "SECRET"
                    | "PASSWORD"
                    | "PASSWD"
                    | "CREDENTIAL"
                    | "AUTH"
                    | "COOKIE"
            )
        });
    if segment_secret {
        return true;
    }
    let lower = name.to_ascii_lowercase();
    if matches!(lower.as_str(), "authorization" | "proxyauthorization") {
        return true;
    }
    [
        "Key",
        "Token",
        "Secret",
        "Password",
        "Passwd",
        "Credential",
        "Auth",
        "Cookie",
    ]
    .iter()
    .any(|suffix| name.ends_with(suffix))
        || [
            "TOKEN",
            "SECRET",
            "PASSWORD",
            "PASSWD",
            "CREDENTIAL",
            "AUTH",
            "COOKIE",
        ]
        .iter()
        .any(|suffix| name.ends_with(suffix))
}

/// One-time lossless migration of legacy literal headers. No provider credential is
/// created, rotated or changed. Unix preserves owner-private source files; Windows
/// imports the exact value into the user-bound DPAPI Vault without persisting plaintext.
pub fn reconcile_runtime(config_dir: &Path) -> Result<()> {
    let path = config_dir.join("runtime.json");
    let bytes = fs::read(&path).context("cannot read runtime configuration")?;
    let mut runtime: Value =
        serde_json::from_slice(crate::core::runtime_config::json_bytes(&bytes))
            .context("invalid runtime configuration")?;
    let mut changed = false;
    if let Some(servers) = runtime.get_mut("servers").and_then(Value::as_object_mut) {
        for (server_name, server) in servers {
            let Some(headers) = server.get("http_headers").and_then(Value::as_object) else {
                continue;
            };
            let secrets = headers
                .iter()
                .filter(|(name, _)| credential_header(name))
                .map(|(name, value)| (name.clone(), value.clone()))
                .collect::<Vec<_>>();
            for (header, value) in secrets {
                let value = value
                    .as_str()
                    .context("credential header must be a string")?;
                let id = format!("remote.{server_name}.{}", header.to_ascii_lowercase());
                identity(&id)?;
                #[cfg(unix)]
                {
                    let source = config_dir.join("credentials").join(&id);
                    fs::create_dir_all(source.parent().unwrap())?;
                    fs::set_permissions(
                        source.parent().unwrap(),
                        fs::Permissions::from_mode(0o700),
                    )?;
                    let mut options = OpenOptions::new();
                    options.write(true).create_new(true).mode(0o600);
                    match options.open(&source) {
                        Ok(mut file) => {
                            file.write_all(value.as_bytes())?;
                            file.sync_all()?;
                        }
                        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
                            private_file(&source)?;
                            if fs::read_to_string(&source)? != value {
                                bail!("legacy credential conflicts with existing Vault identity");
                            }
                        }
                        Err(error) => return Err(error.into()),
                    }
                    register(
                        config_dir,
                        Credential {
                            id: id.clone(),
                            provider: server_name.clone(),
                            label: format!("{server_name} / {header}"),
                            source_path: source,
                        },
                    )?;
                }
                #[cfg(windows)]
                register_windows_value(
                    config_dir,
                    id.clone(),
                    server_name.clone(),
                    format!("{server_name} / {header}"),
                    value.as_bytes(),
                )?;
                server
                    .get_mut("http_headers")
                    .unwrap()
                    .as_object_mut()
                    .unwrap()
                    .remove(&header);
                let references = server
                    .as_object_mut()
                    .context("invalid server")?
                    .entry("http_header_credentials")
                    .or_insert_with(|| json!({}))
                    .as_object_mut()
                    .context("invalid credential references")?;
                if references
                    .get(&header)
                    .is_some_and(|existing| existing != &json!(id))
                {
                    bail!("literal credential conflicts with configured reference");
                }
                references.insert(header, json!(id));
                changed = true;
            }
        }
    }
    if changed {
        let temporary = config_dir.join(format!(".runtime-vault-{}.tmp", uuid::Uuid::new_v4()));
        let mut options = OpenOptions::new();
        options.create_new(true).write(true);
        #[cfg(unix)]
        options.mode(0o600);
        let mut file = options.open(&temporary)?;
        file.write_all(&serde_json::to_vec_pretty(&runtime)?)?;
        file.sync_all()?;
        fs::rename(temporary, path)?;
    }
    Ok(())
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Credential {
    pub id: String,
    pub provider: String,
    pub label: String,
    pub source_path: PathBuf,
}

fn identity(id: &str) -> Result<()> {
    if id.is_empty()
        || !id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    {
        bail!("credential identity must contain only letters, numbers, dot, dash or underscore");
    }
    Ok(())
}

pub fn list(config_dir: &Path) -> Result<Vec<Credential>> {
    match fs::read(config_dir.join(INDEX)) {
        Ok(bytes) => serde_json::from_slice(&bytes).context("invalid Vault metadata"),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(e).context("cannot read Vault metadata"),
    }
}

fn private_file(path: &Path) -> Result<()> {
    let metadata = fs::metadata(path).context("credential file is unavailable")?;
    if !metadata.is_file() {
        bail!("credential source must be a regular file");
    }
    #[cfg(unix)]
    if metadata.permissions().mode() & 0o077 != 0 {
        bail!("credential source must be owner-only");
    }
    Ok(())
}

fn lock_vault(config_dir: &Path) -> Result<crate::platform::ExclusiveFileLock> {
    fs::create_dir_all(config_dir)?;
    let lock_path = config_dir.join("vault.lock");
    let lock = OpenOptions::new()
        .create(true)
        .read(true)
        .write(true)
        .truncate(false)
        .open(&lock_path)?;
    #[cfg(unix)]
    fs::set_permissions(&lock_path, fs::Permissions::from_mode(0o600))?;
    crate::platform::ExclusiveFileLock::new(lock, "cannot lock Vault")
}

fn write_index(config_dir: &Path, entries: &[Credential]) -> Result<()> {
    let temporary = config_dir.join(format!(".vault-{}.tmp", uuid::Uuid::new_v4()));
    let mut options = OpenOptions::new();
    options.create_new(true).write(true);
    #[cfg(unix)]
    options.mode(0o600);
    let mut file = options.open(&temporary)?;
    file.write_all(&serde_json::to_vec_pretty(entries)?)?;
    file.sync_all()?;
    fs::rename(temporary, config_dir.join(INDEX))?;
    Ok(())
}

pub fn contains(config_dir: &Path, id: &str) -> Result<bool> {
    identity(id)?;
    Ok(list(config_dir)?
        .iter()
        .any(|credential| credential.id == id))
}

fn owner_secret_path(config_dir: &Path, id: &str) -> PathBuf {
    #[cfg(windows)]
    {
        windows_secret_path(config_dir, id)
    }
    #[cfg(unix)]
    {
        config_dir.join("credentials").join(id)
    }
}

pub fn set_owner_value(
    config_dir: &Path,
    id: &str,
    provider: &str,
    label: &str,
    plaintext: &[u8],
) -> Result<()> {
    write_owner_value(config_dir, id, provider, label, plaintext, false)
}

/// Explicit owner replacement may move an imported reference into the local protected Vault.
/// Preserve the original source file and identity metadata; local-setting writers stay strict.
pub fn replace_owner_value(config_dir: &Path, id: &str, plaintext: &[u8]) -> Result<()> {
    let entry = list(config_dir)?
        .into_iter()
        .find(|entry| entry.id == id)
        .context("Credential identity unavailable")?;
    write_owner_value(
        config_dir,
        id,
        &entry.provider,
        &entry.label,
        plaintext,
        true,
    )
}

fn write_owner_value(
    config_dir: &Path,
    id: &str,
    provider: &str,
    label: &str,
    plaintext: &[u8],
    migrate_reference: bool,
) -> Result<()> {
    identity(id)?;
    if provider.trim().is_empty() || label.trim().is_empty() || plaintext.is_empty() {
        bail!("owner credential metadata and value must be nonempty");
    }
    let _lock = lock_vault(config_dir)?;
    let mut entries = list(config_dir)?;
    let expected_path = owner_secret_path(config_dir, id);
    let existing = entries.iter().position(|credential| credential.id == id);
    if let Some(index) = existing {
        let credential = &entries[index];
        if credential.provider != provider
            || credential.label != label
            || (!migrate_reference && credential.source_path != expected_path)
        {
            bail!("credential identity is not owned by this local setting");
        }
    }

    fs::create_dir_all(
        expected_path
            .parent()
            .context("owner credential path has no parent")?,
    )?;
    #[cfg(unix)]
    fs::set_permissions(
        expected_path.parent().unwrap(),
        fs::Permissions::from_mode(0o700),
    )?;

    #[cfg(windows)]
    let stored = crate::platform::protect_secret(plaintext)?;
    #[cfg(unix)]
    let stored = plaintext.to_vec();

    let temporary = expected_path.with_file_name(format!(
        ".{}.{}.tmp",
        expected_path
            .file_name()
            .and_then(|value| value.to_str())
            .unwrap_or("credential"),
        uuid::Uuid::new_v4()
    ));
    let mut options = OpenOptions::new();
    options.create_new(true).write(true);
    #[cfg(unix)]
    options.mode(0o600);
    let mut file = options.open(&temporary)?;
    file.write_all(&stored)?;
    file.sync_all()?;
    crate::platform::replace_file(&temporary, &expected_path)?;
    private_file(&expected_path)?;

    if existing.is_none() {
        entries.push(Credential {
            id: id.to_string(),
            provider: provider.to_string(),
            label: label.to_string(),
            source_path: expected_path,
        });
        write_index(config_dir, &entries)?;
    } else if let Some(index) = existing
        && entries[index].source_path != expected_path
    {
        entries[index].source_path = expected_path;
        write_index(config_dir, &entries)?;
    }
    Ok(())
}

pub fn remove_owner_value(config_dir: &Path, id: &str) -> Result<()> {
    identity(id)?;
    let _lock = lock_vault(config_dir)?;
    let mut entries = list(config_dir)?;
    let Some(index) = entries.iter().position(|credential| credential.id == id) else {
        return Ok(());
    };
    let expected_path = owner_secret_path(config_dir, id);
    if entries[index].source_path != expected_path {
        bail!("credential identity is not owned by this local setting");
    }
    match fs::remove_file(&expected_path) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(error).context("cannot remove owner credential"),
    }
    entries.remove(index);
    write_index(config_dir, &entries)
}

#[cfg(windows)]
fn windows_secret_path(config_dir: &Path, id: &str) -> PathBuf {
    config_dir.join("credentials").join(format!("{id}.dpapi"))
}

#[cfg(windows)]
fn register_windows_value(
    config_dir: &Path,
    id: String,
    provider: String,
    label: String,
    plaintext: &[u8],
) -> Result<()> {
    identity(&id)?;
    let _lock = lock_vault(config_dir)?;
    let mut entries = list(config_dir)?;
    let protected_path = windows_secret_path(config_dir, &id);

    if let Some(existing) = entries.iter().find(|credential| credential.id == id) {
        if existing.provider != provider
            || existing.label != label
            || existing.source_path != protected_path
        {
            bail!(
                "credential identity already exists; replacement and credential permission changes are owner-only"
            );
        }
        private_file(&existing.source_path)?;
        let protected =
            fs::read(&existing.source_path).context("cannot read Windows protected credential")?;
        let existing_plaintext = crate::platform::unprotect_secret(&protected)?;
        if existing_plaintext != plaintext {
            bail!(
                "credential identity already exists; replacement and credential permission changes are owner-only"
            );
        }
        return Ok(());
    }

    fs::create_dir_all(
        protected_path
            .parent()
            .context("Windows credential path has no parent")?,
    )?;
    if protected_path.exists() {
        private_file(&protected_path)?;
        let protected = fs::read(&protected_path)
            .context("cannot read orphaned Windows protected credential")?;
        let existing_plaintext = crate::platform::unprotect_secret(&protected)?;
        if existing_plaintext != plaintext {
            bail!("Windows protected credential path conflicts with the requested Vault identity");
        }
        entries.push(Credential {
            id,
            provider,
            label,
            source_path: protected_path,
        });
        return write_index(config_dir, &entries);
    }
    let protected = crate::platform::protect_secret(plaintext)?;
    let temporary = protected_path.with_file_name(format!(
        ".{}.{}.tmp",
        protected_path
            .file_name()
            .and_then(|value| value.to_str())
            .unwrap_or("credential"),
        uuid::Uuid::new_v4()
    ));
    let mut file = OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&temporary)?;
    file.write_all(&protected)?;
    file.sync_all()?;
    fs::rename(&temporary, &protected_path)?;

    entries.push(Credential {
        id,
        provider,
        label,
        source_path: protected_path,
    });
    write_index(config_dir, &entries)
}

pub fn read(config_dir: &Path, id: &str) -> Result<String> {
    identity(id)?;
    let credential = list(config_dir)?
        .into_iter()
        .find(|c| c.id == id)
        .with_context(|| format!("credential {id:?} is not registered in Vault"))?;
    #[cfg(windows)]
    let source_path = if credential.source_path.is_file() {
        credential.source_path.clone()
    } else {
        let relocated = windows_secret_path(config_dir, id);
        if relocated.is_file() {
            relocated
        } else {
            credential.source_path.clone()
        }
    };
    #[cfg(unix)]
    let source_path = credential.source_path.clone();

    private_file(&source_path)?;

    #[cfg(unix)]
    let bytes = fs::read(&source_path).context("cannot read credential source")?;
    #[cfg(windows)]
    let bytes = {
        let protected =
            fs::read(&source_path).context("cannot read Windows protected credential")?;
        crate::platform::unprotect_secret(&protected)?
    };

    let value = std::str::from_utf8(&bytes).context("credential source is not UTF-8")?;
    let value = value.trim();
    if value.is_empty() {
        bail!("credential source is empty");
    }
    Ok(value.to_string())
}

pub fn register(config_dir: &Path, credential: Credential) -> Result<()> {
    identity(&credential.id)?;
    if credential.provider.trim().is_empty() || credential.label.trim().is_empty() {
        bail!("credential provider and label must be nonempty");
    }
    if !credential.source_path.is_absolute() {
        bail!("credential source path must be absolute");
    }
    private_file(&credential.source_path)?;

    #[cfg(windows)]
    {
        let plaintext =
            fs::read(&credential.source_path).context("cannot read credential source")?;
        register_windows_value(
            config_dir,
            credential.id,
            credential.provider,
            credential.label,
            &plaintext,
        )
    }

    #[cfg(unix)]
    {
        let _lock = lock_vault(config_dir)?;
        let mut entries = list(config_dir)?;
        if let Some(existing) = entries.iter().find(|c| c.id == credential.id) {
            if existing.source_path == credential.source_path
                && existing.provider == credential.provider
                && existing.label == credential.label
            {
                return Ok(());
            }
            bail!(
                "credential identity already exists; replacement and credential permission changes are owner-only"
            );
        }
        // Existing owner files stay in place and byte-for-byte unchanged. No token-management API exists.
        entries.push(credential);
        write_index(config_dir, &entries)
    }
}

pub fn manage(config_dir: &Path, args: &Map<String, Value>) -> Result<Value> {
    match args.get("action").and_then(Value::as_str) {
        Some("list") if args.len() == 1 => Ok(json!({"credentials":list(config_dir)?})),
        Some("register") => {
            let mut record = args.clone();
            record.remove("action");
            let credential: Credential = serde_json::from_value(Value::Object(record))
                .context("invalid credential metadata")?;
            register(config_dir, credential)?;
            Ok(json!({"registered":true}))
        }
        _ => bail!("manage_credentials requires action list or register"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn references_preserve_credentials_and_do_not_expose_values() {
        let root = std::env::temp_dir().join(format!("vault-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&root).unwrap();
        let source = root.join("cloudflare.token");
        fs::write(&source, "secret-sentinel").unwrap();
        #[cfg(unix)]
        fs::set_permissions(&source, fs::Permissions::from_mode(0o600)).unwrap();
        let record = Credential {
            id: "cloudflare.owner".into(),
            provider: "cloudflare".into(),
            label: "Immutable existing owner credential".into(),
            source_path: source.clone(),
        };
        register(&root, record.clone()).unwrap();
        register(&root, record.clone()).unwrap();
        #[cfg(windows)]
        {
            let registered = list(&root).unwrap();
            assert_eq!(registered.len(), 1);
            assert_ne!(registered[0].source_path, source);
            assert_eq!(
                registered[0]
                    .source_path
                    .extension()
                    .and_then(|value| value.to_str()),
                Some("dpapi")
            );
            let protected = fs::read(&registered[0].source_path).unwrap();
            assert!(
                !protected
                    .windows(b"secret-sentinel".len())
                    .any(|window| window == b"secret-sentinel")
            );
        }
        assert_eq!(read(&root, "cloudflare.owner").unwrap(), "secret-sentinel");
        assert!(
            !manage(&root, json!({"action":"list"}).as_object().unwrap())
                .unwrap()
                .to_string()
                .contains("secret-sentinel")
        );
        let mut replacement = record;
        replacement.label = "replacement".into();
        assert!(register(&root, replacement).is_err());
        assert_eq!(fs::read_to_string(source).unwrap(), "secret-sentinel");
        assert!(read(&root, "../bad").is_err());
        fs::remove_dir_all(root).unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn orphaned_dpapi_blob_is_reconciled_without_replacing_secret() {
        let root = std::env::temp_dir().join(format!("vault-orphan-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(root.join("credentials")).unwrap();
        let id = "orphan.example";
        let protected_path = windows_secret_path(&root, id);
        let protected = crate::platform::protect_secret(b"secret-sentinel").unwrap();
        fs::write(&protected_path, &protected).unwrap();

        register_windows_value(
            &root,
            id.to_string(),
            "example".to_string(),
            "Example credential".to_string(),
            b"secret-sentinel",
        )
        .unwrap();

        let entries = list(&root).unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].source_path, protected_path);
        assert_eq!(read(&root, id).unwrap(), "secret-sentinel");
        assert!(
            register_windows_value(
                &root,
                id.to_string(),
                "example".to_string(),
                "Example credential".to_string(),
                b"different-secret",
            )
            .is_err()
        );

        fs::remove_dir_all(root).unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn relocated_windows_vault_reads_canonical_secret_without_rewriting_metadata() {
        let root = std::env::temp_dir().join(format!("vault-relocated-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&root).unwrap();
        let id = "relocated.example";
        set_owner_value(
            &root,
            id,
            "example",
            "Relocated credential",
            b"secret-sentinel",
        )
        .unwrap();

        let mut entries = list(&root).unwrap();
        entries[0].source_path = root.join("old-location").join(format!("{id}.dpapi"));
        write_index(&root, &entries).unwrap();
        let metadata_before = fs::read(root.join(INDEX)).unwrap();

        assert_eq!(read(&root, id).unwrap(), "secret-sentinel");
        assert_eq!(fs::read(root.join(INDEX)).unwrap(), metadata_before);
        fs::remove_dir_all(root).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn explicit_owner_replacement_preserves_legacy_source_and_strict_writer() {
        let root = std::env::temp_dir().join(format!("vault-owner-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&root).unwrap();
        let source = root.join("original.secret");
        fs::write(&source, "original-synthetic").unwrap();
        fs::set_permissions(&source, fs::Permissions::from_mode(0o600)).unwrap();
        register(
            &root,
            Credential {
                id: "fixture.owner".into(),
                provider: "fixture".into(),
                label: "Legacy owner".into(),
                source_path: source.clone(),
            },
        )
        .unwrap();
        assert!(
            set_owner_value(
                &root,
                "fixture.owner",
                "fixture",
                "Legacy owner",
                b"replacement-synthetic"
            )
            .is_err()
        );
        replace_owner_value(&root, "fixture.owner", b"replacement-synthetic").unwrap();
        assert_eq!(
            read(&root, "fixture.owner").unwrap(),
            "replacement-synthetic"
        );
        assert_eq!(fs::read_to_string(&source).unwrap(), "original-synthetic");
        let entry = list(&root).unwrap().remove(0);
        assert_eq!(entry.label, "Legacy owner");
        assert_eq!(entry.provider, "fixture");
        assert_ne!(entry.source_path, source);
        assert!(
            !fs::read_to_string(root.join("vault.json"))
                .unwrap()
                .contains("replacement-synthetic")
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn legacy_headers_migrate_losslessly_and_repeatedly() {
        let root = std::env::temp_dir().join(format!("vault-migration-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&root).unwrap();
        let path = root.join("runtime.json");
        fs::write(&path, json!({"servers":{"stitch":{"url":"https://example.test/mcp","http_headers":{"X-Goog-Api-Key":"sentinel","X-Client":"Developer"}}},"projects":{"keep":{"repository":"/keep"}}}).to_string()).unwrap();
        reconcile_runtime(&root).unwrap();
        let migrated = fs::read(&path).unwrap();
        assert!(!String::from_utf8_lossy(&migrated).contains("sentinel"));
        let config: Value = serde_json::from_slice(&migrated).unwrap();
        assert_eq!(config["projects"]["keep"]["repository"], "/keep");
        assert_eq!(
            config["servers"]["stitch"]["http_headers"]["X-Client"],
            "Developer"
        );
        assert_eq!(
            read(&root, "remote.stitch.x-goog-api-key").unwrap(),
            "sentinel"
        );
        reconcile_runtime(&root).unwrap();
        assert_eq!(fs::read(path).unwrap(), migrated);
        fs::remove_dir_all(root).unwrap();
    }
}
