//! Machine-local portable Artifact Inventory.
//!
//! The inventory is intentionally small: explicit registrations, known portable roots, and
//! Developer component downloads. It does not crawl disks or own artifact bytes.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Read;
use std::path::{Component, Path, PathBuf};

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};

const SCHEMA: u32 = 1;
const INVENTORY_FILE: &str = "inventory.json";
const MEDIA_ROOT_FILE: &str = "media-root.json";
const PORTABLE_MANIFEST: &str = "artifacts/manifest.json";

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
struct Inventory {
    schema: u32,
    #[serde(default)]
    roots: Vec<RootRecord>,
    #[serde(default)]
    artifacts: Vec<ArtifactRecord>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
struct RootRecord {
    root: String,
    provenance: String,
    indexed_at: u64,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
struct ArtifactRecord {
    id: String,
    #[serde(default)]
    version: Option<String>,
    #[serde(default)]
    sha256: Option<String>,
    path: String,
    package_type: String,
    provenance: String,
    #[serde(default)]
    source_root: Option<String>,
    #[serde(default)]
    relative_path: Option<String>,
    registered_at: u64,
}

#[derive(Clone, Debug)]
pub(crate) struct RegisteredArtifact {
    pub id: String,
    pub path: PathBuf,
    pub sha256: Option<String>,
    pub package_type: String,
    pub relative_path: Option<String>,
    pub stale: bool,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
struct PortableManifest {
    schema: u32,
    #[serde(default)]
    artifacts: Vec<PortableArtifact>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
struct PortableArtifact {
    id: String,
    #[serde(default)]
    version: Option<String>,
    #[serde(default)]
    sha256: Option<String>,
    relative_path: String,
    package_type: String,
    provenance: String,
}

#[derive(Clone, Debug, Deserialize)]
struct MediaRoot {
    schema: u32,
    root: String,
    #[serde(default)]
    provenance: String,
}

fn root(config_dir: &Path) -> PathBuf {
    config_dir.join("artifacts")
}

fn inventory_path(config_dir: &Path) -> PathBuf {
    root(config_dir).join(INVENTORY_FILE)
}

fn now_millis() -> u64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|value| value.as_millis() as u64)
        .unwrap_or_default()
}

fn sha256_file(path: &Path) -> Result<String> {
    let mut file =
        fs::File::open(path).with_context(|| format!("cannot read {}", path.display()))?;
    let mut digest = Sha256::new();
    let mut buffer = [0_u8; 128 * 1024];
    loop {
        let count = file.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        digest.update(&buffer[..count]);
    }
    Ok(digest
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect())
}

fn normalize_digest(value: &str) -> Result<String> {
    let value = value.trim().to_ascii_lowercase();
    if value.len() != 64 || !value.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        bail!("artifact SHA-256 must contain exactly 64 hexadecimal characters");
    }
    Ok(value)
}

fn require_absolute_existing(path: &Path) -> Result<PathBuf> {
    if !path.is_absolute() {
        bail!("artifact path must be absolute");
    }
    if !path.exists() {
        bail!("artifact path does not exist: {}", path.display());
    }
    Ok(path.to_path_buf())
}

fn safe_relative(value: &str) -> Result<PathBuf> {
    let path = PathBuf::from(value);
    if path.as_os_str().is_empty() || path.is_absolute() {
        bail!("portable artifact relative_path must be a non-empty relative path");
    }
    if path.components().any(|part| {
        matches!(
            part,
            Component::ParentDir | Component::RootDir | Component::Prefix(_)
        )
    }) {
        bail!("portable artifact relative_path escapes its media root");
    }
    Ok(path)
}

fn load(config_dir: &Path) -> Result<Inventory> {
    let path = inventory_path(config_dir);
    if !path.is_file() {
        return Ok(Inventory {
            schema: SCHEMA,
            roots: Vec::new(),
            artifacts: Vec::new(),
        });
    }
    let inventory: Inventory = serde_json::from_slice(
        &fs::read(&path).with_context(|| format!("cannot read {}", path.display()))?,
    )
    .with_context(|| format!("{} is not a valid Artifact Inventory", path.display()))?;
    if inventory.schema != SCHEMA {
        bail!(
            "Artifact Inventory schema {} is unsupported",
            inventory.schema
        );
    }
    Ok(inventory)
}

fn save(config_dir: &Path, inventory: &Inventory) -> Result<()> {
    let directory = root(config_dir);
    fs::create_dir_all(&directory)?;
    let path = inventory_path(config_dir);
    let temp = directory.join(format!(".inventory-{}.tmp", uuid::Uuid::new_v4().simple()));
    let mut text = serde_json::to_string_pretty(inventory)?;
    text.push('\n');
    fs::write(&temp, text)?;
    crate::platform::replace_file(&temp, &path)
}

fn artifact_view(record: &ArtifactRecord) -> Value {
    let path = PathBuf::from(&record.path);
    let stale = !path.exists()
        || record.sha256.as_deref().is_some_and(|expected| {
            path.is_file()
                && sha256_file(&path)
                    .map(|actual| actual != expected)
                    .unwrap_or(true)
        });
    json!({
        "id": record.id,
        "version": record.version,
        "sha256": record.sha256,
        "path": record.path,
        "package_type": record.package_type,
        "provenance": record.provenance,
        "source_root": record.source_root,
        "relative_path": record.relative_path,
        "stale": stale,
    })
}

pub(crate) fn registered_snapshots(
    config_dir: &Path,
) -> Result<BTreeMap<String, RegisteredArtifact>> {
    let inventory = load(config_dir)?;
    Ok(inventory
        .artifacts
        .into_iter()
        .map(|record| {
            let path = PathBuf::from(&record.path);
            let stale = !path.exists()
                || record.sha256.as_deref().is_some_and(|expected| {
                    path.is_file()
                        && sha256_file(&path)
                            .map(|actual| actual != expected)
                            .unwrap_or(true)
                });
            (
                record.id.clone(),
                RegisteredArtifact {
                    id: record.id,
                    path,
                    sha256: record.sha256,
                    package_type: record.package_type,
                    relative_path: record.relative_path,
                    stale,
                },
            )
        })
        .collect())
}

pub(crate) fn registered_snapshot(
    config_dir: &Path,
    id: &str,
) -> Result<Option<RegisteredArtifact>> {
    let inventory = load(config_dir)?;
    let record = inventory
        .artifacts
        .iter()
        .find(|record| record.id == id)
        .cloned();
    Ok(record.map(|record| {
        let path = PathBuf::from(&record.path);
        let stale = !path.exists()
            || record.sha256.as_deref().is_some_and(|expected| {
                path.is_file()
                    && sha256_file(&path)
                        .map(|actual| actual != expected)
                        .unwrap_or(true)
            });
        RegisteredArtifact {
            id: record.id,
            path,
            sha256: record.sha256,
            package_type: record.package_type,
            relative_path: record.relative_path,
            stale,
        }
    }))
}

pub(crate) fn registered(config_dir: &Path, id: &str) -> Result<Option<RegisteredArtifact>> {
    let mut inventory = load(config_dir)?;
    refresh_known_roots(config_dir, &mut inventory);
    let record = inventory
        .artifacts
        .iter()
        .find(|record| record.id == id)
        .cloned();
    save(config_dir, &inventory)?;
    Ok(record.map(|record| {
        let path = PathBuf::from(&record.path);
        let stale = !path.exists()
            || record.sha256.as_deref().is_some_and(|expected| {
                path.is_file()
                    && sha256_file(&path)
                        .map(|actual| actual != expected)
                        .unwrap_or(true)
            });
        RegisteredArtifact {
            id: record.id,
            path,
            sha256: record.sha256,
            package_type: record.package_type,
            relative_path: record.relative_path,
            stale,
        }
    }))
}

fn upsert(inventory: &mut Inventory, record: ArtifactRecord) -> bool {
    if let Some(existing) = inventory
        .artifacts
        .iter_mut()
        .find(|item| item.id == record.id)
    {
        let changed = existing.version != record.version
            || existing.sha256 != record.sha256
            || existing.path != record.path
            || existing.package_type != record.package_type
            || existing.provenance != record.provenance
            || existing.source_root != record.source_root
            || existing.relative_path != record.relative_path;
        *existing = record;
        changed
    } else {
        inventory.artifacts.push(record);
        true
    }
}

fn read_manifest(media_root: &Path) -> Result<PortableManifest> {
    let path = media_root.join(PORTABLE_MANIFEST);
    let manifest: PortableManifest = serde_json::from_slice(
        &fs::read(&path).with_context(|| format!("cannot read {}", path.display()))?,
    )
    .with_context(|| {
        format!(
            "{} is not a valid portable artifact manifest",
            path.display()
        )
    })?;
    if manifest.schema != SCHEMA {
        bail!(
            "portable artifact manifest schema {} is unsupported",
            manifest.schema
        );
    }
    Ok(manifest)
}

fn index_root_into(
    inventory: &mut Inventory,
    media_root: &Path,
    provenance: &str,
) -> Result<usize> {
    let media_root = require_absolute_existing(media_root)?;
    if !media_root.is_dir() {
        bail!("artifact root must be a directory");
    }
    let root_text = media_root.to_string_lossy().into_owned();
    let root_changed = if let Some(root) = inventory
        .roots
        .iter_mut()
        .find(|item| item.root == root_text)
    {
        let changed = root.provenance != provenance;
        root.provenance = provenance.to_string();
        root.indexed_at = now_millis();
        changed
    } else {
        inventory.roots.push(RootRecord {
            root: root_text.clone(),
            provenance: provenance.to_string(),
            indexed_at: now_millis(),
        });
        true
    };
    if !media_root.join(PORTABLE_MANIFEST).is_file() {
        return Ok(usize::from(root_changed));
    }
    let manifest = read_manifest(&media_root)?;
    let mut changed = usize::from(root_changed);
    for item in manifest.artifacts {
        let relative = safe_relative(&item.relative_path)?;
        let path = media_root.join(&relative);
        if !path.exists() {
            continue;
        }
        let expected = item.sha256.as_deref().map(normalize_digest).transpose()?;
        if let Some(expected) = expected.as_deref()
            && path.is_file()
            && sha256_file(&path)? != expected
        {
            continue;
        }
        changed += usize::from(upsert(
            inventory,
            ArtifactRecord {
                id: item.id,
                version: item.version,
                sha256: expected,
                path: path.to_string_lossy().into_owned(),
                package_type: item.package_type,
                provenance: if item.provenance.trim().is_empty() {
                    provenance.to_string()
                } else {
                    item.provenance
                },
                source_root: Some(root_text.clone()),
                relative_path: Some(relative.to_string_lossy().replace('\\', "/")),
                registered_at: now_millis(),
            },
        ));
    }
    Ok(changed)
}

fn installer_media_root(config_dir: &Path) -> Option<(PathBuf, String)> {
    let path = root(config_dir).join(MEDIA_ROOT_FILE);
    let value: MediaRoot = serde_json::from_slice(&fs::read(path).ok()?).ok()?;
    if value.schema != SCHEMA {
        return None;
    }
    let root = PathBuf::from(value.root);
    if !root.is_absolute() || !root.is_dir() {
        return None;
    }
    Some((
        root,
        if value.provenance.is_empty() {
            "installer-adjacent".into()
        } else {
            value.provenance
        },
    ))
}

fn refresh_known_roots(config_dir: &Path, inventory: &mut Inventory) {
    let mut roots = inventory
        .roots
        .iter()
        .map(|item| (PathBuf::from(&item.root), item.provenance.clone()))
        .collect::<Vec<_>>();
    if let Some(media) = installer_media_root(config_dir) {
        roots.push(media);
    }

    let mut seen = BTreeSet::new();
    let mut valid = Vec::new();
    for (path, provenance) in roots {
        let key = path.to_string_lossy().to_string();
        if !seen.insert(key.clone()) || !path.is_dir() {
            continue;
        }
        valid.push((key, path, provenance));
    }

    let valid_roots = valid
        .iter()
        .map(|(key, _, _)| key.clone())
        .collect::<BTreeSet<_>>();
    inventory
        .roots
        .retain(|root| valid_roots.contains(&root.root));
    inventory.artifacts.retain(|artifact| {
        artifact
            .source_root
            .as_ref()
            .is_none_or(|root| valid_roots.contains(root))
    });

    for (_, path, provenance) in valid {
        let _ = index_root_into(inventory, &path, &provenance);
    }
}

pub(crate) fn find_exact(config_dir: &Path, sha256: &str) -> Option<PathBuf> {
    let expected = normalize_digest(sha256).ok()?;
    let mut inventory = load(config_dir).ok()?;
    refresh_known_roots(config_dir, &mut inventory);
    let _ = save(config_dir, &inventory);
    inventory.artifacts.into_iter().find_map(|record| {
        if record.sha256.as_deref() != Some(expected.as_str()) {
            return None;
        }
        let path = PathBuf::from(record.path);
        if !path.is_file() {
            return None;
        }
        sha256_file(&path)
            .ok()
            .filter(|actual| actual == &expected)
            .map(|_| path)
    })
}

pub(crate) fn find_named_exact(
    config_dir: &Path,
    file_name: &str,
    sha256: &str,
) -> Option<PathBuf> {
    if let Some(path) = find_exact(config_dir, sha256) {
        return Some(path);
    }
    let expected = normalize_digest(sha256).ok()?;
    let inventory = load(config_dir).ok()?;
    let mut roots = inventory
        .roots
        .into_iter()
        .map(|item| PathBuf::from(item.root))
        .collect::<Vec<_>>();
    if let Some((root, _)) = installer_media_root(config_dir) {
        roots.push(root);
    }
    let relative = safe_relative(file_name).ok()?;
    let mut seen = BTreeSet::new();
    for root in roots {
        let key = root.to_string_lossy().into_owned();
        if !seen.insert(key) {
            continue;
        }
        for candidate in [
            root.join(&relative),
            root.join("components").join(&relative),
            root.join("components").join("bundles").join(&relative),
        ] {
            if candidate.is_file()
                && sha256_file(&candidate)
                    .ok()
                    .is_some_and(|actual| actual == expected)
            {
                return Some(candidate);
            }
        }
    }
    None
}

pub(crate) fn register_download(
    config_dir: &Path,
    id: &str,
    version: Option<&str>,
    path: &Path,
    sha256: &str,
    provenance: &str,
    package_type: &str,
) -> Result<()> {
    let mut inventory = load(config_dir)?;
    upsert(
        &mut inventory,
        ArtifactRecord {
            id: id.to_string(),
            version: version.map(str::to_string),
            sha256: Some(normalize_digest(sha256)?),
            path: path.to_string_lossy().into_owned(),
            package_type: package_type.to_string(),
            provenance: provenance.to_string(),
            source_root: None,
            relative_path: None,
            registered_at: now_millis(),
        },
    );
    save(config_dir, &inventory)
}

fn copy_tree(source: &Path, destination: &Path) -> Result<()> {
    fs::create_dir_all(destination)?;
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let target = destination.join(entry.file_name());
        let kind = entry.file_type()?;
        if kind.is_dir() {
            copy_tree(&entry.path(), &target)?;
        } else if kind.is_file() {
            fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

fn consolidate(config_dir: &Path, destination: &Path) -> Result<Value> {
    if !destination.is_absolute() {
        bail!("artifact export destination must be absolute");
    }
    fs::create_dir_all(destination)?;
    let mut inventory = load(config_dir)?;
    refresh_known_roots(config_dir, &mut inventory);

    let files_root = destination.join("artifacts").join("files");
    fs::create_dir_all(&files_root)?;
    let mut manifest = PortableManifest {
        schema: SCHEMA,
        artifacts: Vec::new(),
    };
    let mut copied_digests = BTreeMap::<String, String>::new();

    for record in inventory
        .artifacts
        .iter()
        .filter(|record| Path::new(&record.path).exists())
    {
        let source = PathBuf::from(&record.path);
        let extension = source
            .extension()
            .and_then(|value| value.to_str())
            .filter(|value| !value.is_empty())
            .map(|value| format!(".{value}"))
            .unwrap_or_default();
        let relative = if let Some(digest) = record.sha256.as_deref() {
            copied_digests
                .entry(digest.to_string())
                .or_insert_with(|| format!("artifacts/files/{digest}{extension}"))
                .clone()
        } else {
            format!(
                "artifacts/files/{}",
                record.id.replace(['/', '\\', ':'], "_")
            )
        };
        let target = destination.join(PathBuf::from(&relative));
        if !target.exists() {
            if source.is_dir() {
                copy_tree(&source, &target)?;
            } else {
                if let Some(parent) = target.parent() {
                    fs::create_dir_all(parent)?;
                }
                fs::copy(&source, &target)?;
            }
        }
        manifest.artifacts.push(PortableArtifact {
            id: record.id.clone(),
            version: record.version.clone(),
            sha256: record.sha256.clone(),
            relative_path: relative,
            package_type: record.package_type.clone(),
            provenance: record.provenance.clone(),
        });
    }

    manifest.artifacts.sort_by(|a, b| a.id.cmp(&b.id));
    let manifest_path = destination.join(PORTABLE_MANIFEST);
    if let Some(parent) = manifest_path.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut text = serde_json::to_string_pretty(&manifest)?;
    text.push('\n');
    fs::write(&manifest_path, text)?;
    Ok(json!({
        "kind": "artifact_inventory",
        "action": "consolidate-export",
        "changed": true,
        "artifacts": manifest.artifacts.len(),
        "manifest": manifest_path,
    }))
}

fn string_arg<'a>(args: &'a Map<String, Value>, name: &str) -> Result<&'a str> {
    args.get(name)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .with_context(|| format!("manage_artifacts {name} is required"))
}

pub(crate) fn manage(config_dir: &Path, args: &Map<String, Value>) -> Result<Value> {
    let action = string_arg(args, "action")?;
    let mut inventory = load(config_dir)?;
    refresh_known_roots(config_dir, &mut inventory);

    match action {
        "list" | "search" => {
            let query = args
                .get("query")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .trim()
                .to_ascii_lowercase();
            let artifacts = inventory
                .artifacts
                .iter()
                .filter(|record| {
                    query.is_empty()
                        || [
                            record.id.as_str(),
                            record.version.as_deref().unwrap_or_default(),
                            record.package_type.as_str(),
                            record.provenance.as_str(),
                            record.path.as_str(),
                        ]
                        .iter()
                        .any(|value| value.to_ascii_lowercase().contains(&query))
                })
                .map(artifact_view)
                .collect::<Vec<_>>();
            save(config_dir, &inventory)?;
            Ok(json!({
                "kind": "artifact_inventory",
                "action": action,
                "changed": false,
                "artifacts": artifacts,
                "roots": inventory.roots,
            }))
        }
        "register" => {
            let id = string_arg(args, "id")?;
            let path = require_absolute_existing(Path::new(string_arg(args, "path")?))?;
            let supplied = args.get("sha256").and_then(Value::as_str);
            let sha256 = match supplied {
                Some(value) => Some(normalize_digest(value)?),
                None if path.is_file() => Some(sha256_file(&path)?),
                None => None,
            };
            if let Some(expected) = sha256.as_deref()
                && path.is_file()
                && sha256_file(&path)? != expected
            {
                bail!("registered artifact SHA-256 does not match the file");
            }
            let changed = upsert(
                &mut inventory,
                ArtifactRecord {
                    id: id.to_string(),
                    version: args
                        .get("version")
                        .and_then(Value::as_str)
                        .map(str::to_string),
                    sha256,
                    path: path.to_string_lossy().into_owned(),
                    package_type: args
                        .get("package_type")
                        .and_then(Value::as_str)
                        .unwrap_or("generic")
                        .to_string(),
                    provenance: args
                        .get("provenance")
                        .and_then(Value::as_str)
                        .unwrap_or("owner-registered")
                        .to_string(),
                    source_root: None,
                    relative_path: None,
                    registered_at: now_millis(),
                },
            );
            save(config_dir, &inventory)?;
            Ok(
                json!({"kind":"artifact_inventory","action":action,"changed":changed,"artifacts":inventory.artifacts.iter().filter(|item| item.id == id).map(artifact_view).collect::<Vec<_>>() }),
            )
        }
        "remove" => {
            let id = string_arg(args, "id")?;
            let before = inventory.artifacts.len();
            inventory.artifacts.retain(|item| item.id != id);
            let changed = inventory.artifacts.len() != before;
            save(config_dir, &inventory)?;
            Ok(
                json!({"kind":"artifact_inventory","action":action,"changed":changed,"artifacts":[]}),
            )
        }
        "index-root" => {
            let path = PathBuf::from(string_arg(args, "root")?);
            let changed =
                index_root_into(&mut inventory, &path, "owner-indexed-portable-root")? > 0;
            save(config_dir, &inventory)?;
            Ok(
                json!({"kind":"artifact_inventory","action":action,"changed":changed,"artifacts":inventory.artifacts.iter().filter(|item| item.source_root.as_deref() == Some(path.to_string_lossy().as_ref())).map(artifact_view).collect::<Vec<_>>(),"roots":inventory.roots}),
            )
        }
        "rebase" | "rebase-relocate" => {
            let path = PathBuf::from(string_arg(args, "root")?);
            inventory
                .artifacts
                .retain(|item| item.source_root.is_none());
            inventory.roots.clear();
            let changed =
                index_root_into(&mut inventory, &path, "owner-rebased-portable-root")? > 0;
            save(config_dir, &inventory)?;
            Ok(
                json!({"kind":"artifact_inventory","action":action,"changed":changed,"artifacts":inventory.artifacts.iter().map(artifact_view).collect::<Vec<_>>(),"roots":inventory.roots}),
            )
        }
        "consolidate-export" => {
            save(config_dir, &inventory)?;
            consolidate(config_dir, Path::new(string_arg(args, "destination")?))
        }
        other => bail!("unsupported manage_artifacts action {other:?}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_root(label: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "developer-artifacts-{label}-{}",
            uuid::Uuid::new_v4().simple()
        ))
    }

