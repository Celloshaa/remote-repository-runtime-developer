import { For, Show, createEffect, createSignal, onMount } from 'solid-js';
import type { JSX } from 'solid-js';
import {
  desktopAvailable,
  readDesktopCredentialStatus,
  reconnectDesktopTunnel,
  reconcileDesktopRemoteRelease,
  restartDesktopAgent,
  type DesktopCredentialStatus,
} from '../../app/desktop';
import { Panel } from '../../design/composites/Panel';
import { Badge } from '../../design/primitives/Badge';
import { Button } from '../../design/primitives/Button';
import type { AppStore } from '../../app/store';
import type { ConnectionState, HealthLayer } from '../../api/connection';
import { workersAiSettings } from '../../api/workers-ai';

const LABELS: Record<ConnectionState, string> = {
  online: 'Online',
  connecting: 'Connecting',
  reconnecting: 'Reconnecting',
  degraded: 'Degraded',
  local_only: 'Needs setup/attention',
  offline: 'Offline',
  needs_attention: 'Needs attention',
  not_configured: 'Not configured',
};

function tone(state: ConnectionState): 'neutral' | 'ok' | 'warn' {
  if (state === 'online') return 'ok';
  if (state === 'connecting' || state === 'reconnecting' || state === 'not_configured') return 'neutral';
  return 'warn';
}

function layerTone(layer: HealthLayer): 'neutral' | 'ok' | 'warn' {
  if (layer.state === 'ready') return 'ok';
  if (['unknown', 'connecting', 'reconnecting', 'not_configured'].includes(layer.state)) return 'neutral';
  return 'warn';
}

function credentialTone(state: string): 'neutral' | 'ok' | 'warn' {
  if (state === 'saved') return 'ok';
  if (state === 'unavailable') return 'warn';
  return 'neutral';
}

function credentialLabel(state: string): string {
  if (state === 'saved') return 'Saved';
  if (state === 'unavailable') return 'Unavailable';
  return 'Missing';
}

const LAYERS = [
  ['Local Agent / host control', 'host'],
  ['Runner process / protocol', 'runner'],
  ['Agent path', 'agent'],
  ['Tunnel', 'tunnel'],
  ['Edge', 'edge'],
  ['End-to-end MCP', 'mcp'],
  ['Authentication', 'auth'],
  ['Network', 'network'],
] as const;

