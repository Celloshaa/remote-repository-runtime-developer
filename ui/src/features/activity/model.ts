// Owner-only observability presentation. Raw/redacted payload bytes remain in the underlying repository journal
// and are fetched only on explicit diagnostic disclosure; managed job output remains host_job-owned.
export type ActivityStatus = 'running' | 'success' | 'failed' | 'cancelled' | 'unknown';
export type ActivityEventSource = 'tool' | 'operation' | 'journal' | 'transport';

export interface ActivityEvent {
  event_id: string;
  session_id: string;
  turn_id?: string | null;
  timestamp: number;
  source: ActivityEventSource;
  tool?: string | null;
  verb: string;
  text: string;
  status?: ActivityStatus | null;
  task_id?: string | null;
  references?: Record<string, unknown> | null;
}

export interface ActivityEventMetadata {
  sessions: ActivitySession[];
  turns: ActivityTurn[];
}
export type ActivityJournalKind =
  | 'continuation'
  | 'finding'
  | 'decision'
  | 'milestone'
  | 'verification'
  | 'blocker'
  | 'handoff';

export const journalKindLabel: Record<ActivityJournalKind, string> = {
  continuation: 'Continuation',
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

export function chronologicalEvents(events: ActivityEvent[]): ActivityEvent[] {
  return [...events].sort(
    (left, right) =>
      left.timestamp - right.timestamp || left.event_id.localeCompare(right.event_id),
  );
}

export type ConsoleEvent = ActivityEvent;
export type FindingReportState = 'active' | 'superseded' | 'resolved';

export interface FindingReport {
  report_id: string;
  session_id: string;
  turn_id: string | null;
  linked_event_id: string | null;
  created_at: number;
  title: string;
  text: string;
  state: FindingReportState;
  supersedes_report_id: string | null;
  references: Record<string, unknown>;
}

export interface HandoffSummary {
  session_id: string;
  turn_id: string | null;
  updated_at: number;
  findings: FindingReport[];
  decisions: string | null;
  verified_state: string | null;
  blockers: string | null;
  changed_areas: string | null;
  next_safe_action: string | null;
  references: Array<{
    handoff_id: string | null;
    linked_event_id: string | null;
    tool: string | null;
  }>;
}

function eventReferences(event: ActivityEvent): Record<string, unknown> {
  return event.references && typeof event.references === 'object' ? event.references : {};
}

function referenceString(
  references: Record<string, unknown>,
  key: string,
): string | null {
  const value = references[key];
  return typeof value === 'string' && value.length > 0 ? value : null;
}

function findingState(references: Record<string, unknown>): FindingReportState {
  const value = referenceString(references, 'finding_state');
  return value === 'superseded' || value === 'resolved' ? value : 'active';
}

function matchesHistoryScope(
  event: ActivityEvent,
  session: string | null,
  turn: string | null,
): boolean {
  return session !== null
    && event.session_id === session
    && (turn === null || event.turn_id === turn);
}

export function consoleEvents(
  events: ActivityEvent[],
  session: string | null,
  turn: string | null = null,
): ConsoleEvent[] {
  return chronologicalEvents(events).filter(
    event => matchesHistoryScope(event, session, turn) && event.source !== 'journal',
  );
}

export function handoffHistory(
  events: ActivityEvent[],
  session: string | null,
  turn: string | null = null,
): ActivityEvent[] {
  return chronologicalEvents(events).filter(
    event =>
      matchesHistoryScope(event, session, turn)
      && event.source === 'journal'
      && event.verb !== 'continuation',
  );
}

export function findingReports(
  events: ActivityEvent[],
  session: string | null,
  turn: string | null = null,
): FindingReport[] {
  const findings = chronologicalEvents(events)
    .filter(
      event =>
        matchesHistoryScope(event, session, turn)
        && event.source === 'journal'
        && event.verb === 'finding',
    )
    .map(event => {
      const references = eventReferences(event);
      const reportId =
        referenceString(references, 'handoff_id')
        ?? event.event_id.replace(/^handoff:/, '');
      return {
        report_id: reportId,
        session_id: event.session_id,
        turn_id: event.turn_id ?? null,
        linked_event_id: referenceString(references, 'linked_event_id'),
        created_at: event.timestamp,
        title: event.text.split(/\r?\n/, 1)[0].slice(0, 96),
        text: event.text,
        state: findingState(references),
        supersedes_report_id: referenceString(references, 'supersedes_handoff_id'),
        references,
      } satisfies FindingReport;
    });

  const finalStates = new Map<string, FindingReportState>();
  for (const finding of findings) {
    if (finding.supersedes_report_id) {
      finalStates.set(
        finding.supersedes_report_id,
        finding.state === 'resolved' ? 'resolved' : 'superseded',
      );
    }
    finalStates.set(finding.report_id, finding.state);
  }

  return findings.map(finding => ({
    ...finding,
    state: finalStates.get(finding.report_id) ?? finding.state,
  }));
}

export function handoffSummary(
  events: ActivityEvent[],
  session: string | null,
  turn: string | null = null,
): HandoffSummary | null {
  if (!session) return null;
  const history = handoffHistory(events, session, turn);
  const latest = history.at(-1);
  if (!latest) return null;

  const latestText = (verb: ActivityJournalKind): string | null => {
    for (let index = history.length - 1; index >= 0; index -= 1) {
      if (history[index].verb === verb) return history[index].text;
    }
    return null;
  };

  return {
    session_id: session,
    turn_id: latest.turn_id ?? null,
    updated_at: latest.timestamp,
    findings: findingReports(events, session, turn).filter(report => report.state === 'active'),
    decisions: latestText('decision'),
    verified_state: latestText('verification'),
    blockers: latestText('blocker'),
    changed_areas: latestText('milestone'),
    next_safe_action: latestText('handoff'),
    references: history.slice(-16).map(event => {
      const references = eventReferences(event);
      return {
        handoff_id: referenceString(references, 'handoff_id'),
        linked_event_id: referenceString(references, 'linked_event_id'),
        tool: event.tool ?? null,
      };
    }),
  };
}

export function latestConsoleEvent(
  events: ActivityEvent[],
  session: string | null,
  turn: string | null = null,
): ConsoleEvent | null {
  return consoleEvents(events, session, turn).at(-1) ?? null;
}

export function latestActiveFinding(
  events: ActivityEvent[],
  session: string | null,
  turn: string | null = null,
): FindingReport | null {
  const active = findingReports(events, session, turn).filter(report => report.state === 'active');
  return active.at(-1) ?? null;
}


export function sessionTitle(session: ActivitySession | undefined, fallback = 'Work Session'): string {
  return session?.title?.trim() || session?.context?.project?.trim() || fallback;
}
