import { For, Show, createEffect, createSignal } from 'solid-js';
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

function statusTone(status?: string): 'neutral' | 'ok' | 'warn' {
  if (status === 'success' || status === 'completed') return 'ok';
  if (status === 'running' || status === 'failed' || status === 'cancelled') return 'warn';
  return 'neutral';
}

function finding(kind: string): boolean {
  return kind.toLowerCase() === 'finding';
}

export function ConsolePanel(props: { store: AppStore }): JSX.Element {
  const state = props.store.state;
  const turns = () => props.store.repositoryTurns();
  const [expanded, setExpanded] = createSignal<Record<string, boolean>>({});
  const [unseen, setUnseen] = createSignal(0);
  let timeline!: HTMLDivElement;
  let previousIds = new Set<string>();

  createEffect(() => {
    const feed = turns();
    const nextIds = new Set(feed.map(turn => turn.turn_id));
    const added = feed.filter(turn => !previousIds.has(turn.turn_id));
    if (previousIds.size > 0 && added.length > 0 && timeline) {
      const top = timeline.scrollTop;
      const height = timeline.scrollHeight;
      if (top > 48) {
        setUnseen(count => count + added.length);
        queueMicrotask(() => {
          timeline.scrollTop = top + timeline.scrollHeight - height;
        });
      } else {
        queueMicrotask(() => { timeline.scrollTop = 0; });
      }
    }
    previousIds = nextIds;
  });

  const onScroll = (): void => {
    if (!timeline) return;
    if (timeline.scrollTop <= 48) setUnseen(0);
    const distanceToBottom = timeline.scrollHeight - timeline.scrollTop - timeline.clientHeight;
    if (
      distanceToBottom <= 160
      && state.repository?.history.has_more
      && !state.historyLoading
    ) {
      void props.store.loadOlderRepositoryHistory();
    }
  };

  const showLatest = (): void => {
    setUnseen(0);
    if (timeline) timeline.scrollTop = 0;
  };

  const toggleDetail = async (item: { item_id: string; detail_available: boolean }): Promise<void> => {
    const next = !expanded()[item.item_id];
    if (next && item.detail_available && !props.store.repositoryLogItemDetail(item.item_id)) {
      await props.store.loadRepositoryLogItem(item.item_id);
    }
    setExpanded(current => ({ ...current, [item.item_id]: next }));
  };

  return (
    <section class="observability-surface console-surface" aria-labelledby="console-heading">
      <header class="observability-header">
        <div>
          <p class="observability-eyebrow">Repository history</p>
          <h2 id="console-heading">Console</h2>
          <p>Newest repository turns, grouped as User Prompt → chronological Log → Artifacts.</p>
        </div>
        <Badge tone={state.activityConnection === 'live' ? 'ok' : 'neutral'}>
          {state.activityConnection === 'live' ? 'Live' : 'History'}
        </Badge>
      </header>

      <HistoryFilters store={props.store} />

      <Show when={state.historyError}>
        {message => <p class="observability-notice" role="alert">{message()}</p>}
      </Show>

      <div class="console-toolbar">
        <span class="console-toolbar__count">{turns().length} loaded turn{turns().length === 1 ? '' : 's'}</span>
        <Show when={unseen() > 0}>
          <Button variant="primary" onClick={showLatest}>
            {unseen()} new turn{unseen() === 1 ? '' : 's'} · Latest
          </Button>
        </Show>
      </div>

      <div
        ref={timeline}
        class="console-stream turn-bundle-stream"
        aria-label="Repository TurnBundle stream"
        onScroll={onScroll}
        tabindex="0"
      >
        <Show
          when={turns().length > 0}
          fallback={
            <div class="observability-empty" role="status">
              {state.repository
                ? 'No repository turns are recorded yet.'
                : 'Open this repository to load its history.'}
            </div>
          }
        >
          <For each={turns()}>
            {turn => (
              <article class="turn-bundle" data-turn-id={turn.turn_id}>
                <header class="turn-bundle__header">
                  <div>
                    <span>Turn</span>
                    <strong>{turn.title?.trim() || timestamp(turn.started_at)}</strong>
                  </div>
                  <code>{turn.turn_id}</code>
                </header>

                <section class="turn-bundle__prompt" aria-label="User Prompt">
                  <h3>User Prompt</h3>
                  <p>{turn.user_prompt ?? 'Prompt unavailable because the host did not supply exact prompt bytes.'}</p>
                </section>

                <section class="turn-bundle__log" aria-label="Chronological log">
                  <div class="turn-bundle__section-title">
                    <h3>Log</h3>
                    <span>{turn.log_items.length} item{turn.log_items.length === 1 ? '' : 's'}</span>
                  </div>
                  <Show
                    when={turn.log_items.length > 0}
                    fallback={<p class="turn-bundle__empty">No logical log items for this turn.</p>}
                  >
                    <For each={[...turn.log_items].sort((left, right) => left.ordinal - right.ordinal)}>
                      {item => {
                        const detail = () => props.store.repositoryLogItemDetail(item.item_id);
                        const loading = () => state.historyDetailLoading.includes(item.item_id);
                        return (
                          <article
                            class="console-log-row"
                            classList={{ 'console-log-row--finding': finding(item.kind) }}
                            data-log-item-id={item.item_id}
                          >
                            <div class="console-log-row__rail" aria-hidden="true"><span /></div>
                            <div class="console-log-row__body">
                              <div class="console-log-row__heading">
                                <strong>{label(item.kind)}</strong>
                                <time datetime={new Date(item.occurred_at).toISOString()}>
                                  {timestamp(item.occurred_at)}
                                </time>
                                <Show when={item.status}>
                                  {status => <Badge tone={statusTone(status())}>{status()}</Badge>}
                                </Show>
                              </div>
                              <p>{item.summary}</p>
                              <Show when={item.detail_available}>
                                <Button
                                  onClick={() => void toggleDetail(item)}
                                  disabled={loading()}
                                >
                                  {loading() ? 'Loading…' : expanded()[item.item_id] ? 'Hide details' : 'Show more'}
                                </Button>
                              </Show>
                              <Show when={expanded()[item.item_id] && detail()}>
                                {value => (
                                  <pre class="console-log-row__detail">
                                    {JSON.stringify(value().detail ?? value(), null, 2)}
                                  </pre>
                                )}
                              </Show>
                            </div>
                          </article>
                        );
                      }}
                    </For>
                  </Show>
                </section>

                <Show when={turn.artifacts.length > 0}>
                  <section class="turn-bundle__artifacts" aria-label="Produced Artifacts">
                    <div class="turn-bundle__section-title">
                      <h3>Artifacts</h3>
                      <span>{turn.artifacts.length}</span>
                    </div>
                    <div class="turn-artifact-list">
                      <For each={[...turn.artifacts].sort((left, right) => left.ordinal - right.ordinal)}>
                        {artifact => (
                          <article class="turn-artifact" classList={{ 'turn-artifact--stale': artifact.stale }}>
                            <div>
                              <strong>{artifact.label}</strong>
                              <code>{artifact.uri}</code>
                            </div>
                            <div class="turn-artifact__actions">
                              <Show when={artifact.stale}><Badge tone="warn">Stale</Badge></Show>
                              <a href={artifact.uri} target="_blank" rel="noreferrer">Open</a>
                            </div>
                          </article>
                        )}
                      </For>
                    </div>
                  </section>
                </Show>
              </article>
            )}
          </For>

          <Show when={state.repository?.history.has_more}>
            <div class="turn-bundle-more">
              <Button
                onClick={() => void props.store.loadOlderRepositoryHistory()}
                disabled={state.historyLoading}
              >
                {state.historyLoading ? 'Loading older turns…' : 'Load older turns'}
              </Button>
            </div>
          </Show>
        </Show>
      </div>
    </section>
  );
}
