// Owner-only observability presentation. Raw/redacted payload bytes remain in Activity
// and are fetched only on explicit diagnostic disclosure; managed job output remains host_job-owned.
export type ActivityStatus = 'running' | 'success' | 'failed' | 'cancelled' | 'unknown';
export type ActivityJournalKind =
  | 'finding'
  | 'decision'
  | 'milestone'
  | 'verification'
  | 'blocker'
  | 'handoff';

export const journalKindLabel: Record<ActivityJournalKind, string> = {
  finding: 'Finding',
  decision: 'Decision',
  milestone: 'Milestone',
  verification: 'Verification',
  blocker: 'Blocker',
  handoff: 'Handoff',
};
export type ActivityConnection =
  | 'loading'
  | 'live'
  | 'history'
  | 'reconnecting'
  | 'origin-unavailable'
  | 'unauthorized'
  | 'data-incompatible';

export interface ActivityClientContext {
  client?: { name?: string; version?: string } | null;
  protocol_version?: string | null;
  client_capabilities?: unknown;
  host_session_hash?: string | null;
  traceparent?: string | null;
}

export interface ActivitySessionContext {
  project?: string;
  repository?: string;
  execution_environment?: unknown;
  execution_label?: string;
  client?: ActivityClientContext | null;
}

export interface ActivitySpan {
  span_id: string;
  session_id: string;
  turn_id?: string | null;
  trace_id: string;
  parent_span_id: string | null;
  request_id?: unknown;
  sequence: number;
  repository: string;
  runner: string;
  lease: string;
  task_id: string | null;
  tool: string;
  action: string | null;
  summary: string;
  started_at: number;
  ended_at: number | null;
  status: ActivityStatus;
  detail: string | null;
  plan_progress?: PlanProgress;
}

export interface ActivityCheckpoint {
  checkpoint_id: string;
  session_id: string;
  turn_id?: string | null;
  sequence: number;
  repository: string;
  runner: string;
  lease: string;
  task_id: string | null;
  kind?: ActivityJournalKind;
  text: string;
  continuation_of?: string | null;
  created_at: number;
  covers_through?: number | null;
  source_revisions?: {
    plan?: string | null;
    activity_sequence?: number | null;
    [key: string]: unknown;
  } | null;
}

export interface ActivityTransportPayload {
  wire_sha256: string;
  wire_bytes: number;
  sha256: string | null;
  bytes: number;
  representation: string;
  job_id?: string | null;
}

export type ActivityTransportPhase =
  | 'edge_received'
  | 'edge_forwarded'
  | 'runner_received'
  | 'runner_dispatch'
  | 'provider_running'
  | 'provider_completed'
  | 'provider_failed'
  | 'cancelled'
  | 'response_serialized'
  | 'response_unconfirmed'
  | 'edge_returned';

export interface ActivityTransportBoundary {
  event_id: string;
  correlation_id: string;
  request_id: unknown;
  phase: ActivityTransportPhase;
  observed_at: number;
  provider: string | null;
  payload: ActivityTransportPayload | null;
  reported_sha256?: string | null;
  reported_bytes?: number | null;
  http_status?: number | null;
}

export interface ActivityOperation {
  operation_ref: string;
  session_id: string;
  turn_id?: string | null;
  tool: string;
  started_at: number;
  updated_at: number;
  status: string;
  result?: ActivityTransportPayload | null;
}

export interface PlanProgress {
  document: string;
  exists: boolean;
  total: number;
  completed: number;
  active: number;
  remaining: number;
  blocked: number;
  percent: number | null;
  task?: { id: string; name: string; status: string; position: number } | null;
}

export interface ActivityEnding {
  outcome: string;
  ended_at: number;
}

export interface ActivityJob {
  job_id: string;
  started_at: number;
  state: 'running';
}

export interface ActivitySession {
  session_id: string;
  started_at: number;
  title?: string | null;
  objective?: string | null;
  context?: ActivitySessionContext | null;
  last_activity?: number;
  ending?: ActivityEnding | null;
  resumed_from?: string | null;
}
export interface ActivityTurn {
  turn_id: string;
  session_id: string;
  started_at: number;
  title?: string | null;
  objective?: string | null;
}

export interface ActivityTurnGroup {
  turn_id: string | null;
  turn: ActivityTurn | null;
  label: string;
  objective: string | null;
  started_at: number;
  unassigned: boolean;
  activity: ActivitySpan[];
  execution: ActivitySpan[];
  learning: ActivitySpan[];
  checkpoints: ActivityCheckpoint[];
  operations: ActivityOperation[];
}

export interface ActivityTask {
  id: string;
  name: string;
  status: string;
  updatedAt?: string;
  verificationCriteria?: string;
  dependencies?: { taskId: string }[];
}

