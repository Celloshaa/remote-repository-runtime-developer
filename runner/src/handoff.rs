//! Bounded repository-local semantic handoff projection.
//!
//! Activity HandoffRecord is the append-only semantic authority. Shrimp remains task authority,
//! Runner Memory remains stable Runner knowledge, and managed execution remains execution authority.
//! This module only renders one bounded current-state Markdown projection per Work Session.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, bail};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::activity::{JournalKind, Session};

const DIRECTORY: &str = ".handoff";
const MAX_BYTES: usize = 32 * 1024;
const TITLE: &str = "# Developer Work-Session Handoff";
const EMPTY: &str = "(none)";
static WRITE_LOCK: OnceLock<Mutex<()>> = OnceLock::new();

#[derive(Clone, Debug, PartialEq, Eq)]
struct Document {
    session_id: String,
    updated_at: u64,
    objective: Option<String>,
    current_decisions: Option<String>,
    current_findings: Option<String>,
    current_finding_id: Option<String>,
    verified_state: Option<String>,
    blockers: Option<String>,
    changed_areas: Option<String>,
    next_safe_action: Option<String>,
    do_not_repeat: Option<String>,
    references: Vec<String>,
}

impl Document {
    fn new(session: &Session) -> Self {
        Self {
            session_id: session.id.clone(),
            updated_at: 0,
            objective: session
                .current_objective()
                .and_then(|value| safe_text(&value))
                .or_else(|| session.title.as_deref().and_then(safe_text)),
            current_decisions: None,
            current_findings: None,
            current_finding_id: None,
            verified_state: None,
            blockers: None,
            changed_areas: None,
            next_safe_action: None,
            do_not_repeat: None,
            references: references(session),
        }
    }

    fn refresh_session_context(&mut self, session: &Session) {
        self.objective = session
            .current_objective()
            .and_then(|value| safe_text(&value))
            .or_else(|| session.title.as_deref().and_then(safe_text));
        self.references = references(session);
    }

    fn apply(
        &mut self,
        handoff_id: &str,
        kind: JournalKind,
        finding_state: Option<crate::activity::FindingState>,
        supersedes_handoff_id: Option<&str>,
        text: String,
    ) {
        match kind {
            JournalKind::Continuation => {}
            JournalKind::Finding => match finding_state.unwrap_or_default() {
                crate::activity::FindingState::Active => {
                    self.current_findings = Some(text);
                    self.current_finding_id = Some(handoff_id.to_owned());
                }
                crate::activity::FindingState::Superseded
                | crate::activity::FindingState::Resolved => {
                    if self.current_finding_id.as_deref() == supersedes_handoff_id {
                        self.current_findings = None;
                        self.current_finding_id = None;
                    }
                }
            },
            JournalKind::Decision => self.current_decisions = Some(text),
            JournalKind::Milestone => self.changed_areas = Some(text),
            JournalKind::Verification => self.verified_state = Some(text),
            JournalKind::Blocker => self.blockers = Some(text),
            JournalKind::Handoff => self.next_safe_action = Some(text),
        }
    }

    fn render(&self) -> String {
        let mut output = String::new();
        output.push_str(TITLE);
        output.push('\n');
        output.push_str(&format!("Session-ID: {}\n", self.session_id));
        output.push_str(&format!("Updated-At: {}\n", self.updated_at));
        if let Some(finding_id) = self.current_finding_id.as_deref() {
            output.push_str(&format!("Current-Finding-ID: {finding_id}\n"));
        }
        output.push('\n');
        section(&mut output, "Objective", self.objective.as_deref());
        section(
            &mut output,
            "Current Decisions",
            self.current_decisions.as_deref(),
        );
        section(
            &mut output,
            "Current Findings",
            self.current_findings.as_deref(),
        );
        section(
            &mut output,
            "Verified State",
            self.verified_state.as_deref(),
        );
        section(&mut output, "Blockers", self.blockers.as_deref());
        section(&mut output, "Changed Areas", self.changed_areas.as_deref());
        section(
            &mut output,
            "Next Safe Action",
            self.next_safe_action.as_deref(),
        );
        section(&mut output, "Do Not Repeat", self.do_not_repeat.as_deref());
        output.push_str("## References\n");
        if self.references.is_empty() {
            output.push_str(EMPTY);
            output.push('\n');
        } else {
            for reference in &self.references {
                output.push_str(reference);
                output.push('\n');
            }
        }
        output
    }

