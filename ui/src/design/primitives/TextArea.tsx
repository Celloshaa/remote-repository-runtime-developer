import { Show, createUniqueId } from 'solid-js';
import type { JSX } from 'solid-js';

export interface TextAreaProps {
  label: string;
  value: string;
  onValue: (value: string) => void;
  placeholder?: string;
  hint?: string;
  rows?: number;
  disabled?: boolean;
  direction?: 'auto' | 'ltr' | 'rtl';
}

export function TextArea(props: TextAreaProps): JSX.Element {
  const id = createUniqueId();
  return (
    <div class="rr-field">
      <label class="rr-field__label" for={id}>
        {props.label}
      </label>
      <textarea
        id={id}
        class="rr-textarea"
        dir={props.direction ?? 'auto'}
        spellcheck={false}
        rows={props.rows}
        placeholder={props.placeholder}
        disabled={props.disabled}
        aria-describedby={props.hint ? `${id}-hint` : undefined}
        value={props.value}
        onInput={(event) => props.onValue(event.currentTarget.value)}
      />
      <Show when={props.hint}>
        <span class="rr-field__hint" id={`${id}-hint`}>
          {props.hint}
        </span>
      </Show>
    </div>
  );
}
