import {
  For,
  Show,
  createEffect,
  createMemo,
  createSignal,
  onCleanup,
} from 'solid-js';
import type { JSX } from 'solid-js';
import { Button } from '../../design/primitives/Button';
import {
  callTitle,
  activityTextDirection,
  activityTurnGroups,
  checkpointFreshness,
  duration,
  journalKindLabel,
  newestFirst,
  overlapCounts,
  providerDiagnostics,
  relativeAge,
  sessionPresentation,
  sessionTitle,
  statusLabel,
} from './model';
import type {
  ActivityCheckpoint,
  ActivityConnection,
  ActivityEnding,
  ActivityJob,
  ActivityJournalKind,
  ActivityOperation,
  ActivitySession,
  ActivitySpan,
  ActivityTurn,
  ActivityTask,
  ActivityTransportBoundary,
  ProviderInventory,
} from './model';
import './activity.css';

interface ProgressItem {
  id: string;
  sequence: number;
  turn_id: string | null;
  task_id: string | null;
  kind: ActivityJournalKind;
  text: string;
  continuation_of: string | null;
  continuation_count: number;
  created_at: number;
}

function coalesceProgress(items: ProgressItem[]): ProgressItem[] {
  const coalesced: ProgressItem[] = [];
  for (const item of items) {
    const prior = coalesced[coalesced.length - 1];
    if (
      item.continuation_of &&
      prior?.continuation_of === item.continuation_of &&
      prior.turn_id === item.turn_id &&
      prior.task_id === item.task_id
    ) {
      prior.continuation_count += item.continuation_count;
      continue;
    }
    coalesced.push({ ...item });
  }
  return coalesced;
}

interface PayloadPage {
  payload: string;
  offset: number;
  next_offset: number;
  total_bytes: number;
  at_end: boolean;
  bytes: number[];
}

type DiagnosticRead = {
  kind: 'payload';
  owner: string;
  id: string;
  bytes: number[];
  next: number;
  total: number;
  atEnd: boolean;
};

type DiagnosticError = {
  owner: string;
  message: string;
};

function diagnosticProgress(value: DiagnosticRead): string {
  if (value.atEnd) return 'Complete evidence loaded.';
  return `${value.bytes.length.toLocaleString()} of ${value.total.toLocaleString()} bytes loaded.`;
}

function basename(path: string): string {
  return path.split(/[\\/]/).filter(Boolean).pop() ?? path;
}

function phaseLabel(phase: string): string {
  const labels: Record<string, string> = {
    edge_received: 'Edge received request',
    edge_forwarded: 'Edge forwarded request',
    runner_received: 'Runner received request',
    runner_dispatch: 'Runner dispatched work',
    provider_running: 'Provider started',
    provider_completed: 'Provider completed',
    provider_failed: 'Provider call failed',
    cancelled: 'Call cancelled',
    response_serialized: 'Response serialized',
    response_unconfirmed: 'Response delivery unconfirmed',
    edge_returned: 'Edge returned response',
  };
  return labels[phase] ?? phase.replaceAll('_', ' ');
}

function endingLabel(ending?: ActivityEnding | null): string {
  if (!ending) return 'Completion unknown';
  const labels: Record<string, string> = {
    completed: 'Completed',
    completed_open: 'Completed · open findings',
    cancelled: 'Cancelled',
    interrupted: 'Interrupted',
    failed: 'Failed',
    released_unknown: 'Released · completion unknown',
  };
  return labels[ending.outcome] ?? 'Ended · completion unknown';
}

