import { For, Show, createEffect, createSignal, onMount } from 'solid-js';
import type { JSX } from 'solid-js';
import type { AppStore } from '../../app/store';
import type { NetworkMode, NetworkTestLayer, NetworkTestState, ProxyScheme, TunnelProtocol } from '../../api/network';
import {
  applyDesktopNetworkSettings,
  desktopAvailable,
  reconnectDesktopTunnel,
  type DesktopNetworkMutation,
} from '../../app/desktop';
import { Panel } from '../../design/composites/Panel';
import { Badge } from '../../design/primitives/Badge';
import { Button } from '../../design/primitives/Button';
import { TextInput } from '../../design/primitives/TextInput';

const MODE_LABELS = {
  system: 'System proxy',
  direct: 'Direct connection',
  manual: 'Manual proxy',
} as const;

function layerTone(state: NetworkTestState): 'neutral' | 'ok' | 'warn' {
  if (state === 'ready') return 'ok';
  if (state === 'failed') return 'warn';
  return 'neutral';
}

function layerLabel(state: NetworkTestState): string {
  return state.replaceAll('_', ' ');
}

const TEST_LAYERS = [
  ['Application HTTP', 'application_http'],
  ['Windows host', 'windows_host'],
  ['WSL', 'wsl'],
  ['Cloudflare Tunnel', 'tunnel'],
] as const;

