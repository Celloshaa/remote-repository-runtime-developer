import { For, Show, createSignal, onMount } from 'solid-js';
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
  const [editing, setEditing] = createSignal(false);
  const [saving, setSaving] = createSignal(false);
  const [mode, setMode] = createSignal<NetworkMode>('system');
  const [tunnelProtocol, setTunnelProtocol] = createSignal<TunnelProtocol>('auto');
  const [replaceManual, setReplaceManual] = createSignal(false);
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

  const beginEdit = (): void => {
    const current = settings();
    if (!current) return;
    setMode(current.mode);
    setTunnelProtocol(current.tunnel_protocol);
    setReplaceManual(!current.manual);
    setScheme(current.manual?.scheme ?? 'http');
    setHost(current.manual?.host ?? '');
    setPort(String(current.manual?.port ?? 8080));
    setUsername('');
    setPassword('');
    setBypass(current.manual?.bypass.join(', ') ?? '');
    setSaveError(null);
    setSaveNotice(null);
    setEditing(true);
  };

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
    } else if (current.manual && !replaceManual()) {
      mutation = {
        mode: 'manual',
        tunnel_protocol: tunnelProtocol() === 'quic' ? 'auto' : tunnelProtocol(),
        preserve_manual: true,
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
      setEditing(false);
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
            <div class="rr-item">
              <div class="rr-item__main">
                <div class="rr-item__actions">
                  <strong>Connection mode</strong>
                  <Badge tone="neutral">{MODE_LABELS[current().mode]}</Badge>
                </div>
                <span class="rr-item__detail">
                  {current().mode === 'system' && 'Developer follows the proxy settings available to this Windows user.'}
                  {current().mode === 'direct' && 'Developer application HTTP bypasses configured proxies.'}
                  {current().mode === 'manual' && 'Developer application HTTP uses the saved manual proxy.'}
                </span>
                <span class="rr-item__detail">Cloudflare Tunnel protocol: {current().mode === 'manual' && current().tunnel_protocol === 'auto' ? 'Auto → HTTP/2' : current().tunnel_protocol === 'http2' ? 'HTTP/2' : current().tunnel_protocol === 'quic' ? 'QUIC' : 'Auto'}</span>
              </div>
              <Show when={desktopAvailable() && !editing()}>
                <div class="rr-item__actions">
                  <Button onClick={beginEdit}>Change</Button>
                </div>
              </Show>
            </div>

            <Show when={current().manual}>
              {(manual) => (
                <div class="rr-item">
                  <div class="rr-item__main">
                    <strong>Saved manual proxy</strong>
                    <span class="rr-item__detail rr-machine">
                      {manual().scheme}://{manual().host}:{manual().port}
                    </span>
                    <span class="rr-item__detail">
                      Authentication: {manual().authentication_configured ? 'saved securely' : 'not configured'}
                    </span>
                    <Show when={manual().bypass.length > 0}>
                      <span class="rr-item__detail">
                        Bypass: <bdi dir="ltr" class="rr-machine-inline">{manual().bypass.join(', ')}</bdi>
                      </span>
                    </Show>
                  </div>
                </div>
              )}
            </Show>

            <Show when={desktopAvailable() && editing()}>
              <section class="rr-desktop-network-editor" aria-label="Change application network settings">
                <div class="rr-settings-group__intro">
                  <h3>Change application network</h3>
                  <p>This local Desktop action updates Developer HTTP. If remote access is already configured, Save also reconnects the Agent-owned Cloudflare Tunnel so the selected path takes effect immediately. Repository runtimes and running jobs are not restarted.</p>
                </div>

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
                      : 'Auto lets cloudflared choose the transport. Use an explicit protocol only for network compatibility or troubleshooting.'}
                  </span>
                </label>

                <Show when={mode() === 'manual'}>
                  <Show when={current().manual && !replaceManual()}>
                    <div class="rr-context-callout rr-context-callout--compact">
                      <div>
                        <strong>Use the saved manual proxy</strong>
                        <p>The existing host, bypass list, username and protected password remain unchanged.</p>
                      </div>
                      <Button disabled={saving()} onClick={() => setReplaceManual(true)}>
                        Replace profile
                      </Button>
                    </div>
                  </Show>

                  <Show when={!current().manual || replaceManual()}>
                    <div class="rr-desktop-network-grid">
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
                      <TextInput label="Username (optional)" value={username()} onValue={setUsername} direction="ltr" autocomplete="username" />
                      <TextInput label="Password (optional)" value={password()} onValue={setPassword} direction="ltr" type="password" autocomplete="current-password" />
                      <TextInput label="Bypass (comma-separated)" value={bypass()} onValue={setBypass} direction="ltr" placeholder="localhost, internal.example" />
                    </div>
                    <p class="rr-item__detail">
                      Passwords are sent only through the authenticated local Agent bridge and remain DPAPI-protected in Developer Vault. Re-enter the username to keep an existing saved password while replacing the profile.
                    </p>
                  </Show>
                </Show>

                <Show when={saveError()}>{error => <p class="rr-empty" role="alert">{error()}</p>}</Show>
                <div class="rr-row">
                  <Button disabled={saving()} onClick={() => setEditing(false)}>Cancel</Button>
                  <Button variant="primary" disabled={saving()} onClick={() => void saveDesktopSettings()}>
                    {saving() ? 'Saving…' : 'Save'}
                  </Button>
                </div>
              </section>
            </Show>

            <div class="rr-item">
              <div class="rr-item__main">
                <strong>Where changes are made</strong>
                <span class="rr-item__detail">
                  <Show
                    when={desktopAvailable()}
                    fallback={<>Proxy changes are available only in Developer Desktop on this PC. Online access is read-only so a remote setting cannot disconnect the machine you are managing.</>}
                  >
                    Developer Desktop applies changes through the authenticated local Agent on this PC. Online access remains read-only for this lockout-sensitive setting.
                  </Show>
                </span>
              </div>
            </div>

            <div class="rr-item">
              <div class="rr-item__main">
                <strong>Connection scope</strong>
                <span class="rr-item__detail">
                  The setting above applies to Developer HTTP requests and remote MCP servers. In Manual mode, the Agent explicitly projects the same proxy to Developer's signed proxy-aware Cloudflare Tunnel edge dialer. WSL network settings are not rewritten.
                </span>
              </div>
            </div>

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
