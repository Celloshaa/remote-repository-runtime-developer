//! LeaseMap and lease entries: CONTRACT.json.lease / .runnerState, ARCHITECTURE §7.
//!
//! LeaseMap synchronization is a short-lived std mutex around lookup/insert/remove only.
//! It is never held across native execution or across native execution. Per-lease execution state is also a short synchronous registration lock, never an async queue. There is no TTL, renewal, reaper,
//! persistence or recovery: a Runner restart drops every lease by design. Inactivity may quiesce
//! disposable Runtime resources without expiring the lease or changing semantic Turn state.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use tokio_util::sync::CancellationToken;

use crate::core::CoreRuntime;

pub(crate) struct ActiveOperation {
    pub started_at: u64,
    pub cancellation: CancellationToken,
    pub changed: tokio::sync::watch::Sender<u64>,
}

struct ExecutionStateInner {
    foreground: usize,
    repository_transition: bool,
    closing: bool,
    owners: usize,
    last_activity: Instant,
    quiesced: bool,
}

impl Default for ExecutionStateInner {
    fn default() -> Self {
        Self {
            foreground: 0,
            repository_transition: false,
            closing: false,
            owners: 1,
            last_activity: Instant::now(),
            quiesced: false,
        }
    }
}

#[derive(Default)]
pub struct ExecutionState {
    inner: Mutex<ExecutionStateInner>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExecutionConflict {
    LeaseClosed,
    RepositoryTransition,
}

pub struct ForegroundPermit {
    state: Arc<ExecutionState>,
}
pub struct RepositoryTransitionPermit {
    state: Arc<ExecutionState>,
}

impl ExecutionState {
    /// Read-only handoff evidence. Closure still takes the existing transition permit.
    pub fn has_incompatible_operations(&self) -> bool {
        let inner = self.inner();
        inner.foreground != 0 || inner.repository_transition || inner.closing
    }

    fn inner(&self) -> std::sync::MutexGuard<'_, ExecutionStateInner> {
        self.inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
    pub fn enter_foreground(self: &Arc<Self>) -> Result<ForegroundPermit, ExecutionConflict> {
        let mut inner = self.inner();
        if inner.closing {
            return Err(ExecutionConflict::LeaseClosed);
        }
        if inner.repository_transition {
            return Err(ExecutionConflict::RepositoryTransition);
        }
        inner.foreground = inner.foreground.saturating_add(1);
        inner.last_activity = Instant::now();
        inner.quiesced = false;
        Ok(ForegroundPermit {
            state: Arc::clone(self),
        })
    }

    pub(crate) fn idle_deadline(&self, grace: Duration) -> Option<Instant> {
        let inner = self.inner();
        (!inner.quiesced && !inner.closing && inner.foreground == 0 && !inner.repository_transition).then(|| inner.last_activity + grace)
    }

    /// Same transition fence as explicit close; no lease expiry or semantic completion.
    pub(crate) fn begin_idle_quiescence(self: &Arc<Self>, now: Instant, grace: Duration) -> Option<RepositoryTransitionPermit> {
        let mut inner = self.inner();
        if inner.foreground != 0 || inner.repository_transition || inner.closing || inner.quiesced
            || now.saturating_duration_since(inner.last_activity) < grace { return None; }
        inner.repository_transition = true;
        inner.quiesced = true;
        Some(RepositoryTransitionPermit { state: Arc::clone(self) })
    }

    pub fn retain_owner(&self) -> Result<(), ExecutionConflict> {
        let mut inner = self.inner();
        if inner.closing {
            return Err(ExecutionConflict::LeaseClosed);
        }
        if inner.repository_transition {
            return Err(ExecutionConflict::RepositoryTransition);
        }
        inner.owners = inner.owners.saturating_add(1);
        Ok(())
    }
    pub fn begin_repository_transition(
        self: &Arc<Self>,
    ) -> Result<RepositoryTransitionPermit, ExecutionConflict> {
        let mut inner = self.inner();
        if inner.closing {
            return Err(ExecutionConflict::LeaseClosed);
        }
        if inner.repository_transition {
            return Err(ExecutionConflict::RepositoryTransition);
        }
        inner.repository_transition = true;
        Ok(RepositoryTransitionPermit {
            state: Arc::clone(self),
        })
    }
}
impl RepositoryTransitionPermit {
    pub fn foreground_count(&self) -> usize {
        self.state.inner().foreground
    }
    pub fn mark_closing(&self) {
        self.state.inner().closing = true;
    }

