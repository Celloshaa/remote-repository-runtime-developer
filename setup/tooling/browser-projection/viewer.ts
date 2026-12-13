import { DOMBrowserView, webSocketConnection } from '@floegence/floebrowser/viewer';
import '@floegence/floebrowser/viewer.css';

const mount = document.getElementById('projection');
if (!(mount instanceof HTMLElement)) {
  throw new Error('Projection mount missing');
}

const base = new URL('./', window.location.href);
const stream = new URL('stream', base);
stream.protocol = window.location.protocol === 'https:' ? 'wss:' : 'ws:';

const connection = webSocketConnection(stream.href);
const view = new DOMBrowserView(mount, connection, {
  fetchResource: (url, signal) =>
    fetch(url, {
      signal,
      credentials: 'same-origin',
      cache: 'no-store',
    }),
});

// "fit" scales the projected DOM locally. Unlike "responsive", it never sends
// a source viewport command, so the Developer-owned Chrome tab keeps its real
// viewport/device metrics.
view.setViewportMode('fit');

window.addEventListener(
  'pagehide',
  () => {
    view.destroy();
  },
  { once: true },
);
