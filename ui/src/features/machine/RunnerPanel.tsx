import { For } from 'solid-js';
import type { JSX } from 'solid-js';
import type { AppStore } from '../../app/store';

/** Compact machine selector for the persistent top bar. */
export function RunnerPanel(props: { store: AppStore }): JSX.Element {
  const state = props.store.state;
  const locked = () => state.busy || state.handoff?.state === 'synchronizing' || Boolean(state.repository);
  return (
    <div class="rr-machine-context">
      <label for="rr-machine-context">Machine</label>
      <select
        id="rr-machine-context"
        aria-label="Current machine"
        value={state.selectedRunner ?? ''}
        disabled={!state.runnersLoaded || state.runners.length < 2 || locked()}
        title={state.repository ? 'Close the current repository runtime before changing machine.' : 'Current machine for this tab'}
        onChange={event => {
          const machine = event.currentTarget.value;
          if (machine) void props.store.selectRunner(machine);
        }}
      >
        <option value="" disabled>Select machine</option>
        <For each={state.runners}>{runner => <option value={runner.slug}>{runner.slug}</option>}</For>
      </select>
    </div>
  );
}
