//! Explicit instance-owned operational learning.
//!
//! Learning is intentionally small: it is not a planner, RAG system, policy injector, or
//! repository-memory layer. The engineering workflow decides when to search or compound a lesson.

use std::collections::HashSet;
use std::fs::{self, OpenOptions};
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

#[cfg(unix)]
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};

pub const TOOL_NAME: &str = "manage_learning";
const STORE_FILE: &str = "developer-learning.json";
const LOCK_FILE: &str = "developer-learning.lock";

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
pub struct Learning {
    pub id: String,
    pub scope: String,
    pub content: String,
    pub tags: Vec<String>,
    pub updated_at: u64,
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
    crate::platform::ExclusiveFileLock::new(file, "cannot lock Developer learning store")
}

fn store_path(config_dir: &Path) -> PathBuf {
    config_dir.join(STORE_FILE)
}

fn legacy_learning(legacy: LegacyLearning) -> Result<Learning> {
    let scope = match legacy.applicability.as_str() {
        "cross_project" => "global".to_string(),
        "project_local" => legacy
            .origin_project
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_string)
            .context("legacy project_local learning has no origin_project")?,
        other => anyhow::bail!("unsupported legacy learning applicability {other:?}"),
    };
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
    Ok(Learning {
        id: legacy.id,
        scope,
        content,
        tags: legacy.tags,
        updated_at: if legacy.last_verified_at == 0 {
            legacy.created_at
        } else {
            legacy.last_verified_at
        },
    })
}

fn load(config_dir: &Path) -> Result<Vec<Learning>> {
    let path = store_path(config_dir);
    if !path.exists() {
        return Ok(Vec::new());
    }
    let bytes = fs::read(&path).with_context(|| format!("cannot read {}", path.display()))?;
    if let Ok(learnings) = serde_json::from_slice::<Vec<Learning>>(&bytes) {
        return Ok(learnings);
    }

    let legacy: LegacyStore =
        serde_json::from_slice(&bytes).with_context(|| format!("{} is invalid", path.display()))?;
    if legacy.version != 1 {
        anyhow::bail!(
            "unsupported Developer learning store version {}",
            legacy.version
        );
    }
    let mut ids = HashSet::with_capacity(legacy.learnings.len());
    let mut learnings = Vec::with_capacity(legacy.learnings.len());
    for legacy in legacy.learnings {
        if !ids.insert(legacy.id.clone()) {
            anyhow::bail!("duplicate legacy learning id {:?}", legacy.id);
        }
        learnings.push(legacy_learning(legacy)?);
    }
    save(config_dir, &learnings)?;
    Ok(learnings)
}

fn save(config_dir: &Path, learnings: &[Learning]) -> Result<()> {
    ensure_private_dir(config_dir)?;
    let path = store_path(config_dir);
    let temporary = config_dir.join(format!(
        ".{STORE_FILE}.{}.tmp",
        uuid::Uuid::new_v4().simple()
    ));
    let bytes = serde_json::to_vec_pretty(learnings).context("cannot encode learning store")?;
    let mut options = OpenOptions::new();
    options.create_new(true).write(true);
    #[cfg(unix)]
    options.mode(0o600);
    let mut file = options.open(&temporary)?;
    file.write_all(&bytes)?;
    file.sync_all()?;
    fs::rename(&temporary, &path)?;
    #[cfg(unix)]
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600))?;
    Ok(())
}

fn string(arguments: &Map<String, Value>, key: &str) -> Result<String, Failure> {
    arguments
        .get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
        .ok_or_else(|| Failure::Invalid(format!("manage_learning requires non-empty {key}")))
}

fn optional_string(arguments: &Map<String, Value>, key: &str) -> Result<Option<String>, Failure> {
    let Some(value) = arguments.get(key) else {
        return Ok(None);
    };
    let value = value
        .as_str()
        .ok_or_else(|| Failure::Invalid(format!("manage_learning {key} must be a string")))?
        .trim();
    if value.is_empty() {
        return Err(Failure::Invalid(format!(
            "manage_learning {key} must be non-empty"
        )));
    }
    Ok(Some(value.to_string()))
}

