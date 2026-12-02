import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';

test('mobile PWA uses explicit PushManager subscription and persistent service-worker notifications without polling', () => {
  const index = readFileSync('ui/index.html', 'utf8');
  const bootstrap = readFileSync('ui/src/index.tsx', 'utf8');
  const control = readFileSync('ui/src/features/activity/PushNotificationControl.tsx', 'utf8');
  const api = readFileSync('ui/src/api/push.ts', 'utf8');
  const worker = readFileSync('ui/public/sw.js', 'utf8');
  const manifest = JSON.parse(readFileSync('ui/public/manifest.webmanifest', 'utf8'));
  const icon192 = readFileSync('ui/public/developer-icon-192.png');
  const icon512 = readFileSync('ui/public/developer-icon-512.png');

  assert.match(index, /rel="manifest" href="\/manifest\.webmanifest"/);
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

  assert.match(control, /Notification\.requestPermission\(\)/);
  assert.match(control, /pushManager\.subscribe\(/);
  assert.match(control, /applicationServerKey/);
  assert.match(control, /registerPushSubscription/);
  assert.match(control, /createEffect/);
  assert.match(control, /subscription\.options\.applicationServerKey/);
  assert.match(control, /removePushSubscription/);
  assert.doesNotMatch(control, /setInterval|EventSource|localStorage/);

  assert.match(api, /\/push/);
  assert.match(api, /credentials: 'same-origin'/);
  assert.match(worker, /addEventListener\('push'/);
  assert.match(worker, /showNotification/);
  assert.match(worker, /developer-icon-192\.png/);
  assert.match(worker, /addEventListener\('notificationclick'/);
  assert.match(worker, /openWindow/);
  assert.doesNotMatch(worker, /addEventListener\('fetch'|caches\./);
});
