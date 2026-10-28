import { desktopAvailable, setDesktopTheme } from './desktop';

export type UiTheme = 'system' | 'light' | 'dark';

const STORAGE_KEY = 'developer-ui-theme';

export function readUiTheme(): UiTheme {
  try {
    const stored = window.localStorage.getItem(STORAGE_KEY);
    if (stored === 'system' || stored === 'light' || stored === 'dark') return stored;
  } catch {
    // Theme must remain usable when browser storage is unavailable.
  }
  return 'system';
}

export function applyUiTheme(theme: UiTheme): void {
  if (theme === 'system') {
    delete document.documentElement.dataset.theme;
    document.documentElement.style.colorScheme = 'light dark';
  } else {
    document.documentElement.dataset.theme = theme;
    document.documentElement.style.colorScheme = theme;
  }
}

function syncDesktopTheme(theme: UiTheme): void {
  if (!desktopAvailable()) return;
  void setDesktopTheme(theme).catch(() => {
    // Shared UI theme remains authoritative for the web surface even if native chrome is unavailable.
  });
}

export function setUiTheme(theme: UiTheme): void {
  try {
    window.localStorage.setItem(STORAGE_KEY, theme);
  } catch {
    // Applying theme must not depend on persistence being available.
  }
  applyUiTheme(theme);
  syncDesktopTheme(theme);
}

export function initializeUiTheme(): UiTheme {
  const theme = readUiTheme();
  applyUiTheme(theme);
  syncDesktopTheme(theme);
  return theme;
}
