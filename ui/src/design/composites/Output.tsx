import type { JSX } from 'solid-js';

export interface OutputProps {
  label: string;
  text: string;
}

/** Verbatim text output (marketplace stdout, serialized tool results, log JSON). */
export function Output(props: OutputProps): JSX.Element {
  return (
    <pre class="rr-output" aria-label={props.label} tabindex="0">
      {props.text}
    </pre>
  );
}
