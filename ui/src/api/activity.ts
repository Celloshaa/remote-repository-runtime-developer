import { managedPath } from '../app/environment';
import { desktopAvailable, observeDesktopActivity } from '../app/desktop';
import type {
  ActivitySession,
  ActivitySpan,
  ActivityCheckpoint,
  ActivityEnding,
  ActivityJob,
  ActivityTransportBoundary,
  ActivityTransportPayload,
  ActivityOperation,
  ActivityTurn,
  ActivityEvent,
  ActivityEventMetadata,
} from '../features/activity/model';
import type { OwnerActivityIdentity } from '../types/contract';

export interface ActivityPageState {
  limit: number;
  next_cursor: string | null;
  has_more: boolean;
}

export interface ActivitySnapshot extends OwnerActivityIdentity {
  sessions: ActivitySession[];
  events: ActivityEvent[];
  metadata: ActivityEventMetadata;
  spans: ActivitySpan[];
  checkpoints: ActivityCheckpoint[];
  transport: ActivityTransportBoundary[];
  operations: ActivityOperation[];
  turns: ActivityTurn[];
  live: boolean;
  degraded: boolean;
  enabled: boolean;
  ending?: ActivityEnding | null;
  jobs?: ActivityJob[];
  pagination: {
    sessions: ActivityPageState;
    history: ActivityPageState;
  };
}

export interface ActivityChange extends OwnerActivityIdentity {
  degraded: boolean;
  enabled: boolean;
}

export interface ActivityPayloadPage {
  kind: 'activity_payload_page';
  payload: string;
  offset: number;
  next_offset: number;
  total_bytes: number;
  at_end: boolean;
  bytes: number[];
}

export interface ActivityJobPage {
  kind: 'activity_job_page';
  job: {
    state: 'running' | 'complete';
    job: Record<string, unknown>;
  };
  output: {
    job_id: string;
    offset: number;
    next_offset: number;
    data: string;
    at_end: boolean;
  };
}

export type ActivityFailureKind =
  | 'origin-unavailable'
  | 'unauthorized'
  | 'data-incompatible';

export class ActivityRequestError extends Error {
  constructor(
    public readonly kind: ActivityFailureKind,
    message: string,
  ) {
    super(message);
    this.name = 'ActivityRequestError';
  }
}

export interface ActivityObserver {
  close(): void;
}

export interface ActivityObserverCallbacks {
  onOpen(): void;
  onChanged(change: ActivityChange): void;
  onReconnecting(): void;
  onDataIncompatible(error: ActivityRequestError): void;
}

const statuses = new Set(['running', 'success', 'failed', 'cancelled', 'unknown']);
const journalKinds = new Set(['continuation', 'finding', 'decision', 'milestone', 'verification', 'blocker', 'handoff']);
const eventSources = new Set(['tool', 'operation', 'journal', 'transport']);
const phases = new Set([
  'edge_received',
  'edge_forwarded',
  'runner_received',
  'runner_dispatch',
  'provider_running',
  'provider_completed',
  'provider_failed',
  'cancelled',
  'response_serialized',
  'response_unconfirmed',
  'edge_returned',
]);

function record(value: unknown): Record<string, unknown> | null {
  return value !== null && typeof value === 'object' && !Array.isArray(value)
    ? value as Record<string, unknown>
    : null;
}

function safeInteger(value: unknown): boolean {
  return Number.isSafeInteger(value) && Number(value) >= 0;
}

function validPageState(value: ActivityPageState | null | undefined): boolean {
  return !!value
    && Number.isSafeInteger(value.limit)
    && value.limit > 0
    && (value.next_cursor === null || typeof value.next_cursor === 'string')
    && typeof value.has_more === 'boolean'
    && value.has_more === (value.next_cursor !== null);
}

function validPayload(payload: ActivityTransportPayload | null | undefined): boolean {
  return payload == null || (
    typeof payload.wire_sha256 === 'string' &&
    safeInteger(payload.wire_bytes) &&
    (payload.sha256 === null || typeof payload.sha256 === 'string') &&
    safeInteger(payload.bytes) &&
    typeof payload.representation === 'string' &&
    (payload.job_id === undefined || payload.job_id === null || typeof payload.job_id === 'string')
  );
}

