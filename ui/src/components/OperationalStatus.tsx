import { createEffect, createSignal, Show } from 'solid-js';
import type { JSX } from 'solid-js';
import type { AppStore } from '../app/store';
import { operationalHealth } from '../api/connection';
import { ConnectionHealthPanel } from '../features/machine/ConnectionHealthPanel';
import { Button } from '../design/primitives/Button';
import { desktopAvailable, setDesktopConnectionHealthState } from '../app/desktop';

export function OperationalStatus(props: { store: AppStore; inert?: boolean }): JSX.Element {
  const state = props.store.state;
  let trigger: HTMLButtonElement | undefined;
  const close = (): void => { setOpen(false); queueMicrotask(() => trigger?.focus()); };
  const [open, setOpen] = createSignal(false);
  const remoteConfigured = () => Boolean(state.connectionHealth?.remote_configured ?? state.onboarding?.requirements.remote_configured);
  const status = () => operationalHealth(
    state.connectionHealth,
    state.connectionHealthError,
    state.connectionHealthConnection === 'loading',
    state.networkTest,
  );
  createEffect(() => {
    const connectionState = state.connectionHealth?.state
      ?? (state.connectionHealthConnection === 'loading' ? 'connecting' : state.connectionHealthError ? 'offline' : 'needs_attention');
    if (!desktopAvailable()) return;
    void setDesktopConnectionHealthState(connectionState).catch(() => undefined);
  });
  return <div class="rr-operational-status" inert={props.inert}>
    <button ref={trigger} type="button" class="rr-operational-status__button" data-tone={status().tone}
      title={status().detail} aria-label={`Connection status: ${status().label}`} onClick={() => setOpen(true)}>
      <span class="rr-operational-status__dot" aria-hidden="true" />
      <strong aria-live="polite">{status().label}</strong>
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
  </div>;
}
