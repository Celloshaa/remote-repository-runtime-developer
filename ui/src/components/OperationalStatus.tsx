import { createSignal, onCleanup, onMount, Show } from 'solid-js';
import type { JSX } from 'solid-js';
import type { AppStore } from '../app/store';
import { operationalHealth } from '../api/connection';
import { ConnectionHealthPanel } from '../features/machine/ConnectionHealthPanel';
import { Button } from '../design/primitives/Button';

export function OperationalStatus(props: { store: AppStore; inert?: boolean }): JSX.Element {
  const state = props.store.state;
  let footer: HTMLElement | undefined;
  let trigger: HTMLButtonElement | undefined;
  onMount(() => {
    const statusFooter = footer;
    const app = statusFooter?.closest<HTMLElement>('.rr-app');
    if (!app || !statusFooter) return;
    const measure = (): void => app.style.setProperty('--rr-operational-status-height', `${statusFooter.getBoundingClientRect().height}px`);
    const observer = new ResizeObserver(measure);
    measure();
    observer.observe(statusFooter);
    onCleanup(() => {
      observer.disconnect();
      app.style.removeProperty('--rr-operational-status-height');
    });
  });
  const close = (): void => { setOpen(false); queueMicrotask(() => trigger?.focus()); };
  const [open, setOpen] = createSignal(false);
  const remoteConfigured = () => Boolean(state.onboarding?.requirements.remote_configured ?? state.connectionHealth?.remote_configured);
  const status = () => !remoteConfigured()
    ? { label: 'Setup required', tone: 'neutral' as const, detail: 'Finish Network and Cloudflare setup before connection health is relevant.' }
    : !state.onboarding?.completed && state.connectionHealth?.state === 'online'
      ? { label: 'Needs setup/attention', tone: 'warn' as const, detail: 'Finish the remaining setup stages and verify the public model connection.' }
      : operationalHealth(state.connectionHealth, state.connectionHealthError,
        state.connectionHealthConnection === 'loading', state.networkTest);
  return <footer ref={footer} class="rr-operational-status" inert={props.inert}>
    <button ref={trigger} type="button" class="rr-operational-status__button" data-tone={status().tone}
      onClick={() => setOpen(true)}>
      <strong aria-live="polite">{status().label}</strong>
      <span>{status().detail}</span><span>View</span>
    </button>
    <Show when={open()}>
      <dialog class="rr-credentials-dialog rr-health-dialog" aria-label="Connection details"
        ref={dialog => queueMicrotask(() => dialog.showModal())}
        onCancel={event => { event.preventDefault(); close(); }}>
        <Button onClick={close}>Close</Button>
        <p role="status" class="rr-health-dialog__summary"><strong>{status().label}</strong> · {status().detail}</p>
        <Show
          when={remoteConfigured()}
          fallback={<p class="rr-empty">Connection health becomes available after Cloudflare remote access is provisioned.</p>}
        >
          <ConnectionHealthPanel store={props.store} detail />
        </Show>
        <section class="rr-stack" aria-label="Application network diagnosis">
          <h2>Application HTTP / configured proxy</h2>
          <p>Tunnel transport and WSL networking retain their own diagnostics. A failed application request alone does not establish a proxy root cause.</p>
          <Button disabled={!state.selectedRunner || state.networkConnection === 'testing'}
            onClick={() => void props.store.runNetworkTest()}>Test application connection</Button>
          <Show when={state.networkTest}>{result => <p role="status">{result().mode}: {result().application_http.message}</p>}</Show>
          <Show when={state.networkError}>{error => <p role="alert">{error()}</p>}</Show>
        </section>
      </dialog>
    </Show>
  </footer>;
}
