import { For, createUniqueId } from 'solid-js';
import type { JSX } from 'solid-js';

export interface SelectProps {
  label: string;
  value: string;
  options: readonly string[];
  onValue: (value: string) => void;
  disabled?: boolean;
}

export function Select(props: SelectProps): JSX.Element {
  const id = createUniqueId();
  return (
    <div class="rr-field">
      <label class="rr-field__label" for={id}>
        {props.label}
      </label>
      <select
        id={id}
        class="rr-select"
        disabled={props.disabled}
        value={props.value}
        onChange={(event) => props.onValue(event.currentTarget.value)}
      >
        <For each={props.options}>{(option) => <option value={option}>{option}</option>}</For>
      </select>
    </div>
  );
}