export function NetworkProxyPanel(props: { store: AppStore }): JSX.Element {
  const state = props.store.state;
  const settings = () => state.networkSettings;
  const [saving, setSaving] = createSignal(false);
  const [mode, setMode] = createSignal<NetworkMode>('system');
  const [tunnelProtocol, setTunnelProtocol] = createSignal<TunnelProtocol>('auto');
  const [scheme, setScheme] = createSignal<ProxyScheme>('http');
  const [host, setHost] = createSignal('');
  const [port, setPort] = createSignal('8080');
  const [username, setUsername] = createSignal('');
  const [password, setPassword] = createSignal('');
  const [bypass, setBypass] = createSignal('');
  const [saveError, setSaveError] = createSignal<string | null>(null);
  const [saveNotice, setSaveNotice] = createSignal<string | null>(null);

  onMount(() => {
    if (!settings() && state.networkConnection !== 'loading') void props.store.loadNetworkSettings();
  });

  const hydrateEditor = (): void => {
    const current = settings();
    if (!current) return;
    setMode(current.mode);
    setTunnelProtocol(current.tunnel_protocol);
    setScheme(current.manual?.scheme ?? 'http');
    setHost(current.manual?.host ?? '');
    setPort(String(current.manual?.port ?? 8080));
    setUsername(current.manual?.username ?? '');
    setPassword('');
    setBypass(current.manual?.bypass.join(', ') ?? '');
    setSaveError(null);
  };

  createEffect(() => {
    void settings();
    if (!saving()) hydrateEditor();
  });

  const saveDesktopSettings = async (): Promise<void> => {
    const current = settings();
    if (!current || saving()) return;

    let mutation: DesktopNetworkMutation;
    if (mode() !== 'manual') {
      mutation = {
        mode: mode(),
        tunnel_protocol: tunnelProtocol(),
        preserve_manual: Boolean(current.manual),
      };
    } else {
      const parsedPort = Number.parseInt(port(), 10);
      if (host().trim() === '' || !Number.isInteger(parsedPort) || parsedPort < 1 || parsedPort > 65535) {
        setSaveError('Enter a valid proxy host and port.');
        return;
      }
      if (password() !== '' && username().trim() === '') {
        setSaveError('A proxy username is required when saving a password.');
        return;
      }

      const bypassEntries = bypass()
        .split(',')
        .map(value => value.trim())
        .filter(Boolean);
      const manual = {
        scheme: scheme(),
        host: host().trim(),
        port: parsedPort,
        ...(username().trim() === '' ? {} : { username: username().trim() }),
        bypass: bypassEntries,
      };
      mutation = {
        mode: 'manual',
        tunnel_protocol: tunnelProtocol() === 'quic' ? 'auto' : tunnelProtocol(),
        manual,
        ...(password() === '' ? {} : { password: password() }),
        clear_password:
          password() === ''
          && username().trim() === ''
          && Boolean(current.manual?.authentication_configured),
      };
    }

    const remoteConfigured = Boolean(
      state.onboarding?.requirements.remote_configured || state.connectionHealth?.remote_configured,
    );
    setSaving(true);
    setSaveError(null);
    setSaveNotice(null);
    try {
      await applyDesktopNetworkSettings(mutation);
      let tunnelReconnected = false;
      if (remoteConfigured) {
        try {
          await reconnectDesktopTunnel();
          tunnelReconnected = true;
        } catch {
          // The setting is already durable. Keep recovery local and report the reconnect
          // boundary separately instead of pretending the proxy save itself failed.
        }
      }
      await Promise.all([props.store.loadNetworkSettings(), props.store.loadOnboarding()]);
      if (remoteConfigured) {
        await props.store.runNetworkTest();
        await props.store.loadConnectionHealth(true);
      }
      setPassword('');
      setSaveNotice(remoteConfigured
        ? tunnelReconnected
          ? 'Network settings saved. The Cloudflare Tunnel was reconnected with the selected network path and connection checks were refreshed.'
          : 'Network settings saved, but the Cloudflare Tunnel could not reconnect. Review the connection test below and retry after confirming the proxy is reachable.'
        : 'Network settings saved. Cloudflare Tunnel will use this explicit network path after remote access is configured.');
    } catch (cause) {
      setSaveError(cause instanceof Error ? cause.message : 'Network settings could not be saved.');
    } finally {
      setSaving(false);
    }
  };

  return (
    <Panel
      title="Network & proxy"
      hint="Choose the outbound path before connection verification. Manual mode applies the same explicit proxy to Developer HTTP and the packaged proxy-aware Cloudflare Tunnel; WSL networking remains separate."
      actions={
        <Button
          disabled={!settings()?.test_available || state.networkConnection === 'testing'}
          onClick={() => void props.store.runNetworkTest()}
        >
          {state.networkConnection === 'testing' ? 'Testing…' : 'Test connection'}
        </Button>
      }
    >
      <Show
        when={settings()}
        fallback={
          <p class="rr-empty" role={state.networkError ? 'alert' : undefined}>
            {state.networkError ?? 'Network settings have not been loaded yet.'}
          </p>
        }
      >
        {(current) => (
          <div class="rr-stack">
            <Show
              when={desktopAvailable()}
              fallback={
                <>
                  <div class="rr-item">
                    <div class="rr-item__main">
                      <div class="rr-item__actions">
                        <strong>Connection mode</strong>
                        <Badge tone="neutral">{MODE_LABELS[current().mode]}</Badge>
                      </div>
                      <span class="rr-item__detail">
                        Cloudflare Tunnel protocol: {current().mode === 'manual' && current().tunnel_protocol === 'auto'
                          ? 'Auto → HTTP/2'
                          : current().tunnel_protocol === 'http2'
                            ? 'HTTP/2'
                            : current().tunnel_protocol === 'quic'
                              ? 'QUIC'
                              : 'Auto'}
                      </span>
                    </div>
                  </div>
                  <Show when={current().mode === 'manual' && current().manual}>
                    {manual => (
                      <div class="rr-item">
                        <div class="rr-item__main">
                          <strong>Manual proxy</strong>
                          <span class="rr-item__detail rr-machine">{manual().scheme}://{manual().host}:{manual().port}</span>
                          <Show when={manual().username}>
                            {value => <span class="rr-item__detail">Username: <bdi dir="ltr">{value()}</bdi></span>}
                          </Show>
                          <Show when={manual().bypass.length > 0}>
                            <span class="rr-item__detail">Bypass: <bdi dir="ltr">{manual().bypass.join(', ')}</bdi></span>
                          </Show>
                        </div>
                      </div>
                    )}
                  </Show>
                  <p class="rr-local-only">Network changes are available in Developer Desktop on this PC.</p>
                </>
              }
            >
              <section class="rr-desktop-network-editor" aria-label="Application network settings">
                <div class="rr-desktop-network-primary">
                  <label class="rr-field">
                    <span class="rr-field__label">Connection mode</span>
                    <select
                      class="rr-select"
                      value={mode()}
                      disabled={saving()}
                      onChange={event => {
                        const next = event.currentTarget.value as NetworkMode;
                        setMode(next);
                        if (next === 'manual' && tunnelProtocol() === 'quic') setTunnelProtocol('auto');
                      }}
                    >
                      <option value="system">System proxy</option>
                      <option value="direct">Direct connection</option>
                      <option value="manual">Manual proxy</option>
                    </select>
                  </label>

                  <label class="rr-field">
                    <span class="rr-field__label">Cloudflare Tunnel protocol</span>
                    <select
                      class="rr-select"
                      value={tunnelProtocol()}
                      disabled={saving()}
                      onChange={event => setTunnelProtocol(event.currentTarget.value as TunnelProtocol)}
                    >
                      <option value="auto">Auto (recommended)</option>
                      <option value="http2">HTTP/2</option>
                      <option value="quic" disabled={mode() === 'manual'}>QUIC</option>
                    </select>
                    <span class="rr-field__hint">
                      {mode() === 'manual'
                        ? 'Manual proxy uses the signed TCP edge proxy, so Auto resolves to HTTP/2 and QUIC is unavailable.'
                        : 'Auto lets cloudflared choose the transport.'}
                    </span>
                  </label>
                </div>

                <Show when={mode() === 'manual'}>
                  <div class="rr-desktop-network-grid rr-desktop-network-grid--endpoint">
                    <label class="rr-field">
                      <span class="rr-field__label">Scheme</span>
                      <select
                        class="rr-select"
                        value={scheme()}
                        disabled={saving()}
                        onChange={event => setScheme(event.currentTarget.value as ProxyScheme)}
                      >
                        <option value="http">HTTP</option>
                        <option value="https">HTTPS</option>
                      </select>
                    </label>
                    <TextInput label="Host" value={host()} onValue={setHost} direction="ltr" placeholder="proxy.example" />
                    <TextInput label="Port" value={port()} onValue={setPort} direction="ltr" placeholder="8080" />
                  </div>
                  <div class="rr-desktop-network-grid rr-desktop-network-grid--credentials">
                    <TextInput label="Username (optional)" value={username()} onValue={setUsername} direction="ltr" autocomplete="username" />
                    <TextInput
                      label="Password (optional)"
                      value={password()}
                      onValue={setPassword}
                      direction="ltr"
                      type="password"
                      autocomplete="current-password"
                      placeholder={current().manual?.authentication_configured ? 'Saved — leave blank to keep' : undefined}
                    />
                    <TextInput label="Bypass" value={bypass()} onValue={setBypass} direction="ltr" placeholder="localhost, 127.0.0.1" />
                  </div>
                </Show>

                <Show when={saveError()}>{error => <p class="rr-empty" role="alert">{error()}</p>}</Show>
                <div class="rr-row">
                  <Button variant="primary" disabled={saving()} onClick={() => void saveDesktopSettings()}>
                    {saving() ? 'Saving…' : 'Save network'}
                  </Button>
                </div>
              </section>
            </Show>


            <Show when={saveNotice()}>{notice => <p class="rr-empty" role="status">{notice()}</p>}</Show>
            <Show when={state.networkError}>
              <p role="alert" class="rr-empty">{state.networkError}</p>
            </Show>

            <Show when={state.networkTest}>
              {(result) => (
                <div class="rr-stack" aria-label="Network test results">
                  <strong>Connection test</strong>
                  <For each={TEST_LAYERS}>
                    {([label, key]) => {
                      const layer = (): NetworkTestLayer => result()[key];
                      return (
                        <div class="rr-item">
                          <div class="rr-item__main">
                            <div class="rr-item__actions">
                              <strong>{label}</strong>
                              <Badge tone={layerTone(layer().state)}>{layerLabel(layer().state)}</Badge>
                            </div>
                            <span class="rr-item__detail">{layer().message}</span>
                          </div>
                        </div>
                      );
                    }}
                  </For>
                </div>
              )}
            </Show>
          </div>
        )}
      </Show>
    </Panel>
  );
}