    pub fn release_owner(&self) -> bool {
        let mut inner = self.state.inner();
        debug_assert!(
            inner.owners > 0,
            "live lease must retain at least one owner"
        );
        inner.owners = inner.owners.saturating_sub(1);
        inner.owners == 0
    }

    #[cfg(test)]
    pub fn owner_count(&self) -> usize {
        self.state.inner().owners
    }
}
impl Drop for ForegroundPermit {
    fn drop(&mut self) {
        let mut inner = self.state.inner();
        inner.foreground = inner.foreground.saturating_sub(1);
        inner.last_activity = Instant::now();
    }
}
impl Drop for RepositoryTransitionPermit {
    fn drop(&mut self) {
        self.state.inner().repository_transition = false;
    }
}

#[derive(Debug)]
struct RepositoryWorkClaim {
    owner_lease: Option<String>,
    generation: u64,
    active_calls: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum WorkClaimFailure {
    Busy,
    Superseded,
}

pub(crate) struct WorkClaimPermit {
    claims: Arc<Mutex<HashMap<PathBuf, RepositoryWorkClaim>>>,
    repository: PathBuf,
    lease_token: String,
    generation: u64,
}

impl Drop for WorkClaimPermit {
    fn drop(&mut self) {
        let mut claims = self
            .claims
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let Some(claim) = claims.get_mut(&self.repository) else {
            return;
        };
        if claim.owner_lease.as_deref() == Some(self.lease_token.as_str())
            && claim.generation == self.generation
        {
            claim.active_calls = claim.active_calls.saturating_sub(1);
        }
    }
}

/// One `LeaseEntry`. It contains the immutable repository/runtime authority plus its
/// live opaque lease token. Reopening the same live repository resumes this exact entry.
pub struct Lease {
    token: String,
    pub workspace: crate::workspace::Workspace,
    /// Compatibility projection for repository-root consumers. For ephemeral work this is the
    /// durable workspace root, not a Git repository assertion.
    pub canonical_repository: PathBuf,
    /// Repository-only compatibility projection. Ephemeral workspaces keep this empty and are
    /// never registered as fake Projects.
    pub project_name: String,
    pub project_source_identity: String,
    pub project_instructions: String,
    /// Short-lived foreground/transition bookkeeping. Ordinary calls never hold an exclusive
    /// Privacy-safe owner conversation identity derived from host metadata. Raw host/session IDs
    /// are never stored. None is retained only for clients that do not provide a stable host session.
    pub conversation_owner_hash: Option<String>,
    /// lease-wide lock for their execution lifetime.
    pub execution: Arc<ExecutionState>,
    /// Observation only: no execution permit, task store or model-visible tool.
    pub activity: Arc<crate::activity::Session>,
    /// One live semantic conversation owns this repository runtime; child turns stay in Activity.
    pub sessions: Mutex<HashMap<String, Arc<crate::activity::Session>>>,
    /// Explicit current semantic Work Session selected by open_repository(work_title=...).
    /// Omitted work_session calls use this authority rather than timestamp inference.
    pub current_session: Mutex<Option<String>>,