    fn bounded_markdown(&self) -> Result<String> {
        let mut compact = self.clone();
        for drop in [
            DropField::CurrentFindings,
            DropField::Objective,
            DropField::ChangedAreas,
        ] {
            let rendered = compact.render();
            if rendered.len() <= MAX_BYTES {
                return Ok(rendered);
            }
            drop.clear(&mut compact);
        }
        let rendered = compact.render();
        if rendered.len() > MAX_BYTES {
            bail!("handoff protected current state exceeds the 32 KiB bound");
        }
        Ok(rendered)
    }

    fn parse(value: &str) -> Result<Self> {
        if value.len() > MAX_BYTES {
            bail!("handoff file exceeds the 32 KiB bound");
        }
        if value.lines().next() != Some(TITLE) {
            bail!("handoff file header is invalid");
        }
        let session_id = metadata(value, "Session-ID:")
            .context("handoff file has no session identity")?
            .to_owned();
        validate_id(&session_id)?;
        let updated_at = metadata(value, "Updated-At:")
            .context("handoff file has no update timestamp")?
            .parse::<u64>()
            .context("handoff update timestamp is invalid")?;
        Ok(Self {
            session_id,
            updated_at,
            objective: parsed_section(value, "Objective"),
            current_decisions: parsed_section(value, "Current Decisions"),
            current_findings: parsed_section(value, "Current Findings"),
            current_finding_id: metadata(value, "Current-Finding-ID:")
                .map(str::to_owned)
                .filter(|id| validate_id(id).is_ok()),
            verified_state: parsed_section(value, "Verified State"),
            blockers: parsed_section(value, "Blockers"),
            changed_areas: parsed_section(value, "Changed Areas"),
            next_safe_action: parsed_section(value, "Next Safe Action"),
            do_not_repeat: parsed_section(value, "Do Not Repeat"),
            references: parsed_references(value),
        })
    }
}

#[derive(Clone, Copy)]
enum DropField {
    CurrentFindings,
    Objective,
    ChangedAreas,
}

impl DropField {
    fn clear(self, document: &mut Document) {
        match self {
            Self::CurrentFindings => document.current_findings = None,
            Self::Objective => document.objective = None,
            Self::ChangedAreas => document.changed_areas = None,
        }
    }
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

fn validate_id(id: &str) -> Result<()> {
    let parsed = Uuid::parse_str(id).context("handoff session identity is invalid")?;
    if parsed.to_string() != id {
        bail!("handoff session identity is not canonical");
    }
    Ok(())
}

fn safe_text(text: &str) -> Option<String> {
    crate::activity::safe_checkpoint(text).map(|text| {
        text.split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .trim()
            .to_owned()
    })
}

fn section(output: &mut String, name: &str, value: Option<&str>) {
    output.push_str("## ");
    output.push_str(name);
    output.push('\n');
    output.push_str(value.unwrap_or(EMPTY));
    output.push('\n');
    output.push('\n');
}

fn metadata<'a>(value: &'a str, key: &str) -> Option<&'a str> {
    value
        .lines()
        .find_map(|line| line.strip_prefix(key).map(str::trim))
}

fn parsed_section(value: &str, name: &str) -> Option<String> {
    let marker = format!("## {name}\n");
    let start = value.find(&marker)? + marker.len();
    let rest = &value[start..];
    let end = rest.find("\n## ").unwrap_or(rest.len());
    let text = rest[..end].trim();
    if text.is_empty() || text == EMPTY {
        None
    } else {
        safe_text(text)
    }
}

fn parsed_references(value: &str) -> Vec<String> {
    let marker = "## References\n";
    let Some(start) = value.find(marker).map(|index| index + marker.len()) else {
        return Vec::new();
    };
    value[start..]
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && *line != EMPTY)
        .filter(|line| valid_reference(line))
        .map(str::to_owned)
        .collect()
}

fn valid_reference(reference: &str) -> bool {
    let Some((kind, id)) = reference.split_once(':') else {
        return false;
    };
    matches!(kind, "work_session" | "turn" | "task")
        && Uuid::parse_str(id)
            .map(|parsed| parsed.to_string() == id)
            .unwrap_or(false)
}

fn references(session: &Session) -> Vec<String> {
    let mut references = vec![format!("work_session:{}", session.id)];
    if let Some(turn) = session.current_turn_id() {
        references.push(format!("turn:{turn}"));
    }
    if let Some(task) = session.current_task_id() {
        references.push(format!("task:{task}"));
    }
    references
}

fn directory(repository: &Path) -> PathBuf {
    repository.join(DIRECTORY)
}

fn file(repository: &Path, session_id: &str) -> Result<PathBuf> {
    validate_id(session_id)?;
    Ok(directory(repository).join(format!("{session_id}.md")))
}

