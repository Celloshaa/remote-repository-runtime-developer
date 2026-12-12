//! Private per-repository SQLite history authority for R7.
//!
//! This module owns durable repository semantic history only. Cloudflare/Edge observability remains
//! a separate operational diagnostic surface and is never read or joined here.
//!
//! R7A establishes storage and migration invariants. Public MCP ingress/read APIs are wired in R7B,
//! and legacy Activity authority is removed only in R7D after the cutover is qualified.

use std::fs;
#[cfg(unix)]
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Context, Result, bail};
use rusqlite::{Connection, OptionalExtension, Transaction, TransactionBehavior, params};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use uuid::Uuid;

const HISTORY_ROOT: &str = "repository-history";
const DATABASE_FILE: &str = "history.sqlite3";
const SCHEMA_VERSION: i64 = 9;

#[derive(Clone, Debug)]
pub(crate) struct RepositoryHistory {
    path: PathBuf,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct GuidanceRecord {
    pub guidance_id: String,
    pub turn_id: String,
    pub ordinal: u64,
    pub created_at: u64,
    pub direction: String,
    pub owner_text: String,
    pub close_after_response: bool,
    pub delivered_event_id: Option<String>,
    pub answer_text: Option<String>,
    pub answered_at: Option<u64>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ConversationRecord {
    pub conversation_id: String,
    pub created_at: u64,
    pub updated_at: u64,
    pub turn_count: u64,
    pub current_turn_id: Option<String>,
    pub metadata: Option<Value>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct TurnRecord {
    pub turn_id: String,
    pub conversation_id: String,
    pub ordinal: u64,
    pub started_at: u64,
    pub completed_at: Option<u64>,
    pub status: String,
    pub prompt_bytes: Option<Vec<u8>>,
    pub prompt_sha256: Option<String>,
    pub title: Option<String>,
    pub metadata: Option<Value>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct TurnPageCursor {
    pub started_at: u64,
    pub turn_id: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct LogPageCursor {
    pub ordinal: u64,
    pub item_id: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ArtifactPageCursor {
    pub ordinal: u64,
    pub artifact_id: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RepositoryArtifactPageCursor {
    pub created_at: u64,
    pub turn_id: String,
    pub ordinal: u64,
    pub artifact_id: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct LogItemRecord {
    pub item_id: String,
    pub turn_id: String,
    pub ordinal: u64,
    pub occurred_at: u64,
    pub kind: String,
    pub tool: Option<String>,
    pub summary: String,
    pub status: Option<String>,
    pub request_preview: Option<String>,
    pub result_preview: Option<String>,
    pub detail_sha256: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ArtifactRecord {
    pub artifact_id: String,
    pub turn_id: String,
    pub ordinal: u64,
    pub created_at: u64,
    pub label: String,
    pub uri: String,
    pub stale: bool,
    pub metadata: Option<Value>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct RepositoryArtifactRecord {
    pub artifact: ArtifactRecord,
    pub conversation_id: String,
    pub source_turn_deleted: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct LogItemDetailRecord {
    pub item: LogItemRecord,
    pub detail: Option<Value>,
}

pub(crate) struct TurnWrite<'a> {
    pub turn_id: &'a str,
    pub conversation_id: &'a str,
    pub ordinal: u64,
    pub started_at: u64,
    pub prompt_bytes: Option<&'a [u8]>,
    pub host_turn_hash: Option<&'a str>,
    pub title: Option<&'a str>,
}

pub(crate) struct LogItemWrite<'a> {
    pub item_id: &'a str,
    pub turn_id: &'a str,
    pub ordinal: u64,
    pub occurred_at: u64,
    pub kind: &'a str,
    pub tool: Option<&'a str>,
    pub summary: &'a str,
    pub status: Option<&'a str>,
    pub request_preview: Option<&'a str>,
    pub result_preview: Option<&'a str>,
    pub detail: Option<&'a Value>,
}

pub(crate) struct AutoLogItemWrite<'a> {
    pub item_id: &'a str,
    pub turn_id: &'a str,
    pub occurred_at: u64,
    pub kind: &'a str,
    pub tool: Option<&'a str>,
    pub summary: &'a str,
    pub status: Option<&'a str>,
    pub request_preview: Option<&'a str>,
    pub result_preview: Option<&'a str>,
    pub detail: Option<&'a Value>,
}

pub(crate) struct ArtifactWrite<'a> {
    pub artifact_id: &'a str,
    pub turn_id: &'a str,
    pub ordinal: u64,
    pub created_at: u64,
    pub label: &'a str,
    pub uri: &'a str,
    pub metadata: Option<&'a Value>,
}

pub(crate) struct AutoArtifactWrite<'a> {
    pub artifact_id: &'a str,
    pub turn_id: &'a str,
    pub created_at: u64,
    pub label: &'a str,
    pub uri: &'a str,
    pub metadata: Option<&'a Value>,
}

impl RepositoryHistory {
    pub(crate) fn open(config_dir: &Path, repository: &Path) -> Result<Self> {
        let key = crate::workspace::state_key(config_dir, repository)?;
        Self::open_key(config_dir, &key)
    }

    fn open_key(config_dir: &Path, key: &str) -> Result<Self> {
        if key.is_empty() || key.len() > 128 || !key.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            bail!("repository history state key is invalid");
        }
        let base = config_dir.join(HISTORY_ROOT);
        private_directory(&base)?;
        let directory = base.join(key);
        private_directory(&directory)?;
        let path = directory.join(DATABASE_FILE);
        ensure_private_database_file(&path)?;
        let history = Self { path };
        let mut connection = history.connection()?;
        initialize_schema(&mut connection)?;
        Ok(history)
    }

    pub(crate) fn path(&self) -> &Path {
        &self.path
    }

    fn connection(&self) -> Result<Connection> {
        let connection = Connection::open(&self.path)
            .with_context(|| format!("cannot open repository history {}", self.path.display()))?;
        connection.busy_timeout(Duration::from_secs(5))?;
        connection.execute_batch(
            "PRAGMA foreign_keys = ON;
             PRAGMA synchronous = NORMAL;",
        )?;
        Ok(connection)
    }

    pub(crate) fn ensure_conversation(
        &self,
        conversation_id: &str,
        created_at: u64,
        source: &str,
    ) -> Result<()> {
        validate_identity("conversation", conversation_id)?;
        if source.trim().is_empty() {
            bail!("repository history conversation source is empty");
        }
        let connection = self.connection()?;
        connection.execute(
            "INSERT INTO conversations(
                conversation_id, created_at, updated_at, turn_count, current_turn_id, metadata_json, source
             ) VALUES (?1, ?2, ?2, 0, NULL, NULL, ?3)
             ON CONFLICT(conversation_id) DO NOTHING",
            params![conversation_id, sql_i64(created_at)?, source],
        )?;
        let stored: String = connection.query_row(
            "SELECT source FROM conversations WHERE conversation_id = ?1",
            [conversation_id],
            |row| row.get(0),
        )?;
        if stored != source && !(stored == "legacy_activity" && source == "host") {
            bail!("repository history conversation source does not match existing authority");
        }
        Ok(())
    }

    /// The binding survives lease release and process restart. Host metadata is correlation,
    /// never authorization; the caller has already selected an authorized repository database.
    pub(crate) fn bound_conversation(&self, host: Option<&str>, explicit: Option<&str>) -> Result<Option<String>> {
        if let Some(host) = host {
            let bound: Option<String> = self.connection()?.query_row(
                "SELECT conversation_id FROM conversation_hosts WHERE host_key=?1", [host], |row| row.get(0)).optional()?;
            if bound.is_some() { return Ok(bound); }
        }
        Ok(match explicit { Some(id) => self.conversation(id)?.map(|value| value.conversation_id), None => None })
    }

    pub(crate) fn record_conversation_branch(&self, conversation: &str, branch: Option<&str>) -> Result<()> {
        let mut connection = self.connection()?;
        let transaction = connection.transaction()?;
        let bytes: Option<Vec<u8>> = transaction.query_row("SELECT metadata_json FROM conversations WHERE conversation_id=?1", [conversation], |row| row.get(0))?;
        let mut metadata = decode_optional_json(bytes)?.unwrap_or_else(|| serde_json::json!({}));
        metadata["workspace_branch"] = serde_json::json!(branch);
        transaction.execute("UPDATE conversations SET metadata_json=?2 WHERE conversation_id=?1", params![conversation,serde_json::to_vec(&metadata)?])?;
        transaction.commit()?;
        Ok(())
    }

    pub(crate) fn unbind_host(&self, host: &str) -> Result<()> {
        self.connection()?.execute("DELETE FROM conversation_hosts WHERE host_key=?1", [host])?;
        Ok(())
    }

    pub(crate) fn resolve_conversation(
        &self,
        host_key: Option<&str>,
        explicit_id: Option<&str>,
        now: u64,
    ) -> Result<ConversationRecord> {
        let mut connection = self.connection()?;
        let transaction =
            connection.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let bound: Option<String> = match host_key {
            Some(key) => transaction
                .query_row(
                    "SELECT conversation_id FROM conversation_hosts WHERE host_key = ?1",
                    [key],
                    |row| row.get(0),
                )
                .optional()?,
            None => None,
        };
        if let (Some(bound), Some(explicit)) = (bound.as_deref(), explicit_id)
            && bound != explicit
        {
            bail!("conversation_id does not match this host conversation");
        }
        let id = bound
            .or_else(|| explicit_id.map(str::to_owned))
            .unwrap_or_else(|| Uuid::new_v4().to_string());
        validate_identity("conversation", &id)?;
        if explicit_id.is_some()
            && !transaction.query_row(
                "SELECT EXISTS(SELECT 1 FROM conversations WHERE conversation_id = ?1)",
                [&id],
                |row| row.get::<_, bool>(0),
            )?
        {
            bail!("conversation_id is unavailable in this repository");
        }
        transaction.execute(
            "INSERT INTO conversations(conversation_id,created_at,updated_at,source)
             VALUES (?1,?2,?2,'host') ON CONFLICT(conversation_id) DO NOTHING",
            params![id, sql_i64(now)?],
        )?;
        if let Some(key) = host_key {
            let existing: Option<String> = transaction
                .query_row(
                    "SELECT host_key FROM conversation_hosts WHERE conversation_id = ?1",
                    [&id],
                    |row| row.get(0),
                )
                .optional()?;
            if existing.as_deref().is_some_and(|value| value != key) {
                bail!("conversation_id belongs to a different host conversation");
            }
            transaction.execute(
                "INSERT INTO conversation_hosts(host_key,conversation_id) VALUES (?1,?2)
                 ON CONFLICT(host_key) DO NOTHING",
                params![key, id],
            )?;
        }
        transaction.execute(
            "UPDATE conversations SET updated_at = MAX(updated_at,?2) WHERE conversation_id = ?1",
            params![id, sql_i64(now)?],
        )?;
        transaction.commit()?;
        self.conversation(&id)?
            .context("resolved conversation is unavailable")
    }

    pub(crate) fn conversation(&self, conversation_id: &str) -> Result<Option<ConversationRecord>> {
        validate_identity("conversation", conversation_id)?;
        let connection = self.connection()?;
        connection
            .query_row(
                "SELECT conversation_id, created_at, updated_at, turn_count, current_turn_id, metadata_json
                 FROM conversations WHERE conversation_id = ?1",
                [conversation_id],
                |row| {
                    Ok(ConversationRecord {
                        conversation_id: row.get(0)?,
                        created_at: sql_u64(row.get::<_, i64>(1)?)?,
                        updated_at: sql_u64(row.get::<_, i64>(2)?)?,
                        turn_count: sql_u64(row.get::<_, i64>(3)?)?,
                        current_turn_id: row.get(4)?,
                        metadata: decode_optional_json(row.get(5)?)?,
                    })
                },
            )
            .optional()
            .map_err(Into::into)
    }

    pub(crate) fn latest_conversation(&self) -> Result<Option<ConversationRecord>> {
        let connection = self.connection()?;
        connection
            .query_row(
                "SELECT conversation_id, created_at, updated_at, turn_count, current_turn_id, metadata_json
                 FROM conversations
                 ORDER BY updated_at DESC, created_at DESC, conversation_id ASC
                 LIMIT 1",
                [],
                |row| {
                    Ok(ConversationRecord {
                        conversation_id: row.get(0)?,
                        created_at: sql_u64(row.get::<_, i64>(1)?)?,
                        updated_at: sql_u64(row.get::<_, i64>(2)?)?,
                        turn_count: sql_u64(row.get::<_, i64>(3)?)?,
                        current_turn_id: row.get(4)?,
                        metadata: decode_optional_json(row.get(5)?)?,
                    })
                },
            )
            .optional()
            .map_err(Into::into)
    }

    pub(crate) fn is_empty(&self) -> Result<bool> {
        let connection = self.connection()?;
        let count: i64 =
            connection.query_row("SELECT COUNT(*) FROM conversations", [], |row| row.get(0))?;
        Ok(count == 0)
    }

    /// Stable repository-scoped descriptors; never reads Turn bodies or evidence.
    pub(crate) fn conversation_page(
        &self,
        cursor: Option<&str>,
        limit: usize,
    ) -> Result<(Vec<ConversationRecord>, Option<String>)> {
        let connection = self.connection()?;
        let before = cursor
            .map(|id| {
                self.conversation(id)
                    .and_then(|value| value.context("Conversation cursor is unavailable"))
            })
            .transpose()?;
        let mut statement = connection.prepare(
            "SELECT conversation_id, created_at, updated_at, turn_count, current_turn_id, metadata_json
             FROM conversations WHERE ?1 IS NULL OR created_at < ?2
                 OR (created_at = ?2 AND conversation_id < ?1)
             ORDER BY created_at DESC, conversation_id DESC LIMIT ?3")?;
        let rows = statement.query_map(
            params![
                before.as_ref().map(|value| value.conversation_id.as_str()),
                before
                    .as_ref()
                    .map(|value| sql_i64(value.created_at))
                    .transpose()?,
                i64::try_from(
                    limit
                        .checked_add(1)
                        .context("Conversation limit overflow")?
                )?,
            ],
            |row| {
                Ok(ConversationRecord {
                    conversation_id: row.get(0)?,
                    created_at: sql_u64(row.get(1)?)?,
                    updated_at: sql_u64(row.get(2)?)?,
                    turn_count: sql_u64(row.get(3)?)?,
                    current_turn_id: row.get(4)?,
                    metadata: decode_optional_json(row.get(5)?)?,
                })
            },
        )?;
        let mut values = rows.collect::<rusqlite::Result<Vec<_>>>()?;
        let more = values.len() > limit;
        values.truncate(limit);
        let next = more
            .then(|| values.last().map(|value| value.conversation_id.clone()))
            .flatten();
        Ok((values, next))
    }

    pub(crate) fn ensure_turn(
        &self,
        conversation_id: &str,
        host_turn_hash: Option<&str>,
        prompt_bytes: Option<&[u8]>,
        started_at: u64,
        title: Option<&str>,
    ) -> Result<(TurnRecord, bool)> {
        self.ensure_turn_identity(conversation_id, host_turn_hash, prompt_bytes, started_at, title, false)
    }

    /// Model-generated interaction IDs are not authoritative user-message boundaries.
    pub(crate) fn ensure_turn_identity(
        &self, conversation_id: &str, host_turn_hash: Option<&str>,
        prompt_bytes: Option<&[u8]>, started_at: u64, title: Option<&str>,
        reuse_active_prompt: bool,
    ) -> Result<(TurnRecord, bool)> {
        validate_identity("conversation", conversation_id)?;
        if let Some(host_turn_hash) = host_turn_hash {
            validate_identity("host turn hash", host_turn_hash)?;
        }
        if let Some(prompt_bytes) = prompt_bytes {
            std::str::from_utf8(prompt_bytes)
                .context("repository history exact prompt bytes must be UTF-8")?;
        }
        let prompt_sha256 = prompt_bytes.map(hash);
        let mut connection = self.connection()?;
        let transaction = connection.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        if let Some(host_turn_hash) = host_turn_hash {
            let existing = {
                let mut statement = transaction.prepare(
                    "SELECT turn_id, conversation_id, ordinal, started_at,
                            completed_at, status, prompt_bytes, prompt_sha256, title, metadata_json
                     FROM turns
                     WHERE conversation_id = ?1 AND host_turn_hash = ?2 AND deleted_at IS NULL",
                )?;
                statement
                    .query_row(params![conversation_id, host_turn_hash], turn_record)
                    .optional()?
            };
            if let Some(mut existing) = existing {
                match (&existing.prompt_bytes, prompt_bytes) {
                    (Some(current), Some(incoming)) if current.as_slice() != incoming => {
                        bail!(
                            "host turn exact prompt bytes conflict with existing repository history"
                        );
                    }
                    (None, Some(incoming)) => {
                        transaction.execute(
                            "UPDATE turns
                             SET prompt_bytes = ?2, prompt_sha256 = ?3
                             WHERE turn_id = ?1",
                            params![existing.turn_id, incoming, prompt_sha256],
                        )?;
                        existing.prompt_bytes = Some(incoming.to_vec());
                        existing.prompt_sha256 = prompt_sha256;
                    }
                    _ => {}
                }
                transaction.commit()?;
                return Ok((existing, false));
            }
        }
        // An owner-input exchange is a continuation, not a new task boundary.
        // Keep this decision in the same transaction as global supersession.
        let waiting = transaction.query_row(
            "SELECT turn_id, conversation_id, ordinal, started_at, completed_at, status,
                    prompt_bytes, prompt_sha256, title, metadata_json FROM turns t
             WHERE conversation_id=?1 AND status='active' AND deleted_at IS NULL
               AND EXISTS(SELECT 1 FROM turn_guidance g WHERE g.turn_id=t.turn_id
                   AND direction='model_to_owner'
                   AND (answer_text IS NULL OR delivered_event_id IS NULL
                       OR NOT EXISTS(SELECT 1 FROM log_items r
                           WHERE r.item_id='review:' || g.delivered_event_id AND r.status='success')))
             ORDER BY ordinal DESC LIMIT 1",
            [conversation_id], turn_record,
        ).optional()?;
        if let Some(turn) = waiting {
            transaction.commit()?;
            return Ok((turn, false));
        }
        if reuse_active_prompt && let Some(prompt) = prompt_bytes {
            let existing = transaction.query_row(
                "SELECT turn_id, conversation_id, ordinal, started_at, completed_at, status,
                        prompt_bytes, prompt_sha256, title, metadata_json FROM turns
                 WHERE conversation_id=?1 AND status='active' AND deleted_at IS NULL
                   AND prompt_bytes=?2 ORDER BY ordinal DESC LIMIT 1",
                params![conversation_id, prompt], turn_record,
            ).optional()?;
            if let Some(turn) = existing {
                transaction.commit()?;
                return Ok((turn, false));
            }
        }
        let ordinal: i64 = transaction.query_row(
            "SELECT COALESCE(MAX(ordinal), -1) + 1
             FROM turns WHERE conversation_id = ?1",
            [conversation_id],
            |row| row.get(0),
        )?;
        // Beginning a new repository interaction is concrete evidence that every unfinished
        // prior repository Turn was superseded. Keep this atomic with insertion and repair
        // Conversation pointers; never invent a timeout or background janitor.
        let waiting_elsewhere: bool = transaction.query_row(
            "SELECT EXISTS(SELECT 1 FROM turns t JOIN turn_guidance g USING(turn_id)
             WHERE t.status='active' AND t.deleted_at IS NULL
               AND g.direction='model_to_owner'
               AND (g.answer_text IS NULL OR g.delivered_event_id IS NULL
                   OR NOT EXISTS(SELECT 1 FROM log_items r
                       WHERE r.item_id='review:' || g.delivered_event_id AND r.status='success')))",
            [], |row| row.get(0),
        )?;
        if waiting_elsewhere {
            bail!("An active Turn is waiting for owner input. Resume its Conversation, or explicitly cancel/take over that work before starting another Turn in this Workspace");
        }
        let prior_active = {
            let mut statement = transaction.prepare(
                "SELECT turn_id, conversation_id, metadata_json
                 FROM turns WHERE status = 'active' AND deleted_at IS NULL",
            )?;
            let rows = statement.query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, Option<Vec<u8>>>(2)?,
                ))
            })?;
            rows.collect::<rusqlite::Result<Vec<_>>>()?
        };
        for (prior_turn_id, prior_conversation_id, stored_metadata) in prior_active {
            let mut metadata =
                decode_optional_json(stored_metadata)?.unwrap_or_else(|| serde_json::json!({}));
            if let Some(continuation) = metadata
                .get_mut("continuation")
                .and_then(Value::as_object_mut)
                && continuation.get("state").and_then(Value::as_str)
                    == Some("awaiting_model_continuation")
            {
                continuation.insert("state".into(), Value::String("superseded".into()));
                continuation.insert(
                    "reason".into(),
                    Value::String("continuation_not_acknowledged".into()),
                );
                continuation.insert("updated_at".into(), Value::from(started_at));
            }
            transaction.execute(
                "UPDATE turns
                 SET completed_at = ?2, status = 'superseded_unfinalized', metadata_json = ?3
                 WHERE turn_id = ?1 AND status = 'active'",
                params![
                    prior_turn_id,
                    sql_i64(started_at)?,
                    serde_json::to_vec(&metadata)?
                ],
            )?;
            transaction.execute(
                "UPDATE conversations
                 SET updated_at = MAX(updated_at, ?2), current_turn_id = NULL
                 WHERE conversation_id = ?1 AND current_turn_id = ?3",
                params![prior_conversation_id, sql_i64(started_at)?, prior_turn_id],
            )?;
        }
        let turn_id = Uuid::new_v4().to_string();
        transaction.execute(
            "INSERT INTO turns(
                turn_id, conversation_id, ordinal, started_at, completed_at, status,
                prompt_bytes, prompt_sha256, host_turn_hash, title, metadata_json
             ) VALUES (?1, ?2, ?3, ?4, NULL, 'active', ?5, ?6, ?7, ?8, NULL)",
            params![
                turn_id,
                conversation_id,
                ordinal,
                sql_i64(started_at)?,
                prompt_bytes,
                prompt_sha256,
                host_turn_hash,
                title
            ],
        )?;
        let turn = TurnRecord {
            turn_id,
            conversation_id: conversation_id.to_owned(),
            ordinal: sql_u64(ordinal)?,
            started_at,
            completed_at: None,
            status: "active".to_owned(),
            prompt_bytes: prompt_bytes.map(ToOwned::to_owned),
            prompt_sha256,
            title: title.map(str::to_owned),
            metadata: None,
        };
        transaction.execute(
            "UPDATE conversations
             SET updated_at = ?2,
                 turn_count = turn_count + 1,
                 current_turn_id = ?3
             WHERE conversation_id = ?1",
            params![conversation_id, sql_i64(started_at)?, turn.turn_id],
        )?;
        transaction.commit()?;
        Ok((turn, true))
    }

    pub(crate) fn insert_turn(&self, turn: TurnWrite<'_>) -> Result<()> {
        validate_identity("turn", turn.turn_id)?;
        validate_identity("conversation", turn.conversation_id)?;
        let prompt_sha256 = turn.prompt_bytes.map(hash);
        let connection = self.connection()?;
        connection.execute(
            "INSERT INTO turns(
                turn_id, conversation_id, ordinal, started_at, completed_at, status,
                prompt_bytes, prompt_sha256, host_turn_hash, title, metadata_json
             ) VALUES (?1, ?2, ?3, ?4, ?4, 'completed', ?5, ?6, ?7, ?8, NULL)",
            params![
                turn.turn_id,
                turn.conversation_id,
                sql_i64(turn.ordinal)?,
                sql_i64(turn.started_at)?,
                turn.prompt_bytes,
                prompt_sha256,
                turn.host_turn_hash,
                turn.title
            ],
        )?;
        Ok(())
    }

    pub(crate) fn append_log_item(&self, item: LogItemWrite<'_>) -> Result<()> {
        validate_log_item(&item)?;
        let detail_json = item.detail.map(serde_json::to_vec).transpose()?;
        let detail_sha256 = detail_json.as_deref().map(hash);
        let connection = self.connection()?;
        insert_log_item(
            &connection,
            &item,
            detail_json.as_deref(),
            detail_sha256.as_deref(),
        )
    }

    pub(crate) fn append_log_item_auto(&self, item: AutoLogItemWrite<'_>) -> Result<()> {
        validate_identity("log item", item.item_id)?;
        validate_identity("turn", item.turn_id)?;
        if item.kind.trim().is_empty() || item.summary.trim().is_empty() {
            bail!("repository history log item kind/summary is empty");
        }
        let detail_json = item.detail.map(serde_json::to_vec).transpose()?;
        let detail_sha256 = detail_json.as_deref().map(hash);
        let mut connection = self.connection()?;
        let transaction = connection.transaction()?;
        let existing_turn: Option<String> = transaction
            .query_row(
                "SELECT turn_id FROM log_items WHERE item_id = ?1",
                [item.item_id],
                |row| row.get(0),
            )
            .optional()?;
        if let Some(existing_turn) = existing_turn {
            if existing_turn == item.turn_id {
                return Ok(());
            }
            bail!("repository history log item identity belongs to another Turn");
        }
        let ordinal: i64 = transaction.query_row(
            "SELECT COALESCE(MAX(ordinal), -1) + 1 FROM log_items WHERE turn_id = ?1",
            [item.turn_id],
            |row| row.get(0),
        )?;
        let row = LogItemWrite {
            item_id: item.item_id,
            turn_id: item.turn_id,
            ordinal: sql_u64(ordinal)?,
            occurred_at: item.occurred_at,
            kind: item.kind,
            tool: item.tool,
            summary: item.summary,
            status: item.status,
            request_preview: item.request_preview,
            result_preview: item.result_preview,
            detail: None,
        };
        insert_log_item(
            &transaction,
            &row,
            detail_json.as_deref(),
            detail_sha256.as_deref(),
        )?;
        transaction.commit()?;
        Ok(())
    }

    pub(crate) fn append_review_with_owner_input_requests(
        &self,
        conversation_id: &str,
        item: AutoLogItemWrite<'_>,
        prompts: &[&str],
    ) -> Result<bool> {
        validate_identity("conversation", conversation_id)?;
        validate_identity("log item", item.item_id)?;
        validate_identity("turn", item.turn_id)?;
        if item.kind.trim().is_empty() || item.summary.trim().is_empty() {
            bail!("repository history log item kind/summary is empty");
        }
        if prompts.iter().any(|prompt| prompt.trim().is_empty()) {
            bail!("Owner input request requires a prompt");
        }
        let detail_json = item.detail.map(serde_json::to_vec).transpose()?;
        let detail_sha256 = detail_json.as_deref().map(hash);
        let occurred_at = sql_i64(item.occurred_at)?;
        let mut connection = self.connection()?;
        let transaction =
            connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let existing_turn: Option<String> = transaction
            .query_row(
                "SELECT turn_id FROM log_items WHERE item_id = ?1",
                [item.item_id],
                |row| row.get(0),
            )
            .optional()?;
        if let Some(existing_turn) = existing_turn {
            if existing_turn == item.turn_id {
                return Ok(false);
            }
            bail!("repository history log item identity belongs to another Turn");
        }
        let active: bool = transaction.query_row(
            "SELECT EXISTS(SELECT 1 FROM turns WHERE conversation_id=?1 AND turn_id=?2 AND status='active' AND deleted_at IS NULL)",
            params![conversation_id, item.turn_id],
            |row| row.get(0),
        )?;
        if !active {
            bail!("Owner input request requires an active Turn");
        }
        let mut guidance_ordinal: i64 = transaction.query_row(
            "SELECT COALESCE(MAX(ordinal)+1,0) FROM turn_guidance WHERE turn_id=?1",
            [item.turn_id],
            |row| row.get(0),
        )?;
        for prompt in prompts {
            transaction.execute(
                "INSERT INTO turn_guidance(guidance_id,turn_id,ordinal,created_at,direction,owner_text,close_after_response) VALUES(?1,?2,?3,?4,'model_to_owner',?5,0)",
                params![
                    Uuid::new_v4().to_string(),
                    item.turn_id,
                    guidance_ordinal,
                    occurred_at,
                    prompt.trim()
                ],
            )?;
            guidance_ordinal += 1;
        }
        let ordinal: i64 = transaction.query_row(
            "SELECT COALESCE(MAX(ordinal), -1) + 1 FROM log_items WHERE turn_id = ?1",
            [item.turn_id],
            |row| row.get(0),
        )?;
        let row = LogItemWrite {
            item_id: item.item_id,
            turn_id: item.turn_id,
            ordinal: sql_u64(ordinal)?,
            occurred_at: item.occurred_at,
            kind: item.kind,
            tool: item.tool,
            summary: item.summary,
            status: item.status,
            request_preview: item.request_preview,
            result_preview: item.result_preview,
            detail: None,
        };
        insert_log_item(
            &transaction,
            &row,
            detail_json.as_deref(),
            detail_sha256.as_deref(),
        )?;
        transaction.commit()?;
        Ok(true)
    }

    pub(crate) fn append_artifact(&self, artifact: ArtifactWrite<'_>) -> Result<()> {
        validate_identity("artifact", artifact.artifact_id)?;
        validate_identity("turn", artifact.turn_id)?;
        if artifact.label.trim().is_empty() || artifact.uri.trim().is_empty() {
            bail!("repository history artifact label/uri is empty");
        }
        let metadata_json = artifact.metadata.map(serde_json::to_vec).transpose()?;
        let connection = self.connection()?;
        connection.execute(
            "INSERT INTO artifacts(
                artifact_id, turn_id, ordinal, created_at, label, uri, stale, metadata_json
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, 0, ?7)",
            params![
                artifact.artifact_id,
                artifact.turn_id,
                sql_i64(artifact.ordinal)?,
                sql_i64(artifact.created_at)?,
                artifact.label,
                artifact.uri,
                metadata_json
            ],
        )?;
        Ok(())
    }

    pub(crate) fn append_artifact_once(&self, artifact: AutoArtifactWrite<'_>) -> Result<bool> {
        validate_identity("artifact", artifact.artifact_id)?;
        validate_identity("turn", artifact.turn_id)?;
        if artifact.label.trim().is_empty() || artifact.uri.trim().is_empty() {
            bail!("repository history artifact label/uri is empty");
        }
        let metadata_json = artifact.metadata.map(serde_json::to_vec).transpose()?;
        let mut connection = self.connection()?;
        let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let existing: Option<i64> = transaction
            .query_row(
                "SELECT ordinal FROM artifacts WHERE turn_id = ?1 AND artifact_id = ?2",
                params![artifact.turn_id, artifact.artifact_id],
                |row| row.get(0),
            )
            .optional()?;
        if existing.is_some() {
            transaction.execute(
                "UPDATE artifacts
                 SET created_at = ?3, label = ?4, uri = ?5, stale = 0, metadata_json = ?6
                 WHERE turn_id = ?1 AND artifact_id = ?2",
                params![
                    artifact.turn_id,
                    artifact.artifact_id,
                    sql_i64(artifact.created_at)?,
                    artifact.label,
                    artifact.uri,
                    metadata_json
                ],
            )?;
            transaction.commit()?;
            return Ok(false);
        }
        let ordinal: i64 = transaction.query_row(
            "SELECT COALESCE(MAX(ordinal), -1) + 1 FROM artifacts WHERE turn_id = ?1",
            [artifact.turn_id],
            |row| row.get(0),
        )?;
        transaction.execute(
            "INSERT INTO artifacts(
                artifact_id, turn_id, ordinal, created_at, label, uri, stale, metadata_json
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, 0, ?7)",
            params![
                artifact.artifact_id,
                artifact.turn_id,
                ordinal,
                sql_i64(artifact.created_at)?,
                artifact.label,
                artifact.uri,
                metadata_json
            ],
        )?;
        transaction.commit()?;
        Ok(true)
    }

    pub(crate) fn mark_artifact_stale(&self, artifact_id: &str, stale: bool) -> Result<()> {
        validate_identity("artifact", artifact_id)?;
        let connection = self.connection()?;
        let changed = connection.execute(
            "UPDATE artifacts SET stale = ?2 WHERE artifact_id = ?1",
            params![artifact_id, if stale { 1_i64 } else { 0_i64 }],
        )?;
        if changed == 0 {
            bail!("repository history artifact is unavailable");
        }
        Ok(())
    }

    pub(crate) fn replace_handoff(&self, snapshot: &Value, updated_at: u64) -> Result<bool> {
        let bytes = serde_json::to_vec(snapshot)?;
        let sha256 = hash(&bytes);
        let connection = self.connection()?;
        let changed = connection.execute(
            "INSERT INTO repository_handoff(singleton, snapshot_json, snapshot_sha256, updated_at)
             VALUES (1, ?1, ?2, ?3)
             ON CONFLICT(singleton) DO UPDATE SET
               snapshot_json = excluded.snapshot_json,
               snapshot_sha256 = excluded.snapshot_sha256,
               updated_at = excluded.updated_at
             WHERE repository_handoff.snapshot_sha256 <> excluded.snapshot_sha256",
            params![bytes, sha256, sql_i64(updated_at)?],
        )?;
        Ok(changed != 0)
    }

    pub(crate) fn reset_handoff(&self) -> Result<bool> {
        let connection = self.connection()?;
        Ok(connection.execute("DELETE FROM repository_handoff WHERE singleton = 1", [])? != 0)
    }

    pub(crate) fn latest_turns(
        &self,
        conversation_id: &str,
        limit: usize,
    ) -> Result<Vec<TurnRecord>> {
        self.turn_page(conversation_id, None, limit)
            .map(|(turns, _)| turns)
    }

    pub(crate) fn turn(&self, conversation_id: &str, turn_id: &str) -> Result<Option<TurnRecord>> {
        validate_identity("conversation", conversation_id)?;
        validate_identity("turn", turn_id)?;
        let connection = self.connection()?;
        connection
            .query_row(
                "SELECT turn_id, conversation_id, ordinal, started_at,
                        completed_at, status, prompt_bytes, prompt_sha256, title, metadata_json
                 FROM turns
                 WHERE conversation_id = ?1 AND turn_id = ?2 AND deleted_at IS NULL",
                params![conversation_id, turn_id],
                turn_record,
            )
            .optional()
            .map_err(Into::into)
    }

    pub(crate) fn record_turn_git_before(
        &self,
        conversation_id: &str,
        turn_id: &str,
        git: &Value,
    ) -> Result<()> {
        let mut connection = self.connection()?;
        let transaction = connection.transaction()?;
        let stored: Option<Vec<u8>> = transaction.query_row(
            "SELECT metadata_json FROM turns WHERE conversation_id=?1 AND turn_id=?2",
            params![conversation_id, turn_id],
            |row| row.get(0),
        )?;
        let mut metadata = decode_optional_json(stored)?.unwrap_or_else(|| serde_json::json!({}));
        if metadata.get("git_before").is_none() {
            metadata["git_before"] = git.clone();
            transaction.execute("UPDATE turns SET metadata_json=?3 WHERE conversation_id=?1 AND turn_id=?2 AND status='active'",
                params![conversation_id,turn_id,serde_json::to_vec(&metadata)?])?;
        }
        transaction.commit()?;
        Ok(())
    }

    pub(crate) fn mark_continuation_pending(
        &self,
        conversation_id: &str,
        turn_id: &str,
        linked_event_id: &str,
        tool: &str,
        observed_at: u64,
    ) -> Result<()> {
        validate_identity("conversation", conversation_id)?;
        validate_identity("turn", turn_id)?;
        if linked_event_id.trim().is_empty() || tool.trim().is_empty() {
            bail!("continuation debt requires linked_event_id and tool");
        }
        let mut connection = self.connection()?;
        let transaction = connection.transaction()?;
        let previous: Option<Vec<u8>> = transaction.query_row(
            "SELECT metadata_json FROM turns
             WHERE conversation_id = ?1 AND turn_id = ?2 AND status = 'active'",
            params![conversation_id, turn_id],
            |row| row.get(0),
        )?;
        let mut metadata = decode_optional_json(previous)?.unwrap_or_else(|| serde_json::json!({}));
        metadata["continuation"] = serde_json::json!({
            "state": "awaiting_model_continuation",
            "linked_event_id": linked_event_id,
            "tool": tool,
            "updated_at": observed_at,
        });
        transaction.execute(
            "UPDATE turns SET metadata_json = ?3
             WHERE conversation_id = ?1 AND turn_id = ?2 AND status = 'active'",
            params![conversation_id, turn_id, serde_json::to_vec(&metadata)?],
        )?;
        transaction.commit()?;
        Ok(())
    }

    pub(crate) fn acknowledge_continuation(
        &self,
        conversation_id: &str,
        turn_id: &str,
        review_of: &str,
        acknowledged_at: u64,
    ) -> Result<bool> {
        validate_identity("conversation", conversation_id)?;
        validate_identity("turn", turn_id)?;
        let mut connection = self.connection()?;
        let transaction = connection.transaction()?;
        let previous: Option<Vec<u8>> = transaction.query_row(
            "SELECT metadata_json FROM turns
             WHERE conversation_id = ?1 AND turn_id = ?2 AND status = 'active'",
            params![conversation_id, turn_id],
            |row| row.get(0),
        )?;
        let mut metadata = decode_optional_json(previous)?.unwrap_or_else(|| serde_json::json!({}));
        let Some(continuation) = metadata
            .get_mut("continuation")
            .and_then(Value::as_object_mut)
        else {
            return Ok(false);
        };
        if continuation.get("state").and_then(Value::as_str) != Some("awaiting_model_continuation")
            || continuation.get("linked_event_id").and_then(Value::as_str) != Some(review_of)
        {
            return Ok(false);
        }
        continuation.insert("state".into(), Value::String("acknowledged".into()));
        continuation.insert("acknowledged_at".into(), Value::from(acknowledged_at));
        continuation.insert("updated_at".into(), Value::from(acknowledged_at));
        transaction.execute(
            "UPDATE turns SET metadata_json = ?3
             WHERE conversation_id = ?1 AND turn_id = ?2 AND status = 'active'",
            params![conversation_id, turn_id, serde_json::to_vec(&metadata)?],
        )?;
        transaction.commit()?;
        Ok(true)
    }

    pub(crate) fn finalize_turn(
        &self,
        conversation_id: &str,
        turn_id: &str,
        completed_at: u64,
        status: &str,
    ) -> Result<()> {
        self.finalize_turn_with_state(conversation_id, turn_id, completed_at, status, None)
    }

    pub(crate) fn finalize_turn_with_state(
        &self,
        conversation_id: &str,
        turn_id: &str,
        completed_at: u64,
        status: &str,
        final_state: Option<&Value>,
    ) -> Result<()> {
        self.finalize_turn_transaction(conversation_id, turn_id, completed_at, status, final_state, None)?;
        Ok(())
    }

    /// The owner may submit until this transaction either claims Guidance or closes the Turn.
    pub(crate) fn finalize_model_turn(
        &self,
        conversation_id: &str,
        turn_id: &str,
        completed_at: u64,
        status: &str,
        final_state: Option<&Value>,
        tool: &str,
    ) -> Result<Option<String>> {
        self.finalize_turn_transaction(conversation_id, turn_id, completed_at, status, final_state, Some(tool))
    }

    fn finalize_turn_transaction(
        &self,
        conversation_id: &str,
        turn_id: &str,
        completed_at: u64,
        status: &str,
        final_state: Option<&Value>,
        model_tool: Option<&str>,
    ) -> Result<Option<String>> {
        validate_identity("conversation", conversation_id)?;
        validate_identity("turn", turn_id)?;
        if status.trim().is_empty() {
            bail!("repository history turn status is empty");
        }
        let mut connection = self.connection()?;
        let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let (previous, existing_status): (Option<Vec<u8>>, String) = transaction.query_row(
            "SELECT metadata_json, status FROM turns WHERE conversation_id = ?1 AND turn_id = ?2",
            params![conversation_id, turn_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?;
        if existing_status == "active" && let Some(tool) = model_tool {
            let event = format!("guidance-finalization:{}", Uuid::new_v4());
            let claimed = transaction.execute(
                "UPDATE turn_guidance SET delivered_event_id=?2 WHERE turn_id=?1 AND direction='owner_to_model' AND answer_text IS NULL",
                params![turn_id, event],
            )?;
            if claimed > 0 {
                let ordinal = next_ordinal(
                    &transaction,
                    "SELECT COALESCE(MAX(ordinal), -1) + 1 FROM log_items WHERE turn_id = ?1",
                    turn_id,
                )?;
                insert_log_item(&transaction, &LogItemWrite {
                    item_id: &event,
                    turn_id,
                    ordinal: sql_u64(ordinal)?,
                    occurred_at: completed_at,
                    kind: "called",
                    tool: Some(tool),
                    summary: "Turn remains active for pending Live Guidance",
                    status: Some("failed"),
                    request_preview: None,
                    result_preview: None,
                    detail: None,
                }, None, None)?;
                transaction.commit()?;
                return Ok(Some(event));
            }

            let event = format!("guidance-owner-response:{}", Uuid::new_v4());
            let claimed = transaction.execute(
                "UPDATE turn_guidance SET delivered_event_id=?2 WHERE turn_id=?1 AND direction='model_to_owner' AND answer_text IS NOT NULL AND delivered_event_id IS NULL",
                params![turn_id, event],
            )?;
            if claimed > 0 {
                let ordinal = next_ordinal(
                    &transaction,
                    "SELECT COALESCE(MAX(ordinal), -1) + 1 FROM log_items WHERE turn_id = ?1",
                    turn_id,
                )?;
                insert_log_item(&transaction, &LogItemWrite {
                    item_id: &event,
                    turn_id,
                    ordinal: sql_u64(ordinal)?,
                    occurred_at: completed_at,
                    kind: "called",
                    tool: Some(tool),
                    summary: "Turn remains active to deliver owner Live Guidance response",
                    status: Some("failed"),
                    request_preview: None,
                    result_preview: None,
                    detail: None,
                }, None, None)?;
                transaction.commit()?;
                return Ok(Some(event));
            }
            let waiting: bool = transaction.query_row(
                "SELECT EXISTS(SELECT 1 FROM turn_guidance WHERE turn_id=?1
                 AND direction='model_to_owner' AND answer_text IS NULL)
                 AND NOT EXISTS(SELECT 1 FROM turn_guidance WHERE turn_id=?1
                 AND direction='owner_to_model' AND close_after_response=1 AND answer_text IS NOT NULL)",
                [turn_id], |row| row.get(0),
            )?;
            if waiting {
                let event = format!("guidance-owner-input:{}", Uuid::new_v4());
                let ordinal = next_ordinal(&transaction,
                    "SELECT COALESCE(MAX(ordinal), -1) + 1 FROM log_items WHERE turn_id = ?1", turn_id)?;
                insert_log_item(&transaction, &LogItemWrite {
                    item_id: &event, turn_id, ordinal: sql_u64(ordinal)?, occurred_at: completed_at,
                    kind: "called", tool: Some(tool), summary: "Turn remains active awaiting owner input",
                    status: Some("failed"), request_preview: None, result_preview: None, detail: None,
                }, None, None)?;
                transaction.commit()?;
                return Ok(Some(event));
            }
        }
        let mut metadata = decode_optional_json(previous)?.unwrap_or_else(|| serde_json::json!({}));
        if let Some(final_state) = final_state {
            if let Some(existing) = metadata.get("final_state")
                && existing != final_state
            {
                bail!("Turn final state is already recorded and cannot be changed");
            }
            if metadata.get("final_state").is_none() {
                if existing_status != "active" {
                    bail!("A terminal Turn cannot acquire a new final state");
                }
            }
            metadata["final_state"] = final_state.clone();
        }
        if let Some(continuation) = metadata
            .get_mut("continuation")
            .and_then(Value::as_object_mut)
            && matches!(
                continuation.get("state").and_then(Value::as_str),
                Some("awaiting_model_continuation" | "acknowledged")
            )
        {
            continuation.insert("state".into(), Value::String("finalized".into()));
            continuation.insert("finalized_at".into(), Value::from(completed_at));
            continuation.insert("updated_at".into(), Value::from(completed_at));
        }
        let metadata = metadata
            .as_object()
            .is_some_and(|object| !object.is_empty())
            .then(|| serde_json::to_vec(&metadata))
            .transpose()?;
        let changed = transaction.execute(
            "UPDATE turns
             SET completed_at = COALESCE(completed_at, ?3), status = ?4,
                 metadata_json = COALESCE(?5,metadata_json)
             WHERE conversation_id = ?1 AND turn_id = ?2 AND status = 'active'",
            params![
                conversation_id,
                turn_id,
                sql_i64(completed_at)?,
                status,
                metadata
            ],
        )?;
        if changed != 1 {
            let existing: Option<String> = transaction
                .query_row(
                    "SELECT status FROM turns WHERE conversation_id = ?1 AND turn_id = ?2",
                    params![conversation_id, turn_id],
                    |row| row.get(0),
                )
                .optional()?;
            if existing.as_deref() == Some(status) {
                return Ok(None);
            }
            bail!(
                "repository history turn is unavailable or already finalized with a different outcome"
            );
        }
        transaction.execute(
            "UPDATE conversations
             SET updated_at = MAX(updated_at, ?2), current_turn_id = ?3
             WHERE conversation_id = ?1",
            params![conversation_id, sql_i64(completed_at)?, turn_id],
        )?;
        transaction.commit()?;
        Ok(None)
    }

    pub(crate) fn turn_title(&self, turn_id: &str) -> Result<Option<String>> {
        Ok(self.connection()?.query_row("SELECT title FROM turns WHERE turn_id=?1", [turn_id], |row| row.get(0)).optional()?.flatten())
    }

    pub(crate) fn guidance(&self, turn_id: &str) -> Result<Vec<GuidanceRecord>> {
        let connection = self.connection()?;
        guidance_with_connection(&connection, turn_id)
    }

    pub(crate) fn append_guidance(&self, conversation_id: &str, turn_id: &str, text: &str, close: bool, now: u64) -> Result<GuidanceRecord> {
        if text.trim().is_empty() { bail!("Write guidance before sending"); }
        let mut connection = self.connection()?;
        let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let active: bool = transaction.query_row(
            "SELECT EXISTS(SELECT 1 FROM turns WHERE conversation_id=?1 AND turn_id=?2 AND status='active' AND deleted_at IS NULL)",
            params![conversation_id, turn_id], |row| row.get(0))?;
        if !active { bail!("Guidance requires an active Turn"); }
        let ordinal: i64 = transaction.query_row("SELECT COALESCE(MAX(ordinal)+1,0) FROM turn_guidance WHERE turn_id=?1", [turn_id], |row| row.get(0))?;
        let record = GuidanceRecord { guidance_id: Uuid::new_v4().to_string(), turn_id: turn_id.into(), ordinal: sql_u64(ordinal)?, created_at: now, direction: "owner_to_model".into(), owner_text: text.trim().into(), close_after_response: close, delivered_event_id: None, answer_text: None, answered_at: None };
        transaction.execute("INSERT INTO turn_guidance(guidance_id,turn_id,ordinal,created_at,direction,owner_text,close_after_response) VALUES(?1,?2,?3,?4,?5,?6,?7)",
            params![record.guidance_id, turn_id, ordinal, sql_i64(now)?, record.direction, record.owner_text, close])?;
        transaction.commit()?;
        Ok(record)
    }
    pub(crate) fn reply_to_owner_input_request(&self, conversation_id: &str, turn_id: &str, guidance_id: &str, text: &str, now: u64) -> Result<GuidanceRecord> {
        if text.trim().is_empty() { bail!("Write a reply before sending"); }
        let mut connection = self.connection()?;
        let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let active: bool = transaction.query_row(
            "SELECT EXISTS(SELECT 1 FROM turns WHERE conversation_id=?1 AND turn_id=?2 AND status='active' AND deleted_at IS NULL)",
            params![conversation_id, turn_id], |row| row.get(0))?;
        if !active { bail!("Guidance reply requires an active Turn"); }
        let changed = transaction.execute(
            "UPDATE turn_guidance SET answer_text=?3,answered_at=?4 WHERE turn_id=?1 AND guidance_id=?2 AND direction='model_to_owner' AND answer_text IS NULL",
            params![turn_id, guidance_id, text.trim(), sql_i64(now)?],
        )?;
        if changed != 1 { bail!("Owner input request is unavailable or already answered"); }
        let record = guidance_with_connection(&transaction, turn_id)?
            .into_iter()
            .find(|record| record.guidance_id == guidance_id)
            .context("Owner input request is unavailable")?;
        transaction.commit()?;
        Ok(record)
    }

    /// Claim new owner messages for the exact result. A replay of that result can still show its unanswered batch.
    pub(crate) fn deliver_guidance(&self, turn_id: &str, event: &str) -> Result<Option<Value>> {
        let mut connection = self.connection()?;
        let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let changed = transaction.execute("UPDATE turn_guidance SET delivered_event_id=?2 WHERE turn_id=?1 AND direction='owner_to_model' AND answer_text IS NULL AND delivered_event_id IS NULL", params![turn_id, event])?;
        if changed == 0 && !has_pending_guidance(&transaction, turn_id, event)? {
            return Ok(None);
        }
        let records = guidance_with_connection(&transaction, turn_id)?
            .into_iter()
            .filter(|record| record.direction == "owner_to_model")
            .collect();
        transaction.commit()?;
        Ok(Some(guidance_payload(records)))
    }

    pub(crate) fn claimed_guidance(&self, turn_id: &str, event: &str) -> Result<Option<Value>> {
        let records = self.guidance(turn_id)?;
        Ok(records.iter().any(|record| record.direction == "owner_to_model" && record.answer_text.is_none() && record.delivered_event_id.as_deref() == Some(event))
            .then(|| guidance_payload(records.into_iter().filter(|record| {
                record.direction == "owner_to_model" && (record.answer_text.is_some() || record.delivered_event_id.as_deref() == Some(event))
            }).collect())))
    }

    pub(crate) fn deliver_owner_responses(&self, turn_id: &str, event: &str) -> Result<Option<Value>> {
        let mut connection = self.connection()?;
        let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let changed = transaction.execute(
            "UPDATE turn_guidance SET delivered_event_id=?2 WHERE turn_id=?1 AND direction='model_to_owner' AND answer_text IS NOT NULL AND delivered_event_id IS NULL",
            params![turn_id, event],
        )?;
        if changed == 0 && !has_claimed_owner_response(&transaction, turn_id, event)? {
            return Ok(None);
        }
        let payload = owner_response_payload(guidance_with_connection(&transaction, turn_id)?, event);
        transaction.commit()?;
        Ok(Some(payload))
    }

    pub(crate) fn claimed_owner_responses(&self, turn_id: &str, event: &str) -> Result<Option<Value>> {
        let records = self.guidance(turn_id)?;
        if records.iter().any(|record| record.direction == "model_to_owner" && record.answer_text.is_some() && record.delivered_event_id.as_deref() == Some(event)) {
            Ok(Some(owner_response_payload(records, event)))
        } else {
            Ok(None)
        }
    }

    pub(crate) fn validate_guidance_answers(&self, turn_id: &str, event: &str, review: &Value) -> Result<()> {
        let connection = self.connection()?;
        validate_guidance_answers_with_connection(&connection, turn_id, event, review)
    }

    pub(crate) fn answer_guidance(&self, turn_id: &str, event: &str, review: &Value, now: u64) -> Result<()> {
        let mut connection = self.connection()?;
        let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
        validate_guidance_answers_with_connection(&transaction, turn_id, event, review)?;
        for answer in review.get("guidance_answers").and_then(Value::as_array).into_iter().flatten() {
            transaction.execute("UPDATE turn_guidance SET answer_text=?4,answered_at=COALESCE(answered_at,?5) WHERE turn_id=?1 AND guidance_id=?2 AND delivered_event_id=?3 AND direction='owner_to_model'", params![turn_id, answer["guidance_id"].as_str(), event, answer["answer"].as_str().map(str::trim), sql_i64(now)?])?;
        }
        transaction.commit()?;
        Ok(())
    }

    /// Owner exchanges retain disposable resources until the reply is reviewed.
    pub(crate) fn has_pending_owner_input(&self, turn_id: &str) -> Result<bool> {
        Ok(self.connection()?.query_row(
            "SELECT EXISTS(SELECT 1 FROM turn_guidance g JOIN turns t ON t.turn_id=g.turn_id
             WHERE g.turn_id=?1 AND t.status='active' AND t.deleted_at IS NULL
               AND g.direction='model_to_owner'
               AND (g.answer_text IS NULL OR g.delivered_event_id IS NULL
                    OR NOT EXISTS(SELECT 1 FROM log_items r
                        WHERE r.turn_id=g.turn_id AND r.item_id='review:' || g.delivered_event_id
                          AND r.kind='review' AND r.status='success')))",
            [turn_id], |row| row.get(0),
        )?)
    }

    pub(crate) fn clear_guidance(&self, conversation_id: &str, turn_id: &str) -> Result<u64> {
        let mut connection = self.connection()?;
        let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let status: String = transaction.query_row("SELECT status FROM turns WHERE conversation_id=?1 AND turn_id=?2 AND deleted_at IS NULL", params![conversation_id,turn_id], |row| row.get(0))?;
        let pending: bool = transaction.query_row("SELECT EXISTS(SELECT 1 FROM turn_guidance WHERE turn_id=?1 AND (answer_text IS NULL OR (direction='model_to_owner' AND delivered_event_id IS NULL)))", [turn_id], |row| row.get(0))?;
        if status == "active" && pending { bail!("Wait for outstanding Guidance to be answered or for the Turn to end before clearing"); }
        let count = transaction.execute("DELETE FROM turn_guidance WHERE turn_id=?1", [turn_id])?;
        transaction.commit()?;
        Ok(count as u64)
    }

    pub(crate) fn delete_turn(
        &self,
        conversation_id: &str,
        turn_id: &str,
        deleted_at: u64,
    ) -> Result<u64> {
        validate_identity("conversation", conversation_id)?;
        validate_identity("turn", turn_id)?;
        let mut connection = self.connection()?;
        let transaction = connection.transaction()?;
        let changed = delete_or_tombstone_turn(&transaction, conversation_id, turn_id, deleted_at)?;
        if changed != 1 {
            bail!("repository history turn is unavailable");
        }
        recompute_visible_conversation(&transaction, conversation_id, deleted_at)?;
        transaction.commit()?;
        Ok(changed)
    }

    pub(crate) fn delete_turns_except(
        &self,
        conversation_id: &str,
        protected_turn_id: Option<&str>,
        deleted_at: u64,
    ) -> Result<u64> {
        validate_identity("conversation", conversation_id)?;
        if let Some(turn_id) = protected_turn_id {
            validate_identity("turn", turn_id)?;
        }
        let mut connection = self.connection()?;
        let transaction = connection.transaction()?;
        let targets = visible_turn_ids(&transaction, conversation_id, protected_turn_id)?;
        let mut changed = 0_u64;
        for turn_id in targets {
            changed +=
                delete_or_tombstone_turn(&transaction, conversation_id, &turn_id, deleted_at)?;
        }
        recompute_visible_conversation(&transaction, conversation_id, deleted_at)?;
        transaction.commit()?;
        Ok(changed)
    }

    pub(crate) fn purge_repository_except_live(
        &self,
        protected: &[(String, Option<String>)],
        deleted_at: u64,
    ) -> Result<(u64, u64)> {
        for (conversation_id, turn_id) in protected {
            validate_identity("conversation", conversation_id)?;
            if let Some(turn_id) = turn_id {
                validate_identity("turn", turn_id)?;
            }
        }

        let mut connection = self.connection()?;
        let transaction = connection.transaction()?;
        let before_turns: i64 = transaction.query_row(
            "SELECT COUNT(*) FROM turns WHERE deleted_at IS NULL",
            [],
            |row| row.get(0),
        )?;
        let before_conversations: i64 =
            transaction.query_row("SELECT COUNT(*) FROM conversations", [], |row| row.get(0))?;

        for (conversation_id, turn_id) in protected {
            let conversation_exists: Option<i64> = transaction
                .query_row(
                    "SELECT 1 FROM conversations WHERE conversation_id = ?1",
                    [conversation_id],
                    |row| row.get(0),
                )
                .optional()?;
            if conversation_exists.is_none() {
                bail!("protected repository history Conversation is unavailable");
            }
            if let Some(turn_id) = turn_id {
                let turn_exists: Option<i64> = transaction
                    .query_row(
                        "SELECT 1 FROM turns
                         WHERE conversation_id = ?1 AND turn_id = ?2 AND deleted_at IS NULL",
                        params![conversation_id, turn_id],
                        |row| row.get(0),
                    )
                    .optional()?;
                if turn_exists.is_none() {
                    bail!("protected repository history Turn is unavailable");
                }
            }
        }

        let mut statement = transaction.prepare("SELECT conversation_id FROM conversations")?;
        let conversation_ids = statement
            .query_map([], |row| row.get::<_, String>(0))?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        drop(statement);

        for conversation_id in conversation_ids {
            let protected_turn_id = protected
                .iter()
                .find(|(candidate, _)| candidate == &conversation_id)
                .and_then(|(_, turn_id)| turn_id.as_deref());
            let targets = visible_turn_ids(&transaction, &conversation_id, protected_turn_id)?;
            for turn_id in targets {
                delete_or_tombstone_turn(&transaction, &conversation_id, &turn_id, deleted_at)?;
            }
            recompute_visible_conversation(&transaction, &conversation_id, deleted_at)?;

            if !protected
                .iter()
                .any(|(candidate, _)| candidate == &conversation_id)
            {
                let remaining_turns: i64 = transaction.query_row(
                    "SELECT COUNT(*) FROM turns WHERE conversation_id = ?1",
                    [&conversation_id],
                    |row| row.get(0),
                )?;
                if remaining_turns == 0 {
                    transaction.execute(
                        "DELETE FROM conversations WHERE conversation_id = ?1",
                        [&conversation_id],
                    )?;
                }
            }
        }

        let after_turns: i64 = transaction.query_row(
            "SELECT COUNT(*) FROM turns WHERE deleted_at IS NULL",
            [],
            |row| row.get(0),
        )?;
        let after_conversations: i64 =
            transaction.query_row("SELECT COUNT(*) FROM conversations", [], |row| row.get(0))?;
        transaction.commit()?;

        Ok((
            before_turns.saturating_sub(after_turns) as u64,
            before_conversations.saturating_sub(after_conversations) as u64,
        ))
    }

    pub(crate) fn turn_page(
        &self,
        conversation_id: &str,
        before: Option<&TurnPageCursor>,
        limit: usize,
    ) -> Result<(Vec<TurnRecord>, Option<TurnPageCursor>)> {
        validate_identity("conversation", conversation_id)?;
        let limit_i64 = bounded_limit(limit)?;
        let query_limit = limit_i64
            .checked_add(1)
            .context("repository history page limit overflow")?;
        let connection = self.connection()?;
        let mut turns = if let Some(before) = before {
            validate_identity("turn cursor", &before.turn_id)?;
            let mut statement = connection.prepare(
                "SELECT turn_id, conversation_id, ordinal, started_at,
                        completed_at, status, prompt_bytes, prompt_sha256, title, metadata_json
                 FROM turns
                 WHERE conversation_id = ?1
                   AND deleted_at IS NULL
                   AND (started_at < ?2 OR (started_at = ?2 AND turn_id < ?3))
                 ORDER BY started_at DESC, turn_id DESC
                 LIMIT ?4",
            )?;
            let rows = statement.query_map(
                params![
                    conversation_id,
                    sql_i64(before.started_at)?,
                    before.turn_id,
                    query_limit
                ],
                turn_record,
            )?;
            rows.collect::<rusqlite::Result<Vec<_>>>()?
        } else {
            let mut statement = connection.prepare(
                "SELECT turn_id, conversation_id, ordinal, started_at,
                        completed_at, status, prompt_bytes, prompt_sha256, title, metadata_json
                 FROM turns
                 WHERE conversation_id = ?1 AND deleted_at IS NULL
                 ORDER BY started_at DESC, turn_id DESC
                 LIMIT ?2",
            )?;
            let rows = statement.query_map(params![conversation_id, query_limit], turn_record)?;
            rows.collect::<rusqlite::Result<Vec<_>>>()?
        };
        let has_more = turns.len() > limit;
        if has_more {
            turns.truncate(limit);
        }
        let next = has_more.then(|| {
            let oldest = turns
                .last()
                .expect("positive repository history page limit");
            TurnPageCursor {
                started_at: oldest.started_at,
                turn_id: oldest.turn_id.clone(),
            }
        });
        Ok((turns, next))
    }

    /// Repository-wide keyset pagination; this database belongs to exactly one repository.
    pub(crate) fn evidence_turn_page(
        &self,
        conversation_id: Option<&str>,
        turn_id: Option<&str>,
        view: Option<&str>,
        before: Option<&TurnPageCursor>,
        limit: usize,
    ) -> Result<(Vec<TurnRecord>, Option<TurnPageCursor>)> {
        self.evidence_turn_page_for_branch(conversation_id, turn_id, view, before, limit, None)
    }

    pub(crate) fn evidence_turn_page_for_branch(
        &self, conversation_id: Option<&str>, turn_id: Option<&str>, view: Option<&str>,
        before: Option<&TurnPageCursor>, limit: usize, branch: Option<&str>,
    ) -> Result<(Vec<TurnRecord>, Option<TurnPageCursor>)> {
        let query_limit = bounded_limit(limit)?
            .checked_add(1)
            .context("repository history page limit overflow")?;
        let connection = self.connection()?;
        let mut statement = connection.prepare(
            "SELECT turn_id, conversation_id, ordinal, started_at,
                    completed_at, status,
                    CASE WHEN ?6 = 'prompt' THEN prompt_bytes
                         WHEN ?6 IS NULL THEN CAST(substr(CAST(prompt_bytes AS TEXT),1,240) AS BLOB)
                         ELSE NULL END,
                    prompt_sha256, title,
                    CASE WHEN ?6 IN ('final_state', 'details') THEN
                        CAST(json_object('final_state',json_extract(CAST(metadata_json AS TEXT),'$.final_state')) AS BLOB)
                        WHEN ?6 IS NULL THEN
                        CAST(json_object('continuation',json_object('state',
                            json_extract(CAST(metadata_json AS TEXT),'$.continuation.state')),
                            'git_before',json_object('branch',json_extract(CAST(metadata_json AS TEXT),'$.git_before.branch'))) AS BLOB)
                        ELSE NULL END
             FROM turns
             WHERE deleted_at IS NULL
               AND (?1 IS NULL OR started_at < ?1 OR (started_at = ?1 AND turn_id < ?2))
               AND (?4 IS NULL OR conversation_id = ?4)
               AND (?5 IS NULL OR turn_id = ?5)
               AND (?7 IS NULL OR json_extract(CAST(metadata_json AS TEXT),'$.git_before.branch') = ?7)
             ORDER BY started_at DESC, turn_id DESC LIMIT ?3",
        )?;
        let mut turns = statement
            .query_map(
                params![
                    before
                        .map(|cursor| sql_i64(cursor.started_at))
                        .transpose()?,
                    before.map(|cursor| cursor.turn_id.as_str()),
                    query_limit,
                    conversation_id,
                    turn_id,
                    view,
                    branch
                ],
                turn_record,
            )?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let has_more = turns.len() > limit;
        turns.truncate(limit);
        let next = if has_more {
            turns.last().map(|turn| TurnPageCursor {
                started_at: turn.started_at,
                turn_id: turn.turn_id.clone(),
            })
        } else {
            None
        };
        Ok((turns, next))
    }

    pub(crate) fn active_turn(&self) -> Result<Option<TurnRecord>> {
        self.connection()?.query_row(
            "SELECT turn_id, conversation_id, ordinal, started_at, completed_at, status,
                    CAST(substr(CAST(prompt_bytes AS TEXT),1,240) AS BLOB), prompt_sha256, title,
                    CAST(json_object('git_before',json_object('branch',json_extract(CAST(metadata_json AS TEXT),'$.git_before.branch'))) AS BLOB)
             FROM turns WHERE status='active' AND deleted_at IS NULL
             ORDER BY started_at DESC, turn_id DESC LIMIT 1", [], turn_record,
        ).optional().map_err(Into::into)
    }

    pub(crate) fn latest_log_item_id(&self, turn_id: &str) -> Result<Option<String>> {
        self.latest_log_item_id_excluding(turn_id, None)
    }

    pub(crate) fn latest_log_item_id_excluding(
        &self,
        turn_id: &str,
        excluded_item_id: Option<&str>,
    ) -> Result<Option<String>> {
        validate_identity("turn", turn_id)?;
        if let Some(excluded_item_id) = excluded_item_id {
            validate_identity("excluded log item", excluded_item_id)?;
        }
        let connection = self.connection()?;
        connection
            .query_row(
                "SELECT item_id FROM log_items
                 WHERE turn_id = ?1
                   AND tool IS NOT NULL
                   AND (?2 IS NULL OR item_id <> ?2)
                 ORDER BY ordinal DESC, item_id DESC
                 LIMIT 1",
                params![turn_id, excluded_item_id],
                |row| row.get(0),
            )
            .optional()
            .map_err(Into::into)
    }

    pub(crate) fn log_page(
        &self,
        turn_id: &str,
        before: Option<&LogPageCursor>,
        limit: usize,
        tool: Option<&str>,
        kind: Option<&str>,
        status: Option<&str>,
    ) -> Result<(Vec<LogItemRecord>, Option<LogPageCursor>)> {
        validate_identity("turn", turn_id)?;
        if let Some(before) = before {
            validate_identity("log cursor", &before.item_id)?;
        }
        let limit_i64 = bounded_limit(limit)?;
        let query_limit = limit_i64
            .checked_add(1)
            .context("repository log page limit overflow")?;
        let before_ordinal = before.map(|value| sql_i64(value.ordinal)).transpose()?;
        let before_item = before.map(|value| value.item_id.as_str());
        let connection = self.connection()?;
        let mut statement = connection.prepare(
            "SELECT item_id, turn_id, ordinal, occurred_at, kind, tool, summary, status,
                    request_preview, result_preview, detail_sha256
             FROM log_items
             WHERE turn_id = ?1
               AND (?2 IS NULL OR tool = ?2)
               AND (?3 IS NULL OR kind = ?3)
               AND (?4 IS NULL OR status = ?4)
               AND (
                    ?5 IS NULL
                    OR ordinal < ?5
                    OR (ordinal = ?5 AND item_id < ?6)
               )
             ORDER BY ordinal DESC, item_id DESC
             LIMIT ?7",
        )?;
        let rows = statement.query_map(
            params![
                turn_id,
                tool,
                kind,
                status,
                before_ordinal,
                before_item,
                query_limit
            ],
            log_item_record,
        )?;
        let mut items = rows.collect::<rusqlite::Result<Vec<_>>>()?;
        let has_more = items.len() > limit;
        if has_more {
            items.truncate(limit);
        }
        let next = has_more.then(|| {
            let oldest = items.last().expect("positive repository log page limit");
            LogPageCursor {
                ordinal: oldest.ordinal,
                item_id: oldest.item_id.clone(),
            }
        });
        items.reverse();
        Ok((items, next))
    }

    pub(crate) fn log_items(&self, turn_id: &str) -> Result<Vec<LogItemRecord>> {
        validate_identity("turn", turn_id)?;
        let connection = self.connection()?;
        log_items_with_connection(&connection, turn_id)
    }

    pub(crate) fn turn_counts(&self, turn_id: &str) -> Result<(u64, u64)> {
        validate_identity("turn", turn_id)?;
        let connection = self.connection()?;
        let log_count: i64 = connection.query_row(
            "SELECT COUNT(*) FROM log_items WHERE turn_id = ?1",
            [turn_id],
            |row| row.get(0),
        )?;
        let artifact_count: i64 = connection.query_row(
            "SELECT COUNT(*) FROM artifacts WHERE turn_id = ?1",
            [turn_id],
            |row| row.get(0),
        )?;
        Ok((sql_u64(log_count)?, sql_u64(artifact_count)?))
    }

    pub(crate) fn log_item_detail(&self, item_id: &str) -> Result<Option<LogItemDetailRecord>> {
        validate_identity("log item", item_id)?;
        let connection = self.connection()?;
        connection
            .query_row(
                "SELECT item_id, turn_id, ordinal, occurred_at, kind, tool, summary, status,
                        request_preview, result_preview, detail_sha256, detail_json
                 FROM log_items WHERE item_id = ?1",
                [item_id],
                |row| {
                    let detail_bytes: Option<Vec<u8>> = row.get(11)?;
                    let detail = decode_optional_json(detail_bytes)?;
                    Ok(LogItemDetailRecord {
                        item: log_item_record(row)?,
                        detail,
                    })
                },
            )
            .optional()
            .map_err(Into::into)
    }

    pub(crate) fn read_log_item(&self, item_id: &str) -> Result<Option<Value>> {
        Ok(self
            .log_item_detail(item_id)?
            .and_then(|record| record.detail))
    }

    pub(crate) fn artifact_page(
        &self,
        turn_id: &str,
        before: Option<&ArtifactPageCursor>,
        limit: usize,
    ) -> Result<(Vec<ArtifactRecord>, Option<ArtifactPageCursor>)> {
        validate_identity("turn", turn_id)?;
        if let Some(before) = before {
            validate_identity("artifact cursor", &before.artifact_id)?;
        }
        let limit_i64 = bounded_limit(limit)?;
        let query_limit = limit_i64
            .checked_add(1)
            .context("repository artifact page limit overflow")?;
        let before_ordinal = before.map(|value| sql_i64(value.ordinal)).transpose()?;
        let before_artifact = before.map(|value| value.artifact_id.as_str());
        let connection = self.connection()?;
        let mut statement = connection.prepare(
            "SELECT artifact_id, turn_id, ordinal, created_at, label, uri, stale, metadata_json
             FROM artifacts
             WHERE turn_id = ?1
               AND (
                    ?2 IS NULL
                    OR ordinal < ?2
                    OR (ordinal = ?2 AND artifact_id < ?3)
               )
             ORDER BY ordinal DESC, artifact_id DESC
             LIMIT ?4",
        )?;
        let rows = statement.query_map(
            params![turn_id, before_ordinal, before_artifact, query_limit],
            artifact_record,
        )?;
        let mut items = rows.collect::<rusqlite::Result<Vec<_>>>()?;
        let has_more = items.len() > limit;
        if has_more {
            items.truncate(limit);
        }
        let next = has_more.then(|| {
            let oldest = items
                .last()
                .expect("positive repository artifact page limit");
            ArtifactPageCursor {
                ordinal: oldest.ordinal,
                artifact_id: oldest.artifact_id.clone(),
            }
        });
        items.reverse();
        Ok((items, next))
    }

    pub(crate) fn repository_artifact_page(
        &self,
        before: Option<&RepositoryArtifactPageCursor>,
        limit: usize,
    ) -> Result<(
        Vec<RepositoryArtifactRecord>,
        Option<RepositoryArtifactPageCursor>,
    )> {
        if let Some(before) = before {
            validate_identity("repository artifact turn cursor", &before.turn_id)?;
            validate_identity("repository artifact id cursor", &before.artifact_id)?;
        }
        let limit_i64 = bounded_limit(limit)?;
        let query_limit = limit_i64
            .checked_add(1)
            .context("repository artifact page limit overflow")?;
        let before_created_at = before
            .map(|cursor| sql_i64(cursor.created_at))
            .transpose()?;
        let before_turn_id = before.map(|cursor| cursor.turn_id.as_str());
        let before_ordinal = before.map(|cursor| sql_i64(cursor.ordinal)).transpose()?;
        let before_artifact_id = before.map(|cursor| cursor.artifact_id.as_str());
        let connection = self.connection()?;
        let mut statement = connection.prepare(
            "SELECT a.artifact_id, a.turn_id, a.ordinal, a.created_at, a.label, a.uri,
                    a.stale, a.metadata_json, t.conversation_id,
                    CASE WHEN t.deleted_at IS NULL THEN 0 ELSE 1 END
             FROM artifacts a
             JOIN turns t ON t.turn_id = a.turn_id
             WHERE (
                ?1 IS NULL
                OR a.created_at < ?1
                OR (a.created_at = ?1 AND a.turn_id < ?2)
                OR (a.created_at = ?1 AND a.turn_id = ?2 AND a.ordinal < ?3)
                OR (a.created_at = ?1 AND a.turn_id = ?2 AND a.ordinal = ?3 AND a.artifact_id < ?4)
             )
             ORDER BY a.created_at DESC, a.turn_id DESC, a.ordinal DESC, a.artifact_id DESC
             LIMIT ?5",
        )?;
        let rows = statement.query_map(
            params![
                before_created_at,
                before_turn_id,
                before_ordinal,
                before_artifact_id,
                query_limit
            ],
            |row| {
                Ok(RepositoryArtifactRecord {
                    artifact: artifact_record(row)?,
                    conversation_id: row.get(8)?,
                    source_turn_deleted: row.get::<_, i64>(9)? != 0,
                })
            },
        )?;
        let mut items = rows.collect::<rusqlite::Result<Vec<_>>>()?;
        let has_more = items.len() > limit;
        if has_more {
            items.truncate(limit);
        }
        let next = has_more.then(|| {
            let oldest = items
                .last()
                .expect("positive repository artifact page limit");
            RepositoryArtifactPageCursor {
                created_at: oldest.artifact.created_at,
                turn_id: oldest.artifact.turn_id.clone(),
                ordinal: oldest.artifact.ordinal,
                artifact_id: oldest.artifact.artifact_id.clone(),
            }
        });
        Ok((items, next))
    }

    pub(crate) fn artifacts_for_turn(&self, turn_id: &str) -> Result<Vec<ArtifactRecord>> {
        validate_identity("turn", turn_id)?;
        let connection = self.connection()?;
        let mut statement = connection.prepare(
            "SELECT artifact_id, turn_id, ordinal, created_at, label, uri, stale, metadata_json
             FROM artifacts WHERE turn_id = ?1 ORDER BY ordinal ASC, artifact_id ASC",
        )?;
        let rows = statement.query_map([turn_id], artifact_record)?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    pub(crate) fn browser_owners(&self) -> Result<Vec<(String, Value)>> {
        let connection = self.connection()?;
        let mut statement = connection.prepare("SELECT target_id, owner_json FROM browser_targets")?;
        let rows = statement.query_map([], |row| Ok((row.get::<_, String>(0)?, row.get::<_, Vec<u8>>(1)?)))?;
        rows.map(|row| { let (target, bytes) = row?; Ok((target, serde_json::from_slice(&bytes)?)) }).collect()
    }

    pub(crate) fn save_browser_owner(&self, target: &str, owner: Option<&Value>) -> Result<()> {
        let connection = self.connection()?;
        if let Some(owner) = owner {
            connection.execute("INSERT INTO browser_targets(target_id, owner_json) VALUES(?1,?2)
                ON CONFLICT(target_id) DO UPDATE SET owner_json=excluded.owner_json",
                params![target, serde_json::to_vec(owner)?])?;
        } else {
            connection.execute("DELETE FROM browser_targets WHERE target_id=?1", [target])?;
        }
        Ok(())
    }

    pub(crate) fn handoff(&self) -> Result<Option<Value>> {
        let connection = self.connection()?;
        let bytes: Option<Vec<u8>> = connection
            .query_row(
                "SELECT snapshot_json FROM repository_handoff WHERE singleton = 1",
                [],
                |row| row.get(0),
            )
            .optional()?;
        bytes
            .map(|bytes| serde_json::from_slice(&bytes).context("repository handoff is invalid"))
            .transpose()
    }

    pub(crate) fn import_legacy_activity(
        &self,
        sessions: &[crate::activity::HistoryExportSession],
    ) -> Result<usize> {
        let mut connection = self.connection()?;
        let transaction = connection.transaction()?;
        let mut inserted = 0usize;
        for session in sessions {
            inserted += import_legacy_session(&transaction, session)?;
        }
        transaction.commit()?;
        Ok(inserted)
    }
}

