import { Show } from 'solid-js';
import type { JSX } from 'solid-js';
import { Banner } from '../design/composites/Banner';
import type { AppStore } from '../app/store';

export function Notifications(props: { store: AppStore }): JSX.Element {
  return (
    <div class="rr-notification-region" aria-live="polite">
      <Show when={props.store.state.error}>
        {error => <Banner tone="error" text={error()} onDismiss={() => props.store.dismiss()} />}
      </Show>
      <Show when={props.store.state.notice}>
        {notice => <Banner tone="notice" text={notice()} onDismiss={() => props.store.dismiss()} />}
      </Show>
    </div>
  );
}