export function ConnectionHealthPanel(props: {
  store: AppStore;
  detail?: boolean;
}): JSX.Element {
  const state = props.store.state;
  const health = () => state.connectionHealth;
  const [reconnecting, setReconnecting] = createSignal(false);
  const [repairing, setRepairing] = createSignal(false);
  const [restarting, setRestarting] = createSignal(false);
  const [reconnectError, setReconnectError] = createSignal<string | null>(null);
  const [credentials, setCredentials] = createSignal<DesktopCredentialStatus | null>(null);
  const [primaryAccountId, setPrimaryAccountId] = createSignal('');

  const loadCredentialStatus = async (): Promise<void> => {
    if (!desktopAvailable()) return;
    try {
      setCredentials(await readDesktopCredentialStatus());
    } catch {
      setCredentials(null);
    }
  };

  const loadPrimaryAccount = async (): Promise<void> => {
    const runner = state.selectedRunner;
    if (!runner) {
      setPrimaryAccountId('');
      return;
    }
    try {
      const settings = await workersAiSettings(runner);
      setPrimaryAccountId(settings.primary.account_id);
    } catch {
      setPrimaryAccountId('');
    }
  };

  const publicOrigin = (): string => {
    const fromDesktop = credentials()?.metadata.public_origin?.trim();
    if (fromDesktop) return fromDesktop;
    if (!desktopAvailable() && typeof window !== 'undefined') return window.location.origin;
    return '';
  };

  const reconnectTunnel = async (): Promise<void> => {
    if (reconnecting()) return;
    setReconnecting(true);
    setReconnectError(null);
    try {
      await reconnectDesktopTunnel();
      await props.store.loadConnectionHealth();
      await loadCredentialStatus();
    } catch (cause) {
      setReconnectError(cause instanceof Error ? cause.message : 'Remote access could not be reconnected.');
    } finally {
      setReconnecting(false);
    }
  };

  const repairRemote = async (): Promise<void> => {
    if (repairing()) return;
    setRepairing(true);
    setReconnectError(null);
    try {
      await reconcileDesktopRemoteRelease();
      await props.store.loadConnectionHealth(true);
      await loadCredentialStatus();
    } catch (cause) {
      setReconnectError(cause instanceof Error ? cause.message : 'Remote access could not be reconciled.');
    } finally {
      setRepairing(false);
    }
  };

  const restartRunner = async (): Promise<void> => {
    if (restarting()) return;
    setRestarting(true);
    setReconnectError(null);
    try {
      await restartDesktopAgent();
      await props.store.loadConnectionHealth(true);
    } catch (cause) {
      setReconnectError(cause instanceof Error ? cause.message : 'Runner restart was refused or failed.');
    } finally {
      setRestarting(false);
    }
  };

  const remoteConfigured = (): boolean => Boolean(
    state.onboarding?.requirements.remote_configured ?? health()?.remote_configured,
  );

  createEffect(() => {
    void state.credentialsVersion;
    void state.selectedRunner;
    void Promise.all([loadPrimaryAccount(), loadCredentialStatus()]);
  });

  onMount(() => {
    if (remoteConfigured() && !health()) void props.store.loadConnectionHealth();
  });

  const checkedAt = (): string | null => {
    const value = state.connectionHealthCheckedAt;
    return value === null ? null : new Date(value).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit', second: '2-digit' });
  };

  const needsCredentialAction = (): boolean => {
    const credential = credentials()?.credentials.cloudflare_api.state;
    return credential === 'missing'
      || credential === 'unavailable'
      || health()?.layers.auth.state === 'needs_attention';
  };

  return (
    <Panel
      title="Connection"
      hint="Remote health is a live read-only projection. Cloudflare and the Runner retain retry and transport authority."
      actions={
        <>
          <Show when={health()?.actions.includes('retry') || (!health() && remoteConfigured())}>
            <Button
              disabled={state.connectionHealthConnection === 'loading'}
              onClick={() => void props.store.loadConnectionHealth()}
            >
              {state.connectionHealthConnection === 'loading' ? 'Checking…' : 'Retry check'}
            </Button>
          </Show>
          <Show when={desktopAvailable() && health()?.actions.includes('reconnect_tunnel')}>
            <Button disabled={reconnecting()} onClick={() => void reconnectTunnel()}>
              {reconnecting() ? 'Reconnecting…' : 'Reconnect Tunnel'}
            </Button>
          </Show>
          <Show when={desktopAvailable() && remoteConfigured()}>
            <Button disabled={repairing()} onClick={() => void repairRemote()}>
              {repairing() ? 'Repairing…' : 'Repair / reconcile'}
            </Button>
          </Show>
          <Show when={desktopAvailable()}>
            <Button disabled={restarting()} onClick={() => void restartRunner()}>
              {restarting() ? 'Restarting…' : 'Restart Runner'}
            </Button>
          </Show>
          <Show when={health()?.actions.includes('diagnose')}>
            <Button onClick={() => props.store.navigate('deployment', null)}>Diagnostics</Button>
          </Show>
        </>
      }
    >
      <Show
        when={health()}
        fallback={
          <p class="rr-empty" role={state.connectionHealthError ? 'alert' : undefined}>
            {!remoteConfigured()
              ? 'Remote access is not configured yet. Configure the Primary account and remote access in Tokens & proxy.'
              : state.connectionHealthError && /(HTTP 401|HTTP 403|unauthori[sz]ed|forbidden|authentication)/i.test(state.connectionHealthError)
                ? 'The public endpoint is reachable, but authentication is required.'
                : state.connectionHealthError ?? 'Connection health has not been checked yet.'}
          </p>
        }
      >
        {(current) => (
          <div class="rr-stack">
            <div class="rr-item">
              <div class="rr-item__main">
                <div class="rr-item__actions">
                  <strong>{current().summary}</strong>
                  <Badge tone={tone(current().state)}>{LABELS[current().state]}</Badge>
                  <Show when={current().model_work_ready !== undefined}>
                    <Badge tone={current().model_work_ready ? 'ok' : 'warn'}>
                      {current().model_work_ready ? 'Model work ready' : 'Model work not ready'}
                    </Badge>
                  </Show>
                </div>
                <span class="rr-item__detail">
                  {current().remote_configured
                    ? 'Remote access is configured and monitored end to end.'
                    : 'The required public model connection is not configured.'}
                </span>
                <span class="rr-item__detail">
                  <Show when={checkedAt()} fallback={<>Waiting for first live update.</>}>
                    {(value) => <>Last checked {value()} · updates automatically</>}
                  </Show>
                </span>
              </div>
            </div>

            <Show when={state.connectionHealthError}>
              {(message) => (
                <p class="rr-empty" role="alert">
                  Latest automatic check failed: {message()}. Showing the last known snapshot.
                </p>
              )}
            </Show>
            <Show when={reconnectError()}>
              {(error) => <p class="rr-empty" role="alert">{error()}</p>}
            </Show>


            <Show when={props.detail}>
              <div class="rr-connection-identity">
                <div class="rr-settings-card">
                  <span class="rr-item__detail">Public URL</span>
                  <strong><bdi class="rr-machine-inline" dir="ltr">{publicOrigin() || 'Not reported'}</bdi></strong>
                </div>
                <div class="rr-settings-card">
                  <span class="rr-item__detail">Primary account</span>
                  <strong><bdi class="rr-machine-inline" dir="ltr">{primaryAccountId() || 'Not configured'}</bdi></strong>
                </div>
              </div>
            </Show>
            <Show when={props.detail}>
              <div class="rr-settings-card" aria-label="Live connection evidence">
                <div class="rr-settings-row">
                  <div>
                    <strong>Provider evidence</strong>
                    <span>Current provider and protocol details from the same health projection.</span>
                  </div>
                  <div class="rr-item__actions">
                    <Show when={typeof current().evidence.tunnel_connections === 'number'}>
                      <Badge tone="ok">{current().evidence.tunnel_connections} Tunnel connections</Badge>
                    </Show>
                    <Show when={typeof current().evidence.mcp_http_status === 'number'}>
                      <Badge tone={current().evidence.mcp_http_status === 200 ? 'ok' : 'warn'}>
                        MCP HTTP {current().evidence.mcp_http_status}
                      </Badge>
                    </Show>
                    <Badge tone={current().evidence.cloudflare_observability === 'ready' ? 'ok' : 'neutral'}>
                      Observability {current().evidence.cloudflare_observability}
                    </Badge>
                  </div>
                </div>
              </div>

              <Show when={desktopAvailable() && credentials()}>
                {(credentialStatus) => (
                  <div class="rr-settings-card" aria-label="Remote access credential status">
                    <div class="rr-settings-row">
                      <div>
                        <strong>Credential status</strong>
                        <span>Credential values remain owned by Tokens & proxy.</span>
                      </div>
                      <div class="rr-item__actions">
                        <Badge tone={credentialTone(credentialStatus().credentials.cloudflare_api.state)}>
                          Cloudflare API · {credentialLabel(credentialStatus().credentials.cloudflare_api.state)}
                        </Badge>
                        <Badge tone={credentialTone(credentialStatus().credentials.tunnel.state)}>
                          Tunnel · {credentialLabel(credentialStatus().credentials.tunnel.state)}
                        </Badge>
                      </div>
                    </div>
                  </div>
                )}
              </Show>

              <div class="rr-stack" aria-label="Connection layers">
                <For each={LAYERS}>
                  {([label, key]) => (
                    <div class="rr-item">
                      <div class="rr-item__main">
                        <div class="rr-item__actions">
                          <strong>{label}</strong>
                          <Badge tone={layerTone((current().layers[key] ?? { state: 'unknown', message: 'Not verified.' }))}>
                            {(current().layers[key] ?? { state: 'unknown', message: 'Not verified.' }).state.replaceAll('_', ' ')}
                          </Badge>
                        </div>
                        <span class="rr-item__detail">{(current().layers[key] ?? { state: 'unknown', message: 'Not verified.' }).message}</span>
                      </div>
                    </div>
                  )}
                </For>
              </div>


              <Show when={needsCredentialAction() || current().model_work_ready === false || !current().remote_configured}>
                <div class="rr-context-callout rr-context-callout--compact">
                  <div>
                    <strong>Recommended action</strong>
                    <p>
                      {needsCredentialAction()
                        ? 'Review the saved Cloudflare credential in Tokens & proxy.'
                        : current().model_work_ready === false
                          ? 'Review the repository execution environment that needs attention.'
                          : 'Configure the Primary Cloudflare account and remote access in Tokens & proxy.'}
                    </p>
                  </div>
                  <Button
                    onClick={() => {
                      if (needsCredentialAction() || !current().remote_configured) props.store.openCredentials();
                      else props.store.navigate('environment', null);
                    }}
                  >
                    {needsCredentialAction() || !current().remote_configured ? 'Open Tokens & proxy' : 'Open environment'}
                  </Button>
                </div>
              </Show>
            </Show>
          </div>
        )}
      </Show>
    </Panel>
  );
}
