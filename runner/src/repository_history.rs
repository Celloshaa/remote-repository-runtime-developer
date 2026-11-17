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
use rusqlite::{Connection, OptionalExtension, Transaction, params};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use uuid::Uuid;

const HISTORY_ROOT: &str = "repository-history";
const DATABASE_FILE: &str = "history.sqlite3";
const SCHEMA_VERSION: i64 = 2;

#[derive(Clone, Debug)]
pub(crate) struct RepositoryHistory {
    path: PathBuf,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct TurnRecord {
    pub turn_id: String,
    pub conversation_id: String,
    pub ordinal: u64,
    pub started_at: u64,
    pub prompt_bytes: Option<Vec<u8>>,
    pub prompt_sha256: Option<String>,
    pub title: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct TurnPageCursor {
    pub started_at: u64,
    pub turn_id: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct LogItemRecord {
    pub item_id: String,
    pub turn_id: String,
    pub ordinal: u64,
    pub occurred_at: u64,
    pub kind: String,
    pub summary: String,
    pub status: Option<String>,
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
pub(crate) struct TurnBundleRecord {
    pub turn: TurnRecord,
    pub log_items: Vec<LogItemRecord>,
    pub artifacts: Vec<ArtifactRecord>,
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
    pub summary: &'a str,
    pub status: Option<&'a str>,
    pub detail: Option<&'a Value>,
}

pub(crate) struct AutoLogItemWrite<'a> {
    pub item_id: &'a str,
    pub turn_id: &'a str,
    pub occurred_at: u64,
    pub kind: &'a str,
    pub summary: &'a str,
    pub status: Option<&'a str>,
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
            "INSERT INTO conversations(conversation_id, created_at, source)
             VALUES (?1, ?2, ?3)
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

    pub(crate) fn is_empty(&self) -> Result<bool> {
        let connection = self.connection()?;
        let count: i64 =
            connection.query_row("SELECT COUNT(*) FROM conversations", [], |row| row.get(0))?;
        Ok(count == 0)
    }

    pub(crate) fn ensure_turn(
        &self,
        conversation_id: &str,
        host_turn_hash: Option<&str>,
        prompt_bytes: Option<&[u8]>,
        started_at: u64,
        title: Option<&str>,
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
        let transaction = connection.transaction()?;
        if let Some(host_turn_hash) = host_turn_hash {
            let existing = {
                let mut statement = transaction.prepare(
                    "SELECT turn_id, conversation_id, ordinal, started_at,
                            prompt_bytes, prompt_sha256, title
                     FROM turns
                     WHERE conversation_id = ?1 AND host_turn_hash = ?2",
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
        let ordinal: i64 = transaction.query_row(
            "SELECT COALESCE(MAX(ordinal), -1) + 1
             FROM turns WHERE conversation_id = ?1",
            [conversation_id],
            |row| row.get(0),
        )?;
        let turn_id = Uuid::new_v4().to_string();
        transaction.execute(
            "INSERT INTO turns(
                turn_id, conversation_id, ordinal, started_at,
                prompt_bytes, prompt_sha256, host_turn_hash, title
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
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
            prompt_bytes: prompt_bytes.map(ToOwned::to_owned),
            prompt_sha256,
            title: title.map(str::to_owned),
        };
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
                turn_id, conversation_id, ordinal, started_at,
                prompt_bytes, prompt_sha256, host_turn_hash, title
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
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
            summary: item.summary,
            status: item.status,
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

    pub(crate) fn mark_artifact_stale(&self, artifact_id: &str, stale: bool) -> Result<()> {
        validate_identity("artifact", artifact_id)?;
        let connection = self.connection()?;
        let changed = connection.execute(
            "UPDATE artifacts SET stale = ?2 WHERE artifact_id = ?1",
            params![artifact_id, if stale { 1_i64 } else { 0_i64 }],
        )?;
        if changed != 1 {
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

    pub(crate) fn latest_turns(&self, limit: usize) -> Result<Vec<TurnRecord>> {
        self.turn_page(None, limit).map(|(turns, _)| turns)
    }

    pub(crate) fn turn_page(
        &self,
        before: Option<&TurnPageCursor>,
        limit: usize,
    ) -> Result<(Vec<TurnRecord>, Option<TurnPageCursor>)> {
        let limit_i64 = bounded_limit(limit)?;
        let query_limit = limit_i64
            .checked_add(1)
            .context("repository history page limit overflow")?;
        let connection = self.connection()?;
        let mut turns = if let Some(before) = before {
            validate_identity("turn cursor", &before.turn_id)?;
            let mut statement = connection.prepare(
                "SELECT turn_id, conversation_id, ordinal, started_at,
                        prompt_bytes, prompt_sha256, title
                 FROM turns
                 WHERE started_at < ?1
                    OR (started_at = ?1 AND turn_id < ?2)
                 ORDER BY started_at DESC, turn_id DESC
                 LIMIT ?3",
            )?;
            let rows = statement.query_map(
                params![sql_i64(before.started_at)?, before.turn_id, query_limit],
                turn_record,
            )?;
            rows.collect::<rusqlite::Result<Vec<_>>>()?
        } else {
            let mut statement = connection.prepare(
                "SELECT turn_id, conversation_id, ordinal, started_at,
                        prompt_bytes, prompt_sha256, title
                 FROM turns
                 ORDER BY started_at DESC, turn_id DESC
                 LIMIT ?1",
            )?;
            let rows = statement.query_map([query_limit], turn_record)?;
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

    pub(crate) fn log_items(&self, turn_id: &str) -> Result<Vec<LogItemRecord>> {
        validate_identity("turn", turn_id)?;
        let connection = self.connection()?;
        log_items_with_connection(&connection, turn_id)
    }

    pub(crate) fn log_item_detail(&self, item_id: &str) -> Result<Option<LogItemDetailRecord>> {
        validate_identity("log item", item_id)?;
        let connection = self.connection()?;
        connection
            .query_row(
                "SELECT item_id, turn_id, ordinal, occurred_at, kind, summary, status,
                        detail_sha256, detail_json
                 FROM log_items WHERE item_id = ?1",
                [item_id],
                |row| {
                    let detail_bytes: Option<Vec<u8>> = row.get(8)?;
                    let detail = decode_optional_json(detail_bytes)?;
                    Ok(LogItemDetailRecord {
                        item: LogItemRecord {
                            item_id: row.get(0)?,
                            turn_id: row.get(1)?,
                            ordinal: sql_u64(row.get::<_, i64>(2)?)?,
                            occurred_at: sql_u64(row.get::<_, i64>(3)?)?,
                            kind: row.get(4)?,
                            summary: row.get(5)?,
                            status: row.get(6)?,
                            detail_sha256: row.get(7)?,
                        },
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

    pub(crate) fn artifacts(&self, turn_id: &str) -> Result<Vec<ArtifactRecord>> {
        validate_identity("turn", turn_id)?;
        let connection = self.connection()?;
        artifacts_with_connection(&connection, turn_id)
    }

    pub(crate) fn turn_bundle_page(
        &self,
        before: Option<&TurnPageCursor>,
        limit: usize,
    ) -> Result<(Vec<TurnBundleRecord>, Option<TurnPageCursor>)> {
        let (turns, next) = self.turn_page(before, limit)?;
        let connection = self.connection()?;
        let mut bundles = Vec::with_capacity(turns.len());
        for turn in turns {
            let log_items = log_items_with_connection(&connection, &turn.turn_id)?;
            let artifacts = artifacts_with_connection(&connection, &turn.turn_id)?;
            bundles.push(TurnBundleRecord {
                turn,
                log_items,
                artifacts,
            });
        }
        Ok((bundles, next))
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
            item_id, turn_id, ordinal, occurred_at, kind, summary, status,
            detail_json, detail_sha256
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            item.item_id,
            item.turn_id,
            sql_i64(item.ordinal)?,
            sql_i64(item.occurred_at)?,
            item.kind,
            item.summary,
            item.status,
            detail_json,
            detail_sha256
        ],
    )?;
    Ok(())
}

fn log_items_with_connection(connection: &Connection, turn_id: &str) -> Result<Vec<LogItemRecord>> {
    let mut statement = connection.prepare(
        "SELECT item_id, turn_id, ordinal, occurred_at, kind, summary, status, detail_sha256
         FROM log_items
         WHERE turn_id = ?1
         ORDER BY ordinal ASC, item_id ASC",
    )?;
    let rows = statement.query_map([turn_id], |row| {
        Ok(LogItemRecord {
            item_id: row.get(0)?,
            turn_id: row.get(1)?,
            ordinal: sql_u64(row.get::<_, i64>(2)?)?,
            occurred_at: sql_u64(row.get::<_, i64>(3)?)?,
            kind: row.get(4)?,
            summary: row.get(5)?,
            status: row.get(6)?,
            detail_sha256: row.get(7)?,
        })
    })?;
    rows.collect::<rusqlite::Result<Vec<_>>>()
        .map_err(Into::into)
}

fn artifacts_with_connection(
    connection: &Connection,
    turn_id: &str,
) -> Result<Vec<ArtifactRecord>> {
    let mut statement = connection.prepare(
        "SELECT artifact_id, turn_id, ordinal, created_at, label, uri, stale, metadata_json
         FROM artifacts
         WHERE turn_id = ?1
         ORDER BY ordinal ASC, artifact_id ASC",
    )?;
    let rows = statement.query_map([turn_id], |row| {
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
    })?;
    rows.collect::<rusqlite::Result<Vec<_>>>()
        .map_err(Into::into)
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
    if existing_version == 1 {
        connection.execute_batch("ALTER TABLE turns ADD COLUMN host_turn_hash TEXT;")?;
    }
    connection.execute_batch(
        "CREATE TABLE IF NOT EXISTS conversations(
            conversation_id TEXT PRIMARY KEY NOT NULL,
            created_at INTEGER NOT NULL,
            source TEXT NOT NULL,
            legacy_source_sha256 TEXT
         );
         CREATE UNIQUE INDEX IF NOT EXISTS idx_conversations_legacy_source
           ON conversations(legacy_source_sha256)
           WHERE legacy_source_sha256 IS NOT NULL;

         CREATE TABLE IF NOT EXISTS turns(
            turn_id TEXT PRIMARY KEY NOT NULL,
            conversation_id TEXT NOT NULL REFERENCES conversations(conversation_id) ON DELETE CASCADE,
            ordinal INTEGER NOT NULL CHECK(ordinal >= 0),
            started_at INTEGER NOT NULL,
            prompt_bytes BLOB,
            prompt_sha256 TEXT,
            host_turn_hash TEXT,
            title TEXT,
            UNIQUE(conversation_id, ordinal),
            CHECK(
              (prompt_bytes IS NULL AND prompt_sha256 IS NULL)
              OR (prompt_bytes IS NOT NULL AND prompt_sha256 IS NOT NULL)
            )
         );
         CREATE INDEX IF NOT EXISTS idx_turns_newest
           ON turns(started_at DESC, turn_id DESC);
         CREATE INDEX IF NOT EXISTS idx_turns_conversation
           ON turns(conversation_id, ordinal DESC);
         CREATE UNIQUE INDEX IF NOT EXISTS idx_turns_host_turn
           ON turns(conversation_id, host_turn_hash)
           WHERE host_turn_hash IS NOT NULL;

         CREATE TABLE IF NOT EXISTS log_items(
            item_id TEXT PRIMARY KEY NOT NULL,
            turn_id TEXT NOT NULL REFERENCES turns(turn_id) ON DELETE CASCADE,
            ordinal INTEGER NOT NULL CHECK(ordinal >= 0),
            occurred_at INTEGER NOT NULL,
            kind TEXT NOT NULL,
            summary TEXT NOT NULL,
            status TEXT,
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
         CREATE INDEX IF NOT EXISTS idx_artifacts_turn
           ON artifacts(turn_id, ordinal ASC);

         CREATE TABLE IF NOT EXISTS repository_handoff(
            singleton INTEGER PRIMARY KEY CHECK(singleton = 1),
            snapshot_json BLOB NOT NULL,
            snapshot_sha256 TEXT NOT NULL,
            updated_at INTEGER NOT NULL
         );",
    )?;
    match existing_version {
        0 => connection.pragma_update(None, "user_version", SCHEMA_VERSION)?,
        1 => connection.pragma_update(None, "user_version", SCHEMA_VERSION)?,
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
                    conversation_id, created_at, source, legacy_source_sha256
                 ) VALUES (?1, ?2, 'legacy_activity', ?3)",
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
                turn_id, conversation_id, ordinal, started_at,
                prompt_bytes, prompt_sha256, host_turn_hash, title
             ) VALUES (?1, ?2, ?3, ?4, NULL, NULL, NULL, ?5)",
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
                item_id, turn_id, ordinal, occurred_at, kind, summary, status,
                detail_json, detail_sha256
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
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
         SET legacy_source_sha256 = ?2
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
        prompt_bytes: row.get(4)?,
        prompt_sha256: row.get(5)?,
        title: row.get(6)?,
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

        let turns = history.latest_turns(20).unwrap();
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
        let (first_page, next) = history.turn_page(None, 2).unwrap();
        assert_eq!(
            first_page
                .iter()
                .map(|turn| turn.turn_id.as_str())
                .collect::<Vec<_>>(),
            vec!["turn-c", "turn-b"]
        );
        let next = next.expect("three turns require a second page");
        let (second_page, exhausted) = history.turn_page(Some(&next), 2).unwrap();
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
                summary: "second",
                status: Some("success"),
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
                summary: "first",
                status: Some("success"),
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
        let artifacts = history.artifacts("turn-1").unwrap();
        assert_eq!(artifacts.len(), 1);
        assert_eq!(artifacts[0].artifact_id, "artifact-1");
        assert_eq!(artifacts[0].uri, "file:///tmp/report.html");
        assert!(artifacts[0].stale);
        assert_eq!(artifacts[0].metadata, Some(json!({"mime":"text/html"})));

        drop(history);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn handoff_is_one_replaceable_repository_singleton() {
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
        assert_eq!(version, 2);
        let host_turn_column: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM pragma_table_info('turns') WHERE name = 'host_turn_hash'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(host_turn_column, 1);
        drop(connection);
        let turns = history.latest_turns(20).unwrap();
        assert_eq!(turns.len(), 1);
        assert_eq!(turns[0].turn_id, "legacy-turn");

        drop(history);
        fs::remove_dir_all(root).unwrap();
    }
}