    /// Last repository work-claim generation owned by this lease. Zero persistent state:
    /// it exists only to reject a superseded lease if it later attempts more work.
    work_generation: Mutex<Option<u64>>,
    /// Ephemeral execution handles only. Terminal lifecycle/result authority is Activity.
    /// A Runner restart intentionally drops these handles so persisted running records
    /// become explicit interrupted/unknown operations rather than being replayed.
    operations: Mutex<HashMap<String, Arc<ActiveOperation>>>,
    /// Provider-free native runtime plus its immutable catalog snapshot.
    pub runtime: CoreRuntime,
}

impl Lease {
    pub(crate) fn project_repository(&self) -> &Path {
        self.workspace.project_repository.as_deref().unwrap_or(&self.canonical_repository)
    }

    pub fn new(
        token: String,
        workspace: crate::workspace::Workspace,
        runtime: CoreRuntime,
        conversation_owner_hash: Option<String>,
    ) -> Self {
        Self::new_with_activity(token, workspace, runtime, conversation_owner_hash, None)
    }

    pub(crate) fn new_with_activity(
        token: String,
        workspace: crate::workspace::Workspace,
        runtime: CoreRuntime,
        conversation_owner_hash: Option<String>,
        restored_activity: Option<crate::activity::Session>,
    ) -> Self {
        let canonical_repository = workspace.root.clone();
        let project_name = workspace.project.clone().unwrap_or_default();
        let project_source_identity = workspace.source_identity.clone().unwrap_or_default();
        let project_instructions = workspace.instructions.clone();
        let is_restored = restored_activity.is_some();
        let activity = Arc::new(restored_activity.unwrap_or_else(crate::activity::Session::new));
        let mut sessions = HashMap::new();
        let current_session = if is_restored {
            sessions.insert(activity.id.clone(), Arc::clone(&activity));
            Some(activity.id.clone())
        } else {
            None
        };
        Self {
            token,
            workspace,
            canonical_repository,
            project_name,
            project_source_identity,
            project_instructions,
            execution: Arc::new(ExecutionState::default()),
            conversation_owner_hash,
            activity,
            sessions: Mutex::new(sessions),
            current_session: Mutex::new(current_session),
            work_generation: Mutex::new(None),
            operations: Mutex::new(HashMap::new()),
            runtime,
        }
    }

    pub fn token(&self) -> String {
        self.token.clone()
    }
    pub(crate) fn conversation_matches(&self, incoming: Option<&str>) -> bool {
        matches!(
            (self.conversation_owner_hash.as_deref(), incoming),
            (Some(owner), Some(candidate)) if owner == candidate
        )
    }

    pub(crate) fn conversation_conflicts(&self, incoming: Option<&str>) -> bool {
        matches!(
            (self.conversation_owner_hash.as_deref(), incoming),
            (Some(owner), Some(candidate)) if owner != candidate
        )
    }

    fn operations(&self) -> std::sync::MutexGuard<'_, HashMap<String, Arc<ActiveOperation>>> {
        self.operations
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub(crate) fn register_operation(
        &self,
        operation_ref: String,
        started_at: u64,
    ) -> Arc<ActiveOperation> {
        let (changed, _) = tokio::sync::watch::channel(0_u64);
        let operation = Arc::new(ActiveOperation {
            started_at,
            cancellation: CancellationToken::new(),
            changed,
        });
        self.operations()
            .insert(operation_ref, Arc::clone(&operation));
        operation
    }

    pub(crate) fn active_operation(&self, operation_ref: &str) -> Option<Arc<ActiveOperation>> {
        self.operations().get(operation_ref).cloned()
    }

    pub(crate) fn finish_operation(&self, operation_ref: &str) {
        if let Some(operation) = self.operations().remove(operation_ref) {
            operation.changed.send_replace(1);
        }
    }