export interface ProviderInventory {
  name: string;
  configured_on_runner: boolean;
  enabled: boolean;
  readiness_state: string;
  readiness_kind: string;
  projects: string[];
  active_projects: string[];
  remediation?: string;
}

export interface ProviderDiagnostic {
  name: string;
  state: 'configured' | 'ready' | 'degraded' | 'unavailable';
  label: string;
  detail: string;
  observed_at?: number;
}

export function planProgress(tasks: ActivityTask[]): PlanProgress {
  const completed = tasks.filter(t => t.status === 'completed').length;
  const byId = new Map(tasks.map(t => [t.id, t]));
  const blocked = tasks.filter(
    t => t.status === 'pending' && t.dependencies?.some(d => byId.get(d.taskId)?.status !== 'completed'),
  ).length;
  return {
    document: 'current',
    exists: tasks.length > 0,
    total: tasks.length,
    completed,
    active: tasks.filter(t => t.status === 'in_progress').length,
    remaining: tasks.length - completed,
    blocked,
    percent: tasks.length ? (completed / tasks.length) * 100 : null,
  };
}

export function newestFirst(spans: ActivitySpan[]): ActivitySpan[] {
  return [...spans].sort((a, b) => b.started_at - a.started_at || b.sequence - a.sequence);
}

function spanCategory(span: ActivitySpan): 'activity' | 'execution' | 'learning' {
  if (span.tool === 'manage_execution') return 'execution';
  if (span.tool === 'runner_memory' || span.tool === 'manage_learning' || span.tool === 'load_skill') {
    return 'learning';
  }
  return 'activity';
}

export function activityTurnGroups(
  turns: ActivityTurn[],
  spans: ActivitySpan[],
  checkpoints: ActivityCheckpoint[],
  operations: ActivityOperation[],
): ActivityTurnGroup[] {
  const groups = new Map<string, ActivityTurnGroup>();
  const key = (turnId: string | null | undefined) => turnId ?? '__unassigned__';
  const ensure = (turnId: string | null | undefined, turn: ActivityTurn | null = null) => {
    const identity = key(turnId);
    const existing = groups.get(identity);
    if (existing) {
      if (turn && !existing.turn) {
        existing.turn = turn;
        existing.label = turn.title?.trim() || 'Untitled turn';
        existing.objective = turn.objective?.trim() || null;
        existing.started_at = turn.started_at;
      }
      return existing;
    }
    const group: ActivityTurnGroup = {
      turn_id: turnId ?? null,
      turn,
      label: turn
        ? turn.title?.trim() || 'Untitled turn'
        : turnId
          ? 'Earlier turn · metadata not loaded'
          : 'Earlier / unassigned',
      objective: turn?.objective?.trim() || null,
      started_at: turn?.started_at ?? 0,
      unassigned: turnId == null,
      activity: [],
      execution: [],
      learning: [],
      checkpoints: [],
      operations: [],
    };
    groups.set(identity, group);
    return group;
  };

  for (const turn of turns) ensure(turn.turn_id, turn);
  for (const span of spans) {
    const group = ensure(span.turn_id);
    group[spanCategory(span)].push(span);
    if (!group.turn) group.started_at = Math.max(group.started_at, span.started_at);
  }
  for (const checkpoint of checkpoints) {
    const group = ensure(checkpoint.turn_id);
    group.checkpoints.push(checkpoint);
    if (!group.turn) group.started_at = Math.max(group.started_at, checkpoint.created_at);
  }
  for (const operation of operations) {
    const group = ensure(operation.turn_id);
    group.operations.push(operation);
    if (!group.turn) group.started_at = Math.max(group.started_at, operation.started_at);
  }

  for (const group of groups.values()) {
    group.activity = newestFirst(group.activity);
    group.execution = newestFirst(group.execution);
    group.learning = newestFirst(group.learning);
    group.checkpoints.sort((a, b) => b.created_at - a.created_at || b.sequence - a.sequence);
    group.operations.sort((a, b) => b.started_at - a.started_at);
  }

  return [...groups.values()].sort((a, b) => {
    if (a.unassigned !== b.unassigned) return a.unassigned ? 1 : -1;
    return b.started_at - a.started_at;
  });
}

