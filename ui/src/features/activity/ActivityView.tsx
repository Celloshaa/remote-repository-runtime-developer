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
  checkpointFreshness,
  clientLabel,
  duration,
  compactRelativeAge,
  displayPath,
  newestFirst,
  overlapCounts,
  planProgress,
  providerDiagnostics,
  sessionPresentation,
  sessionTitle,
  statusLabel,
} from './model';
import type {
  ActivityCheckpoint,
  ActivityConnection,
  ActivityEnding,
  ActivityJob,
  ActivityOperation,
  ActivitySession,
  ActivitySpan,
  ActivityTask,
  ActivityTransportBoundary,
  PlanProgress,
  ProviderInventory,
} from './model';
import './activity.css';

interface ProgressItem {
  id: string;
  sequence: number;
  task_id: string | null;
  text: string;
  created_at: number;
}

interface PayloadPage {
  payload: string;
  offset: number;
  next_offset: number;
  total_bytes: number;
  at_end: boolean;
  bytes: number[];
}

interface JobPage {
  job: { state: string; job: Record<string, unknown> };
  output: {
    job_id: string;
    offset: number;
    next_offset: number;
    data: string;
    at_end: boolean;
  };
}

type DiagnosticRead =
  | {
      kind: 'payload';
      id: string;
      bytes: number[];
      next: number;
      total: number;
      atEnd: boolean;
    }
  | {
      kind: 'job';
      id: string;
      output: string;
      next: number;
      atEnd: boolean;
      metadata: JobPage['job'];
    };

