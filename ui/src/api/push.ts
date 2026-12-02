import { managedPath } from '../app/environment';

export interface PushConfig {
  public_key: string;
}

async function responseJson<T>(response: Response, fallback: string): Promise<T> {
  let body: T & { error?: string; message?: string };
  try {
    body = await response.json() as T & { error?: string; message?: string };
  } catch {
    throw new Error(`${fallback} (HTTP ${response.status}).`);
  }
  if (!response.ok) throw new Error(body.message ?? body.error ?? fallback);
  return body;
}

export async function readPushConfig(runner: string): Promise<PushConfig> {
  const response = await fetch(`${managedPath(runner)}/push`, {
    credentials: 'same-origin',
    cache: 'no-store',
  });
  return responseJson<PushConfig>(response, 'Push configuration is unavailable.');
}

export async function registerPushSubscription(
  runner: string,
  subscription: ReturnType<PushSubscription['toJSON']>,
  vapidPublicKey: string,
): Promise<void> {
  const response = await fetch(`${managedPath(runner)}/push`, {
    method: 'PUT',
    credentials: 'same-origin',
    cache: 'no-store',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ subscription, vapid_public_key: vapidPublicKey }),
  });
  await responseJson<{ subscribed: boolean }>(response, 'Push subscription could not be registered.');
}

export async function removePushSubscription(runner: string, endpoint: string): Promise<void> {
  const response = await fetch(`${managedPath(runner)}/push`, {
    method: 'DELETE',
    credentials: 'same-origin',
    cache: 'no-store',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ endpoint }),
  });
  await responseJson<{ subscribed: boolean }>(response, 'Push subscription could not be removed.');
}