function validBoundary(boundary: ActivityTransportBoundary): boolean {
  return !!boundary &&
    typeof boundary.event_id === 'string' &&
    typeof boundary.correlation_id === 'string' &&
    phases.has(boundary.phase) &&
    safeInteger(boundary.observed_at) &&
    (boundary.provider === null || typeof boundary.provider === 'string') &&
    validPayload(boundary.payload) &&
    (boundary.reported_sha256 === undefined || boundary.reported_sha256 === null || typeof boundary.reported_sha256 === 'string') &&
    (boundary.reported_bytes === undefined || boundary.reported_bytes === null || safeInteger(boundary.reported_bytes)) &&
    (boundary.http_status === undefined || boundary.http_status === null || safeInteger(boundary.http_status));
}

function validOperation(operation: ActivityOperation, selected: string | null): boolean {
  return !!operation &&
    typeof operation.operation_ref === 'string' &&
    operation.session_id === selected &&
    (operation.turn_id === undefined || operation.turn_id === null || typeof operation.turn_id === 'string') &&
    typeof operation.tool === 'string' &&
    safeInteger(operation.started_at) &&
    safeInteger(operation.updated_at) &&
    typeof operation.status === 'string' &&
    validPayload(operation.result);
}

function validEvent(event: ActivityEvent, selected: string | null): boolean {
  return !!event
    && typeof event.event_id === 'string'
    && event.event_id.length > 0
    && event.session_id === selected
    && (event.turn_id === undefined || event.turn_id === null || typeof event.turn_id === 'string')
    && safeInteger(event.timestamp)
    && eventSources.has(event.source)
    && (event.tool === undefined || event.tool === null || typeof event.tool === 'string')
    && typeof event.verb === 'string'
    && event.verb.length > 0
    && typeof event.text === 'string'
    && (event.status === undefined || event.status === null || statuses.has(event.status))
    && (event.task_id === undefined || event.task_id === null || typeof event.task_id === 'string')
    && (event.references === undefined || event.references === null || record(event.references) !== null);
}

function validEventMetadata(metadata: ActivityEventMetadata | null | undefined, selected: string | null): boolean {
  if (!metadata || !Array.isArray(metadata.sessions) || !Array.isArray(metadata.turns)) return false;
  if (selected && !metadata.sessions.some(session => session?.session_id === selected)) return false;
  return metadata.sessions.every(session =>
    !!session
    && typeof session.session_id === 'string'
    && safeInteger(session.started_at)
  ) && metadata.turns.every(turn =>
    !!turn
    && typeof turn.turn_id === 'string'
    && turn.session_id === selected
    && safeInteger(turn.started_at)
    && (turn.title === undefined || turn.title === null || typeof turn.title === 'string')
    && (turn.objective === undefined || turn.objective === null || typeof turn.objective === 'string')
  );
}

function safeExtensions(span: ActivitySpan): boolean {
  const progress = span.plan_progress;
  return (
    !progress ||
    (progress.document === 'current' &&
      typeof progress.exists === 'boolean' &&
      [
        progress.total,
        progress.completed,
        progress.active,
        progress.remaining,
        progress.blocked,
      ].every((n) => Number.isSafeInteger(n) && n >= 0) &&
      progress.completed + progress.remaining === progress.total &&
      progress.active <= progress.remaining &&
      (progress.percent === null ||
        (typeof progress.percent === 'number' &&
          Number.isFinite(progress.percent) &&
          progress.percent >= 0 &&
          progress.percent <= 100)))
  );
}

function incompatible(): never {
  throw new ActivityRequestError(
    'data-incompatible',
    'Repository history is incompatible with this Developer build. The last valid observation is retained.',
  );
}