export function ActivityView(props: {
  project: string;
  repository: string;
  sessions: ActivitySession[];
  session: string | null;
  spans: ActivitySpan[];
  checkpoints: ActivityCheckpoint[];
  transport: ActivityTransportBoundary[];
  operations: ActivityOperation[];
  turns: ActivityTurn[];
  providers: ProviderInventory[];
  providerError?: string | null;
  tasks: ActivityTask[];
  planRevision?: string | null;
  connection: ActivityConnection;
  modelActivityEnabled: boolean;
  taskFilter: string;
  degradation?: string | null;
  live?: boolean;
  ending?: ActivityEnding | null;
  jobs?: ActivityJob[];
  exporting?: boolean;
  sessionsHasMore?: boolean;
  historyHasMore?: boolean;
  onSession: (session: string) => void;
  onMoreSessions: () => void;
  onMoreHistory: () => void;
  onTaskFilter: (task: string) => void;
  onPlan: (task: string) => void;
  onPayload: (payload: string, offset: number) => Promise<PayloadPage>;
  onExport: () => void;
  onDelete: () => void;
  onPurge: (request: { before?: number; from?: number; to?: number }) => Promise<number>;
  ownerControls?: JSX.Element;
}): JSX.Element {
  const [follow, setFollow] = createSignal(true);
  const [unseen, setUnseen] = createSignal(0);
  const [selected, setSelected] = createSignal<string | null>(null);
  const [now, setNow] = createSignal(Date.now());
  const [focused, setFocused] = createSignal(false);
  const [diagnosticOwner, setDiagnosticOwner] = createSignal<string | null>(null);
  const [diagnostic, setDiagnostic] = createSignal<DiagnosticRead | null>(null);
  const [diagnosticLoading, setDiagnosticLoading] = createSignal<string | null>(null);
  const [diagnosticError, setDiagnosticError] = createSignal<DiagnosticError | null>(null);
  const [purgeFrom, setPurgeFrom] = createSignal('');
  const [purgeTo, setPurgeTo] = createSignal('');
  const [purgeStatus, setPurgeStatus] = createSignal<string | null>(null);
  const [purging, setPurging] = createSignal(false);
  const payloadTriggers = new Map<string, HTMLButtonElement>();

  let timeline!: HTMLDivElement;
  let dialog!: HTMLDialogElement;
  let workspace!: HTMLElement;
  let focusButton!: HTMLButtonElement;

  const spans = createMemo(() =>
    newestFirst(
      props.spans.filter(
        span => span.repository === props.repository && span.session_id === props.session,
      ),
    ),
  );
  const progressItems = createMemo<ProgressItem[]>(() =>
    coalesceProgress(
      props.checkpoints
        .filter(
          item => item.repository === props.repository && item.session_id === props.session,
        )
        .map(item => ({
          id: item.checkpoint_id,
          sequence: item.sequence,
          turn_id: item.turn_id ?? null,
          task_id: item.task_id,
          kind: item.kind ?? 'milestone',
          text: item.text,
          continuation_of: item.continuation_of ?? null,
          continuation_count: 1,
          created_at: item.created_at,
        }))
        .sort((a, b) => b.created_at - a.created_at || b.sequence - a.sequence),
    ),
  );
  const selectedSpan = createMemo(() => spans().find(span => span.span_id === selected()));
  const running = createMemo(() => spans().filter(span => span.status === 'running'));
  const parallel = createMemo(() => overlapCounts(spans()));
  const live = () => props.live ?? props.connection === 'live';
  const head = createMemo(() =>
    sessionPresentation(
      props.connection,
      live(),
      spans(),
      props.jobs ?? [],
      props.ending,
    ),
  );
  const visibleProgress = createMemo(() =>
    progressItems().filter(item => !props.taskFilter || item.task_id === props.taskFilter),
  );
  const turnGroups = createMemo(() => {
    const groups = activityTurnGroups(
      props.turns,
      spans().filter(span => !props.taskFilter || span.task_id === props.taskFilter),
      props.checkpoints.filter(
        item =>
          item.repository === props.repository
          && item.session_id === props.session
          && (item.kind ?? 'milestone') !== 'handoff'
          && (!props.taskFilter || item.task_id === props.taskFilter),
      ),
      props.taskFilter
        ? []
        : props.operations.filter(operation => operation.session_id === props.session),
    );
    if (!props.taskFilter) return groups;
    return groups.filter(group =>
      group.activity.length
      + group.execution.length
      + group.learning.length
      + group.checkpoints.length
      + group.operations.length > 0,
    );
  });
  const sessionHandoff = createMemo(() =>
    progressItems().find(item => !item.continuation_of && item.kind === 'handoff'),
  );
  const progressForTurn = (turnId: string | null) =>
    visibleProgress().filter(item => item.turn_id === turnId && item.kind !== 'handoff');
  const task = (id: string) => props.tasks.find(candidate => candidate.id === id);
  const currentSession = () =>
    props.sessions.find(session => session.session_id === props.session);
  const latestTurn = createMemo(() =>
    props.turns.reduce<ActivityTurn | undefined>(
      (latest, turn) => !latest || turn.started_at > latest.started_at ? turn : latest,
      undefined,
    ),
  );
  const currentTask = createMemo(() => {
    const inProgress = props.tasks.filter(candidate => candidate.status === 'in_progress');
    return inProgress.length === 1 ? inProgress[0] : undefined;
  });
  const freshness = createMemo(() =>
    checkpointFreshness(props.checkpoints, props.planRevision),
  );
  const providerStates = createMemo(() =>
    providerDiagnostics(props.providers, props.transport, props.project),
  );
  const resumedFrom = createMemo(() => {
    const id = currentSession()?.resumed_from;
    return id ? props.sessions.find(session => session.session_id === id) : undefined;
  });

async function purgeHistory(
    request: { before?: number; from?: number; to?: number },
    label: string,
  ): Promise<void> {
    if (!window.confirm(`Delete Activity history ${label}? Live sessions, tasks, code, Runner Memory, and managed job output are kept.`)) return;
    setPurging(true);
    setPurgeStatus(null);
    try {
      const deleted = await props.onPurge(request);
      setPurgeStatus(`Deleted ${deleted} recorded Work Session${deleted === 1 ? '' : 's'}.`);
    } catch (cause) {
      setPurgeStatus(cause instanceof Error ? cause.message : 'Activity cleanup failed.');
    } finally {
      setPurging(false);
    }
  }

  function customRange(): { from: number; to: number } | null {
    const from = new Date(purgeFrom()).getTime();
    const to = new Date(purgeTo()).getTime();
    if (!Number.isFinite(from) || !Number.isFinite(to) || from >= to) return null;
    return { from, to };
  }
  let clock: ReturnType<typeof setInterval> | undefined;
  createEffect(() => {
    if (clock) clearInterval(clock);
    clock = undefined;
    if (live() && props.connection === 'live') {
      setNow(Date.now());
      clock = setInterval(() => setNow(Date.now()), 1000);
    }
  });

  const latest = () => {
    setFollow(true);
    setUnseen(0);
    if (timeline) timeline.scrollTop = 0;
  };

  let previousSession: string | null | undefined;
  let previousSeq = 0;
  let savedTop = 0;
  let savedHeight = 0;
  createEffect(() => {
    const session = props.session;
    const feed = progressItems();
    const seq = Math.max(0, ...feed.map(item => item.sequence));
    if (session !== previousSession) {
      previousSession = session;
      previousSeq = seq;
      setFollow(true);
      setUnseen(0);
      setSelected(null);
      setDiagnosticOwner(null);
      setDiagnostic(null);
      setDiagnosticLoading(null);
      setDiagnosticError(null);
      if (dialog?.open) dialog.close();
      queueMicrotask(latest);
    } else if (seq > previousSeq) {
      if (follow()) queueMicrotask(latest);
      else {
        setUnseen(count => count + feed.filter(item => item.sequence > previousSeq).length);
        const top = savedTop;
        const height = savedHeight;
        queueMicrotask(() => {
          timeline.scrollTop = top + timeline.scrollHeight - height;
          savedTop = timeline.scrollTop;
          savedHeight = timeline.scrollHeight;
        });
      }
      previousSeq = seq;
    }
    queueMicrotask(() => {
      if (timeline) {
        savedTop = timeline.scrollTop;
        savedHeight = timeline.scrollHeight;
      }
    });
  });

  const onScroll = () => {
    savedTop = timeline.scrollTop;
    savedHeight = timeline.scrollHeight;
    const atHead = timeline.scrollTop <= 1;
    setFollow(atHead);
    if (atHead) setUnseen(0);
  };

  const inspect = (span: ActivitySpan) => {
    setSelected(span.span_id);
    if (!dialog.open) dialog.showModal();
  };

  const closePayload = (owner: string, restoreFocus = true) => {
    if (diagnosticOwner() !== owner) return;
    setDiagnosticOwner(null);
    setDiagnostic(null);
    setDiagnosticLoading(null);
    setDiagnosticError(null);
    if (restoreFocus) {
      queueMicrotask(() => payloadTriggers.get(owner)?.focus({ preventScroll: true }));
    }
  };

  const readPayload = async (owner: string, payload: string) => {
    setDiagnosticOwner(owner);
    setDiagnostic(null);
    setDiagnosticLoading(owner);
    setDiagnosticError(null);
    try {
      const page = await props.onPayload(payload, 0);
      if (diagnosticOwner() !== owner) return;
      setDiagnostic({
        kind: 'payload',
        owner,
        id: payload,
        bytes: [...page.bytes],
        next: page.next_offset,
        total: page.total_bytes,
        atEnd: page.at_end,
      });
    } catch (cause) {
      if (diagnosticOwner() !== owner) return;
      setDiagnosticError({
        owner,
        message: cause instanceof Error ? cause.message : 'Payload evidence is unavailable.',
      });
    } finally {
      if (diagnosticOwner() === owner) setDiagnosticLoading(null);
    }
  };

  const togglePayload = (owner: string, payload: string) => {
    if (diagnosticOwner() === owner) closePayload(owner);
    else void readPayload(owner, payload);
  };

  const loadMoreDiagnostic = async (owner: string) => {
    const value = diagnostic();
    if (!value || value.owner !== owner || value.atEnd) return;
    setDiagnosticLoading(owner);
    setDiagnosticError(null);
    try {
      const page = await props.onPayload(value.id, value.next);
      if (diagnosticOwner() !== owner) return;
      setDiagnostic({
        ...value,
        bytes: [...value.bytes, ...page.bytes],
        next: page.next_offset,
        total: page.total_bytes,
        atEnd: page.at_end,
      });
    } catch (cause) {
      if (diagnosticOwner() !== owner) return;
      setDiagnosticError({
        owner,
        message: cause instanceof Error ? cause.message : 'More diagnostic evidence is unavailable.',
      });
    } finally {
      if (diagnosticOwner() === owner) setDiagnosticLoading(null);
    }
  };

  const diagnosticText = createMemo(() => {
    const value = diagnostic();
    return value ? new TextDecoder().decode(Uint8Array.from(value.bytes)) : '';
  });

  let restoreInert: (() => void) | undefined;
  const exitFocus = () => {
    setFocused(false);
    restoreInert?.();
    restoreInert = undefined;
    focusButton?.focus({ preventScroll: true });
  };
  const enterFocus = () => {
    const siblings: { element: HTMLElement; inert: boolean }[] = [];
    let branch: HTMLElement = workspace;
    while (branch.parentElement) {
      for (const element of Array.from(branch.parentElement.children)) {
        if (element !== branch && element instanceof HTMLElement) {
          siblings.push({ element, inert: element.inert });
          element.inert = true;
        }
      }
      branch = branch.parentElement;
    }
    restoreInert = () =>
      siblings.forEach(({ element, inert }) => {
        element.inert = inert;
      });
    setFocused(true);
    queueMicrotask(() => workspace.focus({ preventScroll: true }));
  };

  onCleanup(() => {
    if (clock) clearInterval(clock);
    restoreInert?.();
    if (dialog?.open) dialog.close();
  });


  const spanRows = (items: ActivitySpan[]) => (
    <ol class="activity-list activity-turn-records">
      <For each={items}>
        {span => (
          <li class="activity-row" data-status={span.status} data-span-id={span.span_id}>
            <time
              class="rr-machine"
              dir="ltr"
              datetime={new Date(span.started_at).toISOString()}
              title={new Date(span.started_at).toISOString()}
            >
              {new Date(span.started_at).toLocaleTimeString([], { hour12: false })} · {relativeAge(span.started_at, now())}
            </time>
            <div class="activity-call">
              <button
                class="activity-inspect"
                onClick={() => inspect(span)}
                aria-label={`${callTitle(span)} — inspect call diagnostics, ${statusLabel[span.status]}`}
              >
                <strong>{callTitle(span)}</strong>
              </button>
              <p class="activity-narrative">
                <span dir={activityTextDirection(span.summary)}>{span.summary}</span>
                <Show when={span.detail}>
                  {detail => <> · <span dir={activityTextDirection(detail())}>{detail()}</span></>}
                </Show>
              </p>
              <div class="activity-context">
                <span>{span.tool}{span.action ? ' · ' + span.action : ''}</span>
                <Show when={span.task_id}>
                  {id => (
                    <button class="activity-task-link" onClick={() => props.onPlan(id())}>
                      {span.plan_progress?.task?.name ?? task(id())?.name ?? 'Recorded Task'} · View in Plan
                    </button>
                  )}
                </Show>
                <Show when={(parallel().get(span.span_id) ?? 0) > 0}>
                  <span>Overlaps {parallel().get(span.span_id)} calls</span>
                </Show>
              </div>
            </div>
            <div class="activity-outcome">
              <span>
                {span.status === 'running' && props.connection !== 'live'
                  ? 'Running at last observation'
                  : statusLabel[span.status]}
              </span>
              <span>
                {duration(span, now())}
                {span.status === 'running' ? ' elapsed' : ''}
              </span>
            </div>
          </li>
        )}
      </For>
    </ol>
  );

  const checkpointRows = (items: ProgressItem[]) => (
    <ol class="activity-list activity-turn-records">
      <For each={items}>
        {item => (
          <li
            class="activity-row activity-row--checkpoint"
            classList={{ 'activity-row--continuation': !!item.continuation_of }}
            data-checkpoint-id={item.id}
            data-kind={item.kind}
            data-continuation={item.continuation_of ? 'true' : 'false'}
          >
            <time
              class="rr-machine"
              dir="ltr"
              datetime={new Date(item.created_at).toISOString()}
            >
              {new Date(item.created_at).toLocaleTimeString([], { hour12: false })} · {relativeAge(item.created_at, now())}
            </time>
            <div>
              <div class="activity-context">
                <strong>
                  {item.continuation_of
                    ? 'Continuing current work'
                    : journalKindLabel[item.kind]}
                </strong>
                <Show when={item.task_id}>
                  {id => (
                    <button class="activity-task-link" onClick={() => props.onPlan(id())}>
                      {task(id())?.name ?? 'Recorded Task'} · View in Plan
                    </button>
                  )}
                </Show>
              </div>
              <Show
                when={item.continuation_of}
                fallback={<p class="activity-checkpoint" dir={activityTextDirection(item.text)}>{item.text}</p>}
              >
                <div class="activity-continuation">
                  <blockquote dir={activityTextDirection(item.text)}>{item.text}</blockquote>
                  <p>
                    {item.continuation_count === 1
                      ? 'Still current · confirmed before this operation'
                      : `Still current · confirmed across ${item.continuation_count} operations`}
                  </p>
                </div>
              </Show>
            </div>
          </li>
        )}
      </For>
    </ol>
  );

  const operationRows = (items: ActivityOperation[]) => (
    <ul class="activity-operation-list activity-turn-records">
      <For each={items}>
        {operation => (
          <li>
            <strong>{operation.tool}</strong>
            <span>{operation.status}</span>
            <span>Updated {new Date(operation.updated_at).toLocaleString()}</span>
            <Show when={operation.result?.job_id}>
              <span>Output available in Runs</span>
            </Show>
          </li>
        )}
      </For>
    </ul>
  );
  return (
    <section
      ref={workspace}
      class="activity-workspace"
      classList={{ 'activity-workspace--focused': focused() }}
      aria-label="Repository activity"
      tabindex="-1"
      onKeyDown={event => {
        if (event.key === 'Escape' && focused() && !dialog.open) {
          event.preventDefault();
          exitFocus();
        }
      }}
    >
      <div class="activity-heading">
        <div>
          <span class="activity-kicker">Repository</span>
          <h2>{props.project || basename(props.repository)}</h2>
          <p class="activity-orientation">
            Activity · newest first ·{' '}
            {props.connection === 'history' ? 'recorded activity' : 'live activity'}
          </p>
        </div>
        <div class="activity-heading-actions">
          {props.ownerControls}
          <button
            ref={focusButton}
            class="rr-button"
            onClick={() => focused() ? exitFocus() : enterFocus()}
            aria-pressed={focused()}
          >
            {focused() ? 'Exit focused Activity' : 'Focus Activity'}
          </button>
        </div>
      </div>

      <Show when={props.degradation}>
        <p class="activity-notice" role="alert">
          {props.degradation} Tool execution continues; recorded activity may be incomplete.
        </p>
      </Show>

      <div class="activity-controls">
        <label>
          Work session
          <select
            value={props.session ?? ''}
            onChange={event => props.onSession(event.currentTarget.value)}
          >
            <Show when={!props.sessions.length}>
              <option value="">No recorded Work Sessions</option>
            </Show>
            <For each={props.sessions}>
              {session => (
                <option value={session.session_id}>
                  {sessionTitle(session, props.project || 'Work Session')} ·{' '}
                  {endingLabel(session.ending)} ·{' '}
                  {new Date(session.last_activity ?? session.started_at).toLocaleString()}
                </option>
              )}
            </For>
          </select>
        </label>
        <Show when={props.sessionsHasMore}>
          <Button onClick={props.onMoreSessions}>Load older Work Sessions</Button>
        </Show>
      </div>

      <div class="activity-semantic-head" aria-label="Selected Work Session">
        <div>
          <span class="activity-kicker">Work Session</span>
          <h3>{sessionTitle(currentSession(), props.project || 'Work Session')}</h3>
          <Show
            when={latestTurn()?.objective?.trim() || currentSession()?.objective?.trim()}
            fallback={<p>No objective was recorded for this Work Session.</p>}
          >
            {objective => <p>{objective()}</p>}
          </Show>
        </div>
        <div class="activity-semantic-meta">
          <span data-state={props.connection}>{head().label}</span>
          <span>{props.modelActivityEnabled ? 'Model Activity on' : 'Model Activity off'}</span>
          <Show when={currentSession()?.last_activity}>
            {value => <span>Last activity {new Date(value()).toLocaleString()}</span>}
          </Show>
        </div>
        <p>{head().detail}</p>
        <Show when={!props.modelActivityEnabled}>
          <p class="activity-resume">
            Model Activity is off. Existing Journal history remains readable; new semantic entries
            and continuity are paused. Mechanical telemetry continues in Session diagnostics.
          </p>
        </Show>
        <Show when={resumedFrom()}>
          {prior => (
            <p class="activity-resume">
              Continues the same host conversation after{' '}
              <strong>{sessionTitle(prior(), 'an earlier Work Session')}</strong>.
            </p>
          )}
        </Show>
        <Show when={sessionHandoff()}>
          {handoff => (
            <div class="activity-handoff" aria-label="Work Session handoff">
              <div class="activity-handoff__head">
                <span class="activity-kicker">Handoff</span>
                <Show when={handoff().task_id}>
                  {id => (
                    <button class="activity-task-link" onClick={() => props.onPlan(id())}>
                      {task(id())?.name ?? 'Recorded Task'} · View in Plan
                    </button>
                  )}
                </Show>
              </div>
              <p dir={activityTextDirection(handoff().text)}>{handoff().text}</p>
            </div>
          )}
        </Show>
        <Show when={currentTask()}>
          {planTask => (
            <div class="activity-current-task">
              <span>Current Task</span>
              <button onClick={() => props.onPlan(planTask().id)}>{planTask().name}</button>
            </div>
          )}
        </Show>
      </div>

      <div class="activity-follow">
        <p role="status" aria-live="polite">
          {follow()
            ? 'Following latest Journal'
            : 'Reading Journal history' + (unseen() ? ' · ' + unseen() + ' newer entries' : '')}
        </p>
        <Show when={!follow()}>
          <Button onClick={latest}>Show newer Journal entries</Button>
        </Show>
        <Show when={props.historyHasMore}>
          <Button onClick={props.onMoreHistory}>Load older Journal</Button>
        </Show>
      </div>

      <div
        class="activity-timeline"
        ref={timeline}
        onScroll={onScroll}
        role="region"
        aria-label="Work Session turns"
        tabindex="0"
      >
        <Show
          when={turnGroups().length}
          fallback={
            <div class="activity-empty">
              <h3>
                {props.taskFilter && progressItems().length
                  ? 'No activity recorded for this Task'
                  : 'No activity recorded'}
              </h3>
              <p>
                {!props.modelActivityEnabled
                  ? 'Model Activity is off. Mechanical telemetry remains available in Session diagnostics.'
                  : props.taskFilter && progressItems().length
                    ? 'This Work Session has Journal history, but none is associated with the selected Task.'
                    : 'Turn records appear as Activity, Execution, Learning, and semantic checkpoints.'}
              </p>
              <Show when={props.taskFilter}>
                <Button onClick={() => props.onTaskFilter('')}>Show all Journal entries</Button>
              </Show>
            </div>
          }
        >
          <div class="activity-tree">
            <For each={turnGroups()}>
              {(group, index) => {
                const checkpoints = () => progressForTurn(group.turn_id);
                const recordCount = () =>
                  group.activity.length
                  + group.execution.length
                  + group.learning.length
                  + group.operations.length
                  + checkpoints().length;
                return (
                  <details
                    class="activity-turn"
                    classList={{ 'activity-turn--unassigned': group.unassigned }}
                    open={index() === 0 && !group.unassigned}
                    data-turn-id={group.turn_id ?? 'unassigned'}
                  >
                    <summary>
                      <span class="activity-turn-summary-main">
                        <strong>{group.label}</strong>
                        <Show when={group.started_at > 0}>
                          <time datetime={new Date(group.started_at).toISOString()}>
                            {new Date(group.started_at).toLocaleString()}
                          </time>
                        </Show>
                      </span>
                      <span class="activity-turn-summary-meta">
                        {recordCount()} record{recordCount() === 1 ? '' : 's'}
                      </span>
                    </summary>
                    <div class="activity-turn-body">
                      <Show when={group.objective}>
                        {objective => <p class="activity-turn-objective">{objective()}</p>}
                      </Show>

                      <Show when={group.activity.length}>
                        <section class="activity-turn-section" aria-label="Activity">
                          <h4>Activity</h4>
                          {spanRows(group.activity)}
                        </section>
                      </Show>

                      <Show when={group.execution.length || group.operations.length}>
                        <section class="activity-turn-section" aria-label="Execution">
                          <h4>Execution</h4>
                          <Show when={group.execution.length}>{spanRows(group.execution)}</Show>
                          <Show when={group.operations.length}>{operationRows(group.operations)}</Show>
                        </section>
                      </Show>

                      <Show when={group.learning.length}>
                        <section class="activity-turn-section" aria-label="Learning">
                          <h4>Learning</h4>
                          {spanRows(group.learning)}
                        </section>
                      </Show>

                      <Show when={checkpoints().length}>
                        <section class="activity-turn-section" aria-label="Semantic checkpoints">
                          <h4>Semantic checkpoints</h4>
                          {checkpointRows(checkpoints())}
                        </section>
                      </Show>

                      <Show when={recordCount() === 0}>
                        <p class="activity-diagnostic-muted">
                          This Turn is recorded, but its child records have not been loaded in the current history page.
                        </p>
                      </Show>
                    </div>
                  </details>
                );
              }}
            </For>
          </div>
        </Show>
      </div>

      <details class="activity-diagnostics">
        <summary>Session diagnostics</summary>
        <div class="activity-diagnostics__body">
          <div class="activity-owner-actions">
            <Button disabled={!props.session || props.exporting} onClick={props.onExport}>
              {props.exporting ? 'Building diagnostics…' : 'Export diagnostics'}
            </Button>
            <Button
              disabled={!props.session || props.live || running().length > 0}
              onClick={props.onDelete}
            >
              Delete Work Session
            </Button>
          </div>
<div class="activity-owner-actions">
            <Button
              disabled={purging()}
              onClick={() => void purgeHistory(
                { before: Date.now() - 24 * 60 * 60 * 1000 },
                'older than 1 day',
              )}
            >
              Delete older than 1 day
            </Button>
            <Button
              disabled={purging()}
              onClick={() => void purgeHistory(
                { before: Date.now() - 30 * 24 * 60 * 60 * 1000 },
                'older than 30 days',
              )}
            >
              Delete older than 30 days
            </Button>
            <label>
              From
              <input
                type="datetime-local"
                value={purgeFrom()}
                onInput={event => setPurgeFrom(event.currentTarget.value)}
              />
            </label>
            <label>
              To
              <input
                type="datetime-local"
                value={purgeTo()}
                onInput={event => setPurgeTo(event.currentTarget.value)}
              />
            </label>
            <Button
              disabled={purging() || customRange() === null}
              onClick={() => {
                const range = customRange();
                if (range) void purgeHistory(range, 'in the selected date range');
              }}
            >
              Delete custom range
            </Button>
          </div>
          <Show when={purgeStatus()}>
            {status => <p class="activity-diagnostic-muted">{status()}</p>}
          </Show>


          <section aria-labelledby="activity-continuity-title">
            <h3 id="activity-continuity-title">Continuity</h3>
            <div class="activity-diagnostic-status" data-state={freshness().state}>
              <strong>{freshness().label}</strong>
              <p>{freshness().detail}</p>
            </div>
          </section>

          <section aria-labelledby="activity-providers-title">
            <h3 id="activity-providers-title">Providers</h3>
            <Show
              when={providerStates().length}
              fallback={
                <p class="activity-diagnostic-muted">
                  {props.providerError
                    ? 'Provider inventory is temporarily unavailable; Activity evidence remains connected independently.'
                    : 'No provider capabilities are configured for this repository context.'}
                </p>
              }
            >
              <ul class="activity-provider-list">
                <For each={providerStates()}>
                  {provider => (
                    <li data-state={provider.state}>
                      <div>
                        <strong>{provider.name}</strong>
                        <span>{provider.label}</span>
                      </div>
                      <p>{provider.detail}</p>
                    </li>
                  )}
                </For>
              </ul>
            </Show>
          </section>

          <section aria-labelledby="activity-boundaries-title">
            <h3 id="activity-boundaries-title">Request and provider boundaries</h3>
            <Show
              when={props.transport.length}
              fallback={<p class="activity-diagnostic-muted">No transport boundary evidence was recorded for this work segment.</p>}
            >
              <ol class="activity-boundary-list">
                <For each={props.transport}>
                  {boundary => (
                    <li>
                      <div class="activity-boundary-main">
                        <strong>{phaseLabel(boundary.phase)}</strong>
                        <span>{new Date(boundary.observed_at).toLocaleTimeString([], { hour12: false })} · {relativeAge(boundary.observed_at, now())}</span>
                        <Show when={boundary.provider}>
                          {provider => <span>Provider: {provider()}</span>}
                        </Show>
                        <Show when={boundary.http_status}>
                          {http => <span>HTTP {http()}</span>}
                        </Show>
                      </div>
                      <Show when={boundary.payload}>
                        {payload => (
                          <>
                            <div class="activity-boundary-actions">
                              <span>{payload().wire_bytes.toLocaleString()} wire bytes · {payload().representation}</span>
                              <Show when={payload().sha256}>
                                {digest => (
                                  <Button
                                    ref={element => payloadTriggers.set(boundary.event_id, element)}
                                    aria-expanded={diagnosticOwner() === boundary.event_id}
                                    disabled={diagnosticLoading() === boundary.event_id}
                                    onClick={() => togglePayload(boundary.event_id, digest())}
                                  >
                                    {diagnosticLoading() === boundary.event_id
                                      ? 'Loading exact payload…'
                                      : diagnosticOwner() === boundary.event_id
                                        ? 'Hide exact payload'
                                        : 'View exact payload'}
                                  </Button>
                                )}
                              </Show>
                              <Show when={payload().job_id}>
                                <span>Managed job output is available in Runs.</span>
                              </Show>
                            </div>
                            <Show when={diagnosticOwner() === boundary.event_id && payload().sha256}>
                              {digest => (
                                <div
                                  class="activity-payload-disclosure"
                                  role="region"
                                  aria-label={`Exact stored payload for ${phaseLabel(boundary.phase)}`}
                                  onKeyDown={event => {
                                    if (event.key === 'Escape') {
                                      event.preventDefault();
                                      closePayload(boundary.event_id);
                                    }
                                  }}
                                >
                                  <div class="activity-payload-disclosure__head">
                                    <div>
                                      <strong>Exact stored payload</strong>
                                      <p class="rr-machine" dir="ltr">{digest()}</p>
                                    </div>
                                    <Button onClick={() => closePayload(boundary.event_id)}>
                                      Close payload
                                    </Button>
                                  </div>

                                  <Show
                                    when={
                                      diagnosticLoading() === boundary.event_id
                                      && diagnostic()?.owner !== boundary.event_id
                                    }
                                  >
                                    <p class="activity-diagnostic-muted" role="status">
                                      Loading the exact stored bytes…
                                    </p>
                                  </Show>

                                  <Show
                                    when={
                                      diagnosticError()?.owner === boundary.event_id
                                        ? diagnosticError()
                                        : null
                                    }
                                  >
                                    {failure => (
                                      <div class="activity-payload-disclosure__error">
                                        <p role="alert">{failure().message}</p>
                                        <Button
                                          disabled={diagnosticLoading() === boundary.event_id}
                                          onClick={() => void readPayload(boundary.event_id, digest())}
                                        >
                                          Retry
                                        </Button>
                                      </div>
                                    )}
                                  </Show>

                                  <Show
                                    when={
                                      diagnostic()?.owner === boundary.event_id
                                        ? diagnostic()
                                        : null
                                    }
                                  >
                                    {value => (
                                      <>
                                        <pre tabindex="0">{diagnosticText()}</pre>
                                        <div class="activity-payload-disclosure__footer">
                                          <p class="activity-diagnostic-muted">
                                            {diagnosticProgress(value())}
                                          </p>
                                          <Show when={!value().atEnd}>
                                            <Button
                                              disabled={diagnosticLoading() === boundary.event_id}
                                              onClick={() => void loadMoreDiagnostic(boundary.event_id)}
                                            >
                                              {diagnosticLoading() === boundary.event_id
                                                ? 'Loading…'
                                                : 'Load next page'}
                                            </Button>
                                          </Show>
                                        </div>
                                      </>
                                    )}
                                  </Show>
                                </div>
                              )}
                            </Show>
                          </>
                        )}
                      </Show>
                    </li>
                  )}
                </For>
              </ol>
            </Show>
          </section>


          <section aria-labelledby="activity-identity-title">
            <h3 id="activity-identity-title">Technical identity</h3>
            <dl class="activity-identity">
              <dt>Session</dt>
              <dd class="rr-machine" dir="ltr">{props.session ?? 'None'}</dd>
              <dt>Repository path</dt>
              <dd class="rr-machine" dir="ltr">{props.repository}</dd>
              <Show when={currentSession()?.resumed_from}>
                {previous => <>
                  <dt>Continues from session</dt>
                  <dd class="rr-machine" dir="ltr">{previous()}</dd>
                </>}
              </Show>
            </dl>
          </section>


        </div>
      </details>

      <p class="activity-footnote">
        Journal entries are model-authored semantic continuity. The current Plan remains Task
        authority; Session diagnostics contain mechanical evidence, while durable command output
        stays in Runs.
      </p>

      <dialog
        class="activity-dialog"
        ref={dialog}
        aria-labelledby="activity-detail-title"
        onClose={() => setSelected(null)}
        onClick={event => {
          if (event.target !== event.currentTarget) return;
          const rect = event.currentTarget.getBoundingClientRect();
          if (
            event.clientX < rect.left ||
            event.clientX > rect.right ||
            event.clientY < rect.top ||
            event.clientY > rect.bottom
          ) dialog.close();
        }}
      >
        <div class="activity-detail-head">
          <h2 id="activity-detail-title">Call diagnostics</h2>
          <Button onClick={() => dialog.close()}>Close details</Button>
        </div>
        <Show when={selectedSpan()}>
          {span => (
            <div class="activity-details">
              <h3>{span().tool}</h3>
              <p>{span().summary}</p>
              <dl>
                <For
                  each={Object.entries({
                    Status: statusLabel[span().status],
                    Started: new Date(span().started_at).toISOString(),
                    Ended: span().ended_at
                      ? new Date(span().ended_at!).toISOString()
                      : 'Not recorded',
                    Duration: duration(span(), now()),
                    Repository: span().repository,
                    Runner: span().runner,
                    Session: span().session_id,
                    Span: span().span_id,
                    Trace: span().trace_id,
                    Parent: span().parent_span_id ?? 'None',
                    Task: span().task_id ?? 'No exact association',
                    Sequence: String(span().sequence),
                    Operation: span().action ?? 'None',
                    'Lease identity (not bearer)': span().lease,
                    'Request id': span().request_id == null
                      ? 'Not recorded'
                      : JSON.stringify(span().request_id),
                  })}
                >
                  {([label, value]) => <>
                    <dt>{label}</dt>
                    <dd class="rr-machine" dir="ltr">{value}</dd>
                  </>}
                </For>
              </dl>
              <Show when={span().detail}>
                <p>{span().detail}</p>
              </Show>
            </div>
          )}
        </Show>
      </dialog>
    </section>
  );
}
