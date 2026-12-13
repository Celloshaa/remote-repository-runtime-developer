import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import vm from 'node:vm';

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


test('Android inline reply uses the authenticated Turn message path, retains failure and groups notifications', async () => {
  const handlers: Record<string, (event: any) => void> = {};
  const notifications: any[] = [];
  const requests: any[] = [];
  let accepted = true;
  const origin = 'https://developer.example.test';
  vm.runInNewContext(readFileSync('ui/public/sw.js', 'utf8'), {
    URL, crypto: {randomUUID: () => 'fixture-message-id'},
    self: {location:{origin}, addEventListener:(name:string, handler:any) => {handlers[name]=handler;},
      registration:{showNotification:async (title:string, options:any) => {notifications.push({title,options});}},
      clients:{matchAll:async()=>[],openWindow:async()=>{}}},
    fetch:async (url:string, options:any) => {requests.push({url,options}); return {ok:accepted,json:async()=>({message:{guidance_id:JSON.parse(options.body).message_id}})};},
  });
  const payload = {title:'Needs your input · Fixture',body:'Choose the approach',kind:'owner.input_required',event_id:'event-1',tag:'turn:developer:turn-a',url:origin+'/#workspace?turn=turn-a',reply_url:'/r/developer/history?project=Fixture&conversation_id=chat&turn_id=turn-a&action=guidance'};
  let work: Promise<any> = Promise.resolve();
  handlers.push({data:{json:()=>payload},waitUntil:(promise:Promise<any>)=>{work=promise;}});
  await work;
  const shown=notifications[0].options;
  assert.equal(shown.tag,payload.tag);
  assert.equal(shown.actions[0].type,'text');
  assert.equal(shown.actions[0].action,'reply');
  let closed=0;
  const click={action:'reply',reply:'Use option A for all questions',notification:{data:shown.data,tag:shown.tag,close:()=>{closed++;}},waitUntil:(promise:Promise<any>)=>{work=promise;}};
  handlers.notificationclick(click); await work;
  assert.equal(closed,1);
  assert.equal(requests[0].options.credentials,'same-origin');
  assert.equal(requests[0].options.redirect,'error');
  assert.deepEqual(JSON.parse(requests[0].options.body),{owner_text:click.reply,close_after_response:false,message_id:'fixture-message-id'});
  assert.equal(new URL(requests[0].url).pathname,'/r/developer/history');
  accepted=false;handlers.notificationclick(click);await work;
  assert.equal(closed,1,'failed send must not be reported as sent');
  assert.equal(notifications.at(-1).title,'Reply not sent');
  assert(!notifications.at(-1).options.body.includes(click.reply),'owner reply must not be copied into notification text');
  const before=requests.length;
  handlers.notificationclick({...click,notification:{...click.notification,data:{...shown.data,reply_url:'https://foreign.test/history'}}});await work;
  assert.equal(requests.length,before,'never transmit owner input cross-origin');
});