export function parseActivitySnapshot(
  value: unknown,
  project: string,
  expectedSession?: string | null,
): ActivitySnapshot {
  const data = value as ActivitySnapshot;
  if (
    !data ||
    data.contract_version !== 1 ||
    data.project !== project ||
    typeof data.repository !== 'string' ||
    !data.repository.trim() ||
    typeof data.revision !== 'string' ||
    !data.revision ||
    typeof data.live !== 'boolean' ||
    typeof data.degraded !== 'boolean' ||
    typeof data.enabled !== 'boolean' ||
    !data.pagination ||
    !validPageState(data.pagination.sessions) ||
    !validPageState(data.pagination.history) ||
    (data.jobs !== undefined &&
      (!Array.isArray(data.jobs) ||
        data.jobs.some(
          (job) =>
            !job ||
            typeof job.job_id !== 'string' ||
            !safeInteger(job.started_at) ||
            job.state !== 'running',
        ))) ||
    (data.ending != null &&
      (typeof data.ending.outcome !== 'string' ||
        !safeInteger(data.ending.ended_at))) ||
    !Array.isArray(data.sessions) ||
    !Array.isArray(data.events) ||
    !validEventMetadata(data.metadata, data.selected) ||
    !Array.isArray(data.spans) ||
    !Array.isArray(data.checkpoints) ||
    !Array.isArray(data.transport) ||
    !Array.isArray(data.operations) ||
    (data.turns !== undefined && !Array.isArray(data.turns)) ||
    !(data.selected === null || typeof data.selected === 'string') ||
    !(data.current === null || typeof data.current === 'string') ||
    (expectedSession != null && data.selected !== expectedSession) ||
    data.sessions.some((session) => {
      if (
        !session ||
        typeof session.session_id !== 'string' ||
        !safeInteger(session.started_at) ||
        (session.title !== undefined && session.title !== null && typeof session.title !== 'string') ||
        (session.last_activity !== undefined && !safeInteger(session.last_activity)) ||
        (session.resumed_from !== undefined && session.resumed_from !== null && typeof session.resumed_from !== 'string') ||
        (session.context !== undefined && session.context !== null && !record(session.context))
      ) return true;
      return session.ending != null &&
        (typeof session.ending.outcome !== 'string' || !safeInteger(session.ending.ended_at));
    }) ||
    (() => {
      const seen = new Set<string>();
      const turnIds = new Set(data.metadata.turns.map(turn => turn.turn_id));
      return data.events.some(event =>
        !validEvent(event, data.selected)
        || seen.has(event.event_id)
        || (seen.add(event.event_id), false)
        || (event.turn_id != null && !turnIds.has(event.turn_id))
      );
    })() ||
    data.checkpoints.some(
      (checkpoint) =>
        !checkpoint ||
        typeof checkpoint.repository !== 'string' ||
        !checkpoint.repository ||
        checkpoint.session_id !== data.selected ||
        (checkpoint.turn_id !== undefined && checkpoint.turn_id !== null && typeof checkpoint.turn_id !== 'string') ||
        typeof checkpoint.checkpoint_id !== 'string' ||
        typeof checkpoint.runner !== 'string' ||
        typeof checkpoint.lease !== 'string' ||
        typeof checkpoint.text !== 'string' ||
        (checkpoint.kind !== undefined && !journalKinds.has(checkpoint.kind)) ||
        !checkpoint.text.trim() ||
        !safeInteger(checkpoint.sequence) ||
        !safeInteger(checkpoint.created_at) ||
        !(checkpoint.task_id === null || typeof checkpoint.task_id === 'string') ||
        (checkpoint.covers_through !== undefined && checkpoint.covers_through !== null && !safeInteger(checkpoint.covers_through)) ||
        (checkpoint.source_revisions !== undefined && checkpoint.source_revisions !== null && !record(checkpoint.source_revisions)),
    ) ||
    data.spans.some(
      (span) =>
        !span ||
        typeof span.repository !== 'string' ||
        !span.repository ||
        span.session_id !== data.selected ||
        (span.turn_id !== undefined && span.turn_id !== null && typeof span.turn_id !== 'string') ||
        typeof span.span_id !== 'string' ||
        typeof span.trace_id !== 'string' ||
        typeof span.lease !== 'string' ||
        typeof span.runner !== 'string' ||
        typeof span.tool !== 'string' ||
        typeof span.summary !== 'string' ||
        !safeInteger(span.sequence) ||
        !safeInteger(span.started_at) ||
        !(span.ended_at === null || safeInteger(span.ended_at)) ||
        !statuses.has(span.status) ||
        ![span.parent_span_id, span.task_id, span.action, span.detail].every(
          (item) => item === null || typeof item === 'string',
        ) ||
        !safeExtensions(span),
    ) ||
    data.transport.some(boundary => !validBoundary(boundary)) ||
    data.operations.some(operation => !validOperation(operation, data.selected)) ||
    (data.turns ?? []).some(turn =>
      !turn ||
      typeof turn.turn_id !== 'string' ||
      turn.session_id !== data.selected ||
      !safeInteger(turn.started_at) ||
      (turn.title !== undefined && turn.title !== null && typeof turn.title !== 'string') ||
      (turn.objective !== undefined && turn.objective !== null && typeof turn.objective !== 'string')
    )
  ) {
    incompatible();
  }
  if (data.turns === undefined) data.turns = [];
  return data;
}