fn ensure_directory(repository: &Path) -> Result<PathBuf> {
    let path = directory(repository);
    match fs::symlink_metadata(&path) {
        Ok(metadata) if metadata.file_type().is_symlink() || !metadata.is_dir() => {
            bail!("handoff path must be a real directory");
        }
        Ok(_) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => fs::create_dir(&path)?,
        Err(error) => return Err(error.into()),
    }
    Ok(path)
}

fn git_directory(repository: &Path) -> Result<Option<PathBuf>> {
    for ancestor in repository.ancestors() {
        let marker = ancestor.join(".git");
        let metadata = match fs::symlink_metadata(&marker) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => return Err(error.into()),
        };
        if metadata.is_dir() {
            return Ok(Some(marker));
        }
        if !metadata.is_file() {
            continue;
        }
        let value = fs::read_to_string(&marker)?;
        let Some(raw) = value.trim().strip_prefix("gitdir:") else {
            continue;
        };
        let raw = raw.trim();
        let git_dir = {
            let candidate = PathBuf::from(raw);
            if candidate.is_absolute() {
                candidate
            } else {
                ancestor.join(candidate)
            }
        };
        let common = git_dir.join("commondir");
        if common.is_file() {
            let raw = fs::read_to_string(common)?;
            let candidate = PathBuf::from(raw.trim());
            return Ok(Some(if candidate.is_absolute() {
                candidate
            } else {
                git_dir.join(candidate)
            }));
        }
        return Ok(Some(git_dir));
    }
    Ok(None)
}

fn ensure_local_exclude(repository: &Path) -> Result<()> {
    let Some(git_dir) = git_directory(repository)? else {
        return Ok(());
    };
    let info = git_dir.join("info");
    match fs::symlink_metadata(&info) {
        Ok(metadata) if metadata.file_type().is_symlink() || !metadata.is_dir() => {
            bail!("Git info path must be a real directory");
        }
        Ok(_) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => fs::create_dir_all(&info)?,
        Err(error) => return Err(error.into()),
    }
    let exclude = info.join("exclude");
    if let Ok(metadata) = fs::symlink_metadata(&exclude)
        && (metadata.file_type().is_symlink() || !metadata.is_file())
    {
        bail!("Git exclude path must be a real file");
    }
    let current = match fs::read_to_string(&exclude) {
        Ok(value) => value,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(error) => return Err(error.into()),
    };
    if current.lines().any(|line| line.trim() == ".handoff/") {
        return Ok(());
    }
    let mut updated = current;
    if !updated.is_empty() && !updated.ends_with('\n') {
        updated.push('\n');
    }
    updated.push_str(".handoff/\n");
    fs::write(exclude, updated)?;
    Ok(())
}

fn read_document(path: &Path) -> Result<Option<Document>> {
    if !path.exists() {
        return Ok(None);
    }
    let metadata = fs::symlink_metadata(path)?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        bail!("handoff entry must be a real file");
    }
    let value = fs::read_to_string(path)?;
    Document::parse(&value).map(Some)
}

pub(crate) fn record(
    repository: &Path,
    session: &Session,
    handoff_id: &str,
    kind: JournalKind,
    finding_state: Option<crate::activity::FindingState>,
    supersedes_handoff_id: Option<&str>,
    text: &str,
) -> Result<bool> {
    validate_id(handoff_id)?;
    validate_id(&session.id)?;
    let text = safe_text(text).context("handoff text is not owner-safe semantic prose")?;
    let lock = WRITE_LOCK.get_or_init(|| Mutex::new(()));
    let _guard = lock.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    ensure_directory(repository)?;
    ensure_local_exclude(repository)?;
    let path = file(repository, &session.id)?;
    let mut document = read_document(&path)?.unwrap_or_else(|| Document::new(session));
    if document.session_id != session.id {
        bail!("handoff file does not match its Work Session identity");
    }
    let before = document.clone();
    document.refresh_session_context(session);
    document.apply(handoff_id, kind, finding_state, supersedes_handoff_id, text);
    if document == before {
        return Ok(false);
    }
    document.updated_at = now();
    let rendered = document.bounded_markdown()?;
    fs::write(path, rendered)?;
    Ok(true)
}

fn read_session(repository: &Path, session_id: &str) -> Result<Option<(Document, String)>> {
    let path = file(repository, session_id)?;
    let Some(document) = read_document(&path)? else {
        return Ok(None);
    };
    let content = document.bounded_markdown()?;
    Ok(Some((document, content)))
}

