import { For, Show } from 'solid-js';
import type { JSX } from 'solid-js';
import type { AppStore } from '../../app/store';
import { Button } from '../../design/primitives/Button';

export function HistoryFilters(props: { store: AppStore }): JSX.Element {
  const state = props.store.state;
  const turns = () => state.historyRepository?.history.turns ?? [];
  const selected = () => state.historyTurn ?? '';

  const chooseTurn = (value: string): void => {
    props.store.historyLink('console', value || null);
  };

  const copy = (value: string): void => {
    if (value) void navigator.clipboard.writeText(value);
  };

  return (
    <div class="history-filters" aria-label="Repository history filters">
      <label>
        <span>Turn</span>
        <select
          aria-label="Turn"
          value={selected()}
          onChange={event => chooseTurn(event.currentTarget.value)}
        >
          <option value="">All loaded turns</option>
          <For each={turns()}>
            {turn => (
              <option value={turn.turn_id}>
                {turn.title?.trim() || new Date(turn.started_at).toLocaleString()}
              </option>
            )}
          </For>
        </select>
      </label>
      <Show when={selected()}>
        {value => <Button onClick={() => copy(value())}>Copy turn ID</Button>}
      </Show>
      <div class="history-filters__scope">
        <span>Repository history</span>
        <strong>Newest first · {turns().length} loaded</strong>
      </div>
    </div>
  );
}