export function parseActivityEvent(
  value: string,
  project: string,
  expectedSession: string | null | undefined,
  lastRevision: string | null,
): ActivityChange | null {
  let decoded: unknown;
  try {
    decoded = JSON.parse(value);
  } catch {
    incompatible();
  }
  const change = decoded as ActivityChange;
  if (
    !change ||
    change.contract_version !== 1 ||
    change.project !== project ||
    typeof change.repository !== 'string' ||
    !change.repository.trim() ||
    typeof change.revision !== 'string' ||
    !change.revision ||
    !(change.selected === null || typeof change.selected === 'string') ||
    !(change.current === null || typeof change.current === 'string') ||
    typeof change.degraded !== 'boolean' ||
    typeof change.enabled !== 'boolean' ||
    (expectedSession != null && change.selected !== expectedSession)
  ) {
    incompatible();
  }
  return change.revision === lastRevision ? null : change;
}

export interface ActivityPageRequest {
  sessionsCursor?: string | null;
  historyCursor?: string | null;
  turn?: string | null;
  sessionLimit?: number;
  historyLimit?: number;
}

function path(
  runner: string,
  project: string,
  session?: string | null,
  after?: string,
  page?: ActivityPageRequest,
): string {
  const params = new URLSearchParams({ project });
  if (session) params.set('session', session);
  if (after) params.set('after', after);
  if (page?.sessionsCursor) params.set('sessions_cursor', page.sessionsCursor);
  if (page?.turn) params.set('turn', page.turn);
  if (page?.historyCursor) params.set('history_cursor', page.historyCursor);
  if (page?.sessionLimit !== undefined) params.set('session_limit', String(page.sessionLimit));
  if (page?.historyLimit !== undefined) params.set('history_limit', String(page.historyLimit));
  return `${managedPath(runner)}/activity?${params}`;
}

function diagnosticPath(
  runner: string,
  project: string,
  session: string,
  identity: { payload: string } | { job: string },
  offset: number,
  maxBytes: number,
): string {
  const params = new URLSearchParams({
    project,
    session,
    offset: String(offset),
    max_bytes: String(maxBytes),
  });
  if ('payload' in identity) params.set('payload', identity.payload);
  else params.set('job', identity.job);
  return `${managedPath(runner)}/activity?${params}`;
}

function classifyResponse(status: number): ActivityRequestError {
  if (status === 401 || status === 403) {
    return new ActivityRequestError(
      'unauthorized',
      'Repository history authorization is unavailable. The last valid observation is retained.',
    );
  }
  return new ActivityRequestError(
    'origin-unavailable',
    `Repository history origin is unavailable (HTTP ${status}). The last valid observation is retained.`,
  );
}

async function diagnosticJson(response: Response): Promise<unknown> {
  if (!response.ok) throw classifyResponse(response.status);
  try {
    return await response.json();
  } catch {
    incompatible();
  }
}

