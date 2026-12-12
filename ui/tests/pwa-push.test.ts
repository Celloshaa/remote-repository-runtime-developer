import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';

test('mobile PWA uses explicit PushManager subscription and persistent service-worker notifications without polling', () => {
  const index = readFileSync('ui/index.html', 'utf8');
  const bootstrap = readFileSync('ui/src/index.tsx', 'utf8');
  const control = readFileSync('ui/src/features/activity/PushNotificationControl.tsx', 'utf8');
  const manage = readFileSync('ui/src/pages/ManagePage.tsx', 'utf8');
  const consoleSource = readFileSync('ui/src/features/activity/ConsolePanel.tsx', 'utf8');
  const api = readFileSync('ui/src/api/push.ts', 'utf8');
  const worker = readFileSync('ui/public/sw.js', 'utf8');
  const manifest = JSON.parse(readFileSync('ui/public/manifest.webmanifest', 'utf8'));
  const icon192 = readFileSync('ui/public/developer-icon-192.png');
  const icon512 = readFileSync('ui/public/developer-icon-512.png');
  const delivery = readFileSync('.github/workflows/developer-delivery.yml', 'utf8');

  assert.match(index, /rel="manifest" href="\/manifest\.webmanifest"/);
  // The owner app is behind Access, including same-origin manifest requests.
  assert.match(index, /rel="manifest"[^>]*crossorigin="use-credentials"/);
  // Node accepts redirect:error by default; the pinned Workers date does not.
  for (const path of ['edge/wrangler.jsonc', 'setup/src/worker.rs', 'desktop/packaging/linux/deploy-online-surface.py']) {
    assert.match(readFileSync(path, 'utf8'), /"fetch_redirect_error"/, path);
  }
  assert.match(bootstrap, /serviceWorker\.register\('\/sw\.js'\)/);
  assert.equal(manifest.display, 'standalone');
  assert.equal(manifest.id, '/');
  assert.equal(manifest.start_url, '/');
  assert(manifest.icons.some((icon: { src?: string; sizes?: string; type?: string }) =>
    icon.src === '/developer-icon-192.png' && icon.sizes === '192x192' && icon.type === 'image/png'));
  assert(manifest.icons.some((icon: { src?: string; sizes?: string; type?: string }) =>
    icon.src === '/developer-icon-512.png' && icon.sizes === '512x512' && icon.type === 'image/png'));
  for (const [icon, size] of [[icon192, 192], [icon512, 512]] as const) {
    assert.equal(icon.subarray(0, 8).toString('hex'), '89504e470d0a1a0a');
    assert.equal(icon.readUInt32BE(16), size);
    assert.equal(icon.readUInt32BE(20), size);
  }
  const buildStep = delivery.slice(delivery.indexOf('- name: Build canonical online surface'));
  const iconGeneratorOffset = buildStep.indexOf('node ui/scripts/generate-pwa-icons.mjs');
  const viteBuildOffset = buildStep.indexOf('repository-runtime-ui exec vite build');
  assert(iconGeneratorOffset >= 0, 'canonical build must generate PWA raster icons');
  assert(viteBuildOffset > iconGeneratorOffset, 'canonical build must generate PWA raster icons before Vite');

  assert.match(control, /Notification\.requestPermission\(\)/);
  assert.match(control, /pushManager\.subscribe\(/);
  assert.match(control, /applicationServerKey/);
  assert.match(control, /registerPushSubscription/);
  assert.match(control, /createEffect/);
  assert.match(control, /subscription\.options\.applicationServerKey/);
  assert.match(control, /removePushSubscription/);
  assert.match(control, /beforeinstallprompt/);
  assert.match(control, /appinstalled/);
  assert.match(control, /display-mode: standalone/);
  assert.match(control, /Install app/);
  assert.match(control, /Add to Home screen/);
  assert.match(control, /model requests, model responses and Turn updates/);
  assert.match(manage, /class="rr-pwa-tools"/);
  assert.match(manage, /<PushNotificationControl runner=\{state\.selectedRunner\} \/>/);
  assert.doesNotMatch(consoleSource, /PushNotificationControl/);
  assert.doesNotMatch(control, /setInterval|EventSource|localStorage/);

  assert.match(api, /\/push/);
  assert.match(api, /credentials: 'same-origin'/);
  assert.match(worker, /addEventListener\('push'/);
  assert.match(worker, /showNotification/);
  assert.match(worker, /developer-icon-192\.png/);
  assert.match(worker, /addEventListener\('notificationclick'/);
  assert.match(worker, /openWindow/);
  assert.match(consoleSource, /get\('section'\) === 'conversation'/);
  assert.match(consoleSource, /hashchange', openNotificationConversation/);
  assert.doesNotMatch(worker, /addEventListener\('fetch'|caches\./);
});
