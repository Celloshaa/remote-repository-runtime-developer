import type { JSX } from 'solid-js';

export interface BadgeProps {
  tone?: 'neutral' | 'ok' | 'warn';
  children: JSX.Element;
}

export function Badge(props: BadgeProps): JSX.Element {
  const classes = (): string => {
    const tone = props.tone ?? 'neutral';
    return tone === 'neutral' ? 'rr-badge' : `rr-badge rr-badge--${tone}`;
  };
  return <span class={classes()}>{props.children}</span>;
}
