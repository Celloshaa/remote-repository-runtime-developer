//! Runner-scoped operational memory.
//!
//! Runner Memory stores verified machine-specific facts and procedures that should prevent
//! repeated discovery and trial-and-error on the same Runner. The local Runner is the text
//! authority; Cloudflare is used only as a semantic vector index.

use std::collections::{BTreeSet, HashSet};
use std::fs::{self, OpenOptions};
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

#[cfg(unix)]
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};

pub const TOOL_NAME: &str = "runner_memory";
const STORE_FILE: &str = "developer-runner-memory.json";
const LEGACY_STORE_FILE: &str = "developer-learning.json";
const LOCK_FILE: &str = "developer-runner-memory.lock";
const SEARCH_LIMIT_DEFAULT: usize = 5;
const SEARCH_LIMIT_MAX: usize = 10;
const SNIPPET_CHARS_DEFAULT: usize = 320;
const SNIPPET_CHARS_MAX: usize = 800;

#[derive(Debug)]
pub enum Failure {
    Invalid(String),
    Internal(anyhow::Error),
}

impl From<anyhow::Error> for Failure {
    fn from(error: anyhow::Error) -> Self {
        Self::Internal(error)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct RunnerMemory {
    pub id: String,
    pub runner: String,
    pub content: String,
    pub tags: Vec<String>,
    pub content_hash: String,
    pub updated_at: u64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct LegacyFlatLearning {
    id: String,
    scope: String,
    content: String,
    tags: Vec<String>,
    updated_at: u64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct LegacyStore {
    version: u64,
    learnings: Vec<LegacyLearning>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct LegacyLearning {
    id: String,
    applicability: String,
    tags: Vec<String>,
    problem_pattern: String,
    preferred_action: String,
    avoid: String,
    evidence: String,
    confidence: String,
    created_at: u64,
    last_verified_at: u64,
    must_show: bool,
    #[serde(default)]
    origin_project: Option<String>,
}

type StoreLock = crate::platform::ExclusiveFileLock;

fn now_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
        .try_into()
        .unwrap_or(u64::MAX)
}

fn ensure_private_dir(path: &Path) -> Result<()> {
    fs::create_dir_all(path)?;
    #[cfg(unix)]
    fs::set_permissions(path, fs::Permissions::from_mode(0o700))?;
    Ok(())
}

fn lock(config_dir: &Path) -> Result<StoreLock> {
    ensure_private_dir(config_dir)?;
    let mut options = OpenOptions::new();
    options.create(true).read(true).write(true);
    #[cfg(unix)]
    options.mode(0o600);
    let file = options.open(config_dir.join(LOCK_FILE))?;
    crate::platform::ExclusiveFileLock::new(file, "cannot lock Developer Runner Memory store")
}

fn store_path(config_dir: &Path) -> PathBuf {
    config_dir.join(STORE_FILE)
}

fn content_hash(content: &str) -> String {
    crate::digest::sha256_hex(content.trim().as_bytes())
}

fn normalize_tags(values: Vec<String>) -> Vec<String> {
    let mut tags = Vec::new();
    for value in values {
        let value = value.trim();
        if value.is_empty() || tags.iter().any(|existing| existing == value) {
            continue;
        }
        tags.push(value.to_string());
    }
    tags
}

fn memory(
    id: String,
    runner: &str,
    content: String,
    tags: Vec<String>,
    updated_at: u64,
) -> RunnerMemory {
    RunnerMemory {
        id,
        runner: runner.to_string(),
        content_hash: content_hash(&content),
        content,
        tags: normalize_tags(tags),
        updated_at,
    }
}

fn migrate_legacy(config_dir: &Path, runner: &str) -> Result<Vec<RunnerMemory>> {
    let legacy_path = config_dir.join(LEGACY_STORE_FILE);
    let bytes = match fs::read(&legacy_path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error.into()),
    };

    let mut out = Vec::new();
    if let Ok(flat) = serde_json::from_slice::<Vec<LegacyFlatLearning>>(&bytes) {
        for legacy in flat {
            let _ = legacy.scope;
            out.push(memory(
                legacy.id,
                runner,
                legacy.content,
                legacy.tags,
                legacy.updated_at,
            ));
        }
    } else {
        let legacy: LegacyStore = serde_json::from_slice(&bytes)
            .with_context(|| format!("{} is invalid", legacy_path.display()))?;
        if legacy.version != 1 {
            anyhow::bail!(
                "unsupported Developer learning store version {}",
                legacy.version
            );
        }
        for legacy in legacy.learnings {
            let _ = (legacy.applicability, legacy.origin_project);
            let mut content = format!(
                "Problem: {}\nPreferred action: {}\nAvoid: {}\nEvidence: {}\nConfidence: {}",
                legacy.problem_pattern.trim(),
                legacy.preferred_action.trim(),
                legacy.avoid.trim(),
                legacy.evidence.trim(),
                legacy.confidence.trim()
            );
            if legacy.must_show {
                content.push_str("\nLegacy priority: must-show");
            }
            out.push(memory(
                legacy.id,
                runner,
                content,
                legacy.tags,
                if legacy.last_verified_at == 0 {
                    legacy.created_at
                } else {
                    legacy.last_verified_at
                },
            ));
        }
    }

    let mut ids = HashSet::new();
    out.retain(|item| ids.insert(item.id.clone()));
    save(config_dir, &out)?;
    Ok(out)
}

fn load(config_dir: &Path, runner: &str) -> Result<Vec<RunnerMemory>> {
    let path = store_path(config_dir);
    let memories = match fs::read(&path) {
        Ok(bytes) => serde_json::from_slice::<Vec<RunnerMemory>>(&bytes)
            .with_context(|| format!("{} is invalid", path.display()))?,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return migrate_legacy(config_dir, runner);
        }
        Err(error) => return Err(error.into()),
    };
    if memories.iter().any(|memory| memory.runner != runner) {
        anyhow::bail!("Runner Memory store contains records owned by another Runner");
    }
    Ok(memories)
}

fn save(config_dir: &Path, memories: &[RunnerMemory]) -> Result<()> {
    ensure_private_dir(config_dir)?;
    let temporary = config_dir.join(format!(
        ".{STORE_FILE}.{}.tmp",
        uuid::Uuid::new_v4().simple()
    ));
    let bytes = serde_json::to_vec_pretty(memories).context("cannot encode Runner Memory store")?;
    let mut options = OpenOptions::new();
    options.create_new(true).write(true);
    #[cfg(unix)]
    options.mode(0o600);
    let mut file = options.open(&temporary)?;
    file.write_all(&bytes)?;
    file.sync_all()?;
    drop(file);
    #[cfg(windows)]
    crate::platform::replace_file(&temporary, &store_path(config_dir))?;
    #[cfg(not(windows))]
    fs::rename(&temporary, store_path(config_dir))?;
    #[cfg(unix)]
    fs::set_permissions(store_path(config_dir), fs::Permissions::from_mode(0o600))?;
    Ok(())
}

fn string(arguments: &Map<String, Value>, key: &str) -> Result<String, Failure> {
    arguments
        .get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
        .ok_or_else(|| Failure::Invalid(format!("runner_memory requires non-empty {key}")))
}

fn optional_string(arguments: &Map<String, Value>, key: &str) -> Result<Option<String>, Failure> {
    let Some(value) = arguments.get(key) else {
        return Ok(None);
    };
    let value = value
        .as_str()
        .ok_or_else(|| Failure::Invalid(format!("runner_memory {key} must be a string")))?
        .trim();
    if value.is_empty() {
        return Err(Failure::Invalid(format!(
            "runner_memory {key} must be non-empty"
        )));
    }
    Ok(Some(value.to_string()))
}

fn tags(arguments: &Map<String, Value>) -> Result<Vec<String>, Failure> {
    let Some(values) = arguments.get("tags").and_then(Value::as_array) else {
        return Err(Failure::Invalid(
            "runner_memory tags must be an array".into(),
        ));
    };
    let mut out = Vec::with_capacity(values.len());
    for value in values {
        let tag = value
            .as_str()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .ok_or_else(|| {
                Failure::Invalid("runner_memory tags must be non-empty strings".into())
            })?;
        out.push(tag.to_string());
    }
    Ok(normalize_tags(out))
}

fn positive_usize(
    arguments: &Map<String, Value>,
    key: &str,
    default: usize,
    maximum: usize,
) -> Result<usize, Failure> {
    let Some(value) = arguments.get(key) else {
        return Ok(default);
    };
    let value = value
        .as_u64()
        .and_then(|value| usize::try_from(value).ok())
        .filter(|value| *value > 0 && *value <= maximum)
        .ok_or_else(|| {
            Failure::Invalid(format!(
                "runner_memory {key} must be an integer between 1 and {maximum}"
            ))
        })?;
    Ok(value)
}

fn tokenize(text: &str) -> Vec<String> {
    let mut terms = text
        .to_lowercase()
        .split(|ch: char| !ch.is_alphanumeric() && ch != '_' && ch != '-')
        .map(str::trim)
        .filter(|term| !term.is_empty())
        .filter(|term| {
            ![
                "a", "an", "and", "or", "the", "to", "for", "from", "with", "of", "in", "is",
                "this", "that",
            ]
            .contains(term)
        })
        .map(str::to_string)
        .collect::<Vec<_>>();
    terms.sort();
    terms.dedup();
    terms
}

fn semantic_text(memory: &RunnerMemory) -> String {
    if memory.tags.is_empty() {
        memory.content.clone()
    } else {
        format!("{}\nTags: {}", memory.content, memory.tags.join(" "))
    }
}

fn snippet(memory: &RunnerMemory, query_terms: &[String], chars: usize) -> String {
    let line = memory
        .content
        .lines()
        .find(|line| {
            let lower = line.to_lowercase();
            query_terms.iter().any(|term| lower.contains(term))
        })
        .unwrap_or(&memory.content);
    line.chars().take(chars).collect()
}

fn compact_memory(memory: &RunnerMemory) -> Value {
    json!({
        "id": memory.id,
        "runner": memory.runner,
        "tags": memory.tags,
        "updated_at": memory.updated_at
    })
}

fn full_memory(memory: &RunnerMemory) -> Value {
    json!({
        "id": memory.id,
        "runner": memory.runner,
        "content": memory.content,
        "tags": memory.tags,
        "updated_at": memory.updated_at
    })
}

fn record_or_update(
    config_dir: &Path,
    runner: &str,
    arguments: &Map<String, Value>,
) -> std::result::Result<Value, Failure> {
    let content = string(arguments, "content")?;
    let tags = tags(arguments)?;
    let requested_id = optional_string(arguments, "id")?;
    let hash = content_hash(&content);
    let _guard = lock(config_dir)?;
    let mut memories = load(config_dir, runner)?;
    let timestamp = now_millis();

    let index = if let Some(id) = requested_id {
        if let Some(index) = memories.iter().position(|memory| memory.id == id) {
            index
        } else {
            memories.push(memory(id, runner, content.clone(), tags.clone(), timestamp));
            memories.len() - 1
        }
    } else if let Some(index) = memories
        .iter()
        .position(|memory| memory.content_hash == hash)
    {
        index
    } else {
        memories.push(memory(
            uuid::Uuid::new_v4().simple().to_string(),
            runner,
            content.clone(),
            tags.clone(),
            timestamp,
        ));
        memories.len() - 1
    };

    memories[index].content = content;
    memories[index].content_hash = hash;
    memories[index].tags = tags;
    memories[index].updated_at = timestamp;
    let output = full_memory(&memories[index]);
    save(config_dir, &memories)?;
    Ok(json!({"memory": output}))
}

fn forget(
    config_dir: &Path,
    runner: &str,
    arguments: &Map<String, Value>,
) -> std::result::Result<Value, Failure> {
    let id = string(arguments, "id")?;
    let _guard = lock(config_dir)?;
    let mut memories = load(config_dir, runner)?;
    let before = memories.len();
    memories.retain(|memory| memory.id != id);
    if memories.len() == before {
        return Err(Failure::Invalid("Runner Memory id was not found".into()));
    }
    save(config_dir, &memories)?;
    Ok(json!({"forgotten": id, "runner": runner}))
}

pub fn manage(
    config_dir: &Path,
    runner: &str,
    arguments: &Map<String, Value>,
) -> std::result::Result<Value, Failure> {
    let action = string(arguments, "action")?;
    match action.as_str() {
        "list" => {
            let _guard = lock(config_dir)?;
            let mut memories = load(config_dir, runner)?;
            memories.sort_by_key(|memory| std::cmp::Reverse(memory.updated_at));
            Ok(json!({
                "kind":"runner_memory_list",
                "runner":runner,
                "memories": memories.iter().map(compact_memory).collect::<Vec<_>>()
            }))
        }
        "get" => {
            let id = string(arguments, "id")?;
            let _guard = lock(config_dir)?;
            let memories = load(config_dir, runner)?;
            let memory = memories
                .iter()
                .find(|memory| memory.id == id)
                .ok_or_else(|| Failure::Invalid("Runner Memory id was not found".into()))?;
            Ok(json!({"memory":full_memory(memory)}))
        }
        "record-or-update" => record_or_update(config_dir, runner, arguments),
        "forget" => forget(config_dir, runner, arguments),
        "search" => Err(Failure::Invalid(
            "runner_memory search is asynchronous and must use search()".into(),
        )),
        _ => Err(Failure::Invalid(
            "runner_memory action must be list, search, get, record-or-update, or forget".into(),
        )),
    }
}

pub async fn search(
    config_dir: &Path,
    runner: &str,
    arguments: &Map<String, Value>,
) -> std::result::Result<Value, Failure> {
    let query = string(arguments, "query")?;
    let limit = positive_usize(arguments, "limit", SEARCH_LIMIT_DEFAULT, SEARCH_LIMIT_MAX)?;
    let snippet_chars = positive_usize(
        arguments,
        "snippet_chars",
        SNIPPET_CHARS_DEFAULT,
        SNIPPET_CHARS_MAX,
    )?;
    let query_terms = tokenize(&query);
    let memories = {
        let _guard = lock(config_dir)?;
        load(config_dir, runner)?
    };
    if memories.is_empty() {
        return Ok(json!({
            "kind":"runner_memory_search",
            "runner":runner,
            "memories":[],
            "total":0,
            "ranking":{"method":"empty","semantic":"not_needed"}
        }));
    }

    let documents = memories
        .iter()
        .map(|memory| crate::retrieval::Document {
            id: memory.id.clone(),
            text: semantic_text(memory),
        })
        .collect::<Vec<_>>();

    let lower_query = query.to_lowercase();
    let mut lexical_rows = memories
        .iter()
        .enumerate()
        .map(|(index, memory)| {
            let lower_content = memory.content.to_lowercase();
            let tag_terms = memory
                .tags
                .iter()
                .flat_map(|tag| tokenize(tag))
                .collect::<BTreeSet<_>>();
            let matched = query_terms
                .iter()
                .filter(|term| lower_content.contains(term.as_str()) || tag_terms.contains(*term))
                .cloned()
                .collect::<Vec<_>>();
            let exact_phrase = lower_content.contains(&lower_query);
            let exact_tags = memory
                .tags
                .iter()
                .filter(|tag| tag.eq_ignore_ascii_case(query.trim()))
                .count();
            let score = matched.len() + usize::from(exact_phrase) * 2 + exact_tags * 2;
            (index, score, matched, exact_phrase, exact_tags)
        })
        .collect::<Vec<_>>();
    lexical_rows.sort_by(|left, right| {
        right
            .1
            .cmp(&left.1)
            .then_with(|| {
                memories[right.0]
                    .updated_at
                    .cmp(&memories[left.0].updated_at)
            })
            .then_with(|| memories[left.0].id.cmp(&memories[right.0].id))
    });
    let lexical = lexical_rows
        .iter()
        .filter(|row| row.1 > 0)
        .map(|row| row.0)
        .collect::<Vec<_>>();

    let ranking = crate::retrieval::rank_runner_memory(
        config_dir,
        runner,
        &documents,
        &query,
        lexical.clone(),
    )
    .await;

    let exact = lexical_rows
        .iter()
        .filter(|row| row.3 || row.4 > 0)
        .map(|row| row.0)
        .collect::<Vec<_>>();
    let mut seen = BTreeSet::new();
    let order = exact
        .into_iter()
        .chain(ranking.order.iter().copied())
        .filter(|index| seen.insert(*index))
        .collect::<Vec<_>>();
    let total = order.len();
    let rows = order
        .into_iter()
        .take(limit)
        .map(|index| {
            let memory = &memories[index];
            let lexical = lexical_rows
                .iter()
                .find(|row| row.0 == index)
                .cloned()
                .unwrap_or((index, 0, Vec::new(), false, 0));
            json!({
                "id":memory.id,
                "runner":memory.runner,
                "tags":memory.tags,
                "updated_at":memory.updated_at,
                "score":lexical.1,
                "matched_terms":lexical.2,
                "exact_phrase":lexical.3,
                "exact_tags":lexical.4,
                "snippet":snippet(memory, &query_terms, snippet_chars)
            })
        })
        .collect::<Vec<_>>();

    Ok(json!({
        "kind":"runner_memory_search",
        "runner":runner,
        "memories":rows,
        "total":total,
        "limit":limit,
        "snippet_chars":snippet_chars,
        "ranking":ranking.state
    }))
}

pub fn owner_manage(
    config_dir: &Path,
    runner: &str,
    arguments: &Map<String, Value>,
) -> std::result::Result<Value, Failure> {
    let action = string(arguments, "action")?;
    match action.as_str() {
        "list" => {
            let _guard = lock(config_dir)?;
            let mut memories = load(config_dir, runner)?;
            memories.sort_by_key(|memory| std::cmp::Reverse(memory.updated_at));
            Ok(json!({
                "kind":"runner_memory_list",
                "runner":runner,
                "memories":memories.iter().map(full_memory).collect::<Vec<_>>()
            }))
        }
        "record-or-update" => record_or_update(config_dir, runner, arguments),
        "forget" => forget(config_dir, runner, arguments),
        _ => Err(Failure::Invalid(
            "Owner Runner Memory action must be list, record-or-update, or forget".into(),
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn call(root: &Path, runner: &str, value: Value) -> Value {
        manage(root, runner, value.as_object().unwrap()).unwrap()
    }

    #[test]
    fn memory_is_runner_bound_and_exact_content_deduplicates() {
        let root =
            std::env::temp_dir().join(format!("developer-runner-memory-{}", uuid::Uuid::new_v4()));
        let first = call(
            &root,
            "runner-a",
            json!({"action":"record-or-update","content":"Open PlayerX from C:\\Tools\\PlayerX.exe","tags":["player","windows"]}),
        );
        let second = call(
            &root,
            "runner-a",
            json!({"action":"record-or-update","content":"Open PlayerX from C:\\Tools\\PlayerX.exe","tags":["player","windows"]}),
        );
        assert_eq!(first["memory"]["id"], second["memory"]["id"]);
        let list = call(&root, "runner-a", json!({"action":"list"}));
        assert_eq!(list["runner"], "runner-a");
        assert_eq!(list["memories"].as_array().unwrap().len(), 1);
        assert!(list["memories"][0].get("content").is_none());
        assert!(load(&root, "runner-b").is_err());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn legacy_learning_migrates_once_into_current_runner() {
        let root = std::env::temp_dir().join(format!(
            "developer-runner-memory-migration-{}",
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(
            root.join(LEGACY_STORE_FILE),
            serde_json::to_vec_pretty(&json!([
                {
                    "id":"browser",
                    "scope":"global",
                    "content":"Use the Developer Chrome profile",
                    "tags":["browser"],
                    "updated_at":12
                },
                {
                    "id":"player",
                    "scope":"project-a",
                    "content":"PlayerX lives at C:\\Tools\\PlayerX.exe",
                    "tags":["player"],
                    "updated_at":13
                }
            ]))
            .unwrap(),
        )
        .unwrap();
        let memories = load(&root, "runner-a").unwrap();
        assert_eq!(memories.len(), 2);
        assert!(memories.iter().all(|memory| memory.runner == "runner-a"));
        assert!(store_path(&root).exists());
        assert!(root.join(LEGACY_STORE_FILE).exists());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    async fn empty_search_is_compact_and_does_not_inject_content() {
        let root = std::env::temp_dir().join(format!(
            "developer-runner-memory-search-{}",
            uuid::Uuid::new_v4()
        ));
        let value = search(
            &root,
            "runner-a",
            json!({"query":"video player"}).as_object().unwrap(),
        )
        .await
        .unwrap();
        assert_eq!(value["kind"], "runner_memory_search");
        assert_eq!(value["runner"], "runner-a");
        assert_eq!(value["total"], 0);
        std::fs::remove_dir_all(root).unwrap_or(());
    }
}