function diagnosticProgress(value: DiagnosticRead): string {
  if (value.atEnd) return 'Complete evidence loaded.';
  if (value.kind === 'payload') {
    return `${value.bytes.length.toLocaleString()} of ${value.total.toLocaleString()} bytes loaded.`;
  }
  return 'More managed-job output is available.';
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
  providers: ProviderInventory[];
  providerError?: string | null;
  tasks: ActivityTask[];
  planRevision?: string | null;
  connection: ActivityConnection;
  taskFilter: string;
  degradation?: string | null;
  planFresh?: boolean;
  live?: boolean;
  ending?: ActivityEnding | null;
  jobs?: ActivityJob[];
  exporting?: boolean;
  onSession: (session: string) => void;
  onTaskFilter: (task: string) => void;
  onPlan: (task: string) => void;
  onPayload: (payload: string, offset: number) => Promise<PayloadPage>;
  onJob: (job: string, offset: number) => Promise<JobPage>;
  onExport: () => void;
  onDelete: () => void;
  ownerControls?: JSX.Element;
}): JSX.Element {
  const [status, setStatus] = createSignal('all');
  const [view, setView] = createSignal<'progress' | 'evidence'>('evidence');
  const [follow, setFollow] = createSignal(true);
  const [unseen, setUnseen] = createSignal(0);
  const [selected, setSelected] = createSignal<string | null>(null);
  const [now, setNow] = createSignal(Date.now());
  const [focused, setFocused] = createSignal(false);
  const [diagnostic, setDiagnostic] = createSignal<DiagnosticRead | null>(null);
  const [diagnosticLoading, setDiagnosticLoading] = createSignal(false);
  const [diagnosticError, setDiagnosticError] = createSignal<string | null>(null);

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
    props.checkpoints
      .filter(
        item => item.repository === props.repository && item.session_id === props.session,
      )
      .map(item => ({
        id: item.checkpoint_id,
        sequence: item.sequence,
        task_id: item.task_id,
        text: item.text,
        created_at: item.created_at,
      }))
      .sort((a, b) => b.created_at - a.created_at || b.sequence - a.sequence),
  );
  const selectedSpan = createMemo(() => spans().find(span => span.span_id === selected()));
  const running = createMemo(() => spans().filter(span => span.status === 'running'));
  const parallel = createMemo(() => overlapCounts(spans()));
  const progress = createMemo(() => planProgress(props.tasks));
  const freshProgress = () => props.planFresh !== false;
  const progressLabel = () =>
    freshProgress() ? 'Current plan' : 'Last observed plan · freshness unconfirmed';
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
  const visibleEvidence = createMemo(() =>
    spans().filter(
      span =>
        (status() === 'all' || span.status === status()) &&
        (!props.taskFilter || span.task_id === props.taskFilter),
    ),
  );
  const visibleProgress = createMemo(() =>
    progressItems().filter(item => !props.taskFilter || item.task_id === props.taskFilter),
  );
  const task = (id: string) => props.tasks.find(candidate => candidate.id === id);
  const latestSpan = () => spans()[0];
  const latestTaskId = () =>
    progressItems()[0]?.task_id ?? latestSpan()?.task_id ?? null;
  const latestTask = () => (latestTaskId() ? task(latestTaskId()!) : undefined);
  const currentSession = () =>
    props.sessions.find(session => session.session_id === props.session);
  const currentTask = createMemo(() => {
    const inProgress = props.tasks.filter(candidate => candidate.status === 'in_progress');
    return [...inProgress].sort((a, b) =>
      String(b.updatedAt ?? '').localeCompare(String(a.updatedAt ?? '')),
    )[0];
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
  let previousView: 'progress' | 'evidence' | undefined;
  let previousSeq = 0;
  let savedTop = 0;
  let savedHeight = 0;
  createEffect(() => {
    const session = props.session;
    const mode = view();
    const feed = mode === 'progress' ? progressItems() : spans();
    const seq = Math.max(0, ...feed.map(item => item.sequence));
    if (session !== previousSession || mode !== previousView) {
      previousSession = session;
      previousView = mode;
      previousSeq = seq;
      setFollow(true);
      setUnseen(0);
      setSelected(null);
      setDiagnostic(null);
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

  const openPayload = async (payload: string) => {
    setDiagnosticLoading(true);
    setDiagnosticError(null);
    try {
      const page = await props.onPayload(payload, 0);
      setDiagnostic({
        kind: 'payload',
        id: payload,
        bytes: [...page.bytes],
        next: page.next_offset,
        total: page.total_bytes,
        atEnd: page.at_end,
      });
    } catch (cause) {
      setDiagnosticError(cause instanceof Error ? cause.message : 'Payload evidence is unavailable.');
    } finally {
      setDiagnosticLoading(false);
    }
  };

  const openJob = async (job: string) => {
    setDiagnosticLoading(true);
    setDiagnosticError(null);
    try {
      const page = await props.onJob(job, 0);
      setDiagnostic({
        kind: 'job',
        id: job,
        output: page.output.data,
        next: page.output.next_offset,
        atEnd: page.output.at_end,
        metadata: page.job,
      });
    } catch (cause) {
      setDiagnosticError(cause instanceof Error ? cause.message : 'Managed job evidence is unavailable.');
    } finally {
      setDiagnosticLoading(false);
    }
  };

  const loadMoreDiagnostic = async () => {
    const value = diagnostic();
    if (!value || value.atEnd) return;
    setDiagnosticLoading(true);
    setDiagnosticError(null);
    try {
      if (value.kind === 'payload') {
        const page = await props.onPayload(value.id, value.next);
        setDiagnostic({
          ...value,
          bytes: [...value.bytes, ...page.bytes],
          next: page.next_offset,
          total: page.total_bytes,
          atEnd: page.at_end,
        });
      } else {
        const page = await props.onJob(value.id, value.next);
        setDiagnostic({
          ...value,
          output: value.output + page.output.data,
          next: page.output.next_offset,
          atEnd: page.output.at_end,
          metadata: page.job,
        });
      }
    } catch (cause) {
      setDiagnosticError(cause instanceof Error ? cause.message : 'More diagnostic evidence is unavailable.');
    } finally {
      setDiagnosticLoading(false);
    }
  };

  const diagnosticText = createMemo(() => {
    const value = diagnostic();
    if (!value) return '';
    return value.kind === 'payload'
      ? new TextDecoder().decode(Uint8Array.from(value.bytes))
      : value.output;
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

  const Progress = (progressProps: { value: PlanProgress; label: string }) => (
    <div class="activity-progress-context">
      <Show
        when={progressProps.value.percent !== null}
        fallback={<span>{progressProps.label}: no calculable plan progress</span>}
      >
        <span>
          {progressProps.label}: {Math.round(progressProps.value.percent!)}% complete ·{' '}
          {progressProps.value.completed}/{progressProps.value.total} completed ·{' '}
          {progressProps.value.active} active · {progressProps.value.remaining} remaining
          <Show when={progressProps.value.blocked}>
            {' '}· {progressProps.value.blocked} dependency-blocked
          </Show>
        </span>
      </Show>
    </div>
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
          <h2>Activity</h2>
          <p class="activity-orientation">
            {props.project || basename(props.repository)} · newest first ·{' '}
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
              <option value="">No recorded work sessions</option>
            </Show>
            <For each={props.sessions}>
              {session => (
                <option value={session.session_id}>
                  {sessionTitle(session, props.project || 'Work session')} ·{' '}
                  {session.context?.execution_label || 'execution target unknown'} ·{' '}
                  {endingLabel(session.ending)} ·{' '}
                  {new Date(session.last_activity ?? session.started_at).toLocaleString()} ·{' '}
                  {compactRelativeAge(session.last_activity ?? session.started_at, now())}
                </option>
              )}
            </For>
          </select>
        </label>
        <label>
          View
          <select
            value={view()}
            onChange={event => setView(event.currentTarget.value as 'progress' | 'evidence')}
          >
            <option value="progress">Progress updates</option>
            <option value="evidence">Execution evidence</option>
          </select>
        </label>
        <Show when={view() === 'evidence'}>
          <label>
            Call status
            <select value={status()} onChange={event => setStatus(event.currentTarget.value)}>
              <option value="all">All statuses</option>
              <For each={Object.entries(statusLabel)}>
                {([value, label]) => <option value={value}>{label}</option>}
              </For>
            </select>
          </label>
        </Show>
        <label>
          Plan task
          <select
            value={props.taskFilter}
            onChange={event => props.onTaskFilter(event.currentTarget.value)}
          >
            <option value="">All tasks</option>
            <For each={props.tasks}>
              {planTask => <option value={planTask.id}>{planTask.name} · {planTask.status}</option>}
            </For>
            <Show when={props.taskFilter && !task(props.taskFilter)}>
              <option value={props.taskFilter}>Recorded task · current plan unavailable</option>
            </Show>
          </select>
        </label>
      </div>

      <div class="activity-semantic-head" aria-label="Selected work session">
        <div>
          <span class="activity-kicker">WORK SESSION</span>
          <h3>{sessionTitle(currentSession(), props.project || 'Activity session')}</h3>
          <p>
            {props.project || 'Repository'} ·{' '}
            {currentSession()?.context?.execution_label || 'execution target unknown'}
            <Show when={clientLabel(currentSession())}>
              {client => <> · {client()}</>}
            </Show>
          </p>
        </div>
        <div class="activity-semantic-meta">
          <span data-state={freshness().state}>{freshness().label}</span>
          <Show when={currentSession()?.last_activity}>
            {value => <span title={new Date(value()).toLocaleString()}>Last activity {compactRelativeAge(value(), now())}</span>}
          </Show>
        </div>
        <Show when={resumedFrom()}>
          {prior => (
            <p class="activity-resume">
              Continues the same host conversation after{' '}
              <strong>{sessionTitle(prior(), 'an earlier work segment')}</strong>.
            </p>
          )}
        </Show>
        <Show when={currentTask()}>
          {planTask => (
            <div class="activity-current-task">
              <span>Current task</span>
              <button onClick={() => props.onPlan(planTask().id)}>{planTask().name}</button>
              <p>Next action: continue this task and satisfy its verification criteria before dependent work.</p>
            </div>
          )}
        </Show>
      </div>

      <div class="activity-follow">
        <p role="status" aria-live="polite">
          {follow()
            ? view() === 'progress'
              ? 'Following latest progress'
              : 'Following latest execution evidence'
            : 'Reading history' + (unseen() ? ' · ' + unseen() + ' newer updates' : '')}
        </p>
        <Show when={!follow()}>
          <Button onClick={latest}>Show newer activity</Button>
        </Show>
        <div class="activity-owner-actions">
          <Button disabled={!props.session || props.exporting} onClick={props.onExport}>
            {props.exporting ? 'Building diagnostics…' : 'Export diagnostics'}
          </Button>
          <Button
            disabled={!props.session || running().length > 0}
            onClick={props.onDelete}
          >
            Delete session
          </Button>
        </div>
      </div>

      <div
        class="activity-timeline"
        ref={timeline}
        onScroll={onScroll}
        role="region"
        aria-label={
          view() === 'progress'
            ? 'Newest-first task progress'
            : 'Newest-first execution evidence'
        }
        tabindex="0"
      >
        <Show when={props.session || props.connection === 'loading'}>
          <article
            class="activity-live-head"
            data-active={head().active}
            aria-label="Session state"
          >
            <div class="activity-head-title">
              <span class="activity-live-marker" aria-hidden="true" />
              <h3 aria-live="polite" aria-atomic="true">{head().label}</h3>
            </div>
            <p>{head().detail}</p>
            <Show when={latestTask()}>
              {planTask => (
                <button
                  class="activity-task-link"
                  onClick={() => props.onPlan(planTask().id)}
                >
                  <span>{planTask().name}</span> · {planTask().status}
                </button>
              )}
            </Show>
            <Show when={head().active}>
              <div
                class="activity-live-progress"
                role="progressbar"
                aria-label="Authoritative plan completion"
                aria-valuemin={0}
                aria-valuemax={100}
                aria-valuenow={
                  freshProgress() ? progress().percent ?? undefined : undefined
                }
                aria-valuetext={
                  !freshProgress() || progress().percent === null
                    ? 'Indeterminate active work; no task percentage available'
                    : progress().completed + ' of ' + progress().total + ' tasks completed'
                }
              >
                <span
                  style={{
                    width:
                      !freshProgress() || progress().percent === null
                        ? undefined
                        : progress().percent + '%',
                  }}
                  classList={{
                    'is-indeterminate':
                      !freshProgress() || progress().percent === null,
                  }}
                />
              </div>
            </Show>
            <Progress value={progress()} label={progressLabel()} />
            <Show when={view() === 'evidence'}>
              <div class="activity-context">
                <Show when={live() && currentSession()}>
                  Session age {Math.max(
                    0,
                    Math.floor((now() - currentSession()!.started_at) / 1000),
                  )}s · a live session does not prove continuous model work
                </Show>
                <Show when={running().length}>
                  {' '}· {running().length} active operation{running().length === 1 ? '' : 's'}
                </Show>
                <Show when={latestSpan()}>
                  {' '}· last call{' '}
                  <time datetime={new Date(latestSpan()!.started_at).toISOString()}>
                    {new Date(latestSpan()!.started_at).toLocaleTimeString()}
                  </time>
                </Show>
              </div>
            </Show>
          </article>
        </Show>

        <Show
          when={view() === 'progress'}
          fallback={
            <Show
              when={visibleEvidence().length}
              fallback={
                <div class="activity-empty">
                  <h3>
                    {spans().length
                      ? 'No calls match these filters'
                      : 'No execution evidence recorded'}
                  </h3>
                  <p>
                    {spans().length
                      ? 'Clear the status or task filter to see recorded calls.'
                      : 'Actual invocations appear here when recorded.'}
                  </p>
                </div>
              }
            >
              <ol class="activity-list">
                <For each={visibleEvidence()}>
                  {span => (
                    <li
                      class="activity-row"
                      data-status={span.status}
                      data-span-id={span.span_id}
                    >
                      <time
                        class="rr-machine"
                        dir="ltr"
                        datetime={new Date(span.started_at).toISOString()}
                        title={new Date(span.started_at).toISOString()}
                      >
                        {new Date(span.started_at).toLocaleTimeString([], {
                          hour12: false,
                        })} · {compactRelativeAge(span.started_at, now())}
                      </time>
                      <div class="activity-call">
                        <button
                          class="activity-inspect"
                          onClick={() => inspect(span)}
                          aria-label={
                            callTitle(span) +
                            ' — inspect call diagnostics, ' +
                            statusLabel[span.status]
                          }
                        >
                          <strong>{callTitle(span)}</strong>
                        </button>
                        <p class="activity-narrative" dir="auto">
                          {span.summary}
                          <Show when={span.detail}> · {span.detail}</Show>
                        </p>
                        <div class="activity-context">
                          <span>{span.tool}{span.action ? ' · ' + span.action : ''}</span>
                          <Show when={span.task_id}>
                            {id => (
                              <button
                                class="activity-task-link"
                                onClick={() => props.onPlan(id())}
                              >
                                <span>
                                  {span.plan_progress?.task?.name ??
                                    task(id())?.name ??
                                    'Recorded task'}
                                </span>{' '}
                                · View in Plan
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
                        <span>{duration(span, now())}{span.status === 'running' ? ' elapsed' : ''}</span>
                      </div>
                    </li>
                  )}
                </For>
              </ol>
            </Show>
          }
        >
          <Show
            when={visibleProgress().length}
            fallback={
              <div class="activity-empty">
                <h3>
                  {spans().length || progressItems().length
                    ? 'No task-level progress update matches this filter'
                    : 'No activity recorded'}
                </h3>
                <p>
                  {spans().length || progressItems().length
                    ? 'Progress checkpoints are intentionally sparse; execution evidence remains available in the timeline.'
                    : 'Progress checkpoints appear only after the requested work materially changes.'}
                </p>
                <Show when={spans().length}>
                  <Button onClick={() => setView('evidence')}>Show execution timeline</Button>
                </Show>
              </div>
            }
          >
            <ol class="activity-list">
              <For each={visibleProgress()}>
                {item => (
                  <li
                    class="activity-row activity-row--checkpoint"
                    data-checkpoint-id={item.id}
                  >
                    <time
                      class="rr-machine"
                      dir="ltr"
                      datetime={new Date(item.created_at).toISOString()}
                    >
                      {new Date(item.created_at).toLocaleTimeString([], {
                        hour12: false,
                      })} · {compactRelativeAge(item.created_at, now())}
                    </time>
                    <p class="activity-checkpoint" dir="auto">{item.text}</p>
                  </li>
                )}
              </For>
            </ol>
          </Show>
        </Show>
      </div>

      <details class="activity-diagnostics">
        <summary>Session diagnostics</summary>
        <div class="activity-diagnostics__body">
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
                        <span>{new Date(boundary.observed_at).toLocaleTimeString()}</span>
                        <Show when={boundary.provider}>
                          {provider => <span>Provider: {provider()}</span>}
                        </Show>
                        <Show when={boundary.http_status}>
                          {http => <span>HTTP {http()}</span>}
                        </Show>
                      </div>
                      <Show when={boundary.payload}>
                        {payload => (
                          <div class="activity-boundary-actions">
                            <span>{payload().wire_bytes.toLocaleString()} wire bytes · {payload().representation}</span>
                            <Show when={payload().sha256}>
                              {digest => (
                                <Button
                                  disabled={diagnosticLoading()}
                                  onClick={() => void openPayload(digest())}
                                >
                                  View exact payload
                                </Button>
                              )}
                            </Show>
                            <Show when={payload().job_id}>
                              {job => (
                                <Button
                                  disabled={diagnosticLoading()}
                                  onClick={() => void openJob(job())}
                                >
                                  View managed job
                                </Button>
                              )}
                            </Show>
                          </div>
                        )}
                      </Show>
                    </li>
                  )}
                </For>
              </ol>
            </Show>
          </section>

          <Show when={props.operations.length}>
            <section aria-labelledby="activity-operations-title">
              <h3 id="activity-operations-title">Deferred operations</h3>
              <ul class="activity-operation-list">
                <For each={props.operations}>
                  {operation => (
                    <li>
                      <strong>{operation.tool}</strong>
                      <span>{operation.status}</span>
                      <span>Updated {new Date(operation.updated_at).toLocaleString()}</span>
                      <Show when={operation.result?.job_id}>
                        {job => (
                          <Button
                            disabled={diagnosticLoading()}
                            onClick={() => void openJob(job())}
                          >
                            View managed job
                          </Button>
                        )}
                      </Show>
                    </li>
                  )}
                </For>
              </ul>
            </section>
          </Show>

          <section aria-labelledby="activity-identity-title">
            <h3 id="activity-identity-title">Technical identity</h3>
            <dl class="activity-identity">
              <dt>Session</dt>
              <dd class="rr-machine" dir="ltr">{props.session ?? 'None'}</dd>
              <dt>Repository path</dt>
              <dd class="rr-machine" dir="ltr">{displayPath(props.repository)}</dd>
              <Show when={currentSession()?.resumed_from}>
                {previous => <>
                  <dt>Continues from session</dt>
                  <dd class="rr-machine" dir="ltr">{previous()}</dd>
                </>}
              </Show>
            </dl>
          </section>

          <Show when={diagnosticError()}>
            <p class="activity-notice" role="alert">{diagnosticError()}</p>
          </Show>
          <Show when={diagnostic()}>
            {value => (
              <section class="activity-payload-reader" aria-labelledby="activity-payload-title">
                <div class="activity-payload-reader__head">
                  <div>
                    <h3 id="activity-payload-title">
                      {value().kind === 'payload' ? 'Exact stored payload' : 'Managed job output'}
                    </h3>
                    <p class="rr-machine" dir="ltr">{value().id}</p>
                  </div>
                  <Show when={!value().atEnd}>
                    <Button
                      disabled={diagnosticLoading()}
                      onClick={() => void loadMoreDiagnostic()}
                    >
                      {diagnosticLoading() ? 'Loading…' : 'Load next page'}
                    </Button>
                  </Show>
                </div>
                <pre tabindex="0">{diagnosticText()}</pre>
                <p class="activity-diagnostic-muted">
                  {diagnosticProgress(value())}
                </p>
              </section>
            )}
          </Show>
        </div>
      </details>

      <p class="activity-footnote">
        {view() === 'progress'
          ? 'Progress checkpoints are model-authored compression hints. The current Plan remains task-state authority.'
          : 'Execution evidence is mechanically recorded. Exact stored payloads are owner-only and disclosed on request; credential material remains redacted. Managed job output stays host_job-owned.'}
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
              <p dir="auto">{span().summary}</p>
              <dl>
                <For
                  each={Object.entries({
                    Status: statusLabel[span().status],
                    Started: new Date(span().started_at).toISOString(),
                    Ended: span().ended_at
                      ? new Date(span().ended_at!).toISOString()
                      : 'Not recorded',
                    Duration: duration(span(), now()),
                    Repository: displayPath(span().repository),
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
                <p dir="auto">{span().detail}</p>
              </Show>
            </div>
          )}
        </Show>
      </dialog>
    </section>
  );
}