    pub(crate) fn cancel_operation(&self, operation_ref: &str) -> bool {
        let Some(operation) = self.active_operation(operation_ref) else {
            return false;
        };
        operation.cancellation.cancel();
        true
    }
}

/// Why an insert was refused; both cases are contract tool errors.
pub enum InsertRefusal {
    RepositoryInUse,
}

pub enum RepositoryInsert {
    Inserted,
    Existing(Arc<Lease>),
    InUse,
}

#[derive(Default)]
pub struct LeaseMap {
    entries: Mutex<HashMap<String, Arc<Lease>>>,
    work_claims: Arc<Mutex<HashMap<PathBuf, RepositoryWorkClaim>>>,
    shrimp_calls: Mutex<HashMap<PathBuf, Arc<tokio::sync::Mutex<()>>>>,
}

impl LeaseMap {
    pub(crate) fn shrimp_guard(&self, project: &Path) -> Arc<tokio::sync::Mutex<()>> {
        self.shrimp_calls.lock().unwrap_or_else(|e| e.into_inner())
            .entry(project.to_path_buf()).or_default().clone()
    }

    pub(crate) fn repository_owner_conflicts(&self, project: &Path, workspace: &str, branch: Option<&str>, owner: Option<&str>) -> Vec<Arc<Lease>> {
        self.entries().values().filter(|entry| {
            let same = entry.workspace.id == workspace
                || (branch.is_some() && entry.project_repository() == project && entry.workspace.branch.as_deref() == branch);
            same && (branch.is_some() || entry.workspace.branch.is_some())
                && !(entry.conversation_matches(owner) && entry.workspace.branch.as_deref() == branch)
        }).cloned().collect()
    }

    fn entries(&self) -> std::sync::MutexGuard<'_, HashMap<String, Arc<Lease>>> {
        self.entries
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn work_claims(&self) -> std::sync::MutexGuard<'_, HashMap<PathBuf, RepositoryWorkClaim>> {
        self.work_claims
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub(crate) fn enter_repository_work(
        &self,
        lease: &Arc<Lease>,
    ) -> Result<WorkClaimPermit, WorkClaimFailure> {
        let token = lease.token();
        let repository = lease.canonical_repository.clone();
        let previous_generation = *lease
            .work_generation
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut claims = self.work_claims();
        let claim = claims
            .entry(repository.clone())
            .or_insert(RepositoryWorkClaim {
                owner_lease: None,
                generation: 0,
                active_calls: 0,
            });

        if claim.owner_lease.as_deref() == Some(token.as_str()) {
            claim.active_calls = claim.active_calls.saturating_add(1);
            return Ok(WorkClaimPermit {
                claims: Arc::clone(&self.work_claims),
                repository,
                lease_token: token,
                generation: claim.generation,
            });
        }

        if previous_generation.is_some_and(|generation| generation < claim.generation) {
            return Err(WorkClaimFailure::Superseded);
        }
        if claim.active_calls != 0 {
            return Err(WorkClaimFailure::Busy);
        }

        claim.generation = claim.generation.saturating_add(1).max(1);
        claim.owner_lease = Some(token.clone());
        claim.active_calls = 1;
        *lease
            .work_generation
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(claim.generation);

        Ok(WorkClaimPermit {
            claims: Arc::clone(&self.work_claims),
            repository,
            lease_token: token,
            generation: claim.generation,
        })
    }

    pub(crate) fn repository_has_active_work(&self, path: &Path) -> bool {
        self.work_claims()
            .get(path)
            .is_some_and(|claim| claim.active_calls != 0)
    }

    pub(crate) fn lease_owns_repository_work(&self, lease: &Lease) -> bool {
        self.work_claims()
            .get(&lease.canonical_repository)
            .and_then(|claim| claim.owner_lease.as_deref())
            == Some(lease.token.as_str())
    }

    /// Re-checks exclusive canonical-path ownership and inserts one entry. Called only for a freshly built lease; the map itself atomically re-checks canonical repository ownership.
    pub fn insert_exclusive(&self, lease: Arc<Lease>) -> Result<(), InsertRefusal> {
        let mut entries = self.entries();
        if entries
            .values()
            .any(|entry| entry.workspace.id == lease.workspace.id)
        {
            return Err(InsertRefusal::RepositoryInUse);
        }
        let token = lease.token();
        entries.insert(token, lease);
        Ok(())
    }

    pub fn get(&self, token: &str) -> Option<Arc<Lease>> {
        self.entries().get(token).cloned()
    }

