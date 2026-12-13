import { buildPushPayload, type PushSubscription, type VapidKeys } from '@block65/webcrypto-web-push';
import { runnerTransportHeaders, type RunnerEnvironment } from './runners';

const CURRENT_VAPID_KEY = 'push:vapid:current';
const EVENT_TTL_SECONDS = 7 * 24 * 60 * 60;
const SUBSCRIPTION_BODY_LIMIT = 16 * 1024;
const EVENT_BODY_LIMIT = 8 * 1024;
const EVENT_KINDS = new Set(['turn.started', 'turn.completed', 'owner.input_required', 'model.responded']);

export interface PushEnvironment extends RunnerEnvironment {
  PUBLIC_ORIGIN: string;
  RUNNER_ACCESS_CLIENT_ID: string;
  RUNNER_ACCESS_CLIENT_SECRET: string;
  PUSH_SUBSCRIPTIONS: KVNamespace;
}

type StoredVapid = VapidKeys & { id: string };
type StoredSubscription = PushSubscription & {
  subject_hash: string;
  vapid_public_key: string;
};

export interface PushEvent {
  event_id: string;
  kind: 'turn.started' | 'turn.completed' | 'owner.input_required' | 'model.responded';
  project: string;
  summary?: string;
  branch?: string | null;
  conversation_id: string;
  turn_id: string;
}

function jsonError(error: string, status = 400): Response {
  return Response.json({ error }, { status, headers: { 'Cache-Control': 'no-store' } });
}

function encodeBase64Url(bytes: Uint8Array): string {
  let binary = '';
  for (const byte of bytes) binary += String.fromCharCode(byte);
  return btoa(binary).replaceAll('+', '-').replaceAll('/', '_').replace(/=+$/u, '');
}

async function sha256(value: string): Promise<string> {
  const digest = new Uint8Array(await crypto.subtle.digest('SHA-256', new TextEncoder().encode(value)));
  return Array.from(digest, byte => byte.toString(16).padStart(2, '0')).join('');
}

async function readJson(request: Request, limit: number): Promise<unknown> {
  const declared = Number(request.headers.get('Content-Length') ?? '0');
  if (Number.isFinite(declared) && declared > limit) throw new Error('Request is too large');
  const text = await request.text();
  if (new TextEncoder().encode(text).byteLength > limit) throw new Error('Request is too large');
  return JSON.parse(text);
}

function validSubscription(value: unknown): value is PushSubscription {
  if (!value || typeof value !== 'object' || Array.isArray(value)) return false;
  const candidate = value as Partial<PushSubscription>;
  if (typeof candidate.endpoint !== 'string') return false;
  let endpoint: URL;
  try { endpoint = new URL(candidate.endpoint); } catch { return false; }
  if (endpoint.protocol !== 'https:') return false;
  const keys = candidate.keys as { p256dh?: unknown; auth?: unknown } | undefined;
  return Boolean(keys && typeof keys.p256dh === 'string' && keys.p256dh && typeof keys.auth === 'string' && keys.auth);
}

async function vapidRecordKey(publicKey: string): Promise<string> {
  return `push:vapid:${await sha256(publicKey)}`;
}

async function loadVapidByPublicKey(env: PushEnvironment, publicKey: string): Promise<StoredVapid | null> {
  const raw = await env.PUSH_SUBSCRIPTIONS.get(await vapidRecordKey(publicKey));
  if (!raw) return null;
  try {
    const value = JSON.parse(raw) as StoredVapid;
    return value.publicKey === publicKey && typeof value.privateKey === 'string' && typeof value.subject === 'string'
      ? value
      : null;
  } catch {
    return null;
  }
}

async function generateVapid(env: PushEnvironment): Promise<StoredVapid> {
  const pair = await crypto.subtle.generateKey(
    { name: 'ECDSA', namedCurve: 'P-256' },
    true,
    ['sign', 'verify'],
  ) as CryptoKeyPair;
  const rawPublicKey = await crypto.subtle.exportKey('raw', pair.publicKey) as ArrayBuffer;
  const publicKey = encodeBase64Url(new Uint8Array(rawPublicKey));
  const privateJwk = await crypto.subtle.exportKey('jwk', pair.privateKey) as JsonWebKey;
  if (typeof privateJwk.d !== 'string' || !privateJwk.d) throw new Error('VAPID private key export failed');
  const record: StoredVapid = {
    id: await sha256(publicKey),
    subject: env.PUBLIC_ORIGIN,
    publicKey,
    privateKey: privateJwk.d,
  };
  await env.PUSH_SUBSCRIPTIONS.put(await vapidRecordKey(publicKey), JSON.stringify(record));
  await env.PUSH_SUBSCRIPTIONS.put(CURRENT_VAPID_KEY, publicKey);
  return record;
}

