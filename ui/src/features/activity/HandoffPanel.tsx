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
  const [confirmReset, setConfirmReset] = createSignal(false);

  const resetHandoff = async (): Promise<void> => {
    if (!snapshot() || resetting() || props.store.state.historyLoading) return;
    setResetting(true);
    try {
      await props.store.resetRepositoryHistoryHandoff();
      setConfirmReset(false);
    } catch {
      // The store exposes the authoritative mutation error below.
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
          <p>Repository continuity and onboarding, reviewed every Turn. Current facts and authoritative references, not a stream of tool logs.</p>
        </div>
        <Show when={snapshot()}>
          <div class="handoff-summary__actions">
            <Badge tone="ok">Current</Badge>
            <Show when={confirmReset()} fallback={
              <Button disabled={resetting() || props.store.state.historyLoading} onClick={() => setConfirmReset(true)}>Reset Handoff</Button>
            }>
              <span>Reset Handoff? Turn and log history will be preserved.</span>
              <Button variant="danger" disabled={resetting() || props.store.state.historyLoading} onClick={() => void resetHandoff()}>
                {resetting() ? 'Resetting…' : 'Confirm reset'}
              </Button>
              <Button disabled={resetting()} onClick={() => setConfirmReset(false)}>Cancel</Button>
            </Show>
          </div>
        </Show>
      </header>
      <Show when={props.store.state.historyError}><p role="alert">{props.store.state.historyError}</p></Show>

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

            <Show when={value().continuity}>
              <section class="repository-document"><h3>Comprehensive Handoff</h3><div class="repository-document__content">{value().continuity}</div></section>
            </Show>
            <section class="repository-document"><h3>Repository Onboarding</h3>
              <Show when={value().onboarding} fallback={<p>No onboarding has been recorded. The next working Turn should establish the product, domain, architecture and operating references.</p>}>
                <div class="repository-document__content">{value().onboarding}</div>
              </Show>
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