export async function readActivity(
  runner: string,
  project: string,
  signal: AbortSignal,
  session?: string | null,
  page?: ActivityPageRequest,
): Promise<ActivitySnapshot> {
  let response: Response;
  try {
    response = await fetch(path(runner, project, session, undefined, page), {
      signal,
      credentials: 'same-origin',
      cache: 'no-store',
    });
  } catch (cause) {
    if (signal.aborted) throw cause;
    throw new ActivityRequestError(
      'origin-unavailable',
      'Repository history origin is unavailable. The last valid observation is retained.',
    );
  }
  if (!response.ok) throw classifyResponse(response.status);
  let value: unknown;
  try {
    value = await response.json();
  } catch {
    incompatible();
  }
  return parseActivitySnapshot(value, project, session);
}

export async function readActivityPayloadPage(
  runner: string,
  project: string,
  session: string,
  payload: string,
  offset = 0,
  maxBytes = 16 * 1024,
): Promise<ActivityPayloadPage> {
  const value = await diagnosticJson(await fetch(
    diagnosticPath(runner, project, session, { payload }, offset, maxBytes),
    { credentials: 'same-origin', cache: 'no-store' },
  )) as ActivityPayloadPage;
  if (
    value?.kind !== 'activity_payload_page' ||
    value.payload !== payload ||
    !safeInteger(value.offset) ||
    !safeInteger(value.next_offset) ||
    !safeInteger(value.total_bytes) ||
    typeof value.at_end !== 'boolean' ||
    !Array.isArray(value.bytes) ||
    value.bytes.some(byte => !Number.isInteger(byte) || byte < 0 || byte > 255) ||
    value.next_offset < value.offset ||
    value.next_offset - value.offset !== value.bytes.length ||
    value.next_offset > value.total_bytes
  ) incompatible();
  return value;
}

export async function readCompleteActivityPayload(
  runner: string,
  project: string,
  session: string,
  payload: string,
  maxBytes = 16 * 1024,
): Promise<Uint8Array> {
  const chunks: number[] = [];
  let offset = 0;
  let total: number | null = null;
  while (true) {
    const page = await readActivityPayloadPage(runner, project, session, payload, offset, maxBytes);
    if (page.offset !== offset || (total !== null && page.total_bytes !== total)) incompatible();
    total = page.total_bytes;
    chunks.push(...page.bytes);
    if (page.at_end) break;
    if (page.next_offset <= offset) incompatible();
    offset = page.next_offset;
  }
  if (total !== chunks.length) incompatible();
  return Uint8Array.from(chunks);
}

export async function readActivityJobPage(
  runner: string,
  project: string,
  session: string,
  job: string,
  offset = 0,
  maxBytes = 16 * 1024,
): Promise<ActivityJobPage> {
  const value = await diagnosticJson(await fetch(
    diagnosticPath(runner, project, session, { job }, offset, maxBytes),
    { credentials: 'same-origin', cache: 'no-store' },
  )) as ActivityJobPage;
  if (
    value?.kind !== 'activity_job_page' ||
    !record(value.job) ||
    !record(value.job.job) ||
    !['running', 'complete'].includes(value.job.state) ||
    !value.output ||
    value.output.job_id !== job ||
    !safeInteger(value.output.offset) ||
    !safeInteger(value.output.next_offset) ||
    typeof value.output.data !== 'string' ||
    typeof value.output.at_end !== 'boolean' ||
    value.output.next_offset < value.output.offset
  ) incompatible();
  return value;
}

export async function readCompleteActivityJobOutput(
  runner: string,
  project: string,
  session: string,
  job: string,
  maxBytes = 16 * 1024,
): Promise<{ job: ActivityJobPage['job']; output: string }> {
  let offset = 0;
  let metadata: ActivityJobPage['job'] | null = null;
  let output = '';
  while (true) {
    const page = await readActivityJobPage(runner, project, session, job, offset, maxBytes);
    if (page.output.offset !== offset) incompatible();
    metadata ??= page.job;
    output += page.output.data;
    if (page.output.at_end) break;
    if (page.output.next_offset <= offset) incompatible();
    offset = page.output.next_offset;
  }
  return { job: metadata!, output };
}

