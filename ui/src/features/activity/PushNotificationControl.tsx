import { createEffect, createSignal, onCleanup, onMount, Show } from 'solid-js';
import {
  readPushConfig,
  registerPushSubscription,
  removePushSubscription,
} from '../../api/push';

type PushState = 'checking' | 'off' | 'on' | 'busy' | 'denied' | 'error' | 'unsupported';

type BeforeInstallPromptEvent = Event & {
  prompt(): Promise<void>;
  userChoice: Promise<{ outcome: 'accepted' | 'dismissed'; platform: string }>;
};

let deferredInstallPrompt: BeforeInstallPromptEvent | null = null;
const installPromptListeners = new Set<(event: BeforeInstallPromptEvent | null) => void>();

function publishInstallPrompt(event: BeforeInstallPromptEvent | null): void {
  deferredInstallPrompt = event;
  for (const listener of installPromptListeners) listener(event);
}

function standaloneInstalled(): boolean {
  if (typeof window === 'undefined') return false;
  return window.matchMedia('(display-mode: standalone)').matches
    || Boolean((navigator as Navigator & { standalone?: boolean }).standalone);
}

if (typeof window !== 'undefined') {
  window.addEventListener('beforeinstallprompt', event => {
    event.preventDefault();
    publishInstallPrompt(event as BeforeInstallPromptEvent);
  });
  window.addEventListener('appinstalled', () => publishInstallPrompt(null));
}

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
  const [installPrompt, setInstallPrompt] = createSignal<BeforeInstallPromptEvent | null>(deferredInstallPrompt);
  const [installed, setInstalled] = createSignal(standaloneInstalled());
  const [installBusy, setInstallBusy] = createSignal(false);
  const [installNotice, setInstallNotice] = createSignal<string | null>(null);

  onMount(() => {
    const syncPrompt = (event: BeforeInstallPromptEvent | null): void => { setInstallPrompt(event); };
    const syncInstalled = (): void => { setInstalled(standaloneInstalled()); };
    const displayMode = window.matchMedia('(display-mode: standalone)');
    installPromptListeners.add(syncPrompt);
    displayMode.addEventListener('change', syncInstalled);
    window.addEventListener('appinstalled', syncInstalled);
    onCleanup(() => {
      installPromptListeners.delete(syncPrompt);
      displayMode.removeEventListener('change', syncInstalled);
      window.removeEventListener('appinstalled', syncInstalled);
    });
  });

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

  async function installApp(): Promise<void> {
    if (installed() || installBusy()) return;
    const prompt = installPrompt();
    if (!prompt) {
      setInstallNotice('Open the browser menu and choose Install app or Add to Home screen.');
      return;
    }
    setInstallBusy(true);
    setInstallNotice(null);
    try {
      await prompt.prompt();
      const choice = await prompt.userChoice;
      publishInstallPrompt(null);
      setInstallNotice(choice.outcome === 'accepted'
        ? 'Install accepted. Open Developer from your home screen for the best notification experience.'
        : 'Install dismissed. You can install later from the browser menu.');
    } catch (cause) {
      setInstallNotice(cause instanceof Error ? cause.message : 'Developer could not open the install prompt.');
    } finally {
      setInstallBusy(false);
      setInstalled(standaloneInstalled());
    }
  }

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
    <section
      class="push-notification-control"
      aria-label="Developer app and notifications"
      data-installed={installed() ? 'true' : 'false'}
      data-install-prompt={installPrompt() ? 'ready' : 'manual'}
    >
      <div class="pwa-control-copy">
        <strong>{installed() ? 'Developer app installed' : 'Install Developer'}</strong>
        <small>{installed()
          ? 'Keep notifications on for model requests, model responses and Turn updates.'
          : installPrompt()
            ? 'Install Developer as an app, then enable notifications for important background events.'
            : 'Install from the browser menu (Install app / Add to Home screen), then enable notifications.'}</small>
      </div>
      <div class="pwa-control-actions">
        <Show when={!installed()}>
          <button
            class="pwa-install-action"
            type="button"
            disabled={installBusy()}
            onClick={() => void installApp()}
          >
            {installBusy() ? 'Installing…' : 'Install app'}
          </button>
        </Show>
        <button
          class="pwa-notification-action"
          type="button"
          disabled={state() === 'checking' || state() === 'busy'}
          aria-pressed={state() === 'on'}
          onClick={() => void (state() === 'on' ? disable() : enable())}
        >
          {state() === 'busy' ? 'Notifications…' : state() === 'on' ? 'Notifications on' : 'Enable notifications'}
        </button>
      </div>
      <Show when={installNotice()}>{message => <small class="pwa-control-status" role="status">{message()}</small>}</Show>
      <Show when={state() === 'denied'}><small class="pwa-control-status" role="status">Notifications are blocked. Allow them in browser/site settings, then reload Developer.</small></Show>
      <Show when={state() === 'on'}><small class="pwa-control-status">Notifications are enabled for important Developer events.</small></Show>
      <Show when={state() === 'off'}><small class="pwa-control-status">Notifications are off. Enable them to receive model requests, responses and Turn updates.</small></Show>
      <Show when={error()}>{message => <small class="pwa-control-status" role="status">{message()}</small>}</Show>
    </section>
  </Show>;
}