export function callTitle(span: ActivitySpan): string {
  const tool = span.tool;
  const purpose =
    tool.startsWith('lsp__') ? 'Checking source semantics'
      : tool.startsWith('gitnexus__') ? 'Inspecting architecture evidence'
      : tool.startsWith('shrimp__') ? 'Updating the authoritative plan'
      : tool.startsWith('chrome-devtools__') ? 'Inspecting browser behavior'
      : tool === 'manage_execution' ? 'Managing a persistent execution'
      : tool === 'verify_engineering' ? 'Checking engineering proof obligations'
      : tool === 'shell' ? 'Executing a repository command'
      : ['write', 'edit'].includes(tool) ? 'Changing repository source'
      : tool === 'load_skill' ? 'Loading workflow guidance'
      : 'Calling a repository capability';
  return `${purpose} · ${statusLabel[span.status]}`;
}

export function clientLabel(session: ActivitySession | undefined): string | null {
  const client = session?.context?.client;
  const name = client?.client?.name?.trim();
  const version = client?.client?.version?.trim();
  if (name && version) return `${name} ${version}`;
  if (name) return name;
  return client?.host_session_hash ? 'Known host conversation' : null;
}

export function sessionTitle(session: ActivitySession | undefined, fallback = 'Activity session'): string {
  return session?.title?.trim() || session?.context?.project?.trim() || fallback;
}

export function sessionPresentation(
  connection: ActivityConnection,
  live: boolean,
  spans: ActivitySpan[],
  jobs: ActivityJob[],
  ending?: ActivityEnding | null,
): { label: string; detail: string; active: boolean } {
  if (connection === 'loading') {
    return { label: 'Loading Activity', detail: 'Reading the existing Work Session journal.', active: false };
  }
  if (connection === 'reconnecting') {
    return {
      label: 'Reconnecting',
      detail: 'The live Activity stream is reconnecting. The last valid observation remains visible and does not prove the Runner or agent stopped.',
      active: false,
    };
  }
  if (connection === 'origin-unavailable') {
    return {
      label: 'Origin unavailable',
      detail: 'The Runner Activity origin could not be reached. The last valid observation remains visible; Tunnel health alone does not establish Activity health.',
      active: false,
    };
  }
  if (connection === 'unauthorized') {
    return {
      label: 'Sign-in or authorization required',
      detail: 'Owner Activity authorization is unavailable. The last valid observation remains visible.',
      active: false,
    };
  }
  if (connection === 'data-incompatible') {
    return {
      label: 'Activity data incompatible',
      detail: 'The received Activity payload does not match this Developer build. The last valid observation remains visible.',
      active: false,
    };
  }
  if (!live) {
    const labels: Record<string, string> = {
      completed: 'Completed successfully · agent reported',
      completed_open: 'Completed with open findings · agent reported',
      cancelled: 'Cancelled · agent reported',
      interrupted: 'Interrupted · agent reported',
      failed: 'Failed · agent reported',
      released_unknown: 'Lease released — work completion unknown',
    };
    return {
      label: 'Recorded history',
      detail: ending
        ? `${labels[ending.outcome] ?? 'Session ended — completion unknown'}. Exact diagnostic evidence remains available below.`
        : 'No final work outcome was recorded. Successful calls alone do not establish that the goal was completed.',
      active: false,
    };
  }
  const running = spans.filter(s => s.status === 'running');
  const active = Math.max(running.length, jobs.length);
  if (active) {
    return {
      label: 'Live',
      detail: `${active} active operation${active === 1 ? '' : 's'}. Journal entries appear only when meaningful work state changes.`,
      active: true,
    };
  }
  return {
    label: 'Live',
    detail: 'No tool is currently running. Developer cannot infer whether the model is thinking or whether the requested work has ended.',
    active: false,
  };
}

export type CheckpointFreshness = 'fresh' | 'stale' | 'missing' | 'unavailable';

export function checkpointFreshness(
  checkpoints: ActivityCheckpoint[],
  planRevision: string | null | undefined,
): { state: CheckpointFreshness; label: string; detail: string } {
  if (!checkpoints.length) {
    return { state: 'missing', label: 'Journal entry missing', detail: 'No semantic Journal entry has been recorded for this Work Session yet.' };
  }
  const latest = [...checkpoints].sort((a, b) => b.sequence - a.sequence)[0];
  const checkpointPlan = latest.source_revisions?.plan;
  if (!planRevision || !checkpointPlan) {
    return { state: 'unavailable', label: 'Journal freshness unavailable', detail: 'Activity remains available, but there is not enough revision evidence to compare the latest Journal entry with the current Plan.' };
  }
  if (checkpointPlan === planRevision) {
    return { state: 'fresh', label: 'Journal fresh', detail: 'The latest semantic Journal entry was recorded against the current Plan revision.' };
  }
  return { state: 'stale', label: 'Journal stale', detail: 'The Plan has changed since the latest semantic Journal entry. Activity evidence is still valid; use current Plan state for Task truth.' };
}

const unavailableReadiness = /(unavailable|missing|failed|disabled|not[-_ ]enabled|not installed)/i;
const readyReadiness = /(ready|healthy|verified|available)/i;

