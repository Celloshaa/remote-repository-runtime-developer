import { For, Show } from 'solid-js';
import type { JSX } from 'solid-js';
import { Panel } from '../../design/composites/Panel';
import { Output } from '../../design/composites/Output';
import { Badge } from '../../design/primitives/Badge';
import { Button } from '../../design/primitives/Button';
import type { AppStore } from '../../app/store';

export function ExecutionsPanel(props: { store: AppStore }): JSX.Element {
  const state = props.store.state;
  return (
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
                    <Button disabled={state.busy} onClick={() => void props.store.loadExecutionOutput(job.job_id)}>
                      Output
                    </Button>
                  </div>
                </section>
              )}
            </For>
          </div>
        </Show>
        <Show when={state.executionOutput}>
          {(output) => (
            <Output
              label={`host.log · ${output().jobId}${output().done ? '' : ' · partial view'}`}
              text={output().text}
            />
          )}
        </Show>
      </Show>
    </Panel>
  );
}
