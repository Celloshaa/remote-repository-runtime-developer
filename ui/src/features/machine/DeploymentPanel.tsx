import { Show } from 'solid-js';
import type { JSX } from 'solid-js';
import { Panel } from '../../design/composites/Panel';
import { Output } from '../../design/composites/Output';
import { Button } from '../../design/primitives/Button';
import type { AppStore } from '../../app/store';

const HINT =
  'Cloudflare Worker/Tunnel diagnostics only. Managed execution state and host.log are shown directly under Executions. Developer stores no duplicate deployment or repository history.';

/** `get_logs`: Cloudflare-owned recent activity plus current Tunnel state, no product-owned history. */
export function DeploymentPanel(props: { store: AppStore }): JSX.Element {
  const state = props.store.state;
  return (
    <Panel
      title="Deployment diagnostics"
      hint={HINT}
      actions={
        <Button disabled={state.busy} onClick={() => void props.store.getLogs()}>
          Query latest telemetry
        </Button>
      }
    >
      <Show when={state.logs} fallback={<p class="rr-empty">No observation has been taken on this page yet.</p>}>
        {(logs) => (
          <div class="rr-stack">
            <p class="rr-item__detail">
              {logs().worker_events.length} Worker invocation(s) · {logs().connections.length} Tunnel connection(s)
            </p>
            <Output label="Worker activity" text={JSON.stringify(logs().worker_events, null, 2)} />
            <Output label="Tunnel" text={JSON.stringify(logs().tunnel, null, 2)} />
            <Output label="Tunnel connections" text={JSON.stringify(logs().connections, null, 2)} />
          </div>
        )}
      </Show>
    </Panel>
  );
}