fn visible_turn_ids(
    transaction: &Transaction<'_>,
    conversation_id: &str,
    protected_turn_id: Option<&str>,
) -> Result<Vec<String>> {
    let mut statement = transaction.prepare(
        "SELECT turn_id FROM turns
         WHERE conversation_id = ?1
           AND deleted_at IS NULL
           AND (?2 IS NULL OR turn_id <> ?2)
         ORDER BY ordinal ASC",
    )?;
    let rows = statement.query_map(params![conversation_id, protected_turn_id], |row| {
        row.get(0)
    })?;
    Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
}

fn delete_or_tombstone_turn(
    transaction: &Transaction<'_>,
    conversation_id: &str,
    turn_id: &str,
    deleted_at: u64,
) -> Result<u64> {
    let artifact_count: i64 = transaction.query_row(
        "SELECT COUNT(*) FROM artifacts WHERE turn_id = ?1",
        [turn_id],
        |row| row.get(0),
    )?;
    if artifact_count == 0 {
        return Ok(transaction.execute(
            "DELETE FROM turns
             WHERE conversation_id = ?1 AND turn_id = ?2 AND deleted_at IS NULL",
            params![conversation_id, turn_id],
        )? as u64);
    }

    transaction.execute("DELETE FROM turn_guidance WHERE turn_id = ?1", [turn_id])?;
    transaction.execute("DELETE FROM log_items WHERE turn_id = ?1", [turn_id])?;
    let changed = transaction.execute(
        "UPDATE turns
         SET completed_at = COALESCE(completed_at, ?3),
             status = 'deleted',
             prompt_bytes = NULL,
             prompt_sha256 = NULL,
             host_turn_hash = NULL,
             title = NULL,
             metadata_json = NULL,
             deleted_at = ?3
         WHERE conversation_id = ?1 AND turn_id = ?2 AND deleted_at IS NULL",
        params![conversation_id, turn_id, sql_i64(deleted_at)?],
    )?;
    Ok(changed as u64)
}