fn tags(arguments: &Map<String, Value>) -> Result<Vec<String>, Failure> {
    let Some(values) = arguments.get("tags").and_then(Value::as_array) else {
        return Err(Failure::Invalid(
            "manage_learning tags must be an array".into(),
        ));
    };
    let mut tags = Vec::with_capacity(values.len());
    for value in values {
        let tag = value
            .as_str()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .ok_or_else(|| {
                Failure::Invalid("manage_learning tags must be non-empty strings".into())
            })?;
        if !tags.iter().any(|existing| existing == tag) {
            tags.push(tag.to_string());
        }
    }
    Ok(tags)
}

fn normalize_scope(requested: Option<String>, project: &str) -> Result<String, Failure> {
    match requested.as_deref() {
        None | Some("global") => Ok("global".to_string()),
        Some("project") => Ok(project.to_string()),
        Some(value) if value == project => Ok(project.to_string()),
        Some(_) => Err(Failure::Invalid(
            "manage_learning scope must be global, project, or the current project name".into(),
        )),
    }
}

fn visible(learning: &Learning, project: &str) -> bool {
    learning.scope == "global" || learning.scope == project
}

fn terms(query: &str) -> Vec<String> {
    let mut terms = query
        .split(|ch: char| !ch.is_alphanumeric() && ch != '_' && ch != '-')
        .map(str::to_lowercase)
        .filter(|term| {
            !term.is_empty()
                && ![
                    "a", "an", "and", "or", "the", "to", "for", "from", "with", "of", "in", "is",
                    "this", "that",
                ]
                .contains(&term.as_str())
        })
        .collect::<Vec<_>>();
    terms.sort();
    terms.dedup();
    terms
}

fn number(
    arguments: &Map<String, Value>,
    key: &str,
    positive: bool,
) -> Result<Option<usize>, Failure> {
    arguments
        .get(key)
        .map(|value| {
            value
                .as_u64()
                .and_then(|v| usize::try_from(v).ok())
                .filter(|v| !positive || *v > 0)
                .ok_or_else(|| {
                    Failure::Invalid(format!(
                        "manage_learning {key} must be {}integer",
                        if positive {
                            "a positive "
                        } else {
                            "a nonnegative "
                        }
                    ))
                })
        })
        .transpose()
}

