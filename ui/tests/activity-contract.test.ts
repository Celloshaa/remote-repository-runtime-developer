import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import {
  ActivityRequestError,
  observeActivity,
  parseActivityEvent,
  parseActivitySnapshot,
  readActivity,
  readCompleteActivityJobOutput,
  readCompleteActivityPayload,
  purgeActivityHistory,
  type ActivitySnapshot,
} from '../src/api/activity';
import {
  chronologicalEvents,
  consoleEvents,
  findingReports,
  handoffHistory,
  handoffSummary,
  latestActiveFinding,
  latestConsoleEvent,
  type ActivityEvent,
} from '../src/features/activity/model';

function snapshot(revision = 'rev-1'): ActivitySnapshot {
  return {
    contract_version: 1,
    project: 'Alpha',
    repository: 'C:\\Canonical\\Alpha',
    revision,
    selected: 'session-1',
    current: 'session-1',
    sessions: [{ session_id: 'session-1', started_at: 1 }],
    events: [
      {
        event_id: 'event-span',
        session_id: 'session-1',
        turn_id: null,
        timestamp: 2,
        source: 'tool',
        tool: 'shell',
        verb: 'called',
        text: 'bounded command',
        status: 'running',
        task_id: null,
        references: { span_id: 'span-1' },
      },
      {
        event_id: 'event-checkpoint',
        session_id: 'session-1',
        turn_id: null,
        timestamp: 3,
        source: 'journal',
        tool: null,
        verb: 'milestone',
        text: 'Still working',
        task_id: null,
        references: { checkpoint_id: 'checkpoint-1' },
      },
    ],
    metadata: {
      sessions: [{ session_id: 'session-1', started_at: 1 }],
      turns: [],
    },
    spans: [{
      span_id: 'span-1',
      session_id: 'session-1',
      trace_id: 'trace-1',
      parent_span_id: null,
      sequence: 1,
      repository: '/mnt/c/Canonical/Alpha',
      runner: 'runner',
      lease: 'lease',
      task_id: null,
      tool: 'shell',
      action: null,
      summary: 'bounded command',
      started_at: 2,
      ended_at: null,
      status: 'running',
      detail: null,
    }],
    checkpoints: [{
      checkpoint_id: 'checkpoint-1',
      session_id: 'session-1',
      sequence: 1,
      repository: '/different/presentation/path',
      runner: 'runner',
      lease: 'lease',
      task_id: null,
      text: 'Still working',
      created_at: 3,
    }],
    operations: [],
    turns: [],
    live: true,
    degraded: false,
    enabled: true,
    ending: null,
    jobs: [],
    transport: [],
    pagination: {
      sessions: { limit: 20, next_cursor: null, has_more: false },
      history: { limit: 100, next_cursor: null, has_more: false },
    },
  };
}

test('Activity project/session identity accepts canonical path metadata differences', () => {
  const value = parseActivitySnapshot(snapshot(), 'Alpha', 'session-1');
  assert.equal(value.project, 'Alpha');
  assert.equal(value.repository, 'C:\\Canonical\\Alpha');
  assert.equal(value.spans[0].repository, '/mnt/c/Canonical/Alpha');
  assert.equal(value.checkpoints[0].repository, '/different/presentation/path');
});
test('Activity flat events require complete turn metadata while legacy null-turn events remain readable', () => {
  const legacy = parseActivitySnapshot(snapshot(), 'Alpha', 'session-1');
  assert.deepEqual(legacy.events.map(event => event.event_id), ['event-span', 'event-checkpoint']);
  assert.ok(legacy.events.every(event => event.turn_id == null));
  assert.equal(legacy.metadata.sessions[0].session_id, 'session-1');

  const withTurn = snapshot();
  withTurn.events[0] = { ...withTurn.events[0], turn_id: 'turn-1' };
  withTurn.metadata.turns = [{
    turn_id: 'turn-1',
    session_id: 'session-1',
    started_at: 1,
    title: 'Current turn',
    objective: 'Finish the selected slice',
  }];
  const parsed = parseActivitySnapshot(withTurn, 'Alpha', 'session-1');
  assert.equal(parsed.metadata.turns[0].title, 'Current turn');

  const missingMetadata = snapshot();
  missingMetadata.events[0] = { ...missingMetadata.events[0], turn_id: 'turn-missing' };
  assert.throws(
    () => parseActivitySnapshot(missingMetadata, 'Alpha', 'session-1'),
    (error) => error instanceof ActivityRequestError && error.kind === 'data-incompatible',
  );

  const duplicate = snapshot();
  duplicate.events[1] = { ...duplicate.events[1], event_id: duplicate.events[0].event_id };
  assert.throws(
    () => parseActivitySnapshot(duplicate, 'Alpha', 'session-1'),
    (error) => error instanceof ActivityRequestError && error.kind === 'data-incompatible',
  );
});

