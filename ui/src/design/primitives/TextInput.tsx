import { Show, createUniqueId } from 'solid-js';
import type { JSX } from 'solid-js';

export interface TextInputProps {
  label: string;
  value: string;
  onValue: (value: string) => void;
  placeholder?: string;
  hint?: string;
  disabled?: boolean;
  direction?: 'auto' | 'ltr' | 'rtl';
  type?: 'text' | 'password';
  autocomplete?: string;
}

export function TextInput(props: TextInputProps): JSX.Element {
  const id = createUniqueId();
  return (
    <div class="rr-field">
      <label class="rr-field__label" for={id}>
        {props.label}
      </label>
      <input
        id={id}
        class="rr-input"
        type={props.type ?? 'text'}
        dir={props.direction ?? 'auto'}
        spellcheck={false}
        autocomplete={props.autocomplete ?? 'off'}
        value={props.value}
        placeholder={props.placeholder}
        disabled={props.disabled}
        aria-describedby={props.hint ? `${id}-hint` : undefined}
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