pub(crate) fn read(repository: &Path, session_id: &str) -> Result<Option<Value>> {
    let Some((document, content)) = read_session(repository, session_id)? else {
        return Ok(None);
    };
    Ok(Some(json!({
        "session_id": document.session_id,
        "content": content,
        "bytes": content.len()
    })))
}

pub(crate) fn bootstrap(
    repository: &Path,
    current_session_id: &str,
    excluded_live_session_ids: &[String],
) -> Result<Option<Value>> {
    validate_id(current_session_id)?;
    let is_eligible_predecessor = |candidate: &Document| {
        candidate.session_id != current_session_id
            && !excluded_live_session_ids
                .iter()
                .any(|session_id| session_id == &candidate.session_id)
    };
    if let Some((document, content)) = read_session(repository, current_session_id)? {
        let older_available = valid_documents(repository)?
            .into_iter()
            .filter(is_eligible_predecessor)
            .count();
        return Ok(Some(json!({
            "source":"current",
            "session_id":document.session_id,
            "content":content,
            "bytes":content.len(),
            "older_available":older_available
        })));
    }

    let mut documents = valid_documents(repository)?;
    documents.retain(is_eligible_predecessor);
    documents.sort_by(|left, right| {
        left.updated_at
            .cmp(&right.updated_at)
            .then_with(|| left.session_id.cmp(&right.session_id))
    });
    let Some(document) = documents.pop() else {
        return Ok(None);
    };
    let content = document.bounded_markdown()?;
    Ok(Some(json!({
        "source":"predecessor",
        "session_id":document.session_id,
        "content":content,
        "bytes":content.len(),
        "older_available":documents.len()
    })))
}