async function currentVapid(env: PushEnvironment): Promise<StoredVapid> {
  const current = await env.PUSH_SUBSCRIPTIONS.get(CURRENT_VAPID_KEY);
  if (current) {
    const existing = await loadVapidByPublicKey(env, current);
    if (existing) return existing;
  }
  return generateVapid(env);
}

async function subscriptionKey(slug: string, subject: string, endpoint: string): Promise<string> {
  return `push:sub:${slug}:${await sha256(subject)}:${await sha256(endpoint)}`;
}

export function eventNotification(event: PushEvent, publicOrigin: string, slug: string) {
  const route = new URL(publicOrigin);
  route.hash = `workspace?${new URLSearchParams({
    runner: slug, view: 'console', project: event.project, conversation: event.conversation_id, turn: event.turn_id,
  })}`;
  if (event.kind === 'owner.input_required') route.hash += '&section=conversation';
  const labels = {
    'turn.started': 'Started',
    'turn.completed': 'Finished',
    'owner.input_required': 'Needs your input',
    'model.responded': 'Model replied',
  };
  const context = event.branch ? `${event.project} · ${event.branch}` : event.project;
  return {
    title: `${labels[event.kind]} · ${context}`,
    body: event.summary?.trim() || `${labels[event.kind]} in ${context}. Open this Turn for details.`,
    url: route.toString(),
    tag: `turn:${slug}:${event.turn_id}`,
    reply_url: `/r/${encodeURIComponent(slug)}/history?${new URLSearchParams({project:event.project,conversation_id:event.conversation_id,turn_id:event.turn_id,action:'guidance'})}`,
  };
}

function validEvent(value: unknown): value is PushEvent {
  if (!value || typeof value !== 'object' || Array.isArray(value)) return false;
  const event = value as Partial<PushEvent>;
  return typeof event.event_id === 'string' && event.event_id.length >= 8 && event.event_id.length <= 160
    && typeof event.kind === 'string' && EVENT_KINDS.has(event.kind)
    && (event.summary === undefined || (typeof event.summary === 'string' && event.summary.trim().length > 0 && [...event.summary].length <= 360))
    && (event.branch === undefined || event.branch === null || (typeof event.branch === 'string' && event.branch.length > 0 && event.branch.length <= 1024))
    && typeof event.project === 'string' && event.project.length > 0 && event.project.length <= 200
    && typeof event.conversation_id === 'string' && event.conversation_id.length > 0 && event.conversation_id.length <= 200
    && typeof event.turn_id === 'string' && event.turn_id.length > 0 && event.turn_id.length <= 200;
}

async function listSubscriptions(env: PushEnvironment, slug: string): Promise<Array<{ key: string; subscription: StoredSubscription }>> {
  const prefix = `push:sub:${slug}:`;
  let cursor: string | undefined;
  const result: Array<{ key: string; subscription: StoredSubscription }> = [];
  do {
    const page = await env.PUSH_SUBSCRIPTIONS.list({ prefix, cursor });
    for (const item of page.keys) {
      const raw = await env.PUSH_SUBSCRIPTIONS.get(item.name);
      if (!raw) continue;
      try {
        const subscription = JSON.parse(raw) as StoredSubscription;
        if (validSubscription(subscription) && typeof subscription.vapid_public_key === 'string') {
          result.push({ key: item.name, subscription });
        }
      } catch {
      }
    }
    cursor = page.list_complete ? undefined : page.cursor;
  } while (cursor);
  return result;
}