test('R4 projections share session and turn scope while separating Console, Handoff and Reports', () => {
  const events: ActivityEvent[] = [
    {
      event_id: 'tool-a',
      session_id: 'session-1',
      turn_id: 'turn-1',
      timestamp: 10,
      source: 'tool',
      tool: 'octofs__view',
      verb: 'viewed',
      text: 'Viewed source',
      status: 'success',
      references: { span_id: 'span-a' },
    },
    {
      event_id: 'handoff:continuation',
      session_id: 'session-1',
      turn_id: 'turn-1',
      timestamp: 11,
      source: 'journal',
      tool: 'octofs__view',
      verb: 'continuation',
      text: 'Continue without semantic change.',
      references: {
        handoff_id: 'continuation',
        linked_event_id: 'tool-a',
      },
    },
    {
      event_id: 'handoff:finding-a',
      session_id: 'session-1',
      turn_id: 'turn-1',
      timestamp: 12,
      source: 'journal',
      tool: 'octofs__view',
      verb: 'finding',
      text: 'Original finding',
      references: {
        handoff_id: 'finding-a',
        linked_event_id: 'tool-a',
        finding_state: 'active',
      },
    },
    {
      event_id: 'tool-b',
      session_id: 'session-1',
      turn_id: 'turn-2',
      timestamp: 13,
      source: 'tool',
      tool: 'octofs__view',
      verb: 'viewed',
      text: 'Viewed corrected source',
      status: 'success',
      references: { span_id: 'span-b' },
    },
    {
      event_id: 'handoff:finding-b',
      session_id: 'session-1',
      turn_id: 'turn-2',
      timestamp: 14,
      source: 'journal',
      tool: 'octofs__view',
      verb: 'finding',
      text: 'Corrected finding',
      references: {
        handoff_id: 'finding-b',
        linked_event_id: 'tool-b',
        finding_state: 'active',
        supersedes_handoff_id: 'finding-a',
      },
    },
    {
      event_id: 'handoff:handoff',
      session_id: 'session-1',
      turn_id: 'turn-2',
      timestamp: 15,
      source: 'journal',
      tool: 'close_repository',
      verb: 'handoff',
      text: 'Continue with the corrected state.',
      references: {
        handoff_id: 'handoff-final',
        linked_event_id: 'close-event',
      },
    },
    {
      event_id: 'other-session',
      session_id: 'session-2',
      turn_id: null,
      timestamp: 16,
      source: 'tool',
      tool: 'shell',
      verb: 'ran',
      text: 'Other session',
      status: 'success',
      references: {},
    },
  ];

  assert.deepEqual(
    consoleEvents(events, 'session-1').map(event => event.event_id),
    ['tool-a', 'tool-b'],
  );
  assert.deepEqual(
    consoleEvents(events, 'session-1', 'turn-1').map(event => event.event_id),
    ['tool-a'],
  );
  assert.deepEqual(
    handoffHistory(events, 'session-1').map(event => event.event_id),
    ['handoff:finding-a', 'handoff:finding-b', 'handoff:handoff'],
  );

  const reports = findingReports(events, 'session-1');
  assert.equal(reports[0].state, 'superseded');
  assert.equal(reports[1].state, 'active');
  assert.equal(reports[1].supersedes_report_id, 'finding-a');
  assert.equal(latestActiveFinding(events, 'session-1')?.report_id, 'finding-b');

  const summary = handoffSummary(events, 'session-1');
  assert.equal(summary?.next_safe_action, 'Continue with the corrected state.');
  assert.equal(summary?.findings.length, 1);
  assert.equal(summary?.findings[0].report_id, 'finding-b');
  assert.equal(latestConsoleEvent(events, 'session-1')?.event_id, 'tool-b');
});