fn search(
    learnings: Vec<Learning>,
    project: &str,
    arguments: &Map<String, Value>,
) -> std::result::Result<Value, Failure> {
    let query = string(arguments, "query")?;
    let requested_scope = optional_string(arguments, "scope")?;
    let scope = requested_scope
        .map(|value| normalize_scope(Some(value), project))
        .transpose()?;
    let limit = number(arguments, "limit", true)?;
    let offset = number(arguments, "offset", false)?.unwrap_or(0);
    let minimum = number(arguments, "min_score", false)?.unwrap_or(0);
    let snippet_chars = number(arguments, "snippet_chars", true)?;
    let compact = arguments
        .get("compact")
        .map(|value| {
            value
                .as_bool()
                .ok_or_else(|| Failure::Invalid("compact must be boolean".into()))
        })
        .transpose()?
        .unwrap_or(true);
    let matching = optional_string(arguments, "match")?.unwrap_or_else(|| "all".into());
    if !["all", "any"].contains(&matching.as_str()) {
        return Err(Failure::Invalid("match must be all or any".into()));
    }
    let query_terms = terms(&query);
    let phrase = query.to_lowercase();
    let mut matches = learnings
        .into_iter()
        .filter(|learning| {
            visible(learning, project)
                && scope.as_ref().is_none_or(|scope| &learning.scope == scope)
        })
        .filter_map(|learning| {
            let content = learning.content.to_lowercase();
            let mut tokens = terms(&content);
            for tag in &learning.tags {
                tokens.extend(terms(tag));
            }
            let matched = query_terms
                .iter()
                .filter(|term| tokens.contains(term))
                .cloned()
                .collect::<Vec<_>>();
            let exact_phrase = content.contains(&phrase);
            let exact_tags = learning
                .tags
                .iter()
                .filter(|tag| tag.to_lowercase() == phrase)
                .count();
            let eligible = exact_phrase
                || exact_tags > 0
                || (!matched.is_empty()
                    && (matching == "any" || matched.len() == query_terms.len()));
            if !eligible || matched.len() < minimum {
                return None;
            }
            Some((exact_phrase, exact_tags, matched.len(), matched, learning))
        })
        .collect::<Vec<_>>();
    matches.sort_by(|a, b| {
        b.0.cmp(&a.0)
            .then_with(|| b.1.cmp(&a.1))
            .then_with(|| b.2.cmp(&a.2))
            .then_with(|| b.4.updated_at.cmp(&a.4.updated_at))
            .then_with(|| a.4.id.cmp(&b.4.id))
    });
    let total = matches.len();
    let learnings = matches
        .into_iter()
        .skip(offset)
        .take(limit.unwrap_or(usize::MAX))
        .map(|(exact_phrase, exact_tags, score, matched, learning)| {
            let mut item = json!({
                "id": learning.id,
                "scope": learning.scope,
                "tags": learning.tags,
                "updated_at": learning.updated_at,
                "score": score,
                "matched_terms": matched,
                "exact_phrase": exact_phrase,
                "exact_tags": exact_tags
            });
            if !compact {
                item["content"] = json!(learning.content);
            } else if let Some(length) = snippet_chars {
                let line = learning
                    .content
                    .lines()
                    .find(|line| {
                        query_terms
                            .iter()
                            .any(|term| line.to_lowercase().contains(term))
                    })
                    .unwrap_or(&learning.content);
                item["snippet"] = json!(line.chars().take(length).collect::<String>());
            }
            item
        })
        .collect::<Vec<_>>();
    Ok(json!({
        "kind": "learning_search",
        "learnings": learnings,
        "total": total,
        "offset": offset,
        "compact": compact,
        "match": matching
    }))
}

fn semantic_corpus(learnings: &[Learning]) -> (Vec<usize>, Vec<crate::retrieval::Document>) {
    let mut indices = Vec::new();
    let mut documents = Vec::new();
    for (index, learning) in learnings.iter().enumerate() {
        if learning.scope != "global" {
            continue;
        }
        indices.push(index);
        documents.push(crate::retrieval::Document {
            id: learning.id.clone(),
            text: format!("{}\n{}", learning.content, learning.tags.join(" ")),
        });
    }
    (indices, documents)
}

pub async fn hybrid_search(
    config_dir: &Path,
    project: &str,
    arguments: &Map<String, Value>,
) -> std::result::Result<Value, Failure> {
    let query = string(arguments, "query")?;
    let requested_scope = optional_string(arguments, "scope")?
        .map(|value| normalize_scope(Some(value), project))
        .transpose()?;
    let learnings = {
        let _lock = lock(config_dir)?;
        let mut learnings = load(config_dir)?;
        learnings.retain(|learning| {
            visible(learning, project)
                && requested_scope
                    .as_ref()
                    .is_none_or(|scope| scope == &learning.scope)
        });
        learnings
    };
    let mut local_arguments = arguments.clone();
    local_arguments.remove("limit");
    local_arguments.remove("offset");
    let local = search(learnings.clone(), project, &local_arguments)?;
    let rows = local["learnings"]
        .as_array()
        .context("Learning search result missing")?;
    let lexical = rows
        .iter()
        .filter_map(|row| {
            learnings
                .iter()
                .position(|learning| row["id"] == learning.id)
        })
        .collect::<Vec<_>>();

    // Project-local Learning never leaves this Runner. Activating Workers AI opts into
    // semantic ranking only for globally scoped reusable Learning; local lexical results
    // remain available and are fused with those global semantic candidates.
    let (global_indices, documents) = semantic_corpus(&learnings);
    let global_lexical = global_indices
        .iter()
        .enumerate()
        .filter_map(|(document_index, learning_index)| {
            lexical.contains(learning_index).then_some(document_index)
        })
        .collect::<Vec<_>>();
    let revision = crate::digest::sha256_hex(
        &serde_json::to_vec(
            &global_indices
                .iter()
                .map(|index| &learnings[*index])
                .collect::<Vec<_>>(),
        )
        .context("Learning semantic corpus serialization failed")?,
    );
    let ranking = crate::retrieval::rank(
        config_dir,
        "learning:global",
        &revision,
        &documents,
        &query,
        global_lexical,
        crate::retrieval::Disclosure::NONSECRET,
    )
    .await;
    let semantic = ranking
        .order
        .iter()
        .filter_map(|index| global_indices.get(*index).copied())
        .collect::<Vec<_>>();
    hybrid_result(
        &learnings,
        arguments,
        &local,
        &lexical,
        &semantic,
        ranking.state,
        &revision,
    )
}

