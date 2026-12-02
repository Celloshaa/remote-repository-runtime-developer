import { createEffect, createSignal, Show } from 'solid-js';
import {
  readPushConfig,
  registerPushSubscription,
  removePushSubscription,
} from '../../api/push';

type PushState = 'checking' | 'off' | 'on' | 'busy' | 'denied' | 'error' | 'unsupported';

function supported(): boolean {
  return typeof window !== 'undefined'
    && 'serviceWorker' in navigator
    && 'PushManager' in window
    && 'Notification' in window;
}

function decodeBase64Url(value: string): ArrayBuffer {
  const padding = '='.repeat((4 - value.length % 4) % 4);
  const binary = atob((value + padding).replaceAll('-', '+').replaceAll('_', '/'));
  const bytes = new Uint8Array(binary.length);
  for (let index = 0; index < binary.length; index += 1) {
    bytes[index] = binary.charCodeAt(index);
  }
  return bytes.buffer;
}

function encodeBase64Url(value: ArrayBuffer): string {
  let binary = '';
  for (const byte of new Uint8Array(value)) binary += String.fromCharCode(byte);
  return btoa(binary).replaceAll('+', '-').replaceAll('/', '_').replace(/=+$/u, '');
}

async function existingSubscription(): Promise<PushSubscription | null> {
  const registration = await navigator.serviceWorker.getRegistration();
  return registration ? registration.pushManager.getSubscription() : null;
}

export function PushNotificationControl(props: { runner: string | null | undefined }) {
  const [state, setState] = createSignal<PushState>('checking');
  const [error, setError] = createSignal<string | null>(null);

  let syncGeneration = 0;
  createEffect(() => {
    const runner = props.runner;
    const generation = ++syncGeneration;
    if (!runner || !supported()) {
      setState(runner ? 'unsupported' : 'off');
      return;
    }
    void existingSubscription().then(async subscription => {
      if (generation !== syncGeneration) return;
      if (!subscription || Notification.permission !== 'granted') {
        setState('off');
        return;
      }
      const applicationServerKey = subscription.options.applicationServerKey;
      if (!applicationServerKey) {
        setState('off');
        return;
      }
      await registerPushSubscription(runner, subscription.toJSON(), encodeBase64Url(applicationServerKey));
      if (generation === syncGeneration) setState('on');
    }).catch(cause => {
      if (generation !== syncGeneration) return;
      setError(cause instanceof Error ? cause.message : 'Notification subscription could not be synchronized.');
      setState('error');
    });
  });

  async function enable(): Promise<void> {
    const runner = props.runner;
    if (!runner || !supported() || state() === 'busy') return;
    setState('busy');
    setError(null);
    try {
      const permission = await Notification.requestPermission();
      if (permission !== 'granted') {
        setState('denied');
        return;
      }
      const registration = await navigator.serviceWorker.ready;
      let subscription = await registration.pushManager.getSubscription();
      let vapidPublicKey: string | null = subscription?.options.applicationServerKey
        ? encodeBase64Url(subscription.options.applicationServerKey)
        : null;
      if (!subscription || !vapidPublicKey) {
        if (subscription) await subscription.unsubscribe();
        const config = await readPushConfig(runner);
        vapidPublicKey = config.public_key;
        subscription = await registration.pushManager.subscribe({
          userVisibleOnly: true,
          applicationServerKey: decodeBase64Url(vapidPublicKey),
        });
      }
      await registerPushSubscription(runner, subscription.toJSON(), vapidPublicKey);
      setState('on');
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : 'Notifications could not be enabled.');
      setState('error');
    }
  }

  async function disable(): Promise<void> {
    const runner = props.runner;
    if (!runner || !supported() || state() === 'busy') return;
    setState('busy');
    setError(null);
    const subscription = await existingSubscription().catch(() => null);
    try {
      if (subscription) await removePushSubscription(runner, subscription.endpoint);
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : 'Server subscription cleanup will retry when the expired endpoint is observed.');
    } finally {
      if (subscription) await subscription.unsubscribe().catch(() => false);
      setState('off');
    }
  }

  return <Show when={props.runner && state() !== 'unsupported'}>
    <div class="push-notification-control">
      <button
        type="button"
        disabled={state() === 'checking' || state() === 'busy'}
        aria-pressed={state() === 'on'}
        onClick={() => void (state() === 'on' ? disable() : enable())}
      >
        {state() === 'busy' ? 'Notifications…' : state() === 'on' ? 'Notifications on' : 'Enable notifications'}
      </button>
      <Show when={state() === 'denied'}><small>Allow notifications in browser settings.</small></Show>
      <Show when={error()}>{message => <small role="status">{message()}</small>}</Show>
    </div>
  </Show>;
}
