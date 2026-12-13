import assert from 'node:assert/strict';
import test from 'node:test';
import { eventNotification, routeOwnerPush, routeRunnerPushEvent, type PushEnvironment } from '../src/push';

class MemoryKv {
  readonly values = new Map<string, string>();
  async get(key: string): Promise<string | null> { return this.values.get(key) ?? null; }
  async put(key: string, value: string): Promise<void> { this.values.set(key, value); }
  async delete(key: string): Promise<void> { this.values.delete(key); }
  async list(options: { prefix?: string; cursor?: string }): Promise<{ keys: Array<{ name: string }>; list_complete: boolean; cursor: string }> {
    const keys = [...this.values.keys()].filter(key => !options.prefix || key.startsWith(options.prefix)).sort().map(name => ({ name }));
    return { keys, list_complete: true, cursor: '' };
  }
}

function b64url(bytes: Uint8Array): string {
  return Buffer.from(bytes).toString('base64url');
}

async function browserSubscription(endpoint = 'https://push.example.test/subscription') {
  const key = await crypto.subtle.generateKey({ name: 'ECDH', namedCurve: 'P-256' }, true, ['deriveBits']);
  const p256dh = b64url(new Uint8Array(await crypto.subtle.exportKey('raw', key.publicKey)));
  const auth = new Uint8Array(16);
  crypto.getRandomValues(auth);
  return { endpoint, expirationTime: null, keys: { p256dh, auth: b64url(auth) } };
}

function environment(kv: MemoryKv): PushEnvironment {
  return {
    PUBLIC_ORIGIN: 'https://developer.example.test',
    RUNNERS: '[]',
    SERVER_RUNNERS: JSON.stringify([{ slug: 'developer', lease_owner: 'developer', origin: 'https://runner.example.test' }]),
    RUNNER_SERVER_TOKENS: JSON.stringify({ developer: 'server-channel-token' }),
    RUNNER_ACCESS_CLIENT_ID: 'unused',
    RUNNER_ACCESS_CLIENT_SECRET: 'unused',
    PUSH_SUBSCRIPTIONS: kv as unknown as KVNamespace,
  };
}

test('owner push config creates durable VAPID identity and subscription mutation is subject scoped', async () => {
  const kv = new MemoryKv();
  const env = environment(kv);
  const configResponse = await routeOwnerPush(new Request('https://developer.example.test/r/developer/push'), env, 'developer', 'owner-1');
  assert.equal(configResponse.status, 200);
  const config = await configResponse.json() as { public_key: string };
  assert(config.public_key.length > 80);
  assert([...kv.values.keys()].some(key => key.startsWith('push:vapid:')));

  const subscription = await browserSubscription();
  const subscribe = await routeOwnerPush(new Request('https://developer.example.test/r/developer/push', {
    method: 'PUT',
    body: JSON.stringify({ subscription, vapid_public_key: config.public_key }),
  }), env, 'developer', 'owner-1');
  assert.equal(subscribe.status, 200);
  assert.equal([...kv.values.keys()].filter(key => key.startsWith('push:sub:developer:')).length, 1);

  const remove = await routeOwnerPush(new Request('https://developer.example.test/r/developer/push', {
    method: 'DELETE',
    body: JSON.stringify({ endpoint: subscription.endpoint }),
  }), env, 'developer', 'owner-1');
  assert.equal(remove.status, 200);
  assert.equal([...kv.values.keys()].filter(key => key.startsWith('push:sub:developer:')).length, 0);
});