fn recompute_visible_conversation(
    transaction: &Transaction<'_>,
    conversation_id: &str,
    changed_at: u64,
) -> Result<()> {
    transaction.execute(
        "UPDATE conversations
         SET updated_at = MAX(updated_at, ?2),
             turn_count = (
                SELECT COUNT(*) FROM turns
                WHERE conversation_id = ?1 AND deleted_at IS NULL
             ),
             current_turn_id = (
                SELECT turn_id FROM turns
                WHERE conversation_id = ?1 AND deleted_at IS NULL
                ORDER BY ordinal DESC
                LIMIT 1
             )
         WHERE conversation_id = ?1",
        params![conversation_id, sql_i64(changed_at)?],
    )?;
    Ok(())
}

pub(crate) fn encode_turn_cursor(cursor: &TurnPageCursor) -> Result<String> {
    let bytes = serde_json::to_vec(cursor)?;
    let mut encoded = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        use std::fmt::Write as _;
        write!(&mut encoded, "{byte:02x}")?;
    }
    Ok(encoded)
}

pub(crate) fn decode_turn_cursor(value: &str) -> Result<TurnPageCursor> {
    if value.is_empty() || value.len() > 2048 || !value.len().is_multiple_of(2) {
        bail!("invalid repository history cursor");
    }
    let mut bytes = Vec::with_capacity(value.len() / 2);
    for pair in value.as_bytes().chunks_exact(2) {
        let pair = std::str::from_utf8(pair).context("invalid repository history cursor")?;
        bytes.push(u8::from_str_radix(pair, 16).context("invalid repository history cursor")?);
    }
    let cursor: TurnPageCursor =
        serde_json::from_slice(&bytes).context("invalid repository history cursor")?;
    validate_identity("turn cursor", &cursor.turn_id)?;
    Ok(cursor)
}

