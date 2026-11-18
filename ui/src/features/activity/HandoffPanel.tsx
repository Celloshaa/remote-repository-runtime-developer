import { createSignal, For, Show } from 'solid-js';
import type { JSX } from 'solid-js';
import type { AppStore } from '../../app/store';
import { Badge } from '../../design/primitives/Badge';
import { Button } from '../../design/primitives/Button';
import './observability.css';

function ListSection(props: { title: string; values: string[]; empty?: string }): JSX.Element {
  return (
    <section>
      <h3>{props.title}</h3>
      <Show when={props.values.length > 0} fallback={<p>{props.empty ?? 'None recorded.'}</p>}>
        <ul><For each={props.values}>{value => <li>{value}</li>}</For></ul>
      </Show>
    </section>
  );
}

export function HandoffPanel(props: { store: AppStore }): JSX.Element {
  const snapshot = () => props.store.currentRepositoryHandoff();
  const [resetting, setResetting] = createSignal(false);

  const resetHandoff = async (): Promise<void> => {
    if (!snapshot() || resetting()) return;
    if (!window.confirm('Reset the current Handoff for this repository? Turn and log history will not be deleted.')) return;
    setResetting(true);
    try {
      await props.store.resetRepositoryHistoryHandoff();
    } finally {
      setResetting(false);
    }
  };

  return (
    <section class="observability-surface handoff-surface" aria-labelledby="handoff-heading">
      <header class="observability-header">
        <div>
          <p class="observability-eyebrow">Current repository state</p>
          <h2 id="handoff-heading">Handoff</h2>
          <p>One continuously updated structured document. This is current state, not a history feed.</p>
        </div>
        <Show when={snapshot()}>
          <div class="handoff-summary__actions">
            <Badge tone="ok">Current</Badge>
            <Button disabled={resetting()} onClick={() => void resetHandoff()}>
              {resetting() ? 'Resetting…' : 'Reset Handoff'}
            </Button>
          </div>
        </Show>
      </header>

      <Show
        when={snapshot()}
        fallback={<div class="observability-empty">No current repository Handoff exists yet.</div>}
      >
        {value => (
          <article class="handoff-summary handoff-summary--current" aria-label="Current Handoff document">
            <section class="handoff-summary__hero">
              <span>Goal</span>
              <h3>{value().goal}</h3>
              <p>{value().current_state}</p>
            </section>

            <div class="handoff-summary__grid">
              <ListSection title="Next actions" values={value().next_actions} empty="No next action recorded." />
              <ListSection title="Completed" values={value().completed} />
              <ListSection title="Verification" values={value().verification} empty="No verification recorded." />
              <ListSection title="Blockers" values={value().blockers} empty="No blockers recorded." />
              <ListSection title="Changed areas" values={value().changed_areas} />
              <ListSection title="Relevant artifacts" values={value().relevant_artifacts} />
            </div>
          </article>
        )}
      </Show>
    </section>
  );
}
