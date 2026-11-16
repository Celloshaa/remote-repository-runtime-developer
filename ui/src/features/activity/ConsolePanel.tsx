import { For, Show, createEffect, createSignal } from 'solid-js';
import type { JSX } from 'solid-js';
import type { AppStore } from '../../app/store';
import { Badge } from '../../design/primitives/Badge';
import { Button } from '../../design/primitives/Button';
import type { ActivityStatus, ConsoleEvent } from './model';
import { HistoryFilters } from './HistoryFilters';
import './observability.css';

function verbLabel(verb: string): string {
  const labels: Record<string, string> = {
    called: 'Called',
    ran: 'Ran',
    edited: 'Edited',
    added: 'Added',
    viewed: 'Viewed',
    exited: 'Exited',
    started: 'Started',
    completed: 'Completed',
    failed: 'Failed',
    cancelled: 'Cancelled',
  };
  return labels[verb] ?? verb.replaceAll('_', ' ').replace(/^./, value => value.toUpperCase());
}

function statusTone(status?: ActivityStatus | null): 'neutral' | 'ok' | 'warn' {
  if (status === 'success') return 'ok';
  if (status === 'running' || status === 'failed' || status === 'cancelled') return 'warn';
  return 'neutral';
}

function timestamp(value: number): string {
  return new Date(value).toLocaleTimeString([], {
    hour: '2-digit',
    minute: '2-digit',
    second: '2-digit',
  });
}

function referenceText(event: ConsoleEvent): string {
  return JSON.stringify(event.references ?? {}, null, 2);
}

export function ConsolePanel(props: { store: AppStore }): JSX.Element {
  const state = props.store.state;
  const events = () => props.store.consoleItems();
  const [follow, setFollow] = createSignal(true);
  const [unseen, setUnseen] = createSignal(0);
  let timeline!: HTMLDivElement;
  let previousSession: string | null | undefined;
  let previousEventIds = new Set<string>();
  let previousLatestTimestamp = 0;
  let savedTop = 0;
  let savedHeight = 0;

  const scrollToTail = (): void => {
    setFollow(true);
    setUnseen(0);
    if (timeline) timeline.scrollTop = timeline.scrollHeight;
  };

  createEffect(() => {
    const session = state.activity?.selected ?? state.activitySession;
    const feed = events();
    const nextIds = new Set(feed.map(event => event.event_id));
    const nextLatestTimestamp = Math.max(0, ...feed.map(event => event.timestamp));

    if (session !== previousSession) {
      previousSession = session;
      previousEventIds = nextIds;
      previousLatestTimestamp = nextLatestTimestamp;
      setFollow(true);
      setUnseen(0);
      queueMicrotask(scrollToTail);
    } else {
      const added = feed.filter(event => !previousEventIds.has(event.event_id));
      const newer = added.filter(event => event.timestamp >= previousLatestTimestamp);
      if (newer.length) {
        if (follow()) queueMicrotask(scrollToTail);
        else setUnseen(count => count + newer.length);
      } else if (added.length && timeline) {
        const top = savedTop;
        const height = savedHeight;
        queueMicrotask(() => {
          timeline.scrollTop = top + timeline.scrollHeight - height;
          savedTop = timeline.scrollTop;
          savedHeight = timeline.scrollHeight;
        });
      }
      previousEventIds = nextIds;
      previousLatestTimestamp = nextLatestTimestamp;
    }

    queueMicrotask(() => {
      if (!timeline) return;
      savedTop = timeline.scrollTop;
      savedHeight = timeline.scrollHeight;
    });
  });

  createEffect(() => {
    events();
    const target = new URLSearchParams(location.hash.split('?')[1] ?? '').get('event');
    if (!target) return;
    queueMicrotask(() => {
      const row = timeline?.querySelector<HTMLElement>(`[data-event-id="${CSS.escape(target)}"]`);
      row?.scrollIntoView({ block: 'center' });
      row?.focus({ preventScroll: true });
    });
  });

  const onScroll = (): void => {
    savedTop = timeline.scrollTop;
    savedHeight = timeline.scrollHeight;
    const distance = timeline.scrollHeight - timeline.scrollTop - timeline.clientHeight;
    const atTail = distance <= 2;
    setFollow(atTail);
    if (atTail) setUnseen(0);
  };

  const copy = (value: string): void => {
    void navigator.clipboard.writeText(value);
  };

  return (
    <section class="observability-surface console-surface" aria-labelledby="console-heading">
      <header class="observability-header">
        <div>
          <p class="observability-eyebrow">Repository execution</p>
          <h2 id="console-heading">Console</h2>
          <p>Chronological tool and execution events for the selected Work Session.</p>
        </div>
        <Badge tone={state.activityConnection === 'live' ? 'ok' : state.activityConnection === 'reconnecting' ? 'warn' : 'neutral'}>
          {state.activityConnection === 'live' ? 'Live' : state.activityConnection.replaceAll('-', ' ')}
        </Badge>
      </header>

      <HistoryFilters store={props.store} surface="console" />

      <Show when={state.activityError}>
        {message => <p class="observability-notice" role="alert">{message()}</p>}
      </Show>
      <Show when={state.activity?.degraded}>
        <p class="observability-notice" role="status">Some repository history could not be recorded or read.</p>
      </Show>

      <div class="console-toolbar">
        <Show when={state.activity?.pagination.history.has_more}>
          <Button onClick={() => void props.store.loadOlderActivityHistory()}>
            Load older Console events
          </Button>
        </Show>
        <Show when={unseen() > 0}>
          <Button variant="primary" onClick={scrollToTail}>
            {unseen()} new event{unseen() === 1 ? '' : 's'} · Latest
          </Button>
        </Show>
      </div>

      <div
        ref={timeline}
        class="console-stream"
        aria-label="Console event stream"
        onScroll={onScroll}
        tabindex="0"
      >
        <Show
          when={events().length > 0}
          fallback={
            <div class="observability-empty" role="status">
              {state.activityConnection === 'loading'
                ? 'Loading Console…'
                : 'No Console events match this Work Session and turn.'}
            </div>
          }
        >
          <For each={events()}>
            {event => (
              <article class="console-row" data-event-id={event.event_id} tabindex="-1">
                <time datetime={new Date(event.timestamp).toISOString()}>{timestamp(event.timestamp)}</time>
                <strong class="console-row__verb">{verbLabel(event.verb)}</strong>
                <span class="console-row__text">{event.text}</span>
                <span class="console-row__meta">
                  <Show when={event.tool}>{tool => <code>{tool()}</code>}</Show>
                  <Show when={event.status}>
                    {status => <Badge tone={statusTone(status())}>{status()}</Badge>}
                  </Show>
                </span>
                <details class="console-row__inspect">
                  <summary>Inspect</summary>
                  <dl>
                    <div><dt>Event</dt><dd><code>{event.event_id}</code></dd></div>
                    <div><dt>Session</dt><dd><code>{event.session_id}</code></dd></div>
                    <Show when={event.turn_id}>
                      {turn => <div><dt>Turn</dt><dd><code>{turn()}</code></dd></div>}
                    </Show>
                  </dl>
                  <div class="console-row__actions">
                    <Button onClick={() => copy(event.event_id)}>Copy event ID</Button>
                    <Show when={event.turn_id}>
                      {turn => <Button onClick={() => copy(turn())}>Copy turn ID</Button>}
                    </Show>
                  </div>
                  <Show when={Object.keys(event.references ?? {}).length > 0}>
                    <pre>{referenceText(event)}</pre>
                  </Show>
                </details>
              </article>
            )}
          </For>
        </Show>
      </div>
    </section>
  );
}