test('Runner push event reuses server channel auth, sends real Web Push payload once and dedupes retries', async t => {
  const kv = new MemoryKv();
  const env = environment(kv);
  const config = await (await routeOwnerPush(new Request('https://developer.example.test/r/developer/push'), env, 'developer', 'owner-1')).json() as { public_key: string };
  const subscription = await browserSubscription();
  await routeOwnerPush(new Request('https://developer.example.test/r/developer/push', {
    method: 'PUT',
    body: JSON.stringify({ subscription, vapid_public_key: config.public_key }),
  }), env, 'developer', 'owner-1');

  let sends = 0;
  t.mock.method(globalThis, 'fetch', async (input: string | URL | Request, init?: RequestInit) => {
    sends++;
    assert.equal(String(input), subscription.endpoint);
    const headers = new Headers(init?.headers);
    assert.equal(headers.get('content-encoding'), 'aes128gcm');
    assert.match(headers.get('authorization') ?? '', /^vapid t=/);
    assert(init?.body);
    return new Response(null, { status: 201 });
  });

  const events = [
    { event_id: 'turn-started:conversation:turn', kind: 'turn.started' },
    { event_id: 'turn-completed:conversation:turn', kind: 'turn.completed' },
    { event_id: 'needs-owner:conversation:turn:1', kind: 'owner.input_required' },
    { event_id: 'model-responded:conversation:turn:1', kind: 'model.responded' },
  ].map(event => ({
    ...event,
    project: 'developer',
    conversation_id: 'conversation',
    turn_id: 'turn',
  }));

  const deliver = async (event: (typeof events)[number]) => {
    const waits: Promise<unknown>[] = [];
    const accepted = await routeRunnerPushEvent(new Request('https://developer.example.test/r/developer/push/event', {
      method: 'POST',
      headers: { 'X-Developer-Transport-Token': 'server-channel-token' },
      body: JSON.stringify(event),
    }), env, 'developer', { waitUntil(promise: Promise<unknown>) { waits.push(promise); } });
    await Promise.all(waits);
    return accepted;
  };

  for (const [index, event] of events.entries()) {
    const accepted = await deliver(event);
    assert.equal(accepted.status, 202);
    assert.deepEqual(await accepted.json(), { accepted: true, duplicate: false });
    assert.equal(sends, index + 1);
  }

  const duplicate = await deliver(events[0]);
  assert.equal(duplicate.status, 202);
  assert.deepEqual(await duplicate.json(), { accepted: true, duplicate: true });
  assert.equal(sends, events.length);
});

test('Runner push rejects wrong channel and prunes expired push endpoints', async t => {
  const kv = new MemoryKv();
  const env = environment(kv);
  const config = await (await routeOwnerPush(new Request('https://developer.example.test/r/developer/push'), env, 'developer', 'owner-1')).json() as { public_key: string };
  const subscription = await browserSubscription('https://push.example.test/expired');
  await routeOwnerPush(new Request('https://developer.example.test/r/developer/push', {
    method: 'PUT',
    body: JSON.stringify({ subscription, vapid_public_key: config.public_key }),
  }), env, 'developer', 'owner-1');

  const event = {
    event_id: 'needs-owner:conversation:turn:1',
    kind: 'owner.input_required',
    project: 'developer',
    conversation_id: 'conversation',
    turn_id: 'turn',
  };
  const denied = await routeRunnerPushEvent(new Request('https://developer.example.test/r/developer/push/event', {
    method: 'POST',
    headers: { 'X-Developer-Transport-Token': 'wrong' },
    body: JSON.stringify(event),
  }), env, 'developer', { waitUntil() {} });
  assert.equal(denied.status, 403);

  t.mock.method(globalThis, 'fetch', async () => new Response(null, { status: 410 }));
  const waits: Promise<unknown>[] = [];
  const accepted = await routeRunnerPushEvent(new Request('https://developer.example.test/r/developer/push/event', {
    method: 'POST',
    headers: { 'X-Developer-Transport-Token': 'server-channel-token' },
    body: JSON.stringify(event),
  }), env, 'developer', { waitUntil(promise: Promise<unknown>) { waits.push(promise); } });
  assert.equal(accepted.status, 202);
  await Promise.all(waits);
  assert.equal([...kv.values.keys()].filter(key => key.startsWith('push:sub:developer:')).length, 0);
});


test('semantic notifications identify the branch, summarize the event and open the exact Turn', () => {
  for (const kind of ['turn.started', 'turn.completed', 'owner.input_required', 'model.responded'] as const) {
    const notification = eventNotification({event_id: 'fixture-event', kind, project: 'Fixture', branch: 'feature/alpha', summary: 'Please confirm the new layout before I continue.', conversation_id: 'conversation-a', turn_id: 'turn-a'}, 'https://developer.example.test', 'developer');
    assert.equal(notification.tag, 'turn:developer:turn-a');
    const reply = new URL(notification.reply_url, 'https://developer.example.test');
    assert.equal(reply.pathname, '/r/developer/history');
    assert.equal(reply.searchParams.get('turn_id'), 'turn-a');
    assert.match(notification.title, /Fixture · feature\/alpha/);
    assert.equal(notification.body, 'Please confirm the new layout before I continue.');
    const route = new URLSearchParams(new URL(notification.url).hash.split('?')[1]);
    assert.equal(route.get('conversation'), 'conversation-a');
    assert.equal(route.get('turn'), 'turn-a');
    assert.equal(route.get('view'), 'console');
    assert.equal(route.get('section'), kind === 'owner.input_required' ? 'conversation' : null);
  }
});
