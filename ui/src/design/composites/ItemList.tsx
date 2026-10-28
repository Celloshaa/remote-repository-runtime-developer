import { For, Show } from 'solid-js';
import type { JSX } from 'solid-js';

export interface ItemListProps<T> {
  items: readonly T[] | null;
  empty: string;
  children: (item: T) => JSX.Element;
}

/** Renders a loaded list, an explicit empty message, or nothing before load. */
export function ItemList<T>(props: ItemListProps<T>): JSX.Element {
  return (
    <Show when={props.items} fallback={null}>
      {(items) => (
        <Show when={items().length > 0} fallback={<p class="rr-empty">{props.empty}</p>}>
          <ul class="rr-list">
            <For each={items()}>{(item) => <li class="rr-item">{props.children(item)}</li>}</For>
          </ul>
        </Show>
      )}
    </Show>
  );
}