export function observeActivity(
  runner: string,
  project: string,
  session: string | null | undefined,
  after: string,
  callbacks: ActivityObserverCallbacks,
): ActivityObserver {

  let lastRevision: string | null = after;
  if (desktopAvailable()) {
    let closedForData = false;
    const observer = observeDesktopActivity(runner, project, session, after, {
      onOpen: () => callbacks.onOpen(),
      onReconnecting: () => {
        if (!closedForData) callbacks.onReconnecting();
      },
      onChanged(data, revision) {
        try {
          const change = parseActivityEvent(data, project, session, lastRevision);
          if (!change) return;
          if (change.revision !== revision) incompatible();
          lastRevision = change.revision;
          callbacks.onChanged(change);
        } catch (cause) {
          closedForData = true;
          observer.close();
          callbacks.onDataIncompatible(
            cause instanceof ActivityRequestError
              ? cause
              : new ActivityRequestError(
                  'data-incompatible',
                  'Repository history is incompatible with this Developer build. The last valid observation is retained.',
                ),
          );
        }
      },
      onError(error) {
        closedForData = true;
        callbacks.onDataIncompatible(new ActivityRequestError(
          'data-incompatible',
          `Desktop repository-history bridge is incompatible with this Developer build: ${error.message}`,
        ));
      },
    });
    return observer;
  }
  const source = new EventSource(path(runner, project, session, after), {
    withCredentials: true,
  });
  let closedForData = false;

  source.onopen = () => callbacks.onOpen();
  source.onerror = () => {
    if (!closedForData) callbacks.onReconnecting();
  };
  source.addEventListener('activity.changed', (event) => {
    try {
      const change = parseActivityEvent(
        (event as MessageEvent<string>).data,
        project,
        session,
        lastRevision,
      );
      if (!change) return;
      lastRevision = change.revision;
      callbacks.onChanged(change);
    } catch (cause) {
      closedForData = true;
      source.close();
      callbacks.onDataIncompatible(
        cause instanceof ActivityRequestError
          ? cause
          : new ActivityRequestError(
              'data-incompatible',
              'Repository history is incompatible with this Developer build. The last valid observation is retained.',
            ),
      );
    }
  });

  return {
    close() {
      source.close();
    },
  };
}

export async function writeActivityEnabled(
  runner: string,
  project: string,
  enabled: boolean,
): Promise<void> {
  const response = await fetch(path(runner, project), {
    method: 'PUT',
    credentials: 'same-origin',
    cache: 'no-store',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ enabled }),
  });
  if (!response.ok) {
    throw new Error(`Repository history recording setting could not be saved (HTTP ${response.status}).`);
  }
}

export async function deleteActivity(
  runner: string,
  project: string,
  session: string,
): Promise<void> {
  const response = await fetch(path(runner, project, session), {
    method: 'DELETE',
    credentials: 'same-origin',
    cache: 'no-store',
  });
  if (!response.ok) {
    throw new Error(`Repository history session could not be deleted (HTTP ${response.status}).`);
  }
}
export interface ActivityPurgeRequest {
  before?: number;
  from?: number;
  to?: number;
}

export async function purgeActivityHistory(
  runner: string,
  project: string,
  request: ActivityPurgeRequest,
): Promise<number> {
  const params = new URLSearchParams({ project });
  if (request.before !== undefined) params.set('purge_before', String(request.before));
  if (request.from !== undefined) params.set('purge_from', String(request.from));
  if (request.to !== undefined) params.set('purge_to', String(request.to));
  const response = await fetch(`${managedPath(runner)}/activity?${params}`, {
    method: 'DELETE',
    credentials: 'same-origin',
    cache: 'no-store',
  });
  if (!response.ok) {
    throw new Error(`Repository history could not be purged (HTTP ${response.status}).`);
  }
  const value = await response.json() as { deleted?: unknown };
  if (!Number.isSafeInteger(value.deleted) || Number(value.deleted) < 0) incompatible();
  return Number(value.deleted);
}