test('Activity flat events are rendered in stable chronological order', () => {
  const events = snapshot().events;
  const ordered = chronologicalEvents([events[1], events[0]]);
  assert.deepEqual(ordered.map(event => event.event_id), ['event-span', 'event-checkpoint']);
});

test('Activity checkpoints preserve supported semantic kinds and reject unknown kinds', () => {
  const typed = snapshot();
  (typed.checkpoints[0] as typeof typed.checkpoints[0] & { kind?: string }).kind = 'verification';
  const parsed = parseActivitySnapshot(typed, 'Alpha', 'session-1');
  assert.equal(parsed.checkpoints[0].kind, 'verification');

  const continuation = snapshot();
  continuation.checkpoints[0].kind = 'continuation';
  const continued = parseActivitySnapshot(continuation, 'Alpha', 'session-1');
  assert.equal(continued.checkpoints[0].kind, 'continuation');
  const invalid = snapshot();
  (invalid.checkpoints[0] as typeof invalid.checkpoints[0] & { kind?: string }).kind = 'other';
  assert.throws(
    () => parseActivitySnapshot(invalid, 'Alpha', 'session-1'),
    (error) => error instanceof ActivityRequestError && error.kind === 'data-incompatible',
  );
});

test('R7C repository navigation exposes only Console and current Handoff observability surfaces', () => {
  const manage = readFileSync('ui/src/pages/ManagePage.tsx', 'utf8');
  assert.match(manage, /\{ id: 'console', label: 'Console' \}/);
  assert.match(manage, /\{ id: 'handoff', label: 'Handoff' \}/);
  assert.doesNotMatch(manage, /\{ id: 'reports', label: 'Reports' \}/);
  assert.doesNotMatch(manage, /\{ id: 'activity', label: 'Activity' \}/);
  assert.doesNotMatch(manage, /<ReportsPanel/);
  assert.doesNotMatch(manage, /Active finding/);

  const consoleSource = readFileSync('ui/src/features/activity/ConsolePanel.tsx', 'utf8');
  assert.match(consoleSource, /CONSOLE VISUAL ORACLE v4 · STRICT REPOSITORY SCOPE/);
  assert.match(consoleSource, /aria-label="Repository Conversation turns"/);
  assert.match(consoleSource, /User prompt/);
  assert.match(consoleSource, /Execution log/);
  assert.match(consoleSource, /Artifacts ·/);
  assert.match(consoleSource, /TurnBundle history · newest first/);
  assert.match(consoleSource, /Load 20 older · lazy/);
  assert.match(consoleSource, /loadRepositoryLogItem/);
  assert.match(consoleSource, /Show more/);
  assert.match(consoleSource, /loadOlderRepositoryHistory/);
  assert.match(consoleSource, /window\.scrollHeight - oldHeight/);
  assert.match(consoleSource, /Prompt → Log → Metadata \(collapsed\) → Artifacts/);
  assert.doesNotMatch(consoleSource, /Console event stream/);

  const handoffSource = readFileSync('ui/src/features/activity/HandoffPanel.tsx', 'utf8');
  assert.match(handoffSource, /Current repository state/);
  assert.match(handoffSource, /One continuously updated structured document/);
  assert.match(handoffSource, /Next actions/);
  assert.match(handoffSource, /Relevant artifacts/);
  assert.doesNotMatch(handoffSource, /Meaningful history/);
  assert.doesNotMatch(handoffSource, /HistoryFilters/);

  const filters = readFileSync('ui/src/features/activity/HistoryFilters.tsx', 'utf8');
  assert.match(filters, /All loaded turns/);
  assert.match(filters, /Repository history/);
  assert.doesNotMatch(filters, /Work session/);

  const store = readFileSync('ui/src/app/store.ts', 'utf8');
  assert.match(store, /repositoryHistoryCall<QueryHistoryOutput>/);
  assert.match(store, /loadRepositoryLogItem/);
  assert.match(store, /currentRepositoryHandoff/);
  assert.match(store, /latestRepositoryTurn/);
  assert.match(store, /const historyView = \(view: string\): boolean => \['overview', 'console', 'handoff'\]\.includes\(view\)/);
});