async function fanout(env: PushEnvironment, slug: string, event: PushEvent): Promise<void> {
  const notification = eventNotification(event, env.PUBLIC_ORIGIN, slug);
  const topic = (await sha256(notification.tag)).slice(0, 32);
  for (const { key, subscription } of await listSubscriptions(env, slug)) {
    const vapid = await loadVapidByPublicKey(env, subscription.vapid_public_key);
    if (!vapid) continue;
    try {
      const payload = await buildPushPayload(
        { data: { ...notification, kind: event.kind, event_id: event.event_id }, options: { ttl: 300, urgency: 'high', topic } },
        subscription,
        vapid,
      );
      const response = await fetch(subscription.endpoint, { ...payload, redirect: 'error' });
      if (response.status === 404 || response.status === 410) {
        await env.PUSH_SUBSCRIPTIONS.delete(key);
      } else if (!response.ok) {
        console.error('Developer Push service rejected delivery', response.status);
      }
    } catch (error) {
      // Endpoint URLs, payloads and VAPID credentials must never enter logs.
      console.error('Developer Push delivery failed', error instanceof Error ? error.name : 'UnknownError');
    }
  }
}

export async function routeOwnerPush(
  request: Request,
  env: PushEnvironment,
  slug: string,
  subject: string,
): Promise<Response> {
  if (request.method === 'GET') {
    const vapid = await currentVapid(env);
    return Response.json({ public_key: vapid.publicKey }, { headers: { 'Cache-Control': 'no-store' } });
  }
  if (request.method === 'PUT') {
    let value: unknown;
    try { value = await readJson(request, SUBSCRIPTION_BODY_LIMIT); } catch { return jsonError('Invalid push subscription'); }
    if (!value || typeof value !== 'object' || Array.isArray(value)) return jsonError('Invalid push subscription');
    const body = value as { subscription?: unknown; vapid_public_key?: unknown };
    if (!validSubscription(body.subscription) || typeof body.vapid_public_key !== 'string') return jsonError('Invalid push subscription');
    if (!await loadVapidByPublicKey(env, body.vapid_public_key)) return jsonError('Unknown VAPID key', 409);
    const subjectHash = await sha256(subject);
    const stored: StoredSubscription = { ...body.subscription, subject_hash: subjectHash, vapid_public_key: body.vapid_public_key };
    await env.PUSH_SUBSCRIPTIONS.put(await subscriptionKey(slug, subject, stored.endpoint), JSON.stringify(stored));
    return Response.json({ subscribed: true }, { headers: { 'Cache-Control': 'no-store' } });
  }
  if (request.method === 'DELETE') {
    let value: unknown;
    try { value = await readJson(request, SUBSCRIPTION_BODY_LIMIT); } catch { return jsonError('Invalid push subscription'); }
    const endpoint = value && typeof value === 'object' && !Array.isArray(value) ? (value as { endpoint?: unknown }).endpoint : null;
    if (typeof endpoint !== 'string' || !endpoint) return jsonError('Invalid push subscription');
    await env.PUSH_SUBSCRIPTIONS.delete(await subscriptionKey(slug, subject, endpoint));
    return Response.json({ subscribed: false }, { headers: { 'Cache-Control': 'no-store' } });
  }
  return new Response(null, { status: 405, headers: { Allow: 'GET, PUT, DELETE' } });
}

export async function routeRunnerPushEvent(
  request: Request,
  env: PushEnvironment,
  slug: string,
  context: Pick<ExecutionContext, 'waitUntil'>,
): Promise<Response> {
  if (request.method !== 'POST') return new Response(null, { status: 405, headers: { Allow: 'POST' } });
  let expected: string;
  try {
    expected = runnerTransportHeaders(env, slug)['X-Developer-Transport-Token'] ?? '';
  } catch {
    return jsonError('Forbidden', 403);
  }
  if (!expected || request.headers.get('X-Developer-Transport-Token') !== expected) return jsonError('Forbidden', 403);
  let value: unknown;
  try { value = await readJson(request, EVENT_BODY_LIMIT); } catch { return jsonError('Invalid push event'); }
  if (!validEvent(value)) return jsonError('Invalid push event');
  const marker = `push:event:${slug}:${await sha256(value.event_id)}`;
  if (await env.PUSH_SUBSCRIPTIONS.get(marker)) {
    return Response.json({ accepted: true, duplicate: true }, { status: 202, headers: { 'Cache-Control': 'no-store' } });
  }
  await env.PUSH_SUBSCRIPTIONS.put(marker, '1', { expirationTtl: EVENT_TTL_SECONDS });
  context.waitUntil(fanout(env, slug, value));
  return Response.json({ accepted: true, duplicate: false }, { status: 202, headers: { 'Cache-Control': 'no-store' } });
}
