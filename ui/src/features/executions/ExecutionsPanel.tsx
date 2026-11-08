import { For, Show, createSignal, onCleanup } from 'solid-js';
import type { JSX } from 'solid-js';
import { readRunOutput } from '../../api/execution';
import type { AppStore } from '../../app/store';
import { Dialog } from '../../design/composites/Dialog';
import { Output } from '../../design/composites/Output';
import { Panel } from '../../design/composites/Panel';
import { Badge } from '../../design/primitives/Badge';
import { Button } from '../../design/primitives/Button';

const LIVE_OUTPUT_REFRESH_MS = 750;

export function ExecutionsPanel(props: { store: AppStore }): JSX.Element {
  const state = props.store.state;
  const [selectedJobId, setSelectedJobId] = createSignal<string | null>(null);
  const [outputText, setOutputText] = createSignal('');
  const [nextOffset, setNextOffset] = createSignal(0);
  const [outputDone, setOutputDone] = createSignal(false);
  const [outputLoading, setOutputLoading] = createSignal(false);
  const [outputError, setOutputError] = createSignal<string | null>(null);
  const [outputState, setOutputState] = createSignal<string | null>(null);
  const [outputExitCode, setOutputExitCode] = createSignal<number | null>(null);
  const [outputCompletedAt, setOutputCompletedAt] = createSignal<number | null>(null);
  let refreshTimer: ReturnType<typeof setTimeout> | undefined;
  let requestAbort: AbortController | undefined;
  let generation = 0;

  const projectName = () =>
    state.projects?.find(project => project.working_dirs.includes(state.workspacePath ?? ''))?.name;

  function stopOutputRefresh(): void {
    if (refreshTimer !== undefined) {
      clearTimeout(refreshTimer);
      refreshTimer = undefined;
    }
    requestAbort?.abort();
    requestAbort = undefined;
    generation += 1;
  }

  function closeOutput(): void {
    stopOutputRefresh();
    setSelectedJobId(null);
  }

  async function refreshOutput(jobId: string, token: number): Promise<void> {
    const runner = state.selectedRunner;
    const project = projectName();
    if (!runner || !project || token !== generation || selectedJobId() !== jobId) return;

    const offset = nextOffset();
    const controller = new AbortController();
    requestAbort = controller;
    setOutputLoading(true);
    try {
      const snapshot = await readRunOutput(runner, project, jobId, offset, 65_536, controller.signal);
      if (token !== generation || selectedJobId() !== jobId) return;
      if (snapshot.job_id !== jobId || snapshot.offset !== offset) {
        throw new Error('Run output cursor changed unexpectedly.');
      }

      if (snapshot.output) setOutputText(current => current + snapshot.output);
      setNextOffset(snapshot.next_offset);
      setOutputDone(snapshot.done);
      setOutputState(snapshot.job_state);
      setOutputExitCode(snapshot.exit_code ?? null);
      setOutputCompletedAt(snapshot.completed_at ?? null);

      if (!snapshot.done) {
        refreshTimer = setTimeout(() => void refreshOutput(jobId, token), LIVE_OUTPUT_REFRESH_MS);
      }
    } catch (cause) {
      if (controller.signal.aborted || token !== generation || selectedJobId() !== jobId) return;
      setOutputError(cause instanceof Error ? cause.message : 'Managed Run output is unavailable.');
    } finally {
      if (requestAbort === controller) requestAbort = undefined;
      if (token === generation && selectedJobId() === jobId) setOutputLoading(false);
    }
  }

  function openOutput(
    jobId: string,
    jobState: string,
    exitCode?: number | null,
    completedAt?: number | null,
  ): void {
    stopOutputRefresh();
    setSelectedJobId(jobId);
    setOutputText('');
    setNextOffset(0);
    setOutputDone(false);
    setOutputLoading(false);
    setOutputError(null);
    setOutputState(jobState);
    setOutputExitCode(exitCode ?? null);
    setOutputCompletedAt(completedAt ?? null);
    const token = generation;
    void refreshOutput(jobId, token);
  }

  onCleanup(stopOutputRefresh);

  return (
    <>
      <Panel
        title="Executions"
        hint="Read-only durable Runs from host_job and authoritative host.log. Opening or refreshing this view creates no work session, execution lease, or new job."
        actions={
          <Button disabled={state.busy || !state.workspacePath} onClick={() => void props.store.loadExecutions()}>
            Refresh
          </Button>
        }
      >
        <Show
          when={state.workspacePath}
          fallback={<p class="rr-empty">Select a registered workspace to inspect durable Runs.</p>}
        >
          <Show
            when={state.executions.length > 0}
            fallback={<p class="rr-empty">No managed execution has been recorded for this repository.</p>}
          >
            <div class="rr-stack">
              <For each={state.executions}>
                {(job) => (
                  <section class="rr-item">
                    <div class="rr-item__main">
                      <span class="rr-item__name rr-machine">{job.command}</span>
                      <span class="rr-item__detail rr-machine">{job.job_id}</span>
                    </div>
                    <div class="rr-item__actions">
                      <Badge tone={job.state === 'completed' ? 'ok' : job.state === 'running' ? 'warn' : undefined}>
                        {job.state}
                      </Badge>
                      <Button
                        onClick={() => openOutput(job.job_id, job.state, job.exit_code, job.completed_at)}
                      >
                        Output
                      </Button>
                    </div>
                  </section>
                )}
              </For>
            </div>
          </Show>
        </Show>
      </Panel>

      <Show when={selectedJobId()}>
        {(jobId) => (
          <Dialog title={`Run output · ${jobId()}`} onClose={closeOutput}>
            <div class="rr-stack">
              <div class="rr-item__actions">
                <Badge tone={outputState() === 'completed' ? 'ok' : outputState() === 'running' ? 'warn' : undefined}>
                  {outputState() ?? 'unknown'}
                </Badge>
                <span class="rr-machine">exit {outputExitCode() ?? '—'}</span>
                <Show when={outputCompletedAt()}>
                  {(completedAt) => <span class="rr-machine">{new Date(completedAt()).toLocaleString()}</span>}
                </Show>
              </div>
              <Show when={outputError()}>
                {(message) => <p class="rr-error" role="alert">{message()}</p>}
              </Show>
              <Show when={outputLoading() && !outputText()}>
                <p class="rr-empty">Reading host.log…</p>
              </Show>
              <Show when={!outputLoading() && !outputText() && !outputError()}>
                <p class="rr-empty">No output yet.</p>
              </Show>
              <Output
                label={`host.log · ${jobId()}${outputDone() ? ' · terminal' : ' · live'}`}
                text={outputText()}
              />
              <div class="rr-item__actions">
                <Button onClick={closeOutput}>Close</Button>
              </div>
            </div>
          </Dialog>
        )}
      </Show>
    </>
  );
}
