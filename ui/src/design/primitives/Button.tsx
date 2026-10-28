import { splitProps } from 'solid-js';
import type { JSX } from 'solid-js';

export interface ButtonProps extends JSX.ButtonHTMLAttributes<HTMLButtonElement> {
  variant?: 'default' | 'primary' | 'danger';
}

export function Button(props: ButtonProps): JSX.Element {
  const [local, rest] = splitProps(props, ['variant', 'class', 'children']);
  const classes = (): string => {
    const variant = local.variant ?? 'default';
    const parts = ['rr-button'];
    if (variant !== 'default') parts.push(`rr-button--${variant}`);
    if (local.class) parts.push(local.class);
    return parts.join(' ');
  };
  return (
    <button type="button" class={classes()} {...rest}>
      {local.children}
    </button>
  );
}