fn hybrid_result(
    learnings: &[Learning],
    arguments: &Map<String, Value>,
    local: &Value,
    lexical: &[usize],
    semantic: &[usize],
    ranking: Value,
    revision: &str,
) -> std::result::Result<Value, Failure> {
    let limit = number(arguments, "limit", true)?;
    let offset = number(arguments, "offset", false)?.unwrap_or(0);
    let minimum = number(arguments, "min_score", false)?.unwrap_or(0);
    let rows = local["learnings"]
        .as_array()
        .context("Learning search result missing")?;
    let exact = rows
        .iter()
        .filter(|row| row["exact_phrase"] == true || row["exact_tags"].as_u64().unwrap_or(0) > 0)
        .filter_map(|row| {
            learnings
                .iter()
                .position(|learning| row["id"] == learning.id)
        })
        .collect::<Vec<_>>();
    let semantic_available = ranking["semantic"] == "available";
    let mut fused = if semantic_available {
        crate::retrieval::fuse(lexical, semantic)
    } else {
        lexical.to_vec()
    };
    if minimum > 0 {
        fused.retain(|index| rows.iter().any(|row| row["id"] == learnings[*index].id));
    }
    let mut order = exact.clone();
    order.extend(fused.into_iter().filter(|index| !exact.contains(index)));
    let total = order.len();
    let compact = local["compact"] == true;
    let snippet_chars = number(arguments, "snippet_chars", true)?;
    let results = order
        .into_iter()
        .skip(offset)
        .take(limit.unwrap_or(usize::MAX))
        .map(|index| {
            let learning = &learnings[index];
            if let Some(row) = rows.iter().find(|row| row["id"] == learning.id) {
                return row.clone();
            }
            let mut row = json!({
                "id": learning.id,
                "scope": learning.scope,
                "tags": learning.tags,
                "updated_at": learning.updated_at,
                "score": 0,
                "matched_terms": [],
                "exact_phrase": false,
                "exact_tags": 0
            });
            if !compact {
                row["content"] = json!(learning.content);
            } else if let Some(length) = snippet_chars {
                row["snippet"] = json!(learning.content.chars().take(length).collect::<String>());
            }
            row
        })
        .collect::<Vec<_>>();
    Ok(json!({
        "kind": "learning_search",
        "learnings": results,
        "total": total,
        "offset": offset,
        "compact": compact,
        "match": local["match"],
        "ranking": ranking,
        "semantic_candidates_included": semantic_available,
        "semantic_scope": "global_only",
        "corpus_revision": revision
    }))
}