pub(crate) fn encode_log_cursor(cursor: &LogPageCursor) -> Result<String> {
    let bytes = serde_json::to_vec(cursor)?;
    let mut encoded = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        use std::fmt::Write as _;
        write!(&mut encoded, "{byte:02x}")?;
    }
    Ok(encoded)
}

pub(crate) fn decode_log_cursor(value: &str) -> Result<LogPageCursor> {
    if value.is_empty() || value.len() > 2048 || !value.len().is_multiple_of(2) {
        bail!("invalid repository log cursor");
    }
    let mut bytes = Vec::with_capacity(value.len() / 2);
    for pair in value.as_bytes().chunks_exact(2) {
        let pair = std::str::from_utf8(pair).context("invalid repository log cursor")?;
        bytes.push(u8::from_str_radix(pair, 16).context("invalid repository log cursor")?);
    }
    let cursor: LogPageCursor =
        serde_json::from_slice(&bytes).context("invalid repository log cursor")?;
    validate_identity("log cursor", &cursor.item_id)?;
    Ok(cursor)
}

pub(crate) fn encode_artifact_cursor(cursor: &ArtifactPageCursor) -> Result<String> {
    let bytes = serde_json::to_vec(cursor)?;
    let mut encoded = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        use std::fmt::Write as _;
        write!(&mut encoded, "{byte:02x}")?;
    }
    Ok(encoded)
}

pub(crate) fn decode_artifact_cursor(value: &str) -> Result<ArtifactPageCursor> {
    if value.is_empty() || value.len() > 2048 || !value.len().is_multiple_of(2) {
        bail!("invalid repository artifact cursor");
    }
    let mut bytes = Vec::with_capacity(value.len() / 2);
    for pair in value.as_bytes().chunks_exact(2) {
        let pair = std::str::from_utf8(pair).context("invalid repository artifact cursor")?;
        bytes.push(u8::from_str_radix(pair, 16).context("invalid repository artifact cursor")?);
    }
    let cursor: ArtifactPageCursor =
        serde_json::from_slice(&bytes).context("invalid repository artifact cursor")?;
    validate_identity("artifact cursor", &cursor.artifact_id)?;
    Ok(cursor)
}

pub(crate) fn encode_repository_artifact_cursor(
    cursor: &RepositoryArtifactPageCursor,
) -> Result<String> {
    let bytes = serde_json::to_vec(cursor)?;
    let mut encoded = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        use std::fmt::Write as _;
        write!(&mut encoded, "{byte:02x}")?;
    }
    Ok(encoded)
}

