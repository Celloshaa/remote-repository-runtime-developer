import { createUniqueId, onCleanup, onMount } from 'solid-js';
import type { JSX } from 'solid-js';

export interface DialogProps {
  title: string;
  children: JSX.Element;
  onClose?: () => void;
}

function focusable(root: HTMLElement): HTMLElement[] {
  return Array.from(
    root.querySelectorAll<HTMLElement>(
      'button:not([disabled]), input:not([disabled]), select:not([disabled]), textarea:not([disabled]), a[href], [tabindex]:not([tabindex="-1"])',
    ),
  ).filter((element) => !element.hasAttribute('hidden') && element.getAttribute('aria-hidden') !== 'true');
}

export function Dialog(props: DialogProps): JSX.Element {
  const titleId = createUniqueId();
  let dialog!: HTMLDivElement;

  onMount(() => {
    const previous = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    const moveFocusInside = () => {
      const targets = focusable(dialog);
      (targets[0] ?? dialog).focus();
    };
    queueMicrotask(moveFocusInside);

    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === 'Escape' && props.onClose) {
        event.preventDefault();
        props.onClose();
        return;
      }
      if (event.key !== 'Tab') return;
      const targets = focusable(dialog);
      if (targets.length === 0) {
        event.preventDefault();
        dialog.focus();
        return;
      }
      const first = targets[0];
      const last = targets[targets.length - 1];
      if (event.shiftKey && document.activeElement === first) {
        event.preventDefault();
        last.focus();
      } else if (!event.shiftKey && document.activeElement === last) {
        event.preventDefault();
        first.focus();
      }
    };

    document.addEventListener('keydown', onKeyDown);
    onCleanup(() => {
      document.removeEventListener('keydown', onKeyDown);
      previous?.focus();
    });
  });

  return (
    <div class="rr-backdrop">
      <div
        ref={dialog}
        class="rr-dialog"
        role="dialog"
        aria-modal="true"
        aria-labelledby={titleId}
        tabIndex={-1}
      >
        <h2 class="rr-dialog__title" id={titleId}>{props.title}</h2>
        {props.children}
      </div>
    </div>
  );
}