fn valid_documents(repository: &Path) -> Result<Vec<Document>> {
    let path = directory(repository);
    if !path.exists() {
        return Ok(Vec::new());
    }
    let metadata = fs::symlink_metadata(&path)?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        bail!("handoff path must be a real directory");
    }
    let mut documents = Vec::new();
    for entry in fs::read_dir(path)? {
        let entry = entry?;
        let path = entry.path();
        if path.extension().and_then(|value| value.to_str()) != Some("md") {
            continue;
        }
        let Some(stem) = path.file_stem().and_then(|value| value.to_str()) else {
            continue;
        };
        if validate_id(stem).is_err() {
            continue;
        }
        let Ok(Some(document)) = read_document(&path) else {
            continue;
        };
        if document.session_id == stem {
            documents.push(document);
        }
    }
    Ok(documents)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str) -> PathBuf {
        let path =
            std::env::temp_dir().join(format!("developer-handoff-{name}-{}", Uuid::new_v4()));
        fs::create_dir(&path).unwrap();
        path
    }

    fn record_simple(
        repository: &Path,
        session: &Session,
        kind: JournalKind,
        text: &str,
    ) -> Result<bool> {
        record(
            repository,
            session,
            &Uuid::new_v4().to_string(),
            kind,
            None,
            None,
            text,
        )
    }

    #[test]
    fn semantic_updates_rewrite_one_bounded_file_and_git_exclude() {
        let repository = fixture("rewrite");
        fs::create_dir_all(repository.join(".git/info")).unwrap();
        let session = Session::titled("P4 continuity".into());

        assert!(
            record_simple(
                &repository,
                &session,
                JournalKind::Finding,
                "Current finding"
            )
            .unwrap()
        );
        assert!(
            record_simple(
                &repository,
                &session,
                JournalKind::Decision,
                "Current decision"
            )
            .unwrap()
        );
        assert!(
            !record_simple(
                &repository,
                &session,
                JournalKind::Decision,
                "Current decision"
            )
            .unwrap()
        );
        assert!(
            record_simple(
                &repository,
                &session,
                JournalKind::Verification,
                "Focused verification passed"
            )
            .unwrap()
        );
        assert!(
            record_simple(
                &repository,
                &session,
                JournalKind::Handoff,
                "Continue with the next safe phase"
            )
            .unwrap()
        );

        let entries = fs::read_dir(repository.join(DIRECTORY))
            .unwrap()
            .filter_map(Result::ok)
            .collect::<Vec<_>>();
        assert_eq!(entries.len(), 1);
        let content = fs::read_to_string(entries[0].path()).unwrap();
        assert!(content.len() <= MAX_BYTES);
        assert!(content.contains("## Current Decisions\nCurrent decision"));
        assert!(content.contains("## Current Findings\nCurrent finding"));
        assert!(content.contains("## Verified State\nFocused verification passed"));
        assert!(content.contains("## Next Safe Action\nContinue with the next safe phase"));
        assert!(content.contains(&format!("work_session:{}", session.id)));
        assert!(
            fs::read_to_string(repository.join(".git/info/exclude"))
                .unwrap()
                .lines()
                .any(|line| line == ".handoff/")
        );
        fs::remove_dir_all(repository).unwrap();
    }

    #[test]
    fn bootstrap_prefers_current_then_latest_predecessor_and_stays_repo_scoped() {
        let repository = fixture("bootstrap");
        let other = fixture("other");
        let current = Session::new();
        let older = Session::new();
        let latest = Session::new();

        for (session, updated_at, finding) in [
            (&older, 10, "older"),
            (&latest, 20, "latest"),
            (&current, 30, "current"),
        ] {
            ensure_directory(&repository).unwrap();
            let mut document = Document::new(session);
            document.updated_at = updated_at;
            document.current_findings = Some(finding.into());
            fs::write(
                file(&repository, &session.id).unwrap(),
                document.bounded_markdown().unwrap(),
            )
            .unwrap();
        }

        let value = bootstrap(&repository, &current.id, &[]).unwrap().unwrap();
        assert_eq!(value["source"], "current");
        assert_eq!(value["session_id"], current.id);

        fs::remove_file(file(&repository, &current.id).unwrap()).unwrap();
        let value = bootstrap(&repository, &current.id, &[]).unwrap().unwrap();
        assert_eq!(value["source"], "predecessor");
        assert_eq!(value["session_id"], latest.id);
        assert_eq!(value["older_available"], 1);
        assert!(bootstrap(&other, &current.id, &[]).unwrap().is_none());

        let older_value = read(&repository, &older.id)
            .unwrap()
            .expect("older handoff remains lazily readable");
        assert_eq!(older_value["session_id"], older.id);
        assert!(older_value["content"].as_str().unwrap().contains("older"));

        fs::remove_dir_all(repository).unwrap();
        fs::remove_dir_all(other).unwrap();
    }

    #[test]
    fn bootstrap_excludes_other_live_session_handoffs_from_predecessor_selection() {
        let repository = fixture("concurrent-bootstrap");
        let current = Session::new();
        let historical = Session::new();
        let concurrent = Session::new();

        ensure_directory(&repository).unwrap();
        for (session, updated_at, finding) in [
            (&historical, 10, "historical-safe"),
            (&concurrent, 20, "concurrent-private"),
        ] {
            let mut document = Document::new(session);
            document.updated_at = updated_at;
            document.current_findings = Some(finding.into());
            fs::write(
                file(&repository, &session.id).unwrap(),
                document.bounded_markdown().unwrap(),
            )
            .unwrap();
        }

        let value = bootstrap(
            &repository,
            &current.id,
            std::slice::from_ref(&concurrent.id),
        )
        .unwrap()
        .unwrap();
        assert_eq!(value["source"], "predecessor");
        assert_eq!(value["session_id"], historical.id);
        let content = value["content"].as_str().unwrap();
        assert!(content.contains("historical-safe"));
        assert!(!content.contains("concurrent-private"));

        fs::remove_dir_all(repository).unwrap();
    }

    #[test]
    fn compaction_drops_low_value_narrative_but_preserves_protected_state() {
        let session = Session::new();
        let mut document = Document::new(&session);
        document.current_findings = Some("x".repeat(MAX_BYTES));
        document.objective = Some("y".repeat(MAX_BYTES));
        document.changed_areas = Some("z".repeat(MAX_BYTES));
        document.current_decisions = Some("keep decision".into());
        document.verified_state = Some("keep verification".into());
        document.blockers = Some("keep blocker".into());
        document.next_safe_action = Some("keep next".into());
        document.do_not_repeat = Some("keep do-not-repeat".into());

        let content = document.bounded_markdown().unwrap();
        assert!(content.len() <= MAX_BYTES);
        for required in [
            "keep decision",
            "keep verification",
            "keep blocker",
            "keep next",
            "keep do-not-repeat",
        ] {
            assert!(content.contains(required));
        }
        assert!(!content.contains(&"x".repeat(1024)));
        assert!(!content.contains(&"y".repeat(1024)));
        assert!(!content.contains(&"z".repeat(1024)));
    }

    #[test]
    fn unsafe_semantic_text_never_reaches_handoff() {
        let repository = fixture("unsafe");
        let session = Session::new();
        assert!(
            record_simple(
                &repository,
                &session,
                JournalKind::Finding,
                "Authorization: owner-secret"
            )
            .is_err()
        );
        assert!(!directory(&repository).exists());
        fs::remove_dir_all(repository).unwrap();
    }
}