pub(crate) fn decode_repository_artifact_cursor(
    value: &str,
) -> Result<RepositoryArtifactPageCursor> {
    if value.is_empty() || value.len() > 4096 || !value.len().is_multiple_of(2) {
        bail!("invalid repository-wide artifact cursor");
    }
    let mut bytes = Vec::with_capacity(value.len() / 2);
    for pair in value.as_bytes().chunks_exact(2) {
        let pair = std::str::from_utf8(pair).context("invalid repository-wide artifact cursor")?;
        bytes
            .push(u8::from_str_radix(pair, 16).context("invalid repository-wide artifact cursor")?);
    }
    let cursor: RepositoryArtifactPageCursor =
        serde_json::from_slice(&bytes).context("invalid repository-wide artifact cursor")?;
    validate_identity("repository artifact turn cursor", &cursor.turn_id)?;
    validate_identity("repository artifact id cursor", &cursor.artifact_id)?;
    Ok(cursor)
}

fn validate_log_item(item: &LogItemWrite<'_>) -> Result<()> {
    validate_identity("log item", item.item_id)?;
    validate_identity("turn", item.turn_id)?;
    if item.kind.trim().is_empty() || item.summary.trim().is_empty() {
        bail!("repository history log item kind/summary is empty");
    }
    Ok(())
}

fn insert_log_item(
    connection: &Connection,
    item: &LogItemWrite<'_>,
    detail_json: Option<&[u8]>,
    detail_sha256: Option<&str>,
) -> Result<()> {
    connection.execute(
        "INSERT INTO log_items(
            item_id, turn_id, ordinal, occurred_at, kind, tool, summary, status,
            request_preview, result_preview, detail_json, detail_sha256
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
        params![
            item.item_id,
            item.turn_id,
            sql_i64(item.ordinal)?,
            sql_i64(item.occurred_at)?,
            item.kind,
            item.tool,
            item.summary,
            item.status,
            item.request_preview,
            item.result_preview,
            detail_json,
            detail_sha256
        ],
    )?;
    Ok(())
}

fn log_item_record(row: &rusqlite::Row<'_>) -> rusqlite::Result<LogItemRecord> {
    Ok(LogItemRecord {
        item_id: row.get(0)?,
        turn_id: row.get(1)?,
        ordinal: sql_u64(row.get::<_, i64>(2)?)?,
        occurred_at: sql_u64(row.get::<_, i64>(3)?)?,
        kind: row.get(4)?,
        tool: row.get(5)?,
        summary: row.get(6)?,
        status: row.get(7)?,
        request_preview: row.get(8)?,
        result_preview: row.get(9)?,
        detail_sha256: row.get(10)?,
    })
}

fn guidance_payload(records: Vec<GuidanceRecord>) -> Value {
    let close = records.iter().any(|record| record.answer_text.is_none() && record.close_after_response);
    let thread = records.into_iter().map(|record| serde_json::json!({
        "id": record.guidance_id,
        "owner": record.owner_text,
        "answer": record.answer_text,
        "close_after_response": record.close_after_response,
    })).collect::<Vec<_>>();
    serde_json::json!({
        "thread": thread,
        "close_after_response": close,
        "instruction": "Reply to each unanswered owner message in assistant commentary before doing more work. Include the same replies in review.guidance_answers on the next Turn-scoped call so they appear in the Turn chat. For a close request, use finalize_turn or close_repository with turn_finalization=close.",
    })
}

fn owner_response_payload(records: Vec<GuidanceRecord>, event: &str) -> Value {
    Value::Array(records.into_iter().filter_map(|record| {
        (record.direction == "model_to_owner"
            && record.answer_text.is_some()
            && record.delivered_event_id.as_deref() == Some(event))
            .then(|| serde_json::json!({
                "guidance_id": record.guidance_id,
                "request": record.owner_text,
                "response": record.answer_text,
            }))
    }).collect())
}

fn log_items_with_connection(connection: &Connection, turn_id: &str) -> Result<Vec<LogItemRecord>> {
    let mut statement = connection.prepare(
        "SELECT item_id, turn_id, ordinal, occurred_at, kind, tool, summary, status,
                request_preview, result_preview, detail_sha256
         FROM log_items
         WHERE turn_id = ?1
         ORDER BY ordinal ASC, item_id ASC",
    )?;
    let rows = statement.query_map([turn_id], log_item_record)?;
    rows.collect::<rusqlite::Result<Vec<_>>>()
        .map_err(Into::into)
}

fn artifact_record(row: &rusqlite::Row<'_>) -> rusqlite::Result<ArtifactRecord> {
    Ok(ArtifactRecord {
        artifact_id: row.get(0)?,
        turn_id: row.get(1)?,
        ordinal: sql_u64(row.get::<_, i64>(2)?)?,
        created_at: sql_u64(row.get::<_, i64>(3)?)?,
        label: row.get(4)?,
        uri: row.get(5)?,
        stale: row.get::<_, i64>(6)? != 0,
        metadata: decode_optional_json(row.get(7)?)?,
    })
}

fn decode_optional_json(bytes: Option<Vec<u8>>) -> rusqlite::Result<Option<Value>> {
    bytes
        .map(|bytes| {
            serde_json::from_slice(&bytes).map_err(|error| {
                rusqlite::Error::FromSqlConversionFailure(
                    bytes.len(),
                    rusqlite::types::Type::Blob,
                    Box::new(error),
                )
            })
        })
        .transpose()
}

fn initialize_schema(connection: &mut Connection) -> Result<()> {
    let mode: String = connection.query_row("PRAGMA journal_mode = WAL", [], |row| row.get(0))?;
    if !mode.eq_ignore_ascii_case("wal") {
        bail!("repository history requires SQLite WAL mode");
    }
    let existing_version: i64 =
        connection.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    if existing_version > SCHEMA_VERSION {
        bail!(
            "repository history schema version {existing_version} is newer than supported {SCHEMA_VERSION}"
        );
    }
    if existing_version > 0 && existing_version < 5 {
        let has_artifacts: i64 = connection.query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'artifacts')",
            [],
            |row| row.get(0),
        )?;
        if has_artifacts != 0 {
            connection.execute_batch(
                "ALTER TABLE artifacts RENAME TO artifacts_v4;
                 DROP INDEX IF EXISTS idx_artifacts_turn;
                 CREATE TABLE artifacts(
                    artifact_id TEXT NOT NULL,
                    turn_id TEXT NOT NULL REFERENCES turns(turn_id) ON DELETE CASCADE,
                    ordinal INTEGER NOT NULL CHECK(ordinal >= 0),
                    created_at INTEGER NOT NULL,
                    label TEXT NOT NULL,
                    uri TEXT NOT NULL,
                    stale INTEGER NOT NULL DEFAULT 0 CHECK(stale IN (0, 1)),
                    metadata_json BLOB,
                    PRIMARY KEY(turn_id, artifact_id),
                    UNIQUE(turn_id, ordinal)
                 );
                 INSERT INTO artifacts(
                    artifact_id, turn_id, ordinal, created_at, label, uri, stale, metadata_json
                 ) SELECT artifact_id, turn_id, ordinal, created_at, label, uri, stale, metadata_json
                   FROM artifacts_v4;
                 DROP TABLE artifacts_v4;
                 CREATE INDEX idx_artifacts_turn ON artifacts(turn_id, ordinal ASC);"
            )?;
        }
    }
    if existing_version == 1 {
        connection.execute_batch("ALTER TABLE turns ADD COLUMN host_turn_hash TEXT;")?;
    }
    if matches!(existing_version, 1 | 2) {
        connection.execute_batch(
            "ALTER TABLE conversations ADD COLUMN updated_at INTEGER NOT NULL DEFAULT 0;
             ALTER TABLE conversations ADD COLUMN turn_count INTEGER NOT NULL DEFAULT 0;
             ALTER TABLE conversations ADD COLUMN current_turn_id TEXT;
             ALTER TABLE conversations ADD COLUMN metadata_json BLOB;
             ALTER TABLE turns ADD COLUMN completed_at INTEGER;
             ALTER TABLE turns ADD COLUMN status TEXT NOT NULL DEFAULT 'completed';
             ALTER TABLE turns ADD COLUMN metadata_json BLOB;
             ALTER TABLE log_items ADD COLUMN tool TEXT;
             ALTER TABLE log_items ADD COLUMN request_preview TEXT;
             ALTER TABLE log_items ADD COLUMN result_preview TEXT;
             UPDATE turns SET completed_at = started_at, status = 'completed';
             UPDATE conversations
             SET updated_at = MAX(
                    created_at,
                    COALESCE(
                      (SELECT MAX(turns.started_at)
                       FROM turns
                       WHERE turns.conversation_id = conversations.conversation_id),
                      created_at
                    )
                 ),
                 turn_count = (
                    SELECT COUNT(*)
                    FROM turns
                    WHERE turns.conversation_id = conversations.conversation_id
                 ),
                 current_turn_id = (
                    SELECT turn_id
                    FROM turns
                    WHERE turns.conversation_id = conversations.conversation_id
                    ORDER BY ordinal DESC
                    LIMIT 1
                 );",
        )?;
    }
    if (1..=5).contains(&existing_version) {
        connection.execute_batch(
            "ALTER TABLE turns ADD COLUMN deleted_at INTEGER;
             CREATE INDEX IF NOT EXISTS idx_turns_newest_visible
               ON turns(started_at DESC, turn_id DESC) WHERE deleted_at IS NULL;
             CREATE INDEX IF NOT EXISTS idx_turns_conversation_visible
               ON turns(conversation_id, ordinal DESC) WHERE deleted_at IS NULL;",
        )?;
    }
    if existing_version == 7 {
        connection.execute_batch(
            "ALTER TABLE turn_guidance ADD COLUMN direction TEXT NOT NULL DEFAULT 'owner_to_model' CHECK(direction IN ('owner_to_model','model_to_owner'));",
        )?;
    }
    connection.execute_batch(
        "CREATE TABLE IF NOT EXISTS conversations(
            conversation_id TEXT PRIMARY KEY NOT NULL,
            created_at INTEGER NOT NULL,
            updated_at INTEGER NOT NULL,
            turn_count INTEGER NOT NULL DEFAULT 0 CHECK(turn_count >= 0),
            current_turn_id TEXT,
            metadata_json BLOB,
            source TEXT NOT NULL,
            legacy_source_sha256 TEXT
         );
         CREATE UNIQUE INDEX IF NOT EXISTS idx_conversations_legacy_source
           ON conversations(legacy_source_sha256)
           WHERE legacy_source_sha256 IS NOT NULL;

         CREATE TABLE IF NOT EXISTS conversation_hosts(
            host_key TEXT PRIMARY KEY NOT NULL,
            conversation_id TEXT NOT NULL UNIQUE REFERENCES conversations(conversation_id) ON DELETE CASCADE
         );

         CREATE TABLE IF NOT EXISTS turns(
            turn_id TEXT PRIMARY KEY NOT NULL,
            conversation_id TEXT NOT NULL REFERENCES conversations(conversation_id) ON DELETE CASCADE,
            ordinal INTEGER NOT NULL CHECK(ordinal >= 0),
            started_at INTEGER NOT NULL,
            completed_at INTEGER,
            status TEXT NOT NULL,
            prompt_bytes BLOB,
            prompt_sha256 TEXT,
            host_turn_hash TEXT,
            title TEXT,
            metadata_json BLOB,
            deleted_at INTEGER,
            UNIQUE(conversation_id, ordinal),
            CHECK(
              (prompt_bytes IS NULL AND prompt_sha256 IS NULL)
              OR (prompt_bytes IS NOT NULL AND prompt_sha256 IS NOT NULL)
            )
         );
         CREATE INDEX IF NOT EXISTS idx_turns_newest
           ON turns(started_at DESC, turn_id DESC);
         CREATE INDEX IF NOT EXISTS idx_turns_newest_visible
           ON turns(started_at DESC, turn_id DESC) WHERE deleted_at IS NULL;
         CREATE INDEX IF NOT EXISTS idx_turns_conversation
           ON turns(conversation_id, ordinal DESC);
         CREATE INDEX IF NOT EXISTS idx_turns_conversation_visible
           ON turns(conversation_id, ordinal DESC) WHERE deleted_at IS NULL;
         CREATE UNIQUE INDEX IF NOT EXISTS idx_turns_host_turn
           ON turns(conversation_id, host_turn_hash)
           WHERE host_turn_hash IS NOT NULL;

         CREATE TABLE IF NOT EXISTS log_items(
            item_id TEXT PRIMARY KEY NOT NULL,
            turn_id TEXT NOT NULL REFERENCES turns(turn_id) ON DELETE CASCADE,
            ordinal INTEGER NOT NULL CHECK(ordinal >= 0),
            occurred_at INTEGER NOT NULL,
            kind TEXT NOT NULL,
            tool TEXT,
            summary TEXT NOT NULL,
            status TEXT,
            request_preview TEXT,
            result_preview TEXT,
            detail_json BLOB,
            detail_sha256 TEXT,
            UNIQUE(turn_id, ordinal),
            CHECK(
              (detail_json IS NULL AND detail_sha256 IS NULL)
              OR (detail_json IS NOT NULL AND detail_sha256 IS NOT NULL)
            )
         );
         CREATE INDEX IF NOT EXISTS idx_log_items_turn_newest
           ON log_items(turn_id, ordinal DESC);

         CREATE TABLE IF NOT EXISTS artifacts(
            artifact_id TEXT NOT NULL,
            turn_id TEXT NOT NULL REFERENCES turns(turn_id) ON DELETE CASCADE,
            ordinal INTEGER NOT NULL CHECK(ordinal >= 0),
            created_at INTEGER NOT NULL,
            label TEXT NOT NULL,
            uri TEXT NOT NULL,
            stale INTEGER NOT NULL DEFAULT 0 CHECK(stale IN (0, 1)),
            metadata_json BLOB,
            PRIMARY KEY(turn_id, artifact_id),
            UNIQUE(turn_id, ordinal)
         );
         CREATE INDEX IF NOT EXISTS idx_artifacts_turn
           ON artifacts(turn_id, ordinal ASC);
         CREATE INDEX IF NOT EXISTS idx_artifacts_repository_newest
           ON artifacts(created_at DESC, turn_id DESC, ordinal DESC, artifact_id DESC);

         CREATE TABLE IF NOT EXISTS turn_guidance(
            guidance_id TEXT PRIMARY KEY,
            turn_id TEXT NOT NULL REFERENCES turns(turn_id) ON DELETE CASCADE,
            ordinal INTEGER NOT NULL CHECK(ordinal >= 0),
            created_at INTEGER NOT NULL,
            direction TEXT NOT NULL DEFAULT 'owner_to_model' CHECK(direction IN ('owner_to_model','model_to_owner')),
            owner_text TEXT NOT NULL CHECK(length(trim(owner_text)) > 0),
            close_after_response INTEGER NOT NULL CHECK(close_after_response IN (0,1)),
            delivered_event_id TEXT,
            answer_text TEXT,
            answered_at INTEGER,
            UNIQUE(turn_id, ordinal)
         );
         CREATE INDEX IF NOT EXISTS idx_guidance_turn ON turn_guidance(turn_id, ordinal);

         CREATE TABLE IF NOT EXISTS browser_targets(
            target_id TEXT PRIMARY KEY,
            owner_json BLOB NOT NULL
         );
         CREATE TABLE IF NOT EXISTS repository_handoff(
            singleton INTEGER PRIMARY KEY CHECK(singleton = 1),
            snapshot_json BLOB NOT NULL,
            snapshot_sha256 TEXT NOT NULL,
            updated_at INTEGER NOT NULL
         );",
    )?;
    match existing_version {
        0..=8 => connection.pragma_update(None, "user_version", SCHEMA_VERSION)?,
        SCHEMA_VERSION => {}
        _ => bail!("unsupported repository history schema version {existing_version}"),
    }
    let version: i64 = connection.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    if version != SCHEMA_VERSION {
        bail!("unsupported repository history schema version {version}");
    }
    Ok(())
}

fn import_legacy_session(
    transaction: &Transaction<'_>,
    session: &crate::activity::HistoryExportSession,
) -> Result<usize> {
    validate_identity("legacy conversation", &session.session_id)?;
    let existing: Option<(String, Option<String>)> = transaction
        .query_row(
            "SELECT source, legacy_source_sha256
             FROM conversations WHERE conversation_id = ?1",
            [&session.session_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    match existing {
        Some((source, _)) if source != "legacy_activity" => {
            bail!("legacy conversation conflicts with non-legacy repository history")
        }
        Some(_) => {}
        None => {
            transaction.execute(
                "INSERT INTO conversations(
                    conversation_id, created_at, updated_at, turn_count, current_turn_id,
                    metadata_json, source, legacy_source_sha256
                 ) VALUES (?1, ?2, ?2, 0, NULL, NULL, 'legacy_activity', ?3)",
                params![
                    session.session_id,
                    sql_i64(session.started_at)?,
                    session.source_sha256
                ],
            )?;
        }
    }

    let mut inserted = 0usize;
    let mut turns = session.turns.clone();
    turns.sort_by(|left, right| {
        left.started_at
            .cmp(&right.started_at)
            .then_with(|| left.turn_id.cmp(&right.turn_id))
    });
    for turn in turns {
        let existing_conversation: Option<String> = transaction
            .query_row(
                "SELECT conversation_id FROM turns WHERE turn_id = ?1",
                [&turn.turn_id],
                |row| row.get(0),
            )
            .optional()?;
        if let Some(existing_conversation) = existing_conversation {
            if existing_conversation != session.session_id {
                bail!("legacy turn is already owned by another conversation");
            }
            continue;
        }
        let ordinal = next_ordinal(
            transaction,
            "SELECT COALESCE(MAX(ordinal), -1) + 1 FROM turns WHERE conversation_id = ?1",
            &session.session_id,
        )?;
        transaction.execute(
            "INSERT INTO turns(
                turn_id, conversation_id, ordinal, started_at, completed_at, status,
                prompt_bytes, prompt_sha256, host_turn_hash, title, metadata_json
             ) VALUES (?1, ?2, ?3, ?4, ?4, 'completed', NULL, NULL, NULL, ?5, NULL)",
            params![
                turn.turn_id,
                session.session_id,
                ordinal,
                sql_i64(turn.started_at)?,
                turn.title
            ],
        )?;
        inserted += 1;
    }

    let mut events = session.events.clone();
    events.sort_by(|left, right| {
        left.get("timestamp")
            .and_then(Value::as_u64)
            .cmp(&right.get("timestamp").and_then(Value::as_u64))
            .then_with(|| {
                left.get("event_id")
                    .and_then(Value::as_str)
                    .cmp(&right.get("event_id").and_then(Value::as_str))
            })
    });
    for event in events {
        let Some(turn_id) = event.get("turn_id").and_then(Value::as_str) else {
            // Session/transport diagnostics are intentionally not promoted into repository TurnBundles.
            continue;
        };
        let owner: Option<String> = transaction
            .query_row(
                "SELECT conversation_id FROM turns WHERE turn_id = ?1",
                [turn_id],
                |row| row.get(0),
            )
            .optional()?;
        if owner.as_deref() != Some(session.session_id.as_str()) {
            bail!("legacy event references an unavailable turn");
        }
        let event_id = event
            .get("event_id")
            .and_then(Value::as_str)
            .context("legacy event is missing event_id")?;
        let item_id = format!("legacy:{}:{event_id}", session.session_id);
        if transaction
            .query_row(
                "SELECT 1 FROM log_items WHERE item_id = ?1",
                [&item_id],
                |_| Ok(()),
            )
            .optional()?
            .is_some()
        {
            continue;
        }
        let ordinal = next_ordinal(
            transaction,
            "SELECT COALESCE(MAX(ordinal), -1) + 1 FROM log_items WHERE turn_id = ?1",
            turn_id,
        )?;
        let occurred_at = event
            .get("timestamp")
            .and_then(Value::as_u64)
            .context("legacy event is missing timestamp")?;
        let kind = event.get("verb").and_then(Value::as_str).unwrap_or("event");
        let summary = event.get("text").and_then(Value::as_str).unwrap_or(kind);
        let status = event.get("status").and_then(Value::as_str);
        let detail = serde_json::to_vec(&event)?;
        let detail_sha256 = hash(&detail);
        transaction.execute(
            "INSERT INTO log_items(
                item_id, turn_id, ordinal, occurred_at, kind, tool, summary, status,
                request_preview, result_preview, detail_json, detail_sha256
             ) VALUES (?1, ?2, ?3, ?4, ?5, NULL, ?6, ?7, NULL, NULL, ?8, ?9)",
            params![
                item_id,
                turn_id,
                ordinal,
                sql_i64(occurred_at)?,
                kind,
                summary,
                status,
                detail,
                detail_sha256
            ],
        )?;
        inserted += 1;
    }

    transaction.execute(
        "UPDATE conversations
         SET legacy_source_sha256 = ?2,
             updated_at = MAX(
                created_at,
                COALESCE(
                    (SELECT MAX(started_at) FROM turns WHERE conversation_id = ?1),
                    created_at
                )
             ),
             turn_count = (SELECT COUNT(*) FROM turns WHERE conversation_id = ?1),
             current_turn_id = (
                SELECT turn_id FROM turns
                WHERE conversation_id = ?1
                ORDER BY ordinal DESC
                LIMIT 1
             )
         WHERE conversation_id = ?1",
        params![session.session_id, session.source_sha256],
    )?;
    Ok(inserted)
}

