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
} from '../src/api/activity';
import {
  checkpointFreshness,
  providerDiagnostics,
  relativeAge,
} from '../src/features/activity/model';

test('Activity relative age labels remain compact and deterministic', () => {
  assert.equal(relativeAge(100_000, 100_500), '0s ago');
  assert.equal(relativeAge(100_000, 112_000), '12s ago');
  assert.equal(relativeAge(100_000, 400_000), '5m ago');
  assert.equal(relativeAge(100_000, 7_300_000), '2h ago');
});
function snapshot(revision = 'rev-1') {
  return {
    contract_version: 1,
    project: 'Alpha',
    repository: 'C:\\Canonical\\Alpha',
    revision,
    selected: 'session-1',
    current: 'session-1',
    sessions: [{ session_id: 'session-1', started_at: 1 }],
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
    live: true,
    degraded: false,
    enabled: true,
    ending: null,
    jobs: [],
    transport: [],
  };
}

test('Activity project/session identity accepts canonical path metadata differences', () => {
  const value = parseActivitySnapshot(snapshot(), 'Alpha', 'session-1');
  assert.equal(value.project, 'Alpha');
  assert.equal(value.repository, 'C:\\Canonical\\Alpha');
  assert.equal(value.spans[0].repository, '/mnt/c/Canonical/Alpha');
  assert.equal(value.checkpoints[0].repository, '/different/presentation/path');
});

test('Activity checkpoints preserve supported semantic kinds and reject unknown kinds', () => {
  const typed = snapshot();
  (typed.checkpoints[0] as typeof typed.checkpoints[0] & { kind?: string }).kind = 'verification';
  const parsed = parseActivitySnapshot(typed, 'Alpha', 'session-1');
  assert.equal(parsed.checkpoints[0].kind, 'verification');

  const invalid = snapshot();
  (invalid.checkpoints[0] as typeof invalid.checkpoints[0] & { kind?: string }).kind = 'other';
  assert.throws(
    () => parseActivitySnapshot(invalid, 'Alpha', 'session-1'),
    (error) => error instanceof ActivityRequestError && error.kind === 'data-incompatible',
  );
});

test('Activity view renders semantic checkpoint labels from kind', () => {
  const source = readFileSync('ui/src/features/activity/ActivityView.tsx', 'utf8');
  assert.match(source, /data-kind=\{item\.kind\}/);
  assert.match(source, /journalKindLabel\[item\.kind\]/);
});

