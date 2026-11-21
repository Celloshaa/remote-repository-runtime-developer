export type UiDirection = 'ltr' | 'rtl';

const STORAGE_KEY = 'repository-runtime-ui-direction';

export function readUiDirection(): UiDirection {
  try {
    const stored = window.localStorage.getItem(STORAGE_KEY);
    if (stored === 'rtl' || stored === 'ltr') return stored;
  } catch {
    // Browser storage can be unavailable; direction still has a deterministic fallback.
  }
  return 'ltr';
}

export function applyUiDirection(direction: UiDirection): void {
  document.documentElement.dir = direction;
  document.documentElement.dataset.uiDirection = direction;
}

export function setUiDirection(direction: UiDirection): void {
  try {
    window.localStorage.setItem(STORAGE_KEY, direction);
  } catch {
    // Applying direction must not depend on persistence being available.
  }
  applyUiDirection(direction);
}

export function initializeUiDirection(): UiDirection {
  const direction = readUiDirection();
  applyUiDirection(direction);
  return direction;
}