fn next_ordinal(transaction: &Transaction<'_>, sql: &str, identity: &str) -> Result<i64> {
    transaction
        .query_row(sql, [identity], |row| row.get(0))
        .map_err(Into::into)
}

fn validate_identity(kind: &str, value: &str) -> Result<()> {
    if value.trim().is_empty() || value.len() > 512 || value.chars().any(char::is_control) {
        bail!("repository history {kind} identity is invalid");
    }
    Ok(())
}

fn turn_record(row: &rusqlite::Row<'_>) -> rusqlite::Result<TurnRecord> {
    Ok(TurnRecord {
        turn_id: row.get(0)?,
        conversation_id: row.get(1)?,
        ordinal: sql_u64(row.get::<_, i64>(2)?)?,
        started_at: sql_u64(row.get::<_, i64>(3)?)?,
        completed_at: row.get::<_, Option<i64>>(4)?.map(sql_u64).transpose()?,
        status: row.get(5)?,
        prompt_bytes: row.get(6)?,
        prompt_sha256: row.get(7)?,
        title: row.get(8)?,
        metadata: decode_optional_json(row.get(9)?)?,
    })
}

fn bounded_limit(limit: usize) -> Result<i64> {
    if !(1..=200).contains(&limit) {
        bail!("repository history page limit must be between 1 and 200");
    }
    i64::try_from(limit).context("repository history page limit overflow")
}

fn sql_i64(value: u64) -> Result<i64> {
    i64::try_from(value).context("repository history integer exceeds SQLite range")
}

fn sql_u64(value: i64) -> rusqlite::Result<u64> {
    u64::try_from(value).map_err(|error| {
        rusqlite::Error::FromSqlConversionFailure(
            0,
            rusqlite::types::Type::Integer,
            Box::new(error),
        )
    })
}

fn hash(value: &[u8]) -> String {
    Sha256::digest(value)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn private_directory(path: &Path) -> Result<()> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.is_dir() && !metadata.file_type().is_symlink() => {
            #[cfg(unix)]
            if metadata.permissions().mode() & 0o077 != 0 {
                bail!("repository history directory must be owner-only");
            }
            Ok(())
        }
        Ok(_) => bail!("repository history directory must be a regular directory"),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            #[cfg(unix)]
            {
                let mut builder = fs::DirBuilder::new();
                builder.mode(0o700);
                builder.create(path)?;
            }
            #[cfg(windows)]
            fs::create_dir(path)?;
            Ok(())
        }
        Err(error) => Err(error.into()),
    }
}