pub fn owner_manage(
    config_dir: &Path,
    arguments: &Map<String, Value>,
) -> std::result::Result<Value, Failure> {
    let action = string(arguments, "action")?;
    match action.as_str() {
        "list" => {
            let _lock = lock(config_dir)?;
            let mut learnings = load(config_dir)?;
            learnings.sort_by_key(|learning| std::cmp::Reverse(learning.updated_at));
            Ok(json!({"kind":"learning_list","learnings":learnings}))
        }
        "record-or-update" => {
            let content = string(arguments, "content")?;
            let tags = tags(arguments)?;
            let scope = string(arguments, "scope")?;
            if scope != "global" {
                let config = crate::core::runtime_config::RuntimeConfig::load(config_dir)?;
                if !config.projects.contains_key(&scope) {
                    return Err(Failure::Invalid(
                        "Learning scope must be global or an exact registered project name".into(),
                    ));
                }
            }
            let id = optional_string(arguments, "id")?
                .unwrap_or_else(|| uuid::Uuid::new_v4().simple().to_string());
            let _lock = lock(config_dir)?;
            let mut learnings = load(config_dir)?;
            let timestamp = now_millis();
            if let Some(existing) = learnings.iter_mut().find(|learning| learning.id == id) {
                existing.scope = scope;
                existing.content = content;
                existing.tags = tags;
                existing.updated_at = timestamp;
            } else {
                learnings.push(Learning {
                    id: id.clone(),
                    scope,
                    content,
                    tags,
                    updated_at: timestamp,
                });
            }
            save(config_dir, &learnings)?;
            let learning = learnings
                .into_iter()
                .find(|learning| learning.id == id)
                .expect("record was just written");
            Ok(json!({"learning":learning}))
        }
        "forget" => {
            let id = string(arguments, "id")?;
            let _lock = lock(config_dir)?;
            let mut learnings = load(config_dir)?;
            let before = learnings.len();
            learnings.retain(|learning| learning.id != id);
            if learnings.len() == before {
                return Err(Failure::Invalid("Learning id was not found".into()));
            }
            save(config_dir, &learnings)?;
            Ok(json!({"forgotten":id}))
        }
        _ => Err(Failure::Invalid(
            "Owner Learning action must be list, record-or-update, or forget".into(),
        )),
    }
}