test('Activity parser reports schema/project mismatch as data incompatible', () => {
  assert.throws(
    () => parseActivitySnapshot({ ...snapshot(), project: 'Beta' }, 'Alpha', 'session-1'),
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
    const event = new MessageEvent<string>('activity.snapshot', {
      data: JSON.stringify(value),
    });
    for (const listener of this.listeners.get('activity.snapshot') ?? []) listener(event);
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

test('checkpoint freshness reports missing, fresh, stale and unavailable independently of Activity availability', () => {
  assert.equal(checkpointFreshness([], 'plan-1').state, 'missing');
  const checkpoint = {
    checkpoint_id: 'checkpoint-1',
    session_id: 'session-1',
    sequence: 2,
    repository: '/repo',
    runner: 'runner',
    lease: 'lease',
    task_id: null,
    text: 'Verified focused behavior',
    created_at: 3,
    source_revisions: { plan: 'plan-1' },
  };
  assert.equal(checkpointFreshness([checkpoint], 'plan-1').state, 'fresh');
  assert.equal(checkpointFreshness([checkpoint], 'plan-2').state, 'stale');
  assert.equal(checkpointFreshness([checkpoint], null).state, 'unavailable');
});

test('provider diagnostics distinguish configured, ready, degraded and unavailable', () => {
  const providers = [
    {
      name: 'configured',
      configured_on_runner: true,
      enabled: true,
      readiness_state: 'not-probed',
      readiness_kind: 'lazy',
      projects: ['Alpha'],
      active_projects: [],
    },
    {
      name: 'ready',
      configured_on_runner: true,
      enabled: true,
      readiness_state: 'ready',
      readiness_kind: 'verified',
      projects: ['Alpha'],
      active_projects: [],
    },
    {
      name: 'degraded',
      configured_on_runner: true,
      enabled: true,
      readiness_state: 'not-probed',
      readiness_kind: 'lazy',
      projects: ['Alpha'],
      active_projects: [],
    },
    {
      name: 'unavailable',
      configured_on_runner: false,
      enabled: true,
      readiness_state: 'missing',
      readiness_kind: 'missing',
      projects: ['Alpha'],
      active_projects: [],
      remediation: 'Install provider',
    },
  ];
  const boundaries = [{
    event_id: 'failed-event',
    correlation_id: 'correlation',
    request_id: null,
    phase: 'provider_failed' as const,
    observed_at: 9,
    provider: 'degraded',
    payload: null,
  }];
  const states = Object.fromEntries(
    providerDiagnostics(providers, boundaries, 'Alpha').map(provider => [provider.name, provider.state]),
  );
  assert.deepEqual(states, {
    configured: 'configured',
    degraded: 'degraded',
    ready: 'ready',
    unavailable: 'unavailable',
  });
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

test('semantic Activity labels are primary while opaque identities remain diagnostic-only', () => {
  const source = readFileSync('ui/src/features/activity/ActivityView.tsx', 'utf8');
  assert.doesNotMatch(source, />Latest</);
  assert.doesNotMatch(source, />Previous</);
  assert.match(source, /sessionTitle\(session, props\.project \|\| 'Work Session'\)/);
  const identity = source.indexOf('Technical identity');
  const selectedHeading = source.indexOf('aria-label="Selected Work Session"');
  assert.ok(selectedHeading >= 0 && identity > selectedHeading);
  assert.match(source.slice(identity), />Session</);
});

test('Plan failure notice does not gate or replace the Activity timeline', () => {
  const source = readFileSync('ui/src/features/activity/ActivityPanel.tsx', 'utf8');
  const planNotice = source.indexOf('<Show when={state.planError}>');
  const activityView = source.indexOf('<ActivityView');
  assert.ok(planNotice >= 0);
  assert.ok(activityView > planNotice);
  const between = source.slice(planNotice, activityView);
  assert.match(between, /<\/Show>/);
  assert.doesNotMatch(between, /fallback=/);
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
      onSnapshot: (value) => {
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

test('Desktop Activity observer uses trusted push bridge and suppresses duplicate revisions', () => {
  const previousWindow = (globalThis as Record<string, unknown>).window;
  const bridge = new FakeDesktopWebView();
  Object.defineProperty(globalThis, 'window', {
    configurable: true,
    writable: true,
    value: { chrome: { webview: bridge } },
  });
  try {
    const states: string[] = [];
    const applied: string[] = [];
    const observer = observeActivity('runner', 'Alpha', 'session-1', 'rev-1', {
      onOpen: () => states.push('live'),
      onSnapshot: value => applied.push(value.revision),
      onReconnecting: () => states.push('reconnecting'),
      onDataIncompatible: () => states.push('data-incompatible'),
    });

    const subscribe = bridge.posted[0] as {
      action: string;
      payload: { subscription_id: string; after: string; runner: string; project: string };
    };
    assert.equal(subscribe.action, 'activity.subscribe');
    assert.equal(subscribe.payload.after, 'rev-1');
    assert.equal(subscribe.payload.runner, 'runner');
    assert.equal(subscribe.payload.project, 'Alpha');

    const emit = (state: string, revision?: string, data?: string) => bridge.emit({
      type: 'developer.desktop.event',
      event: {
        channel: 'activity',
        subscription_id: subscribe.payload.subscription_id,
        state,
        ...(revision ? { revision } : {}),
        ...(data ? { data } : {}),
      },
    });
    emit('open');
    emit('snapshot', 'rev-1', JSON.stringify(snapshot('rev-1')));
    emit('reconnecting');
    emit('open');
    emit('snapshot', 'rev-2', JSON.stringify(snapshot('rev-2')));

    assert.deepEqual(states, ['live', 'reconnecting', 'live']);
    assert.deepEqual(applied, ['rev-2']);

    observer.close();
    const unsubscribe = bridge.posted.at(-1) as { action: string; payload: { subscription_id: string } };
    assert.equal(unsubscribe.action, 'activity.unsubscribe');
    assert.equal(unsubscribe.payload.subscription_id, subscribe.payload.subscription_id);
  } finally {
    if (previousWindow === undefined) {
      Reflect.deleteProperty(globalThis, 'window');
    } else {
      Object.defineProperty(globalThis, 'window', {
        configurable: true,
        writable: true,
        value: previousWindow,
      });
    }
  }
});