    pub fn get_by_repository(&self, path: &Path) -> Option<Arc<Lease>> {
        self.entries()
            .values()
            .find(|entry| entry.canonical_repository == path)
            .cloned()
    }

    pub fn get_by_repository_for_conversation(
        &self,
        path: &Path,
        conversation_owner_hash: Option<&str>,
    ) -> Option<Arc<Lease>> {
        self.entries()
            .values()
            .find(|entry| {
                entry.canonical_repository == path
                    && entry.conversation_matches(conversation_owner_hash)
            })
            .cloned()
    }

    pub fn leases_by_repository(&self, path: &Path) -> Vec<Arc<Lease>> {
        self.entries()
            .values()
            .filter(|entry| entry.canonical_repository == path)
            .cloned()
            .collect()
    }

    pub fn insert_repository(&self, lease: Arc<Lease>) -> RepositoryInsert {
        let mut entries = self.entries();
        if entries.values().any(|entry| {
            let same = entry.workspace.id == lease.workspace.id
                || (lease.workspace.branch.is_some() && entry.project_repository() == lease.project_repository()
                    && entry.workspace.branch == lease.workspace.branch);
            same && (entry.workspace.branch.is_some() || lease.workspace.branch.is_some())
                && !(entry.conversation_matches(lease.conversation_owner_hash.as_deref()) && entry.workspace.branch == lease.workspace.branch)
        }) {
            return RepositoryInsert::InUse;
        }
        if let Some(existing) = entries
            .values()
            .find(|entry| {
                entry.workspace.id == lease.workspace.id
                    && entry.conversation_matches(lease.conversation_owner_hash.as_deref())
            })
            .cloned()
        {
            return RepositoryInsert::Existing(existing);
        }
        let token = lease.token();
        entries.insert(token, lease);
        RepositoryInsert::Inserted
    }

    pub fn get_by_workspace(&self, workspace_id: &str) -> Option<Arc<Lease>> {
        self.entries()
            .values()
            .find(|entry| entry.workspace.id == workspace_id)
            .cloned()
    }

    pub fn holds_workspace(&self, workspace_id: &str) -> bool {
        self.entries()
            .values()
            .any(|entry| entry.workspace.id == workspace_id)
    }

    pub fn contains_lease(&self, lease: &Arc<Lease>) -> bool {
        self.entries()
            .values()
            .any(|entry| Arc::ptr_eq(entry, lease))
    }

    pub fn notify_activity(&self) {
        for lease in self.entries().values() {
            lease.activity.changed.notify_waiters();
        }
    }

    #[cfg(windows)]
    pub fn len(&self) -> usize {
        self.entries().len()
    }

    pub fn single_repository(&self) -> Option<PathBuf> {
        let entries = self.entries();
        let mut repositories = entries
            .values()
            .map(|entry| entry.canonical_repository.clone());
        let first = repositories.next()?;
        repositories
            .all(|repository| repository == first)
            .then_some(first)
    }

    pub fn repositories(&self) -> Vec<PathBuf> {
        let mut repositories = Vec::new();
        for repository in self
            .entries()
            .values()
            .map(|entry| entry.canonical_repository.clone())
        {
            if !repositories.contains(&repository) {
                repositories.push(repository);
            }
        }
        repositories
    }

    /// Owner/read-only projections may inspect the currently live repository leases.
    /// The returned Arcs are snapshots of map membership; callers must not infer
    /// execution state from membership alone.
    pub fn live_leases(&self) -> Vec<Arc<Lease>> {
        self.entries().values().cloned().collect()
    }

    pub fn remove(&self, token: &str) -> Option<Arc<Lease>> {
        let removed = self.entries().remove(token)?;
        let repository = removed.canonical_repository.clone();
        let any_repository_lease = self
            .entries()
            .values()
            .any(|entry| entry.canonical_repository == repository);
        if !any_repository_lease {
            self.work_claims().remove(&repository);
        }
        Some(removed)
    }

