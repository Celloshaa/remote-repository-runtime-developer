import { Show } from 'solid-js';
import type { JSX } from 'solid-js';

export interface PanelProps {
  title: string;
  hint?: string;
  actions?: JSX.Element;
  children: JSX.Element;
}

export function Panel(props: PanelProps): JSX.Element {
  return (
    <section class="rr-panel">
      <header class="rr-panel__head">
        <div>
          <h2 class="rr-panel__title">{props.title}</h2>
          <Show when={props.hint}>
            <p class="rr-panel__hint">{props.hint}</p>
          </Show>
        </div>
        <Show when={props.actions}>
          <div class="rr-item__actions">{props.actions}</div>
        </Show>
      </header>
      <div class="rr-panel__body">{props.children}</div>
    </section>
  );
}