test('Activity parser reports schema/project mismatch as data incompatible', () => {
  assert.throws(
    () => parseActivitySnapshot({ ...snapshot(), project: 'Beta' }, 'Alpha', 'session-1'),
    (error) => error instanceof ActivityRequestError && error.kind === 'data-incompatible',
  );
});

test('Activity parser rejects malformed turn identities on child records', () => {
  const invalidSpan = snapshot();
  (invalidSpan.spans[0] as typeof invalidSpan.spans[0] & { turn_id?: unknown }).turn_id = 42;
  assert.throws(
    () => parseActivitySnapshot(invalidSpan, 'Alpha', 'session-1'),
    (error) => error instanceof ActivityRequestError && error.kind === 'data-incompatible',
  );

  const invalidCheckpoint = snapshot();
  (invalidCheckpoint.checkpoints[0] as typeof invalidCheckpoint.checkpoints[0] & { turn_id?: unknown }).turn_id = {};
  assert.throws(
    () => parseActivitySnapshot(invalidCheckpoint, 'Alpha', 'session-1'),
    (error) => error instanceof ActivityRequestError && error.kind === 'data-incompatible',
  );
});

test('Activity event parser suppresses duplicate revision and accepts full snapshot recovery', () => {
  assert.equal(
    parseActivityEvent(JSON.stringify(snapshot('rev-1')), 'Alpha', 'session-1', 'rev-1'),
    null,
  );
  const recovered = parseActivityEvent(
    JSON.stringify(snapshot('rev-after-disconnect')),
    'Alpha',
    'session-1',
    'unknown-old-revision',
  );
  assert.equal(recovered?.revision, 'rev-after-disconnect');
});

class FakeEventSource {
  static latest: FakeEventSource | null = null;
  onopen: ((event: Event) => unknown) | null = null;
  onerror: ((event: Event) => unknown) | null = null;
  readonly url: string;
  readonly withCredentials: boolean;
  closed = false;
  private listeners = new Map<string, ((event: MessageEvent<string>) => unknown)[]>();

  constructor(url: string | URL, init?: EventSourceInit) {
    this.url = String(url);
    this.withCredentials = init?.withCredentials ?? false;
    FakeEventSource.latest = this;
  }

  addEventListener(type: string, listener: EventListenerOrEventListenerObject): void {
    const callback = listener as (event: MessageEvent<string>) => unknown;
    const values = this.listeners.get(type) ?? [];
    values.push(callback);
    this.listeners.set(type, values);
  }

  close(): void {
    this.closed = true;
  }

  open(): void {
    this.onopen?.(new Event('open'));
  }

  fail(): void {
    this.onerror?.(new Event('error'));
  }

  snapshot(value: unknown): void {
    const event = new MessageEvent<string>('activity.changed', {
      data: JSON.stringify(value),
    });
    for (const listener of this.listeners.get('activity.changed') ?? []) listener(event);
  }
}

test('Activity request distinguishes unauthorized from origin unavailable', async () => {
  const original = globalThis.fetch;
  try {
    globalThis.fetch = async () => new Response(null, { status: 403 });
    await assert.rejects(
      readActivity('runner', 'Alpha', new AbortController().signal, 'session-1'),
      (error) => error instanceof ActivityRequestError && error.kind === 'unauthorized',
    );

    globalThis.fetch = async () => new Response(null, { status: 502 });
    await assert.rejects(
      readActivity('runner', 'Alpha', new AbortController().signal, 'session-1'),
      (error) => error instanceof ActivityRequestError && error.kind === 'origin-unavailable',
    );
  } finally {
    globalThis.fetch = original;
  }
});

