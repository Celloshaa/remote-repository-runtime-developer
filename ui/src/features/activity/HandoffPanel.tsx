import { For, Show } from 'solid-js';
import type { JSX } from 'solid-js';
import type { AppStore } from '../../app/store';
import { Badge } from '../../design/primitives/Badge';
import { Button } from '../../design/primitives/Button';
import { HistoryFilters } from './HistoryFilters';
import './observability.css';

function label(value: string): string {
  return value.replaceAll('_', ' ').replace(/^./, letter => letter.toUpperCase());
}

function timestamp(value: number): string {
  return new Date(value).toLocaleString();
}

export function HandoffPanel(props: { store: AppStore }): JSX.Element {
  const state = props.store.state;
  const summary = () => props.store.currentHandoffSummary();
  const history = () => props.store.handoffItems();

  const openConsoleEvent = (
    session: string,
    turn: string | null | undefined,
    event: string | null,
  ): void => {
    if (!event) return;
    props.store.navigate('console', state.workspacePath, true, {
      session,
      turn: turn ?? '',
      event,
    });
  };

  return (
    <section class="observability-surface handoff-surface" aria-labelledby="handoff-heading">
      <header class="observability-header">
        <div>
          <p class="observability-eyebrow">Current continuity</p>
          <h2 id="handoff-heading">Handoff</h2>
          <p>Current repository state and the meaningful changes that produced it.</p>
        </div>
        <Show when={summary()}>
          <Badge tone="ok">Current</Badge>
        </Show>
      </header>

      <HistoryFilters store={props.store} surface="handoff" />

      <Show when={state.activityError}>
        {message => <p class="observability-notice" role="alert">{message()}</p>}
      </Show>

      <Show
        when={summary()}
        fallback={<div class="observability-empty">No meaningful Handoff state exists for this Work Session and turn.</div>}
      >
        {value => (
          <article class="handoff-summary" aria-label="Current Handoff summary">
            <div class="handoff-summary__heading">
              <div>
                <span>Updated</span>
                <strong>{timestamp(value().updated_at)}</strong>
              </div>
              <code>{value().session_id}</code>
            </div>

            <div class="handoff-summary__grid">
              <Show when={value().next_safe_action}>
                {text => <section><h3>Next safe action</h3><p>{text()}</p></section>}
              </Show>
              <Show when={value().verified_state}>
                {text => <section><h3>Verified state</h3><p>{text()}</p></section>}
              </Show>
              <Show when={value().decisions}>
                {text => <section><h3>Decision</h3><p>{text()}</p></section>}
              </Show>
              <Show when={value().changed_areas}>
                {text => <section><h3>Changed areas</h3><p>{text()}</p></section>}
              </Show>
              <Show when={value().blockers}>
                {text => <section><h3>Blocker</h3><p>{text()}</p></section>}
              </Show>
              <Show when={value().findings.length > 0}>
                <section>
                  <h3>Active findings</h3>
                  <ul>
                    <For each={value().findings}>{finding => <li>{finding.text}</li>}</For>
                  </ul>
                </section>
              </Show>
            </div>
          </article>
        )}
      </Show>

      <div class="observability-section-heading">
        <div>
          <h3>Meaningful history</h3>
          <p>Continuation-only calls are intentionally omitted.</p>
        </div>
        <Show when={state.activity?.pagination.history.has_more}>
          <Button onClick={() => void props.store.loadOlderActivityHistory()}>
            Load older changes
          </Button>
        </Show>
      </div>

      <div class="handoff-history" role="list" aria-label="Handoff history">
        <Show
          when={history().length > 0}
          fallback={<div class="observability-empty">No meaningful Handoff changes match this filter.</div>}
        >
          <For each={history()}>
            {event => {
              const references = () => event.references ?? {};
              const linkedEvent = () => {
                const value = references().linked_event_id;
                return typeof value === 'string' ? value : null;
              };
              const handoffId = () => {
                const value = references().handoff_id;
                return typeof value === 'string' ? value : null;
              };
              return (
                <article class="handoff-history__row" role="listitem">
                  <div class="handoff-history__time">{timestamp(event.timestamp)}</div>
                  <div class="handoff-history__body">
                    <div class="handoff-history__title">
                      <Badge>{label(event.verb)}</Badge>
                      <Show when={event.tool}>{tool => <code>{tool()}</code>}</Show>
                    </div>
                    <p>{event.text}</p>
                    <div class="handoff-history__actions">
                      <Show when={linkedEvent()}>
                        {id => (
                          <Button
                           
                            onClick={() => openConsoleEvent(event.session_id, event.turn_id, id())}
                          >
                            Open Console event
                          </Button>
                        )}
                      </Show>
                      <Show when={handoffId()}>
                        {id => (
                          <Button onClick={() => void navigator.clipboard.writeText(id())}>
                            Copy Handoff ID
                          </Button>
                        )}
                      </Show>
                    </div>
                  </div>
                </article>
              );
            }}
          </For>
        </Show>
      </div>
    </section>
  );
}