export function providerDiagnostics(
  providers: ProviderInventory[],
  boundaries: ActivityTransportBoundary[],
  project: string,
): ProviderDiagnostic[] {
  const observed = new Map<string, ActivityTransportBoundary>();
  for (const boundary of boundaries) {
    if (!boundary.provider) continue;
    const prior = observed.get(boundary.provider);
    if (!prior || boundary.observed_at >= prior.observed_at) observed.set(boundary.provider, boundary);
  }
  return providers
    .filter(provider =>
      provider.projects.length === 0 ||
      provider.projects.includes(project) ||
      provider.active_projects.includes(project),
    )
    .map(provider => {
      const last = observed.get(provider.name);
      if (!provider.configured_on_runner || !provider.enabled || unavailableReadiness.test(provider.readiness_state)) {
        return {
          name: provider.name,
          state: 'unavailable' as const,
          label: 'Unavailable',
          detail: provider.remediation || provider.readiness_state || 'Provider is not available on this Runner.',
          observed_at: last?.observed_at,
        };
      }
      if (last?.phase === 'provider_failed') {
        return {
          name: provider.name,
          state: 'degraded' as const,
          label: 'Degraded',
          detail: 'The most recent observed provider call failed. This does not imply that the entire Runner is disconnected.',
          observed_at: last.observed_at,
        };
      }
      if (last?.phase === 'provider_completed' || readyReadiness.test(provider.readiness_state)) {
        return {
          name: provider.name,
          state: 'ready' as const,
          label: 'Ready',
          detail: last ? 'A provider call completed successfully in this Activity session.' : provider.readiness_state,
          observed_at: last?.observed_at,
        };
      }
      return {
        name: provider.name,
        state: 'configured' as const,
        label: 'Configured · not started',
        detail: 'Configured for this work context, with no completed provider call observed in this Activity session.',
        observed_at: last?.observed_at,
      };
    })
    .sort((a, b) => a.name.localeCompare(b.name));
}

export const statusLabel: Record<ActivityStatus, string> = {
  running: 'Running',
  success: 'Success',
  failed: 'Failed',
  cancelled: 'Cancelled',
  unknown: 'Completion unknown',
};

export function duration(span: ActivitySpan, now: number): string {
  if (span.status === 'unknown' && span.ended_at === null) return 'Not recorded';
  const ms = Math.max(0, (span.ended_at ?? now) - span.started_at);
  return ms < 1000 ? `${ms} ms` : `${(ms / 1000).toFixed(1)} s`;
}

export function relativeAge(timestamp: number, now: number): string {
  const elapsed = Math.max(0, now - timestamp);
  const seconds = Math.floor(elapsed / 1000);
  if (seconds < 60) return `${seconds}s ago`;
  const minutes = Math.floor(seconds / 60);
  if (minutes < 60) return `${minutes}m ago`;
  const hours = Math.floor(minutes / 60);
  if (hours < 24) return `${hours}h ago`;
  return `${Math.floor(hours / 24)}d ago`;
}

const PERSIAN_SCRIPT = /[\u0600-\u06FF\u0750-\u077F\u08A0-\u08FF]/u;
const LATIN_SCRIPT = /[A-Za-z]/u;

export function activityTextDirection(text: string): 'rtl' | 'ltr' {
  let persian = 0;
  let latin = 0;
  for (const character of text) {
    if (PERSIAN_SCRIPT.test(character)) persian += 1;
    else if (LATIN_SCRIPT.test(character)) latin += 1;
  }
  return persian > latin ? 'rtl' : 'ltr';
}

export function overlapCounts(spans: ActivitySpan[]): Map<string, number> {
  const active = spans.filter(
    span => span.status !== 'unknown' && (span.ended_at === null || span.ended_at > span.started_at),
  );
  const starts = active.map(span => span.started_at).sort((a, b) => a - b);
  const ends = active.map(span => span.ended_at ?? Infinity).sort((a, b) => a - b);
  const bound = (values: number[], target: number, inclusive: boolean): number => {
    let lo = 0;
    let hi = values.length;
    while (lo < hi) {
      const mid = Math.floor((lo + hi) / 2);
      if (values[mid] < target || (inclusive && values[mid] === target)) lo = mid + 1;
      else hi = mid;
    }
    return lo;
  };
  return new Map(
    spans.map(span => [
      span.span_id,
      span.status === 'unknown' || (span.ended_at !== null && span.ended_at <= span.started_at)
        ? 0
        : Math.max(
            0,
            bound(starts, span.ended_at ?? Infinity, false) -
              bound(ends, span.started_at, true) -
              1,
          ),
    ]),
  );
}