    #[test]
    fn remove_forgets_metadata_without_deleting_bytes() {
        let root = temp_root("remove");
        let config = root.join("config");
        let file = root.join("artifact.bin");
        fs::create_dir_all(&config).unwrap();
        fs::write(&file, b"artifact").unwrap();
        manage(
            &config,
            &json!({"action":"register","id":"sdk","path":file})
                .as_object()
                .unwrap()
                .clone(),
        )
        .unwrap();
        manage(
            &config,
            &json!({"action":"remove","id":"sdk"})
                .as_object()
                .unwrap()
                .clone(),
        )
        .unwrap();
        assert!(file.is_file());
        assert!(load(&config).unwrap().artifacts.is_empty());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn moved_portable_root_rebuilds_absolute_paths_from_relative_manifest() {
        let root = temp_root("rebase");
        let config = root.join("config");
        let media = root.join("media");
        let file = media.join("artifacts/files/tool.bin");
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file, b"tool").unwrap();
        let digest = sha256_file(&file).unwrap();
        let manifest = PortableManifest {
            schema: SCHEMA,
            artifacts: vec![PortableArtifact {
                id: "tool".into(),
                version: Some("1.0.0".into()),
                sha256: Some(digest.clone()),
                relative_path: "artifacts/files/tool.bin".into(),
                package_type: "runtime".into(),
                provenance: "test".into(),
            }],
        };
        fs::write(
            media.join(PORTABLE_MANIFEST),
            serde_json::to_vec_pretty(&manifest).unwrap(),
        )
        .unwrap();
        manage(
            &config,
            &json!({"action":"index-root","root":media})
                .as_object()
                .unwrap()
                .clone(),
        )
        .unwrap();
        assert_eq!(find_exact(&config, &digest).unwrap(), file);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn refresh_prunes_deleted_roots_and_preserves_explicit_registrations() {
        let root = temp_root("prune-stale");
        let config = root.join("config");
        let valid = root.join("valid-media");
        let stale = root.join("deleted-media");
        let explicit = root.join("owner.bin");
        fs::create_dir_all(valid.join("artifacts")).unwrap();
        fs::create_dir_all(&config).unwrap();
        fs::write(&explicit, b"owner").unwrap();
        fs::write(
            valid.join(PORTABLE_MANIFEST),
            serde_json::to_vec_pretty(&PortableManifest {
                schema: SCHEMA,
                artifacts: Vec::new(),
            })
            .unwrap(),
        )
        .unwrap();

        let valid_text = valid.to_string_lossy().into_owned();
        let stale_text = stale.to_string_lossy().into_owned();
        let mut inventory = Inventory {
            schema: SCHEMA,
            roots: vec![
                RootRecord {
                    root: valid_text.clone(),
                    provenance: "fixture".into(),
                    indexed_at: 1,
                },
                RootRecord {
                    root: stale_text.clone(),
                    provenance: "fixture".into(),
                    indexed_at: 1,
                },
            ],
            artifacts: vec![
                ArtifactRecord {
                    id: "stale-rooted".into(),
                    version: None,
                    sha256: None,
                    path: stale.join("tool.bin").to_string_lossy().into_owned(),
                    package_type: "runtime".into(),
                    provenance: "fixture".into(),
                    source_root: Some(stale_text),
                    relative_path: Some("tool.bin".into()),
                    registered_at: 1,
                },
                ArtifactRecord {
                    id: "explicit".into(),
                    version: None,
                    sha256: None,
                    path: explicit.to_string_lossy().into_owned(),
                    package_type: "generic".into(),
                    provenance: "owner-registered".into(),
                    source_root: None,
                    relative_path: None,
                    registered_at: 1,
                },
            ],
        };

        refresh_known_roots(&config, &mut inventory);
        assert_eq!(inventory.roots.len(), 1);
        assert_eq!(inventory.roots[0].root, valid_text);
        assert_eq!(inventory.artifacts.len(), 1);
        assert_eq!(inventory.artifacts[0].id, "explicit");
        assert!(inventory.artifacts[0].source_root.is_none());

        let _ = fs::remove_dir_all(root);
    }
}
