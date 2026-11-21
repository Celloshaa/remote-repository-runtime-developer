import { For } from 'solid-js';
import type { JSX } from 'solid-js';

export interface Tab { id: string; label: string; }
export interface TabsProps { tabs: readonly Tab[]; active: string; onSelect: (id: string) => void; }

export function Tabs(props: TabsProps): JSX.Element {
  const move = (event: KeyboardEvent, id: string): void => {
    const index = props.tabs.findIndex((tab) => tab.id === id);
    if (index < 0) return;
    let next = index;
    if (event.key === 'ArrowRight') next = (index + 1) % props.tabs.length;
    else if (event.key === 'ArrowLeft') next = (index - 1 + props.tabs.length) % props.tabs.length;
    else if (event.key === 'Home') next = 0;
    else if (event.key === 'End') next = props.tabs.length - 1;
    else return;
    event.preventDefault();
    const target = props.tabs[next];
    props.onSelect(target.id);
    document.getElementById(`rr-tab-${target.id}`)?.focus();
  };
  return (
    <div class="rr-tabs" role="tablist" aria-label="Repository navigation">
      <For each={props.tabs}>
        {(tab) => (
          <button
            id={`rr-tab-${tab.id}`} type="button" class="rr-tab" role="tab"
            aria-selected={props.active === tab.id} aria-controls={`rr-panel-${tab.id}`}
            tabindex={props.active === tab.id ? 0 : -1}
            onKeyDown={(event) => move(event, tab.id)} onClick={() => props.onSelect(tab.id)}
          >{tab.label}</button>
        )}
      </For>
    </div>
  );
}
