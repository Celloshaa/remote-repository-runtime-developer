import { managedPath } from '../app/environment';
import { desktopAvailable, observeDesktopOwner } from '../app/desktop';
import { RELEASE_VERSION } from '../types/contract';

export interface OwnerChange {
  revision: string;
  domains: string[];
  release_version: string;
}

export interface OwnerObserverCallbacks {
  onOpen(): void;
  onChanged(change: OwnerChange): void;
  onReconnecting(): void;
  onError(error: Error): void;
}

export interface OwnerObserver {
  close(): void;
}

function parseOwnerChange(data: string, revision: string): OwnerChange {
  const value = JSON.parse(data) as Partial<OwnerChange>;
  if (
    value.revision !== revision
    || !Array.isArray(value.domains)
    || !value.domains.every(domain => typeof domain === 'string')
    || typeof value.release_version !== 'string'
    || value.release_version !== RELEASE_VERSION
  ) {
    throw new Error('Owner live-state payload is incompatible with this Developer build.');
  }
  return value as OwnerChange;
}

export function observeOwnerState(
  runner: string,
  callbacks: OwnerObserverCallbacks,
): OwnerObserver {
  if (desktopAvailable()) {
    return observeDesktopOwner(runner, {
      onOpen: callbacks.onOpen,
      onReconnecting: callbacks.onReconnecting,
      onChanged(data, revision) {
        try {
          callbacks.onChanged(parseOwnerChange(data ?? '{}', revision));
        } catch (cause) {
          callbacks.onError(cause instanceof Error ? cause : new Error('Owner live-state payload is invalid.'));
        }
      },
      onError: callbacks.onError,
    });
  }

  const source = new EventSource(`${managedPath(runner)}/observe`, {
    withCredentials: true,
  });
  let closed = false;
  source.onopen = () => callbacks.onOpen();
  source.onerror = () => {
    if (!closed) callbacks.onReconnecting();
  };
  source.addEventListener('owner.changed', event => {
    try {
      const message = event as MessageEvent<string> & { lastEventId?: string };
      const parsed = JSON.parse(message.data) as Partial<OwnerChange>;
      const revision = typeof parsed.revision === 'string'
        ? parsed.revision
        : message.lastEventId ?? '';
      callbacks.onChanged(parseOwnerChange(message.data, revision));
    } catch (cause) {
      callbacks.onError(cause instanceof Error ? cause : new Error('Owner live-state payload is invalid.'));
    }
  });

  return {
    close() {
      closed = true;
      source.close();
    },
  };
}