    /// True when some live lease owns this canonical path; `manage_projects` mutations
    /// that would remove or reassign such a path are rejected.
    pub fn holds_repository(&self, path: &Path) -> bool {
        self.entries()
            .values()
            .any(|entry| entry.canonical_repository == path)
    }

    /// True when some live lease was opened from this Project.
    pub fn holds_project(&self, project: &str) -> bool {
        self.entries()
            .values()
            .any(|entry| entry.project_source_identity == project)
    }
}

/// `CONTRACT.json.lease.grammar`: `<windows-user>:<uuid-v4>`.
/// The Runner mints the token, stores it verbatim and never strips or rewrites it.
pub fn mint(owner: &str) -> String {
    format!("{owner}:{}", uuid::Uuid::new_v4())
}

pub fn is_owner(value: &str) -> bool {
    let bytes = value.as_bytes();
    if bytes.is_empty() || bytes.len() > 64 {
        return false;
    }
    let alphanumeric = |byte: u8| byte.is_ascii_alphanumeric();
    if !alphanumeric(bytes[0]) || !alphanumeric(bytes[bytes.len() - 1]) {
        return false;
    }
    bytes[1..bytes.len().saturating_sub(1)]
        .iter()
        .all(|&byte| alphanumeric(byte) || matches!(byte, b'.' | b'_' | b'-'))
}

/// `CONTRACT.json.slug` grammar: lowercase alphanumeric endpoints with optional internal hyphens, matched without a regex dependency.
pub fn is_slug(value: &str) -> bool {
    let bytes = value.as_bytes();
    if bytes.is_empty() {
        return false;
    }
    let alphanumeric = |byte: u8| byte.is_ascii_lowercase() || byte.is_ascii_digit();
    if !alphanumeric(bytes[0]) || !alphanumeric(bytes[bytes.len() - 1]) {
        return false;
    }
    bytes[1..bytes.len().saturating_sub(1)]
        .iter()
        .all(|&byte| alphanumeric(byte) || byte == b'-')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lease_token_is_owned_by_windows_user_not_runner_slug() {
        let token = mint("arsha");
        let uuid = token
            .strip_prefix("arsha:")
            .expect("lease must begin with the persisted Windows user");
        let parsed = uuid::Uuid::parse_str(uuid).expect("lease suffix must remain a UUID");
        assert_eq!(parsed.get_version_num(), 4);
        assert!(!token.starts_with("d8"));
        assert!(is_owner("arsha"));
        assert!(is_owner("Arsha.Admin"));
        assert!(!is_owner("arsha:runner"));
        assert!(!is_owner(""));
    }
    #[test]
    fn execution_state_allows_overlap_and_only_blocks_real_conflicts() {
        let state = Arc::new(ExecutionState::default());
        let first = state.enter_foreground().unwrap();
        let second = state.enter_foreground().unwrap();
        let third = state.enter_foreground().unwrap();
        drop(third);
        drop(first);
        drop(second);
        let closing = state.begin_repository_transition().unwrap();
        assert_eq!(closing.foreground_count(), 0);
        closing.mark_closing();
        drop(closing);
        assert!(matches!(
            state.enter_foreground(),
            Err(ExecutionConflict::LeaseClosed)
        ));
    }

    #[test]
    fn repository_owners_release_without_closing_shared_runtime() {
        let state = Arc::new(ExecutionState::default());
        state.retain_owner().unwrap();

        let first_close = state.begin_repository_transition().unwrap();
        assert_eq!(first_close.owner_count(), 2);
        assert!(!first_close.release_owner());
        drop(first_close);

        state.enter_foreground().unwrap();

        let final_close = state.begin_repository_transition().unwrap();
        assert_eq!(final_close.owner_count(), 1);
        assert!(final_close.release_owner());
        final_close.mark_closing();
        drop(final_close);

        assert!(matches!(
            state.retain_owner(),
            Err(ExecutionConflict::LeaseClosed)
        ));
    }
}