pub fn manage(
    config_dir: &Path,
    project: &str,
    _project_source_identity: &str,
    arguments: &Map<String, Value>,
) -> std::result::Result<Value, Failure> {
    let action = string(arguments, "action")?;
    match action.as_str() {
        "list" => {
            let _lock = lock(config_dir)?;
            let mut learnings = load(config_dir)?;
            learnings.retain(|learning| visible(learning, project));
            learnings.sort_by_key(|learning| std::cmp::Reverse(learning.updated_at));
            Ok(json!({"kind":"learning_list","learnings": learnings}))
        }
        "get" => {
            let id = string(arguments, "id")?;
            let _lock = lock(config_dir)?;
            let learning = load(config_dir)?
                .into_iter()
                .find(|learning| learning.id == id && visible(learning, project))
                .ok_or_else(|| {
                    Failure::Invalid("manage_learning id is not visible in this project".into())
                })?;
            Ok(json!({"learning":learning}))
        }
        "search" => {
            let _lock = lock(config_dir)?;
            search(load(config_dir)?, project, arguments)
        }
        "record-or-update" => {
            let content = string(arguments, "content")?;
            let tags = tags(arguments)?;
            let scope = normalize_scope(Some(string(arguments, "scope")?), project)?;
            let id = optional_string(arguments, "id")?
                .unwrap_or_else(|| uuid::Uuid::new_v4().simple().to_string());
            let _lock = lock(config_dir)?;
            let mut learnings = load(config_dir)?;
            let timestamp = now_millis();
            if let Some(existing) = learnings.iter_mut().find(|learning| learning.id == id) {
                if !visible(existing, project) {
                    return Err(Failure::Invalid(
                        "manage_learning id is not visible in this project".into(),
                    ));
                }
                existing.scope = scope;
                existing.content = content;
                existing.tags = tags;
                existing.updated_at = timestamp;
            } else {
                learnings.push(Learning {
                    id: id.clone(),
                    scope,
                    content,
                    tags,
                    updated_at: timestamp,
                });
            }
            save(config_dir, &learnings)?;
            let learning = learnings
                .into_iter()
                .find(|learning| learning.id == id)
                .expect("record was just written");
            Ok(json!({"learning": learning}))
        }
        "forget" => {
            let id = string(arguments, "id")?;
            let _lock = lock(config_dir)?;
            let mut learnings = load(config_dir)?;
            let before = learnings.len();
            learnings.retain(|learning| !(learning.id == id && visible(learning, project)));
            if learnings.len() == before {
                return Err(Failure::Invalid(
                    "manage_learning id is not visible in this project".into(),
                ));
            }
            save(config_dir, &learnings)?;
            Ok(json!({"forgotten": id}))
        }
        _ => Err(Failure::Invalid(
            "manage_learning action must be list, search, get, record-or-update, or forget".into(),
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_is_precise_compact_and_caller_bounded_without_hidden_caps() {
        let root = std::env::temp_dir().join(format!(
            "developer-learning-search-{}",
            uuid::Uuid::new_v4()
        ));
        let call = |args: Value| manage(&root, "project", "unused", args.as_object().unwrap());
        let content = format!(
            "Developer MCP browser DevToolsActivePort reliably identifies the managed browser endpoint.\n{}",
            "verified supporting detail ".repeat(3000)
        );
        call(json!({"action":"record-or-update","id":"browser","scope":"global","content":content,"tags":["chrome-devtools","DevToolsActivePort"]})).unwrap();
        call(json!({"action":"record-or-update","id":"unrelated","scope":"global","content":"Developer MCP runtime Git status procedure","tags":["git"]})).unwrap();
        let precise = call(
            json!({"action":"search","query":"Developer MCP browser","limit":1,"snippet_chars":60}),
        )
        .unwrap();
        assert_eq!(precise["total"], 1);
        assert_eq!(precise["learnings"][0]["id"], "browser");
        assert!(precise["learnings"][0].get("content").is_none());
        assert!(
            precise["learnings"][0]["snippet"]
                .as_str()
                .unwrap()
                .chars()
                .count()
                <= 60
        );
        assert!(
            call(json!({"action":"get","id":"browser"})).unwrap()["learning"]["content"].as_str()
                == Some(content.trim()),
            "get must return the complete stored record"
        );
        let broad=call(json!({"action":"search","query":"Developer MCP browser","match":"any","compact":false})).unwrap();
        assert_eq!(broad["total"], 2);
        assert_eq!(broad["learnings"].as_array().unwrap().len(), 2);
        assert_eq!(
            call(json!({"action":"search","query":"DevToolsActivePort"})).unwrap()["learnings"][0]
                ["id"],
            "browser"
        );
        assert!(call(json!({"action":"search","query":"runtime","limit":0})).is_err());
        assert!(call(json!({"action":"search","query":"runtime","compact":"yes"})).is_err());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn explicit_scope_preserves_global_reuse_and_project_isolation() {
        let root =
            std::env::temp_dir().join(format!("developer-learning-scope-{}", uuid::Uuid::new_v4()));
        let call = |project: &str, args: Value| {
            manage(&root, project, "unused", args.as_object().unwrap())
        };
        assert!(
            call(
                "repo-a",
                json!({"action":"record-or-update","content":"local fact","tags":[]})
            )
            .is_err()
        );
        call("repo-a", json!({"action":"record-or-update","id":"general","scope":"global","content":"verified reusable procedure","tags":["runtime"]})).unwrap();
        call("repo-a", json!({"action":"record-or-update","id":"local","scope":"project","content":"repo-a invariant","tags":["runtime"]})).unwrap();
        let a = call("repo-a", json!({"action":"list"})).unwrap();
        assert_eq!(a["learnings"].as_array().unwrap().len(), 2);
        let b = call("repo-b", json!({"action":"list"})).unwrap();
        assert_eq!(b["learnings"].as_array().unwrap().len(), 1);
        assert_eq!(b["learnings"][0]["id"], "general");
        let search = call(
            "repo-b",
            json!({"action":"search","query":"runtime","scope":"global"}),
        )
        .unwrap();
        assert_eq!(search["learnings"][0]["id"], "general");
        assert!(call("repo-b", json!({"action":"record-or-update","id":"local","scope":"global","content":"incorrect promotion","tags":[]})).is_err());
        assert!(call("repo-b", json!({"action":"forget","id":"local"})).is_err());
        call("repo-a", json!({"action":"record-or-update","id":"general","scope":"global","content":"updated verified procedure","tags":[]})).unwrap();
        assert_eq!(
            call("repo-b", json!({"action":"list"})).unwrap()["learnings"][0]["content"],
            "updated verified procedure"
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn record_schema_has_only_final_fields() {
        let learning = Learning {
            id: "x".into(),
            scope: "global".into(),
            content: "lesson".into(),
            tags: vec!["rust".into()],
            updated_at: 1,
        };
        let object = serde_json::to_value(learning)
            .unwrap()
            .as_object()
            .unwrap()
            .keys()
            .cloned()
            .collect::<Vec<_>>();
        assert_eq!(object, vec!["content", "id", "scope", "tags", "updated_at"]);
    }

    #[test]
    fn legacy_store_migrates_once_to_canonical_array() {
        let root = std::env::temp_dir().join(format!(
            "repository-runtime-learning-migration-{}",
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let path = store_path(&root);
        let legacy = json!({
            "version": 1,
            "learnings": [
                {
                    "id": "cross",
                    "applicability": "cross_project",
                    "tags": ["git", "repair"],
                    "problem_pattern": "ordinary Git failed",
                    "preferred_action": "repair ordinary Git",
                    "avoid": "low-level fallback",
                    "evidence": "verified",
                    "confidence": "high",
                    "created_at": 10,
                    "last_verified_at": 20,
                    "must_show": true
                },
                {
                    "id": "local",
                    "applicability": "project_local",
                    "origin_project": "developer-2036",
                    "tags": ["lsp"],
                    "problem_pattern": "language server failure",
                    "preferred_action": "repair configured server",
                    "avoid": "replace the bridge",
                    "evidence": "verified",
                    "confidence": "high",
                    "created_at": 30,
                    "last_verified_at": 0,
                    "must_show": false
                }
            ]
        });
        std::fs::write(&path, serde_json::to_vec_pretty(&legacy).unwrap()).unwrap();

        let learnings = load(&root).unwrap();
        assert_eq!(learnings.len(), 2);
        assert_eq!(learnings[0].id, "cross");
        assert_eq!(learnings[0].scope, "global");
        assert_eq!(learnings[0].updated_at, 20);
        assert!(
            learnings[0]
                .content
                .contains("Problem: ordinary Git failed")
        );
        assert!(learnings[0].content.contains("Legacy priority: must-show"));
        assert_eq!(learnings[1].scope, "developer-2036");
        assert_eq!(learnings[1].updated_at, 30);

        let migrated = std::fs::read(&path).unwrap();
        assert!(serde_json::from_slice::<Vec<Learning>>(&migrated).is_ok());
        assert!(
            serde_json::from_slice::<Value>(&migrated)
                .unwrap()
                .is_array()
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn owner_learning_lists_all_scopes_without_weakening_model_visibility() {
        let root = std::env::temp_dir().join(format!(
            "repository-runtime-owner-learning-{}",
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(
            root.join("runtime.json"),
            serde_json::to_vec_pretty(&json!({
                "servers": {},
                "default_servers": [],
                "default_skills": [],
                "projects": {
                    "repo-a": {"repository":"/repo-a","servers":[],"skills":[]},
                    "repo-b": {"repository":"/repo-b","servers":[],"skills":[]}
                }
            }))
            .unwrap(),
        )
        .unwrap();

        let global = json!({
            "action":"record-or-update",
            "id":"global-one",
            "scope":"global",
            "content":"shared verified lesson",
            "tags":["shared"]
        });
        owner_manage(&root, global.as_object().unwrap()).unwrap();
        let local = json!({
            "action":"record-or-update",
            "id":"repo-b-one",
            "scope":"repo-b",
            "content":"repo b only",
            "tags":["private"]
        });
        owner_manage(&root, local.as_object().unwrap()).unwrap();

        let list = json!({"action":"list"});
        let owner = owner_manage(&root, list.as_object().unwrap()).unwrap();
        assert_eq!(owner["learnings"].as_array().unwrap().len(), 2);

        let model_a = manage(&root, "repo-a", "unused", list.as_object().unwrap()).unwrap();
        assert_eq!(model_a["learnings"].as_array().unwrap().len(), 1);
        assert_eq!(model_a["learnings"][0]["id"], "global-one");

        let invalid = json!({
            "action":"record-or-update",
            "scope":"missing-project",
            "content":"must fail",
            "tags":[]
        });
        assert!(matches!(
            owner_manage(&root, invalid.as_object().unwrap()),
            Err(Failure::Invalid(_))
        ));

        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn semantic_corpus_never_contains_project_scoped_learning() {
        let learnings = vec![
            Learning {
                id: "global".into(),
                scope: "global".into(),
                content: "reusable host recovery guidance".into(),
                tags: vec!["recovery".into()],
                updated_at: 3,
            },
            Learning {
                id: "local".into(),
                scope: "repo-a".into(),
                content: "private repository invariant".into(),
                tags: vec!["private".into()],
                updated_at: 2,
            },
            Learning {
                id: "other".into(),
                scope: "repo-b".into(),
                content: "other private repository detail".into(),
                tags: vec!["private".into()],
                updated_at: 1,
            },
        ];
        let (indices, documents) = semantic_corpus(&learnings);
        assert_eq!(indices, vec![0]);
        assert_eq!(documents.len(), 1);
        assert_eq!(documents[0].id, "global");
        assert!(!documents[0].text.contains("private repository"));
    }

    #[test]
    fn semantic_candidates_extend_lexical_results_without_weakening_phrase_priority() {
        let learnings = vec![
            Learning {
                id: "phrase".into(),
                scope: "global".into(),
                content: "exact recovery phrase for durable jobs".into(),
                tags: vec!["jobs".into()],
                updated_at: 3,
            },
            Learning {
                id: "semantic".into(),
                scope: "global".into(),
                content: "reconcile unfinished background execution before retrying".into(),
                tags: vec!["execution".into()],
                updated_at: 2,
            },
        ];
        let arguments = json!({
            "action": "search",
            "query": "exact recovery phrase",
            "compact": false
        });
        let local = search(learnings.clone(), "repo-a", arguments.as_object().unwrap()).unwrap();
        let result = hybrid_result(
            &learnings,
            arguments.as_object().unwrap(),
            &local,
            &[0],
            &[1, 0],
            json!({"method":"hybrid_candidate_union","semantic":"available","model":crate::retrieval::MODEL}),
            "fixture-revision",
        )
        .unwrap();
        assert_eq!(result["learnings"][0]["id"], "phrase");
        assert_eq!(result["learnings"][1]["id"], "semantic");
        assert_eq!(result["semantic_scope"], "global_only");
        assert_eq!(result["semantic_candidates_included"], true);
    }

    #[test]
    fn invalid_project_local_legacy_record_does_not_rewrite_store() {
        let root = std::env::temp_dir().join(format!(
            "repository-runtime-learning-invalid-{}",
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let path = store_path(&root);
        let legacy = json!({
            "version": 1,
            "learnings": [{
                "id": "local",
                "applicability": "project_local",
                "tags": ["rust"],
                "problem_pattern": "problem",
                "preferred_action": "action",
                "avoid": "avoid",
                "evidence": "evidence",
                "confidence": "high",
                "created_at": 1,
                "last_verified_at": 2,
                "must_show": false
            }]
        });
        let original = serde_json::to_vec_pretty(&legacy).unwrap();
        std::fs::write(&path, &original).unwrap();

        let error = load(&root).unwrap_err().to_string();
        assert!(error.contains("project_local learning has no origin_project"));
        assert_eq!(std::fs::read(&path).unwrap(), original);
        std::fs::remove_dir_all(root).unwrap();
    }
}