test('Activity parser retains semantic session, transport and deferred-operation metadata', () => {
  const value = snapshot();
  value.sessions = [{
    session_id: 'session-1',
    started_at: 1,
    title: 'Checkout repair',
    last_activity: 8,
    resumed_from: 'session-0',
    context: {
      project: 'Alpha',
      repository: 'C:\\Canonical\\Alpha',
      execution_label: 'Windows PowerShell',
      client: {
        client: { name: 'ChatGPT', version: '1' },
        host_session_hash: 'host-hash',
      },
    },
    ending: null,
  }];
  value.transport = [{
    event_id: 'event-1',
    correlation_id: 'correlation-1',
    request_id: 'request-1',
    phase: 'provider_completed',
    observed_at: 7,
    provider: 'gitnexus',
    payload: {
      wire_sha256: 'wire',
      wire_bytes: 4,
      sha256: 'stored',
      bytes: 4,
      representation: 'decoded_json',
      job_id: null,
    },
  }];
  value.operations = [{
    operation_ref: 'operation-1',
    session_id: 'session-1',
    tool: 'fixture__deferred',
    started_at: 6,
    updated_at: 8,
    status: 'success',
    result: {
      wire_sha256: 'wire-result',
      wire_bytes: 3,
      sha256: 'stored-result',
      bytes: 3,
      representation: 'decoded_json',
      job_id: 'job-1',
    },
  }];

  const parsed = parseActivitySnapshot(value, 'Alpha', 'session-1');
  assert.equal(parsed.sessions[0].title, 'Checkout repair');
  assert.equal(parsed.sessions[0].resumed_from, 'session-0');
  assert.equal(parsed.sessions[0].context?.execution_label, 'Windows PowerShell');
  assert.equal(parsed.transport[0].phase, 'provider_completed');
  assert.equal(parsed.transport[0].provider, 'gitnexus');
  assert.equal(parsed.operations[0].result?.job_id, 'job-1');
});


test('complete diagnostic readers reconstruct paged evidence and reject gaps', async () => {
  const original = globalThis.fetch;
  const bytes = Uint8Array.from({ length: 70 * 1024 }, (_, index) => index % 251);
  const jobOutput = 'managed-job-output\n'.repeat(2500);
  try {
    globalThis.fetch = async (input) => {
      const url = new URL(String(input), 'http://activity.test');
      const offset = Number(url.searchParams.get('offset') ?? '0');
      const maxBytes = Number(url.searchParams.get('max_bytes') ?? String(16 * 1024));
      if (url.searchParams.has('payload')) {
        const end = Math.min(offset + maxBytes, bytes.length);
        return Response.json({
          kind: 'activity_payload_page',
          payload: 'payload-1',
          offset,
          next_offset: end,
          total_bytes: bytes.length,
          at_end: end === bytes.length,
          bytes: Array.from(bytes.slice(offset, end)),
        });
      }
      const end = Math.min(offset + maxBytes, jobOutput.length);
      return Response.json({
        kind: 'activity_job_page',
        job: { state: 'running', job: { job_id: 'job-1' } },
        output: {
          job_id: 'job-1',
          offset,
          next_offset: end,
          data: jobOutput.slice(offset, end),
          at_end: end === jobOutput.length,
        },
      });
    };

    const reconstructed = await readCompleteActivityPayload(
      'runner',
      'Alpha',
      'session-1',
      'payload-1',
      16 * 1024,
    );
    assert.equal(reconstructed.length, bytes.length);
    assert.deepEqual(reconstructed, bytes);

    const job = await readCompleteActivityJobOutput(
      'runner',
      'Alpha',
      'session-1',
      'job-1',
      4096,
    );
    assert.equal(job.output, jobOutput);

    globalThis.fetch = async () => Response.json({
      kind: 'activity_payload_page',
      payload: 'payload-1',
      offset: 1,
      next_offset: 2,
      total_bytes: 2,
      at_end: true,
      bytes: [1],
    });
    await assert.rejects(
      readCompleteActivityPayload('runner', 'Alpha', 'session-1', 'payload-1'),
      (error) => error instanceof ActivityRequestError && error.kind === 'data-incompatible',
    );
  } finally {
    globalThis.fetch = original;
  }
});
test('Activity purge client sends explicit bounded DELETE parameters only on demand', async () => {
  const original = globalThis.fetch;
  const requests: { url: URL; method?: string }[] = [];
  try {
    globalThis.fetch = async (input, init) => {
      requests.push({
        url: new URL(String(input), 'http://activity.test'),
        method: init?.method,
      });
      return new Response(JSON.stringify({ deleted: 2 }), {
        status: 200,
        headers: { 'Content-Type': 'application/json' },
      });
    };
    assert.equal(
      await purgeActivityHistory('runner', 'Alpha', { before: 12345 }),
      2,
    );
    assert.equal(requests.length, 1);
    assert.equal(requests[0].method, 'DELETE');
    assert.equal(requests[0].url.searchParams.get('project'), 'Alpha');
    assert.equal(requests[0].url.searchParams.get('purge_before'), '12345');
    assert.equal(requests[0].url.searchParams.has('purge_from'), false);
    assert.equal(requests[0].url.searchParams.has('purge_to'), false);
  } finally {
    globalThis.fetch = original;
  }
});