fn ensure_private_database_file(path: &Path) -> Result<()> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.is_file() && !metadata.file_type().is_symlink() => {
            #[cfg(unix)]
            if metadata.permissions().mode() & 0o077 != 0 {
                bail!("repository history database must be owner-only");
            }
            Ok(())
        }
        Ok(_) => bail!("repository history database must be a regular file"),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            let mut options = fs::OpenOptions::new();
            options.write(true).create_new(true);
            #[cfg(unix)]
            options.mode(0o600);
            options.open(path)?;
            Ok(())
        }
        Err(error) => Err(error.into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use uuid::Uuid;

    fn fixture() -> (PathBuf, RepositoryHistory) {
        let root =
            std::env::temp_dir().join(format!("developer-repository-history-{}", Uuid::new_v4()));
        fs::create_dir_all(&root).unwrap();
        #[cfg(unix)]
        fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();
        let history = RepositoryHistory::open_key(&root, &"a".repeat(64)).unwrap();
        (root, history)
    }

    #[test]
    fn turn_resources_model_ids_do_not_split_active_prompt_but_host_ids_do() {
        let (root, history) = fixture();
        history.ensure_conversation("chat", 1, "fixture").unwrap();
        let (first, _) = history.ensure_turn_identity("chat", Some("model-one"), Some(b"same"), 2, None, true).unwrap();
        let (retry, created) = history.ensure_turn_identity("chat", Some("model-two"), Some(b"same"), 3, None, true).unwrap();
        assert!(!created);
        assert_eq!(first.turn_id, retry.turn_id);
        let (second, created) = history.ensure_turn_identity("chat", Some("trusted-new-message"), Some(b"same"), 4, None, false).unwrap();
        assert!(created);
        assert_ne!(first.turn_id, second.turn_id);
        assert_eq!(history.turn("chat", &first.turn_id).unwrap().unwrap().status, "superseded_unfinalized");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn turn_resources_browser_ownership_survives_history_restart() {
        let (root, history) = fixture();
        let owner = serde_json::json!({"session":"chat","turn_id":"turn","repository":"/repo","project":null});
        history.save_browser_owner("target", Some(&owner)).unwrap();
        let reopened = RepositoryHistory::open_key(&root, &"a".repeat(64)).unwrap();
        assert_eq!(reopened.browser_owners().unwrap(), vec![("target".into(), owner)]);
        reopened.save_browser_owner("target", None).unwrap();
        reopened.save_browser_owner("target", None).unwrap();
        assert!(history.browser_owners().unwrap().is_empty());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn turn_resources_comprehensive_documents_merge_without_erasing_current_context() {
        let (root, history) = fixture();
        let document = serde_json::json!({"goal":"owner task","continuity":"Exact evidence and next steps",
            "onboarding":"Product, domain, architecture and operating references"});
        history.replace_handoff(&document, 1).unwrap();
        assert_eq!(history.handoff().unwrap().unwrap(), document);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn live_guidance_messages_after_an_ordinary_claim_go_to_the_next_result() {
        let (root, history) = fixture();
        history.ensure_conversation("chat", 1, "fixture").unwrap();
        let (turn, _) = history.ensure_turn("chat", Some("first"), Some(b"work"), 2, None).unwrap();
        history.append_guidance("chat", &turn.turn_id, "A", false, 3).unwrap();
        let first = history.deliver_guidance(&turn.turn_id, "result-1").unwrap().unwrap();
        assert_eq!(first["thread"].as_array().unwrap().len(), 1);
        history.append_guidance("chat", &turn.turn_id, "B", false, 4).unwrap();
        let second = history.deliver_guidance(&turn.turn_id, "result-2").unwrap().unwrap();
        assert_eq!(second["thread"][1]["owner"], "B");
        let records = history.guidance(&turn.turn_id).unwrap();
        assert_eq!(records[0].delivered_event_id.as_deref(), Some("result-1"));
        assert_eq!(records[1].delivered_event_id.as_deref(), Some("result-2"));
        drop(history);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn live_guidance_finalization_and_insertion_serialize() {
        let (root, history) = fixture();
        history.ensure_conversation("chat", 1, "fixture").unwrap();
        let (turn, _) = history.ensure_turn("chat", Some("first"), Some(b"work"), 2, None).unwrap();
        let id = turn.turn_id.as_str();
        let start = std::sync::Barrier::new(2);
        let (insert, finalize) = std::thread::scope(|scope| {
            let insert = scope.spawn(|| {
                start.wait();
                history.append_guidance("chat", id, "Concurrent note", false, 3)
            });
            start.wait();
            let finalize = history.finalize_model_turn("chat", id, 4, "completed", None, "finalize_turn");
            (insert.join().unwrap(), finalize.unwrap())
        });
        match (insert, finalize) {
            (Ok(message), Some(event)) => {
                assert_eq!(history.turn("chat", id).unwrap().unwrap().status, "active");
                assert_eq!(history.latest_log_item_id(id).unwrap().as_deref(), Some(event.as_str()));
                assert_eq!(history.claimed_guidance(id, &event).unwrap().unwrap()["thread"][0]["id"], message.guidance_id);
                history.answer_guidance(id, &event, &json!({
                    "turn_finalization":"close",
                    "guidance_answers":[{"guidance_id":message.guidance_id,"answer":"Understood"}],
                }), 5).unwrap();
                assert!(history.finalize_model_turn("chat", id, 6, "completed", None, "finalize_turn").unwrap().is_none());
            }
            (Err(error), None) => assert!(error.to_string().contains("requires an active Turn"), "{error}"),
            pair => panic!("a successful finalization skipped Guidance or blocked without a message: {pair:?}"),
        }
        assert_eq!(history.turn("chat", id).unwrap().unwrap().status, "completed");
        assert!(history.append_guidance("chat", id, "After completion", false, 7).is_err());
        assert!(history.guidance(id).unwrap().iter().all(|message| message.answer_text.is_some()));
        drop(history);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn live_guidance_order_delivery_answers_and_turn_isolation() {
        let (root, history) = fixture();
        history.ensure_conversation("chat", 1, "fixture").unwrap();
        let (turn, _) = history.ensure_turn("chat", Some("first"), Some(b"work"), 2, None).unwrap();
        assert!(history.deliver_guidance(&turn.turn_id, "before").unwrap().is_none());
        let first = history.append_guidance("chat", &turn.turn_id, "Use fewer diffs", false, 3).unwrap();
        let second = history.append_guidance("chat", &turn.turn_id, "Keep it simple", false, 4).unwrap();
        assert!(history.append_guidance("chat", &turn.turn_id, "  ", false, 4).is_err());
        let batch = history.deliver_guidance(&turn.turn_id, "result-1").unwrap().unwrap();
        assert_eq!(batch["thread"][0]["id"], first.guidance_id);
        assert_eq!(batch["thread"][1]["id"], second.guidance_id);
        assert!(history.deliver_guidance(&turn.turn_id, "concurrent-result").unwrap().is_none());
        assert_eq!(history.deliver_guidance(&turn.turn_id, "result-1").unwrap(), Some(batch));
        assert!(history.clear_guidance("chat", &turn.turn_id).is_err());
        let review = json!({"turn_finalization":"continue","guidance_answers":[{"guidance_id":first.guidance_id,"answer":"Understood"},{"guidance_id":second.guidance_id,"answer":"I will"}]});
        assert!(history.answer_guidance(&turn.turn_id, "wrong-result", &review, 5).is_err());
        history.answer_guidance(&turn.turn_id, "result-1", &review, 5).unwrap();
        assert!(history.deliver_guidance(&turn.turn_id, "no-outstanding").unwrap().is_none());
        let close = history.append_guidance("chat", &turn.turn_id, "Answer and close", true, 6).unwrap();
        let batch = history.deliver_guidance(&turn.turn_id, "result-2").unwrap().unwrap();
        assert_eq!(batch["thread"].as_array().unwrap().len(), 3);
        assert_eq!(batch["thread"][0]["answer"], "Understood");
        assert_eq!(batch["close_after_response"], true);
        let mut review = json!({"turn_finalization":"continue","guidance_answers":[{"guidance_id":close.guidance_id,"answer":"Done"}]});
        assert!(history.validate_guidance_answers(&turn.turn_id, "result-2", &review).is_err());
        review["turn_finalization"] = json!("close");
        history.answer_guidance(&turn.turn_id, "result-2", &review, 7).unwrap();
        history.finalize_turn("chat", &turn.turn_id, 8, "completed").unwrap();
        assert!(history.append_guidance("chat", &turn.turn_id, "too late", false, 9).is_err());
        let (next, _) = history.ensure_turn("chat", Some("second"), Some(b"next"), 10, None).unwrap();
        assert!(history.deliver_guidance(&next.turn_id, "next-result").unwrap().is_none());
        assert!(history.guidance(&next.turn_id).unwrap().is_empty());
        assert_eq!(history.guidance(&turn.turn_id).unwrap().len(), 3);
        assert_eq!(history.clear_guidance("chat", &turn.turn_id).unwrap(), 3);
        assert_eq!(history.turn("chat", &turn.turn_id).unwrap().unwrap().status, "completed");
        drop(history); fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn live_guidance_delete_clears_tombstone_and_physical_turn_without_removing_outputs() {
        let (root, history) = fixture();
        history.ensure_conversation("chat", 1, "fixture").unwrap();
        for retained in [false, true] {
            let interaction = if retained { "retained" } else { "empty" };
            let (turn, _) = history.ensure_turn("chat", Some(interaction), Some(b"prompt"), 2, None).unwrap();
            history.append_guidance("chat", &turn.turn_id, "Keep this simple", false, 3).unwrap();
            history.append_log_item_auto(AutoLogItemWrite {item_id: interaction,turn_id:&turn.turn_id,occurred_at:3,kind:"tool",tool:None,summary:"evidence",status:None,request_preview:None,result_preview:None,detail:None}).unwrap();
            if retained {
                history.append_artifact(ArtifactWrite {artifact_id:"report",turn_id:&turn.turn_id,ordinal:0,created_at:3,label:"report.pdf",uri:"/report.pdf",metadata:None}).unwrap();
            }
            history.finalize_turn("chat", &turn.turn_id, 4, "completed").unwrap();
            history.delete_turn("chat", &turn.turn_id, 5).unwrap();
            assert!(history.guidance(&turn.turn_id).unwrap().is_empty());
            assert!(history.log_items(&turn.turn_id).unwrap().is_empty());
            assert_eq!(history.artifact_page(&turn.turn_id,None,20).unwrap().0.len(), usize::from(retained));
        }
        drop(history);fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn live_guidance_concurrent_results_have_one_delivery_claim() {
        let (root, history) = fixture();
        history.ensure_conversation("chat",1,"fixture").unwrap();
        let (turn,_) = history.ensure_turn("chat",Some("first"),Some(b"work"),2,None).unwrap();
        history.append_guidance("chat",&turn.turn_id,"One message",false,3).unwrap();
        let barrier = std::sync::Arc::new(std::sync::Barrier::new(2));
        let threads = (0..2).map(|index| {
            let history=history.clone();let turn=turn.turn_id.clone();let barrier=barrier.clone();
            std::thread::spawn(move || {barrier.wait(); history.deliver_guidance(&turn,&format!("result-{index}")).unwrap().is_some()})
        }).collect::<Vec<_>>();
        assert_eq!(threads.into_iter().filter_map(|handle| handle.join().unwrap().then_some(())).count(),1);
        drop(history);fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn concurrent_same_review_persists_owner_input_request_once() {
        let (root, history) = fixture();
        history.ensure_conversation("chat", 1, "fixture").unwrap();
        let (turn, _) = history
            .ensure_turn("chat", Some("first"), Some(b"work"), 2, None)
            .unwrap();
        let barrier = std::sync::Arc::new(std::sync::Barrier::new(2));
        let threads = (0..2)
            .map(|_| {
                let history = history.clone();
                let turn = turn.turn_id.clone();
                let barrier = barrier.clone();
                std::thread::spawn(move || {
                    barrier.wait();
                    history
                        .append_review_with_owner_input_requests(
                            "chat",
                            AutoLogItemWrite {
                                item_id: "review:result-1",
                                turn_id: &turn,
                                occurred_at: 3,
                                kind: "review",
                                tool: None,
                                summary: "same review",
                                status: Some("success"),
                                request_preview: None,
                                result_preview: None,
                                detail: None,
                            },
                            &["Need the current value"],
                        )
                        .unwrap()
                })
            })
            .collect::<Vec<_>>();
        assert_eq!(
            threads
                .into_iter()
                .filter_map(|handle| handle.join().unwrap().then_some(()))
                .count(),
            1
        );
        let guidance = history.guidance(&turn.turn_id).unwrap();
        assert_eq!(guidance.len(), 1);
        assert_eq!(guidance[0].direction, "model_to_owner");
        assert_eq!(guidance[0].owner_text, "Need the current value");
        assert_eq!(history.log_items(&turn.turn_id).unwrap().len(), 1);
        drop(history);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn concurrent_conflicting_guidance_answers_do_not_overwrite() {
        let (root, history) = fixture();
        history.ensure_conversation("chat", 1, "fixture").unwrap();
        let (turn, _) = history
            .ensure_turn("chat", Some("first"), Some(b"work"), 2, None)
            .unwrap();
        let message = history
            .append_guidance("chat", &turn.turn_id, "Choose once", false, 3)
            .unwrap();
        history
            .deliver_guidance(&turn.turn_id, "result-1")
            .unwrap()
            .unwrap();

        let barrier = std::sync::Arc::new(std::sync::Barrier::new(2));
        let threads = ["first", "second"]
            .into_iter()
            .map(|answer| {
                let history = history.clone();
                let turn = turn.turn_id.clone();
                let guidance_id = message.guidance_id.clone();
                let barrier = barrier.clone();
                std::thread::spawn(move || {
                    let review = json!({
                        "turn_finalization": "continue",
                        "guidance_answers": [{
                            "guidance_id": guidance_id,
                            "answer": answer
                        }]
                    });
                    barrier.wait();
                    history
                        .answer_guidance(&turn, "result-1", &review, 4)
                        .is_ok()
                })
            })
            .collect::<Vec<_>>();

        assert_eq!(
            threads
                .into_iter()
                .filter_map(|handle| handle.join().unwrap().then_some(()))
                .count(),
            1
        );
        let answer = history
            .guidance(&turn.turn_id)
            .unwrap()
            .into_iter()
            .find(|record| record.guidance_id == message.guidance_id)
            .unwrap()
            .answer_text
            .unwrap();
        assert!(answer == "first" || answer == "second");

        drop(history);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn live_guidance_owner_input_preserves_turn_across_host_messages_and_restart() {
        let (root, history) = fixture();
        history.ensure_conversation("chat", 1, "fixture").unwrap();
        let (turn, _) = history.ensure_turn("chat", Some("original-host-message"), Some(b"work"), 2, None).unwrap();
        history.append_review_with_owner_input_requests("chat", AutoLogItemWrite {
            item_id: "review:question", turn_id: &turn.turn_id, occurred_at: 3,
            kind: "review", tool: None, summary: "Need owner input", status: Some("success"),
            request_preview: None, result_preview: None, detail: None,
        }, &["Which option should I use?"]).unwrap();
        let request = history.guidance(&turn.turn_id).unwrap().remove(0);
        let reopened = RepositoryHistory { path: history.path.clone() };
        let (continued, created) = reopened.ensure_turn("chat", Some("next-host-message"), Some(b"continue"), 100_000, None).unwrap();
        assert!(!created);
        assert_eq!(continued.turn_id, turn.turn_id);
        assert_eq!(continued.prompt_bytes.as_deref(), Some(b"work".as_slice()));
        history.ensure_conversation("other-chat", 4, "fixture").unwrap();
        assert!(history.ensure_turn("other-chat", Some("other-message"), Some(b"unrelated"), 100_001, None).is_err());
        for tool in ["finalize_turn", "close_repository"] {
            let event = history.finalize_model_turn("chat", &turn.turn_id, 100_002, "completed", None, tool).unwrap().unwrap();
            assert!(event.starts_with("guidance-owner-input:"));
            assert_eq!(history.turn("chat", &turn.turn_id).unwrap().unwrap().status, "active");
        }
        history.reply_to_owner_input_request("chat", &turn.turn_id, &request.guidance_id, "Use option A", 100_003).unwrap();
        assert!(history.reply_to_owner_input_request("chat", &turn.turn_id, &request.guidance_id, "duplicate", 100_004).is_err());
        let (continued, created) = history.ensure_turn("chat", Some("resume-after-reply"), Some(b"resume"), 100_005, None).unwrap();
        assert!(!created);
        assert_eq!(continued.turn_id, turn.turn_id);
        let event = history.finalize_model_turn("chat", &turn.turn_id, 100_006, "completed", None, "finalize_turn").unwrap().unwrap();
        assert!(event.starts_with("guidance-owner-response:"));
        assert_eq!(history.turn("chat", &turn.turn_id).unwrap().unwrap().status, "active");
        let response = history.claimed_owner_responses(&turn.turn_id, &event).unwrap().unwrap();
        assert!(response.to_string().contains("Use option A"));
        let (after_delivery, created) = history.ensure_turn("chat", Some("host-resumes-after-delivery"), Some(b"continue"), 100_007, None).unwrap();
        assert!(!created);
        assert_eq!(after_delivery.turn_id, turn.turn_id);
        assert!(history.finalize_model_turn("chat", &turn.turn_id, 100_007, "completed", None, "finalize_turn").unwrap().is_none());
        assert_eq!(history.turn("chat", &turn.turn_id).unwrap().unwrap().status, "completed");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn live_guidance_owner_can_explicitly_cancel_waiting_turn() {
        let (root, history) = fixture();
        history.ensure_conversation("chat", 1, "fixture").unwrap();
        let (turn, _) = history.ensure_turn("chat", Some("host"), Some(b"work"), 2, None).unwrap();
        history.append_review_with_owner_input_requests("chat", AutoLogItemWrite {
            item_id: "review:question", turn_id: &turn.turn_id, occurred_at: 3,
            kind: "review", tool: None, summary: "Need owner input", status: Some("success"),
            request_preview: None, result_preview: None, detail: None,
        }, &["Please confirm"]).unwrap();
        history.finalize_turn_with_state("chat", &turn.turn_id, 4, "interrupted", None).unwrap();
        assert_eq!(history.turn("chat", &turn.turn_id).unwrap().unwrap().status, "interrupted");
        assert!(history.reply_to_owner_input_request("chat", &turn.turn_id,
            &history.guidance(&turn.turn_id).unwrap()[0].guidance_id, "too late", 5).is_err());
        let (second, _) = history.ensure_turn("chat", Some("second-host"), Some(b"second task"), 6, None).unwrap();
        history.append_review_with_owner_input_requests("chat", AutoLogItemWrite {
            item_id: "review:second-question", turn_id: &second.turn_id, occurred_at: 7,
            kind: "review", tool: None, summary: "Need owner input", status: Some("success"),
            request_preview: None, result_preview: None, detail: None,
        }, &["Please confirm"]).unwrap();
        let stop = history.append_guidance("chat", &second.turn_id, "Stop after responding", true, 8).unwrap();
        history.deliver_guidance(&second.turn_id, "stop-result").unwrap();
        history.answer_guidance(&second.turn_id, "stop-result", &json!({"turn_finalization":"close", "guidance_answers":[{
            "guidance_id":stop.guidance_id,"answer":"Stopping as requested"
        }]}), 9).unwrap();
        assert!(history.finalize_model_turn("chat", &second.turn_id, 10, "completed", None, "finalize_turn").unwrap().is_none());
        assert_eq!(history.turn("chat", &second.turn_id).unwrap().unwrap().status, "completed");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn clear_guidance_blocks_answered_owner_response_until_delivery() {
        let (root, history) = fixture();
        history.ensure_conversation("chat", 1, "fixture").unwrap();
        let (turn, _) = history
            .ensure_turn("chat", Some("first"), Some(b"work"), 2, None)
            .unwrap();
        assert!(history
            .append_review_with_owner_input_requests(
                "chat",
                AutoLogItemWrite {
                    item_id: "review:result-1",
                    turn_id: &turn.turn_id,
                    occurred_at: 3,
                    kind: "review",
                    tool: None,
                    summary: "need owner input",
                    status: Some("success"),
                    request_preview: None,
                    result_preview: None,
                    detail: None,
                },
                &["Need the current value"],
            )
            .unwrap());
        let request = history.guidance(&turn.turn_id).unwrap().remove(0);
        history
            .reply_to_owner_input_request(
                "chat",
                &turn.turn_id,
                &request.guidance_id,
                "42",
                4,
            )
            .unwrap();

        assert!(history.clear_guidance("chat", &turn.turn_id).is_err());
        assert!(history
            .deliver_owner_responses(&turn.turn_id, "result-2")
            .unwrap()
            .is_some());
        assert_eq!(history.clear_guidance("chat", &turn.turn_id).unwrap(), 1);

        drop(history);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn hosted_conversation_mapping_survives_finalization_reopen_and_restart() {
        let (root, history) = fixture();
        let key = |session: &str, subject: &str, organization: &str| {
            crate::activity::transport::host_conversation_key(&json!({
                "openai/session":session,"openai/subject":subject,"openai/organization":organization,
            })).unwrap()
        };
        let a = key("chat-A", "user-A", "org-A");
        let conversation = history.resolve_conversation(Some(&a), None, 1).unwrap();
        let c1 = conversation.conversation_id;
        let prompt = "Exact prompt\nمتن کاربر\n".as_bytes();
        let (t1, created) = history
            .ensure_turn(&c1, Some("interaction-1"), Some(prompt), 2, None)
            .unwrap();
        assert!(created);
        let state = json!({"summary":"Verified outcome","next_action":"Done"});
        history
            .finalize_turn_with_state(&c1, &t1.turn_id, 3, "completed", Some(&state))
            .unwrap();
        history
            .finalize_turn_with_state(&c1, &t1.turn_id, 4, "completed", Some(&state))
            .unwrap();
        assert!(
            history
                .finalize_turn(&c1, &t1.turn_id, 5, "failed")
                .is_err()
        );
        assert!(
            history
                .finalize_turn_with_state(
                    &c1,
                    &t1.turn_id,
                    5,
                    "completed",
                    Some(&json!({"summary":"Changed"}))
                )
                .is_err()
        );
        let reopened = RepositoryHistory::open_key(&root, &"a".repeat(64)).unwrap();
        assert_eq!(
            reopened
                .resolve_conversation(Some(&a), None, 6)
                .unwrap()
                .conversation_id,
            c1
        );
        let (retry, created) = reopened
            .ensure_turn(&c1, Some("interaction-1"), Some(prompt), 7, None)
            .unwrap();
        assert!(!created);
        assert_eq!(retry.turn_id, t1.turn_id);
        assert_eq!(retry.completed_at, Some(3));
        assert_eq!(retry.prompt_bytes.as_deref(), Some(prompt));
        let (t2, _) = reopened
            .ensure_turn(&c1, Some("interaction-2"), Some(b"second"), 8, None)
            .unwrap();
        let (t3, _) = reopened
            .ensure_turn(&c1, Some("interaction-3"), Some(b"third"), 9, None)
            .unwrap();
        assert_eq!(
            reopened.turn(&c1, &t2.turn_id).unwrap().unwrap().status,
            "superseded_unfinalized"
        );
        assert_eq!(t3.ordinal, t1.ordinal + 2);
        for other in [
            key("chat-B", "user-A", "org-A"),
            key("chat-A", "user-B", "org-A"),
            key("chat-A", "user-A", "org-B"),
        ] {
            assert_ne!(
                reopened
                    .resolve_conversation(Some(&other), None, 10)
                    .unwrap()
                    .conversation_id,
                c1
            );
            assert!(
                reopened
                    .resolve_conversation(Some(&other), Some(&c1), 11)
                    .is_err()
            );
        }
        let repo_b = RepositoryHistory::open_key(&root, &"b".repeat(64)).unwrap();
        assert_ne!(
            repo_b
                .resolve_conversation(Some(&a), None, 12)
                .unwrap()
                .conversation_id,
            c1
        );
        assert!(repo_b.resolve_conversation(None, Some(&c1), 13).is_err());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn continuation_debt_is_exact_and_repository_turn_supersession_is_global() {
        let (root, history) = fixture();
        history
            .ensure_conversation("conversation-a", 1, "host")
            .unwrap();
        history
            .ensure_conversation("conversation-b", 2, "host")
            .unwrap();

        let (first, created) = history
            .ensure_turn(
                "conversation-a",
                Some("interaction-a"),
                Some(b"first prompt"),
                3,
                Some("First"),
            )
            .unwrap();
        assert!(created);

        history
            .mark_continuation_pending("conversation-a", &first.turn_id, "event-a", "shell", 4)
            .unwrap();
        assert!(
            !history
                .acknowledge_continuation("conversation-a", &first.turn_id, "wrong-event", 5,)
                .unwrap()
        );
        assert!(
            history
                .acknowledge_continuation("conversation-a", &first.turn_id, "event-a", 6,)
                .unwrap()
        );

        history
            .mark_continuation_pending(
                "conversation-a",
                &first.turn_id,
                "event-unacknowledged",
                "octofs__view",
                7,
            )
            .unwrap();
        let (second, created) = history
            .ensure_turn(
                "conversation-b",
                Some("interaction-b"),
                Some(b"second prompt"),
                8,
                Some("Second"),
            )
            .unwrap();
        assert!(created);

        let superseded = history
            .turn("conversation-a", &first.turn_id)
            .unwrap()
            .unwrap();
        assert_eq!(superseded.status, "superseded_unfinalized");
        assert_eq!(
            superseded
                .metadata
                .as_ref()
                .and_then(|value| value.pointer("/continuation/state"))
                .and_then(Value::as_str),
            Some("superseded")
        );
        assert_eq!(
            superseded
                .metadata
                .as_ref()
                .and_then(|value| value.pointer("/continuation/reason"))
                .and_then(Value::as_str),
            Some("continuation_not_acknowledged")
        );
        assert!(
            history
                .conversation("conversation-a")
                .unwrap()
                .unwrap()
                .current_turn_id
                .is_none()
        );
        assert_eq!(
            history
                .conversation("conversation-b")
                .unwrap()
                .unwrap()
                .current_turn_id
                .as_deref(),
            Some(second.turn_id.as_str())
        );

        history
            .mark_continuation_pending("conversation-b", &second.turn_id, "event-final", "shell", 9)
            .unwrap();
        history
            .finalize_turn("conversation-b", &second.turn_id, 10, "completed")
            .unwrap();
        let finalized = history
            .turn("conversation-b", &second.turn_id)
            .unwrap()
            .unwrap();
        assert_eq!(
            finalized
                .metadata
                .as_ref()
                .and_then(|value| value.pointer("/continuation/state"))
                .and_then(Value::as_str),
            Some("finalized")
        );

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn generic_hosts_explicitly_resume_conversations_and_cannot_guess_missing_ids() {
        let (root, history) = fixture();
        let first = history.resolve_conversation(None, None, 1).unwrap();
        let second = history.resolve_conversation(None, None, 2).unwrap();
        assert_ne!(first.conversation_id, second.conversation_id);
        assert_eq!(
            history
                .resolve_conversation(None, Some(&first.conversation_id), 3)
                .unwrap()
                .conversation_id,
            first.conversation_id
        );
        assert!(
            history
                .resolve_conversation(None, Some("unknown"), 4)
                .is_err()
        );
        fs::remove_dir_all(root).unwrap();
    }

    fn seed_turn(history: &RepositoryHistory, conversation: &str, turn: &str, started_at: u64) {
        history
            .ensure_conversation(conversation, started_at, "host")
            .unwrap();
        history
            .insert_turn(TurnWrite {
                turn_id: turn,
                conversation_id: conversation,
                ordinal: started_at,
                started_at,
                prompt_bytes: Some(b"prompt"),
                host_turn_hash: None,
                title: None,
            })
            .unwrap();
    }

    #[test]
    fn stores_exact_prompt_bytes_hash_and_wal() {
        let (root, history) = fixture();
        history
            .ensure_conversation("conversation-1", 1, "host")
            .unwrap();
        let prompt = [0_u8, 0xff, b'a', b'\n', 0x80];
        history
            .insert_turn(TurnWrite {
                turn_id: "turn-1",
                conversation_id: "conversation-1",
                ordinal: 0,
                started_at: 10,
                prompt_bytes: Some(&prompt),
                host_turn_hash: None,
                title: Some("Exact prompt"),
            })
            .unwrap();

        let turns = history.latest_turns("conversation-1", 20).unwrap();
        assert_eq!(turns.len(), 1);
        assert_eq!(turns[0].prompt_bytes.as_deref(), Some(prompt.as_slice()));
        assert_eq!(
            turns[0].prompt_sha256.as_deref(),
            Some(hash(&prompt).as_str())
        );
        let connection = history.connection().unwrap();
        let mode: String = connection
            .query_row("PRAGMA journal_mode", [], |row| row.get(0))
            .unwrap();
        assert_eq!(mode.to_ascii_lowercase(), "wal");
        drop(connection);
        drop(history);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn deleting_turns_retains_registered_artifacts_and_repairs_conversation_state() {
        let (root, history) = fixture();
        history
            .ensure_conversation("conversation-delete", 1, "host")
            .unwrap();
        let (first, _) = history
            .ensure_turn(
                "conversation-delete",
                Some("interaction-1"),
                Some(b"first prompt"),
                10,
                Some("First"),
            )
            .unwrap();
        let (second, _) = history
            .ensure_turn(
                "conversation-delete",
                Some("interaction-2"),
                Some(b"second prompt"),
                20,
                Some("Second"),
            )
            .unwrap();
        let (live, _) = history
            .ensure_turn(
                "conversation-delete",
                Some("interaction-3"),
                Some(b"live prompt"),
                30,
                Some("Live"),
            )
            .unwrap();

        history
            .append_log_item(LogItemWrite {
                item_id: "delete-log-1",
                turn_id: &first.turn_id,
                ordinal: 0,
                occurred_at: 11,
                kind: "ran",
                tool: Some("shell"),
                summary: "first log",
                status: Some("success"),
                request_preview: Some("echo first"),
                result_preview: Some("first"),
                detail: Some(&json!({"command":"echo first","output":"first"})),
            })
            .unwrap();
        history
            .append_artifact(ArtifactWrite {
                artifact_id: "delete-artifact-1",
                turn_id: &first.turn_id,
                ordinal: 0,
                created_at: 12,
                label: "First artifact",
                uri: "file:///tmp/first.txt",
                metadata: None,
            })
            .unwrap();

        assert_eq!(
            history
                .delete_turn("conversation-delete", &first.turn_id, 40)
                .unwrap(),
            1
        );
        assert!(
            history
                .turn("conversation-delete", &first.turn_id)
                .unwrap()
                .is_none()
        );
        assert!(history.read_log_item("delete-log-1").unwrap().is_none());
        let connection = history.connection().unwrap();
        let tombstone: (String, Option<Vec<u8>>, Option<String>, Option<i64>) = connection
            .query_row(
                "SELECT status, prompt_bytes, title, deleted_at
                 FROM turns WHERE turn_id = ?1",
                [&first.turn_id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
            )
            .unwrap();
        assert_eq!(tombstone.0, "deleted");
        assert!(tombstone.1.is_none());
        assert!(tombstone.2.is_none());
        assert_eq!(tombstone.3, Some(40));
        drop(connection);

        let (retained, retained_next) = history.artifact_page(&first.turn_id, None, 20).unwrap();
        assert!(retained_next.is_none());
        assert_eq!(retained.len(), 1);
        assert_eq!(retained[0].artifact_id, "delete-artifact-1");

        let (repository_artifacts, repository_next) =
            history.repository_artifact_page(None, 20).unwrap();
        assert!(repository_next.is_none());
        let retained_repository = repository_artifacts
            .iter()
            .find(|item| item.artifact.artifact_id == "delete-artifact-1")
            .unwrap();
        assert_eq!(retained_repository.conversation_id, "conversation-delete");
        assert!(retained_repository.source_turn_deleted);

        let conversation = history
            .conversation("conversation-delete")
            .unwrap()
            .unwrap();
        assert_eq!(conversation.turn_count, 2);
        assert_eq!(
            conversation.current_turn_id.as_deref(),
            Some(live.turn_id.as_str())
        );

        assert_eq!(
            history
                .delete_turns_except("conversation-delete", Some(&live.turn_id), 50)
                .unwrap(),
            1
        );
        assert!(
            history
                .turn("conversation-delete", &second.turn_id)
                .unwrap()
                .is_none()
        );
        let remaining = history.latest_turns("conversation-delete", 20).unwrap();
        assert_eq!(remaining.len(), 1);
        assert_eq!(remaining[0].turn_id, live.turn_id);
        let conversation = history
            .conversation("conversation-delete")
            .unwrap()
            .unwrap();
        assert_eq!(conversation.turn_count, 1);
        assert_eq!(
            conversation.current_turn_id.as_deref(),
            Some(live.turn_id.as_str())
        );

        drop(history);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn repository_artifact_page_is_stable_without_duplicates_or_gaps() {
        let (root, history) = fixture();
        seed_turn(&history, "conversation-a", "turn-a", 1);
        seed_turn(&history, "conversation-b", "turn-b", 2);
        seed_turn(&history, "conversation-a", "turn-c", 3);

        for (artifact_id, turn_id, ordinal, created_at) in [
            ("zeta", "turn-a", 0_u64, 100_u64),
            ("alpha", "turn-a", 1_u64, 100_u64),
            ("beta", "turn-b", 0_u64, 100_u64),
            ("gamma", "turn-c", 0_u64, 101_u64),
            ("delta", "turn-c", 1_u64, 99_u64),
        ] {
            history
                .append_artifact(ArtifactWrite {
                    artifact_id,
                    turn_id,
                    ordinal,
                    created_at,
                    label: artifact_id,
                    uri: artifact_id,
                    metadata: None,
                })
                .unwrap();
        }

        let (expected, expected_next) = history.repository_artifact_page(None, 20).unwrap();
        assert!(expected_next.is_none());
        assert_eq!(expected.len(), 5);

        let mut cursor = None;
        let mut actual = Vec::new();
        loop {
            let (page, next) = history
                .repository_artifact_page(cursor.as_ref(), 2)
                .unwrap();
            actual.extend(
                page.into_iter()
                    .map(|item| (item.artifact.turn_id, item.artifact.artifact_id)),
            );
            let Some(next) = next else {
                break;
            };
            let encoded = encode_repository_artifact_cursor(&next).unwrap();
            cursor = Some(decode_repository_artifact_cursor(&encoded).unwrap());
        }

        let expected = expected
            .into_iter()
            .map(|item| (item.artifact.turn_id, item.artifact.artifact_id))
            .collect::<Vec<_>>();
        assert_eq!(actual, expected);

        drop(history);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn repository_wide_purge_keeps_only_the_protected_live_turn() {
        let (root, history) = fixture();

        for (conversation_id, interaction, prompt, started_at) in [
            ("old-conversation-a", "old-a", "old prompt a", 10_u64),
            ("old-conversation-b", "old-b", "old prompt b", 20_u64),
            ("live-conversation", "live", "live prompt", 30_u64),
        ] {
            history
                .ensure_conversation(conversation_id, started_at, "host")
                .unwrap();
            history
                .ensure_turn(
                    conversation_id,
                    Some(interaction),
                    Some(prompt.as_bytes()),
                    started_at,
                    Some(prompt),
                )
                .unwrap();
        }

        let old_turn = history
            .latest_turns("old-conversation-a", 1)
            .unwrap()
            .remove(0);
        history
            .append_log_item(LogItemWrite {
                item_id: "purge-log-old",
                turn_id: &old_turn.turn_id,
                ordinal: 0,
                occurred_at: 11,
                kind: "ran",
                tool: Some("shell"),
                summary: "old payload",
                status: Some("success"),
                request_preview: None,
                result_preview: Some("old"),
                detail: None,
            })
            .unwrap();

        let live_turn = history
            .latest_turns("live-conversation", 1)
            .unwrap()
            .remove(0);
        let protected = vec![(
            "live-conversation".to_string(),
            Some(live_turn.turn_id.clone()),
        )];
        let (deleted_turns, deleted_conversations) = history
            .purge_repository_except_live(&protected, 40)
            .unwrap();

        assert_eq!(deleted_turns, 2);
        assert_eq!(deleted_conversations, 2);
        assert!(
            history
                .conversation("old-conversation-a")
                .unwrap()
                .is_none()
        );
        assert!(
            history
                .conversation("old-conversation-b")
                .unwrap()
                .is_none()
        );
        assert!(history.read_log_item("purge-log-old").unwrap().is_none());

        let live = history.conversation("live-conversation").unwrap().unwrap();
        assert_eq!(live.turn_count, 1);
        assert_eq!(
            live.current_turn_id.as_deref(),
            Some(live_turn.turn_id.as_str())
        );
        let turns = history.latest_turns("live-conversation", 20).unwrap();
        assert_eq!(turns.len(), 1);
        assert_eq!(turns[0].turn_id, live_turn.turn_id);

        drop(history);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn pages_turns_newest_first_and_keeps_stable_item_detail_identity() {
        let (root, history) = fixture();
        history
            .ensure_conversation("conversation-1", 1, "host")
            .unwrap();
        for (ordinal, started_at, id) in
            [(0, 100, "turn-a"), (1, 300, "turn-c"), (2, 200, "turn-b")]
        {
            history
                .insert_turn(TurnWrite {
                    turn_id: id,
                    conversation_id: "conversation-1",
                    ordinal,
                    started_at,
                    prompt_bytes: Some(id.as_bytes()),
                    host_turn_hash: None,
                    title: None,
                })
                .unwrap();
        }
        let (first_page, next) = history.turn_page("conversation-1", None, 2).unwrap();
        assert_eq!(
            first_page
                .iter()
                .map(|turn| turn.turn_id.as_str())
                .collect::<Vec<_>>(),
            vec!["turn-c", "turn-b"]
        );
        let next = next.expect("three turns require a second page");
        let (second_page, exhausted) = history.turn_page("conversation-1", Some(&next), 2).unwrap();
        assert_eq!(
            second_page
                .iter()
                .map(|turn| turn.turn_id.as_str())
                .collect::<Vec<_>>(),
            vec!["turn-a"]
        );
        assert!(exhausted.is_none());

        history
            .append_log_item(LogItemWrite {
                item_id: "item-2",
                turn_id: "turn-c",
                ordinal: 2,
                occurred_at: 302,
                kind: "verified",
                tool: Some("shell"),
                summary: "second",
                status: Some("success"),
                request_preview: Some("cargo test"),
                result_preview: Some("ok"),
                detail: Some(&json!({"command":"cargo test","output":"ok"})),
            })
            .unwrap();
        history
            .append_log_item(LogItemWrite {
                item_id: "item-1",
                turn_id: "turn-c",
                ordinal: 1,
                occurred_at: 301,
                kind: "ran",
                tool: Some("shell"),
                summary: "first",
                status: Some("success"),
                request_preview: Some("cargo check"),
                result_preview: None,
                detail: Some(&json!({"command":"cargo check"})),
            })
            .unwrap();
        let items = history.log_items("turn-c").unwrap();
        assert_eq!(
            items
                .iter()
                .map(|item| item.item_id.as_str())
                .collect::<Vec<_>>(),
            vec!["item-1", "item-2"]
        );
        assert_eq!(
            history.read_log_item("item-2").unwrap(),
            Some(json!({"command":"cargo test","output":"ok"}))
        );

        drop(history);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn artifact_identity_survives_stale_transition() {
        let (root, history) = fixture();
        seed_turn(&history, "conversation-1", "turn-1", 1);
        history
            .append_artifact(ArtifactWrite {
                artifact_id: "artifact-1",
                turn_id: "turn-1",
                ordinal: 0,
                created_at: 2,
                label: "Report",
                uri: "file:///tmp/report.html",
                metadata: Some(&json!({"mime":"text/html"})),
            })
            .unwrap();
        history.mark_artifact_stale("artifact-1", true).unwrap();
        let (artifacts, next) = history.artifact_page("turn-1", None, 20).unwrap();
        assert!(next.is_none());
        assert_eq!(artifacts.len(), 1);
        assert_eq!(artifacts[0].artifact_id, "artifact-1");
        assert_eq!(artifacts[0].uri, "file:///tmp/report.html");
        assert!(artifacts[0].stale);
        assert_eq!(artifacts[0].metadata, Some(json!({"mime":"text/html"})));

        drop(history);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn artifact_reference_is_idempotent_per_turn_and_reusable_in_later_turns() {
        let (root, history) = fixture();
        seed_turn(&history, "conversation-1", "turn-1", 1);
        seed_turn(&history, "conversation-1", "turn-2", 2);
        let first_metadata = json!({"sha256":"aaa","repository_relative_path":"reports/report.md"});
        assert!(
            history
                .append_artifact_once(AutoArtifactWrite {
                    artifact_id: "inventory-report",
                    turn_id: "turn-1",
                    created_at: 3,
                    label: "report.md",
                    uri: "reports/report.md",
                    metadata: Some(&first_metadata),
                })
                .unwrap()
        );
        let updated_metadata =
            json!({"sha256":"bbb","repository_relative_path":"reports/report.md"});
        assert!(
            !history
                .append_artifact_once(AutoArtifactWrite {
                    artifact_id: "inventory-report",
                    turn_id: "turn-1",
                    created_at: 4,
                    label: "report.md",
                    uri: "reports/report.md",
                    metadata: Some(&updated_metadata),
                })
                .unwrap()
        );
        assert!(
            history
                .append_artifact_once(AutoArtifactWrite {
                    artifact_id: "inventory-report",
                    turn_id: "turn-2",
                    created_at: 5,
                    label: "report.md",
                    uri: "reports/report.md",
                    metadata: Some(&updated_metadata),
                })
                .unwrap()
        );

        let turn_1 = history.artifacts_for_turn("turn-1").unwrap();
        let turn_2 = history.artifacts_for_turn("turn-2").unwrap();
        assert_eq!(turn_1.len(), 1);
        assert_eq!(turn_2.len(), 1);
        assert_eq!(turn_1[0].artifact_id, "inventory-report");
        assert_eq!(turn_2[0].artifact_id, "inventory-report");
        assert_eq!(turn_1[0].ordinal, 0);
        assert_eq!(turn_2[0].ordinal, 0);
        assert_eq!(turn_1[0].metadata, Some(updated_metadata));

        drop(history);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn handoff_is_one_current_repository_singleton() {
        let (root, history) = fixture();
        history
            .replace_handoff(&json!({"goal":"first","next_actions":["one"]}), 1)
            .unwrap();
        history
            .replace_handoff(&json!({"goal":"second","next_actions":["two"]}), 2)
            .unwrap();
        assert_eq!(
            history.handoff().unwrap(),
            Some(json!({"goal":"second","next_actions":["two"]}))
        );
        let connection = history.connection().unwrap();
        let count: i64 = connection
            .query_row("SELECT COUNT(*) FROM repository_handoff", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(count, 1);
        drop(connection);

        assert!(history.reset_handoff().unwrap());
        assert_eq!(history.handoff().unwrap(), None);
        assert!(!history.reset_handoff().unwrap());

        drop(history);
        fs::remove_dir_all(root).unwrap();
    }

    fn legacy_session(event_turn: &str) -> crate::activity::HistoryExportSession {
        crate::activity::HistoryExportSession {
            session_id: "legacy-conversation".into(),
            started_at: 10,
            source_sha256: "deadbeef".into(),
            turns: vec![crate::activity::Turn {
                turn_id: "legacy-turn".into(),
                session_id: "legacy-conversation".into(),
                started_at: 11,
                title: Some("Legacy".into()),
                objective: None,
            }],
            events: vec![json!({
                "event_id":"event-1",
                "session_id":"legacy-conversation",
                "turn_id":event_turn,
                "timestamp":12,
                "source":"tool",
                "tool":"octofs__view",
                "verb":"viewed",
                "text":"Viewed source"
            })],
        }
    }

    #[test]
    fn legacy_import_is_transactional_and_idempotent() {
        let (root, history) = fixture();
        let valid = legacy_session("legacy-turn");
        assert_eq!(
            history
                .import_legacy_activity(std::slice::from_ref(&valid))
                .unwrap(),
            2
        );
        assert_eq!(
            history
                .import_legacy_activity(std::slice::from_ref(&valid))
                .unwrap(),
            0
        );
        let items = history.log_items("legacy-turn").unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].kind, "viewed");
        assert_eq!(
            history.read_log_item(&items[0].item_id).unwrap(),
            Some(valid.events[0].clone())
        );

        let (rollback_root, rollback_history) = fixture();
        let invalid = legacy_session("missing-turn");
        assert!(
            rollback_history
                .import_legacy_activity(std::slice::from_ref(&invalid))
                .is_err()
        );
        let connection = rollback_history.connection().unwrap();
        let conversations: i64 = connection
            .query_row("SELECT COUNT(*) FROM conversations", [], |row| row.get(0))
            .unwrap();
        let turns: i64 = connection
            .query_row("SELECT COUNT(*) FROM turns", [], |row| row.get(0))
            .unwrap();
        assert_eq!((conversations, turns), (0, 0));
        drop(connection);

        drop(history);
        drop(rollback_history);
        fs::remove_dir_all(root).unwrap();
        fs::remove_dir_all(rollback_root).unwrap();
    }

    #[test]
    fn future_schema_version_is_rejected_without_downgrade() {
        let (root, history) = fixture();
        let path = history.path().to_path_buf();
        {
            let connection = history.connection().unwrap();
            connection
                .pragma_update(None, "user_version", SCHEMA_VERSION + 1)
                .unwrap();
        }
        drop(history);

        let error = RepositoryHistory::open_key(&root, &"a".repeat(64)).unwrap_err();
        assert!(
            format!("{error:#}").contains("newer than supported"),
            "{error:#}"
        );

        let connection = Connection::open(&path).unwrap();
        let version: i64 = connection
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .unwrap();
        assert_eq!(version, SCHEMA_VERSION + 1);
        drop(connection);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn host_turn_reuses_one_opaque_turn_and_rejects_prompt_conflict() {
        let (root, history) = fixture();
        history
            .ensure_conversation("conversation-1", 1, "host")
            .unwrap();
        let (first, inserted) = history
            .ensure_turn(
                "conversation-1",
                Some("host-turn-hash"),
                Some(b"exact prompt"),
                10,
                Some("First"),
            )
            .unwrap();
        assert!(inserted);
        let (again, inserted) = history
            .ensure_turn(
                "conversation-1",
                Some("host-turn-hash"),
                Some(b"exact prompt"),
                20,
                None,
            )
            .unwrap();
        assert!(!inserted);
        assert_eq!(again.turn_id, first.turn_id);
        assert_eq!(
            again.prompt_bytes.as_deref(),
            Some(b"exact prompt".as_slice())
        );
        assert!(
            history
                .ensure_turn(
                    "conversation-1",
                    Some("host-turn-hash"),
                    Some(b"different prompt"),
                    30,
                    None,
                )
                .is_err()
        );

        drop(history);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn schema_v1_migrates_to_v2_without_losing_turns() {
        let root = std::env::temp_dir().join(format!(
            "developer-repository-history-v1-{}",
            Uuid::new_v4()
        ));
        fs::create_dir_all(&root).unwrap();
        #[cfg(unix)]
        fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();
        let base = root.join(HISTORY_ROOT);
        private_directory(&base).unwrap();
        let key = "b".repeat(64);
        let directory = base.join(&key);
        private_directory(&directory).unwrap();
        let path = directory.join(DATABASE_FILE);
        ensure_private_database_file(&path).unwrap();
        let connection = Connection::open(&path).unwrap();
        connection
            .execute_batch(
                "PRAGMA journal_mode = WAL;
                 CREATE TABLE conversations(
                    conversation_id TEXT PRIMARY KEY NOT NULL,
                    created_at INTEGER NOT NULL,
                    source TEXT NOT NULL,
                    legacy_source_sha256 TEXT
                 );
                 CREATE TABLE turns(
                    turn_id TEXT PRIMARY KEY NOT NULL,
                    conversation_id TEXT NOT NULL REFERENCES conversations(conversation_id) ON DELETE CASCADE,
                    ordinal INTEGER NOT NULL CHECK(ordinal >= 0),
                    started_at INTEGER NOT NULL,
                    prompt_bytes BLOB,
                    prompt_sha256 TEXT,
                    title TEXT,
                    UNIQUE(conversation_id, ordinal),
                    CHECK(
                      (prompt_bytes IS NULL AND prompt_sha256 IS NULL)
                      OR (prompt_bytes IS NOT NULL AND prompt_sha256 IS NOT NULL)
                    )
                 );
                 CREATE TABLE log_items(
                    item_id TEXT PRIMARY KEY NOT NULL,
                    turn_id TEXT NOT NULL REFERENCES turns(turn_id) ON DELETE CASCADE,
                    ordinal INTEGER NOT NULL,
                    occurred_at INTEGER NOT NULL,
                    kind TEXT NOT NULL,
                    summary TEXT NOT NULL,
                    status TEXT,
                    detail_json BLOB,
                    detail_sha256 TEXT,
                    UNIQUE(turn_id, ordinal)
                 );
                 INSERT INTO conversations(conversation_id, created_at, source)
                   VALUES ('legacy-conversation', 1, 'legacy_activity');
                 INSERT INTO turns(
                    turn_id, conversation_id, ordinal, started_at, prompt_bytes, prompt_sha256, title
                 ) VALUES ('legacy-turn', 'legacy-conversation', 0, 2, NULL, NULL, 'Legacy');
                 PRAGMA user_version = 1;",
            )
            .unwrap();
        drop(connection);

        let history = RepositoryHistory::open_key(&root, &key).unwrap();
        let connection = history.connection().unwrap();
        let version: i64 = connection
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .unwrap();
        assert_eq!(version, SCHEMA_VERSION);
        let host_turn_column: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM pragma_table_info('turns') WHERE name = 'host_turn_hash'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(host_turn_column, 1);
        drop(connection);
        let turns = history.latest_turns("legacy-conversation", 20).unwrap();
        assert_eq!(turns.len(), 1);
        assert_eq!(turns[0].turn_id, "legacy-turn");

        drop(history);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn schema_v5_migrates_to_v6_without_rebuilding_artifacts() {
        let (root, history) = fixture();
        seed_turn(&history, "conversation-1", "turn-1", 1);
        history
            .append_artifact(ArtifactWrite {
                artifact_id: "artifact-1",
                turn_id: "turn-1",
                ordinal: 0,
                created_at: 2,
                label: "artifact",
                uri: "artifact",
                metadata: None,
            })
            .unwrap();

        let path = history.path().to_path_buf();
        let connection = history.connection().unwrap();
        connection
            .execute_batch(
                "DROP INDEX idx_turns_newest_visible;
                 DROP INDEX idx_turns_conversation_visible;
                 DROP INDEX idx_artifacts_repository_newest;
                 ALTER TABLE turns DROP COLUMN deleted_at;
                 CREATE INDEX sentinel_artifact_index ON artifacts(label);
                 PRAGMA user_version = 5;",
            )
            .unwrap();
        drop(connection);
        drop(history);

        let history = RepositoryHistory::open_key(&root, &"a".repeat(64)).unwrap();
        let connection = history.connection().unwrap();
        let version: i64 = connection
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .unwrap();
        assert_eq!(version, SCHEMA_VERSION);
        let deleted_at_column: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM pragma_table_info('turns') WHERE name = 'deleted_at'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(deleted_at_column, 1);
        let sentinel_index: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master
                 WHERE type = 'index' AND name = 'sentinel_artifact_index'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(sentinel_index, 1);
        drop(connection);

        let artifacts = history.artifacts_for_turn("turn-1").unwrap();
        assert_eq!(artifacts.len(), 1);
        assert_eq!(artifacts[0].artifact_id, "artifact-1");

        drop(history);
        assert!(path.exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn schema_v4_migrates_artifact_identity_to_turn_scope_without_losing_rows() {
        let (root, history) = fixture();
        seed_turn(&history, "conversation-1", "turn-1", 1);
        seed_turn(&history, "conversation-1", "turn-2", 2);
        history
            .append_artifact(ArtifactWrite {
                artifact_id: "shared-artifact",
                turn_id: "turn-1",
                ordinal: 0,
                created_at: 3,
                label: "report.md",
                uri: "reports/report.md",
                metadata: Some(&json!({"sha256":"abc"})),
            })
            .unwrap();

        let connection = history.connection().unwrap();
        connection
            .execute_batch(
                "DROP INDEX IF EXISTS idx_turns_newest_visible;
                 DROP INDEX IF EXISTS idx_turns_conversation_visible;
                 ALTER TABLE turns DROP COLUMN deleted_at;
                 ALTER TABLE artifacts RENAME TO artifacts_v5;
                 DROP INDEX IF EXISTS idx_artifacts_turn;
                 CREATE TABLE artifacts(
                    artifact_id TEXT PRIMARY KEY NOT NULL,
                    turn_id TEXT NOT NULL REFERENCES turns(turn_id) ON DELETE CASCADE,
                    ordinal INTEGER NOT NULL CHECK(ordinal >= 0),
                    created_at INTEGER NOT NULL,
                    label TEXT NOT NULL,
                    uri TEXT NOT NULL,
                    stale INTEGER NOT NULL DEFAULT 0 CHECK(stale IN (0, 1)),
                    metadata_json BLOB,
                    UNIQUE(turn_id, ordinal)
                 );
                 INSERT INTO artifacts(
                    artifact_id, turn_id, ordinal, created_at, label, uri, stale, metadata_json
                 ) SELECT artifact_id, turn_id, ordinal, created_at, label, uri, stale, metadata_json
                   FROM artifacts_v5;
                 DROP TABLE artifacts_v5;
                 CREATE INDEX idx_artifacts_turn ON artifacts(turn_id, ordinal ASC);
                 PRAGMA user_version = 4;",
            )
            .unwrap();
        drop(connection);
        drop(history);

        let history = RepositoryHistory::open_key(&root, &"a".repeat(64)).unwrap();
        let connection = history.connection().unwrap();
        let version: i64 = connection
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .unwrap();
        assert_eq!(version, SCHEMA_VERSION);
        drop(connection);

        let first_turn = history.artifacts_for_turn("turn-1").unwrap();
        assert_eq!(first_turn.len(), 1);
        assert_eq!(first_turn[0].artifact_id, "shared-artifact");
        assert_eq!(first_turn[0].label, "report.md");

        let metadata = json!({"sha256":"def"});
        assert!(
            history
                .append_artifact_once(AutoArtifactWrite {
                    artifact_id: "shared-artifact",
                    turn_id: "turn-2",
                    created_at: 4,
                    label: "report.md",
                    uri: "reports/report.md",
                    metadata: Some(&metadata),
                })
                .unwrap()
        );
        let second_turn = history.artifacts_for_turn("turn-2").unwrap();
        assert_eq!(second_turn.len(), 1);
        assert_eq!(second_turn[0].artifact_id, "shared-artifact");

        drop(history);
        fs::remove_dir_all(root).unwrap();
    }
}


fn validate_guidance_answers_with_connection(
    connection: &Connection,
    turn_id: &str,
    event: &str,
    review: &Value,
) -> Result<()> {
    let answers = review.get("guidance_answers").and_then(Value::as_array);
    let records = guidance_with_connection(connection, turn_id)?;
    let mut seen = std::collections::HashSet::new();
    for answer in answers.into_iter().flatten() {
        let id = answer["guidance_id"]
            .as_str()
            .context("Guidance answer requires guidance_id")?;
        let text = answer["answer"]
            .as_str()
            .context("Guidance answer requires answer")?;
        if text.trim().is_empty() || !seen.insert(id) {
            bail!("Guidance answers must be nonempty and unique");
        }
        let record = records
            .iter()
            .find(|record| record.guidance_id == id && record.direction == "owner_to_model")
            .context("Guidance belongs to another Turn, direction, or was cleared")?;
        if record.delivered_event_id.as_deref() != Some(event) {
            bail!("Guidance answer must review the exact result that delivered it");
        }
        if record
            .answer_text
            .as_deref()
            .is_some_and(|old| old != text.trim())
        {
            bail!("Guidance already has a different answer");
        }
    }
    for record in records.iter().filter(|record| {
        record.direction == "owner_to_model"
            && record.delivered_event_id.as_deref() == Some(event)
            && record.answer_text.is_none()
    }) {
        if !seen.contains(record.guidance_id.as_str()) {
            bail!("Answer all delivered Live Guidance in review.guidance_answers before continuing");
        }
        if record.close_after_response && review["turn_finalization"] != "close" {
            bail!("Live Guidance requests close after responding; use finalize_turn or close_repository with turn_finalization=close");
        }
    }
    Ok(())
}
fn has_pending_guidance(connection: &Connection, turn_id: &str, event: &str) -> Result<bool> {
    Ok(connection.query_row(
        "SELECT EXISTS(SELECT 1 FROM turn_guidance WHERE turn_id=?1 AND direction='owner_to_model' AND delivered_event_id=?2 AND answer_text IS NULL)",
        params![turn_id, event],
        |row| row.get(0),
    )?)
}

fn has_claimed_owner_response(connection: &Connection, turn_id: &str, event: &str) -> Result<bool> {
    Ok(connection.query_row(
        "SELECT EXISTS(SELECT 1 FROM turn_guidance WHERE turn_id=?1 AND direction='model_to_owner' AND delivered_event_id=?2 AND answer_text IS NOT NULL)",
        params![turn_id, event],
        |row| row.get(0),
    )?)
}

fn guidance_with_connection(connection: &Connection, turn_id: &str) -> Result<Vec<GuidanceRecord>> {
    let mut statement = connection.prepare("SELECT guidance_id,turn_id,ordinal,created_at,direction,owner_text,close_after_response,delivered_event_id,answer_text,answered_at FROM turn_guidance WHERE turn_id=?1 ORDER BY ordinal ASC")?;
    let rows = statement.query_map([turn_id], |row| Ok(GuidanceRecord {
        guidance_id: row.get(0)?, turn_id: row.get(1)?, ordinal: sql_u64(row.get(2)?)?, created_at: sql_u64(row.get(3)?)?, direction: row.get(4)?, owner_text: row.get(5)?, close_after_response: row.get(6)?, delivered_event_id: row.get(7)?, answer_text: row.get(8)?, answered_at: row.get::<_,Option<i64>>(9)?.map(sql_u64).transpose()?,
    }))?;
    rows.collect::<rusqlite::Result<Vec<_>>>().map_err(Into::into)
}
