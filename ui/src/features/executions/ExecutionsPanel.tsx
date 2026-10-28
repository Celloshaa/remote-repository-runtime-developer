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
      hint="Direct view of manage_execution job state and each job's authoritative host.log. No Activity/session history exists."
      actions={
        <Button disabled={state.busy || !state.repository} onClick={() => void props.store.loadExecutions()}>
          Refresh
        </Button>
      }
    >
      <Show
        when={state.repository}
        fallback={<p class="rr-empty">Open a workspace to inspect managed executions.</p>}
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
