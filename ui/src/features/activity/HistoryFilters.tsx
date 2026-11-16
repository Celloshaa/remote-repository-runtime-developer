import { For, Show } from 'solid-js';
import type { JSX } from 'solid-js';
import type { AppStore } from '../../app/store';
import { Button } from '../../design/primitives/Button';

export function HistoryFilters(props: {
  store: AppStore;
  surface: 'console' | 'handoff' | 'reports';
}): JSX.Element {
  const state = props.store.state;
  const session = () => state.activity?.selected ?? state.activitySession ?? '';
  const sessions = () => {
    const values = [...(state.activity?.sessions ?? [])];
    for (const item of state.activity?.metadata.sessions ?? []) {
      if (!values.some(candidate => candidate.session_id === item.session_id)) values.push(item);
    }
    return values;
  };
  const turns = () => state.activity?.metadata.turns ?? [];

  const chooseSession = (value: string): void => {
    props.store.historyLink(props.surface, value || null, null);
  };

  const chooseTurn = (value: string): void => {
    props.store.historyLink(props.surface, session() || null, value || null);
  };

  const copy = (value: string): void => {
    if (value) void navigator.clipboard.writeText(value);
  };

  return (
    <div class="history-filters" aria-label="History filters">
      <label>
        <span>Work session</span>
        <select
          aria-label="Work session"
          value={session()}
          onChange={event => chooseSession(event.currentTarget.value)}
        >
          <For each={sessions()}>
            {item => (
              <option value={item.session_id}>
                {item.title?.trim() || item.session_id}
              </option>
            )}
          </For>
        </select>
      </label>
      <Show when={session()}>
        {value => (
          <Button onClick={() => copy(value())}>
            Copy session ID
          </Button>
        )}
      </Show>
      <label>
        <span>Turn</span>
        <select
          aria-label="Turn"
          value={state.activityTurn ?? ''}
          onChange={event => chooseTurn(event.currentTarget.value)}
        >
          <option value="">All turns</option>
          <For each={turns()}>
            {turn => (
              <option value={turn.turn_id}>
                {turn.title?.trim() || turn.turn_id}
              </option>
            )}
          </For>
        </select>
      </label>
      <Show when={state.activityTurn}>
        {value => (
          <Button onClick={() => copy(value())}>
            Copy turn ID
          </Button>
        )}
      </Show>
      <Show when={state.activity?.pagination.sessions.has_more}>
        <Button onClick={() => void props.store.loadOlderActivitySessions()}>
          Older sessions
        </Button>
      </Show>
    </div>
  );
}