test('Console alone owns live invalidation while R7C history reads come from Runner TurnBundles', () => {
  const store = readFileSync('ui/src/app/store.ts', 'utf8');
  assert.match(store, /const historyView = \(view: string\): boolean => \['overview', 'console', 'handoff'\]\.includes\(view\)/);
  assert.match(store, /const historyLiveView = \(view: string\): boolean => view === 'console'/);
  assert.match(store, /historyLiveView\(previousView\) && !historyLiveView\(view\)/);
  assert.match(store, /const needsLiveConsole = historyLiveView\(view\) && !activityObserverLive/);
  assert.match(store, /void refreshRepositoryHistory\(\)/);
  assert.match(store, /'query_history'/);
  assert.match(store, /'read_log_item'/);
  assert.doesNotMatch(store, /view === 'activity'/);
});


test('Activity observer relies on EventSource reconnect and resumes without duplicate application', () => {
  const previous = globalThis.EventSource;
  Object.defineProperty(globalThis, 'EventSource', {
    configurable: true,
    writable: true,
    value: FakeEventSource,
  });
  try {
    const states: string[] = [];
    const applied: string[] = [];
    let lastGood = 'rev-1';
    const observer = observeActivity('runner', 'Alpha', 'session-1', 'rev-1', {
      onOpen: () => states.push('live'),
      onChanged: (value) => {
        lastGood = value.revision;
        applied.push(value.revision);
      },
      onReconnecting: () => states.push('reconnecting'),
      onDataIncompatible: () => states.push('data-incompatible'),
    });
    const source = FakeEventSource.latest!;
    assert.match(source.url, /project=Alpha/);
    assert.match(source.url, /after=rev-1/);
    assert.equal(source.withCredentials, true);

    source.open();
    source.fail();
    assert.equal(lastGood, 'rev-1');
    source.snapshot(snapshot('rev-1'));
    assert.equal(lastGood, 'rev-1');
    source.open();
    source.snapshot(snapshot('rev-2'));

    assert.deepEqual(states, ['live', 'reconnecting', 'live']);
    assert.deepEqual(applied, ['rev-2']);
    assert.equal(lastGood, 'rev-2');
    assert.equal(source.closed, false);
    observer.close();
    assert.equal(source.closed, true);
  } finally {
    Object.defineProperty(globalThis, 'EventSource', {
      configurable: true,
      writable: true,
      value: previous,
    });
  }
});

class FakeDesktopWebView {
  readonly posted: unknown[] = [];
  private readonly listeners: ((event: { data: unknown }) => void)[] = [];

  postMessage(message: unknown): void {
    this.posted.push(message);
    const request = message as { id: string; action: string };
    this.emit({
      type: 'developer.desktop.response',
      id: request.id,
      ok: true,
      result: request.action === 'activity.subscribe' ? { subscribed: true } : { unsubscribed: true },
    });
  }

  addEventListener(_type: 'message', handler: (event: { data: unknown }) => void): void {
    this.listeners.push(handler);
  }

  emit(data: unknown): void {
    for (const listener of this.listeners) listener({ data });
  }
}

test('Desktop Activity bridge contract is push-only with explicit subscribe/unsubscribe lifecycle', () => {
  const desktop = readFileSync('ui/src/app/desktop.ts', 'utf8');
  const bridge = readFileSync('desktop/Developer.Desktop/ActivityStreamBridge.cs', 'utf8');

  assert.match(desktop, /activitySubscriptions\.set\(subscriptionId, callbacks\)/);
  assert.match(desktop, /request<\{ subscribed: boolean \}>\('activity\.subscribe'/);
  assert.match(desktop, /request<\{ unsubscribed: boolean \}>\('activity\.unsubscribe'/);
  assert.match(desktop, /callbacks\.onChanged\(streamEvent\.data, streamEvent\.revision\)/);
  assert.match(desktop, /callbacks\.onReconnecting\(\)/);
  assert.match(bridge, /HttpCompletionOption\.ResponseHeadersRead/);
  assert.match(bridge, /Last-Event-ID/);
  assert.doesNotMatch(bridge, /PeriodicTimer|setInterval/);
});
