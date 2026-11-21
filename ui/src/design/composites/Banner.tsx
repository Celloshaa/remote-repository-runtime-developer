import { Show } from 'solid-js';
import type { JSX } from 'solid-js';
import { Button } from '../primitives/Button';

export interface BannerProps {
  tone: 'error' | 'notice' | 'warn';
  text: string;
  onDismiss?: () => void;
}

export function Banner(props: BannerProps): JSX.Element {
  return (
    <div class={`rr-banner rr-banner--${props.tone}`} role={props.tone === 'error' ? 'alert' : 'status'}>
      <p class="rr-banner__text" dir="auto">{props.text}</p>
      <Show when={props.onDismiss}>
        <Button aria-label="Dismiss" onClick={() => props.onDismiss?.()}>
          Dismiss
        </Button>
      </Show>
    </div>
  );
}
