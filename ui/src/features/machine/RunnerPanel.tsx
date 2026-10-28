import { For, Show } from 'solid-js';
import type { JSX } from 'solid-js';
import { Panel } from '../../design/composites/Panel';
import { Badge } from '../../design/primitives/Badge';
import { Button } from '../../design/primitives/Button';
import type { AppStore } from '../../app/store';

export function RunnerPanel(props: { store: AppStore }): JSX.Element {
  const state = props.store.state;
  return (
    <Panel
      title="Runner"
      hint="Selection is local to this browser tab. It does not change any Cloudflare or server-side state."
      actions={
        <Button disabled={state.busy} onClick={() => void props.store.loadRunners()}>
          Refresh
        </Button>
      }
    >
      <Show
        when={state.runnersLoaded}
        fallback={<p class="rr-empty">Loading registered Runners…</p>}
      >
        <Show
          when={state.runners.length > 0}
          fallback={<p class="rr-empty">No registered Runner is available.</p>}
        >
          <div class="rr-stack">
            <For each={state.runners}>
              {(runner) => (
                <section class="rr-item">
                  <div class="rr-item__main">
                    <span class="rr-item__name rr-machine">{runner.slug}</span>
                    <span class="rr-item__detail rr-machine">{runner.origin}</span>
                  </div>
                  <Show
                    when={runner.slug === state.selectedRunner}
                    fallback={
                      <Button
                        disabled={state.busy || !!state.repository}
                        onClick={() => void props.store.selectRunner(runner.slug)}
                      >
                        Select
                      </Button>
                    }
                  >
                    <Badge tone="ok">Selected in this tab</Badge>
                  </Show>
                </section>
              )}
            </For>
          </div>
        </Show>
      </Show>
      <Show when={state.repository}>
        <p class="rr-field__hint">
          Close this tab's repository lease before selecting another Runner.
        </p>
      </Show>
    </Panel>
  );
}
