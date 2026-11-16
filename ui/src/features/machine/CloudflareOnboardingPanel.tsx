import { For, Show, createEffect, createSignal } from 'solid-js';
import type { JSX } from 'solid-js';
import type { AppStore } from '../../app/store';
import { ownerCredentials } from '../../api/credentials';
import { workersAiSettings } from '../../api/workers-ai';
import {
  desktopAvailable,
  discoverCloudflareAccount,
  previewCloudflareOnboarding,
  provisionCloudflareOnboarding,
  type CloudflareCandidate,
  type CloudflareCredentials,
  type CloudflareDiscovery,
  type CloudflarePreview,
} from '../../app/desktop';
import { Panel } from '../../design/composites/Panel';
import { Badge } from '../../design/primitives/Badge';
import { Button } from '../../design/primitives/Button';
import { TextInput } from '../../design/primitives/TextInput';

export function CloudflareOnboardingPanel(props: {
  store: AppStore;
  credentialsOverride?: () => CloudflareCredentials | null;
  editableCredentials?: boolean;
  onProvisioned?: (accountId: string) => void | Promise<void>;
}): JSX.Element {
  const [accountId, setAccountId] = createSignal('');
  const [apiToken, setApiToken] = createSignal('');
  const [discovery, setDiscovery] = createSignal<CloudflareDiscovery | null>(null);
  const [zoneId, setZoneId] = createSignal('');
  const [preview, setPreview] = createSignal<CloudflarePreview | null>(null);
  const [runnerOrigin, setRunnerOrigin] = createSignal('');
  const [tunnelName, setTunnelName] = createSignal('');
  const [tunnelId, setTunnelId] = createSignal('');
  const [busy, setBusy] = createSignal(false);
  const [error, setError] = createSignal<string | null>(null);
  const [notice, setNotice] = createSignal<string | null>(null);
  let credentialGeneration = 0;

  createEffect(() => {
    const runner = props.store.state.selectedRunner;
    void props.store.state.credentialsVersion;
    const generation = ++credentialGeneration;
    const override = props.credentialsOverride?.();
    setDiscovery(null);
    setPreview(null);
    setError(null);
    setNotice(null);
    if (override) {
      setAccountId(override.account_id);
      setApiToken(override.api_token);
      return;
    }
    setAccountId('');
    setApiToken('');
    if (!runner) return;
    void Promise.all([ownerCredentials(runner), workersAiSettings(runner)])
      .then(([snapshot, settings]) => {
        if (generation !== credentialGeneration) return;
        setApiToken(snapshot.entries.find(entry => entry.id === 'cloudflare.owner')?.value ?? '');
        setAccountId(settings.primary.account_id);
      })
      .catch(() => {
        if (generation === credentialGeneration) {
          setError('Primary Cloudflare credential is unavailable. Review Tokens & proxy.');
        }
      });
  });

  const credentials = (): CloudflareCredentials => ({
    account_id: accountId().trim(),
    api_token: apiToken(),
  });

  const candidate = (): CloudflareCandidate => ({
    ...(runnerOrigin().trim() ? { runner_origin: runnerOrigin().trim() } : {}),
    ...(tunnelName().trim() ? { tunnel_name: tunnelName().trim() } : {}),
    ...(tunnelId().trim() ? { tunnel_id: tunnelId().trim() } : {}),
  });

  const verifyAccount = async (): Promise<void> => {
    if (busy()) return;
    if (!accountId().trim() || !apiToken()) {
      setError(props.editableCredentials
        ? 'Enter the Cloudflare Account ID and API token.'
        : 'Complete the Primary Account ID and API token in Tokens & proxy first.');
      return;
    }
    setBusy(true);
    setError(null);
    setNotice(null);
    setPreview(null);
    try {
      const result = await discoverCloudflareAccount(credentials());
      if (props.editableCredentials) {
        const runner = props.store.state.selectedRunner;
        if (!runner) throw new Error('Runner is unavailable.');
        await ownerCredentials(runner, {
          action: 'save_cloudflare_primary',
          account_id: accountId().trim(),
          api_token: apiToken().trim(),
        });
        await props.store.loadOnboarding();
      }
      setDiscovery(result);
      const matching = result.current.zone_id
        ? result.zones.find(zone => zone.id.toLowerCase() === result.current.zone_id?.toLowerCase())
        : undefined;
      setZoneId(matching?.id ?? result.zones[0]?.id ?? '');
      const ownedTunnel = result.tunnels.find(tunnel => tunnel.owned);
      setTunnelId(ownedTunnel?.id ?? '');
      setTunnelName(ownedTunnel?.name ?? '');
      setRunnerOrigin(result.current.runner_origin ?? '');
      if (result.zones.length === 0) {
        setError('This account has no active zones available to the saved token.');
      }
    } catch (cause) {
      setDiscovery(null);
      setError(cause instanceof Error ? cause.message : 'Cloudflare account verification failed.');
    } finally {
      setBusy(false);
    }
  };

  const checkConfiguration = async (): Promise<void> => {
    if (busy() || !zoneId()) return;
    setBusy(true);
    setError(null);
    setNotice(null);
    try {
      const result = await previewCloudflareOnboarding(credentials(), zoneId(), candidate());
      setPreview(result);
      setRunnerOrigin(result.plan.runner_origin);
      setTunnelName(result.plan.tunnel_name);
    } catch (cause) {
      setPreview(null);
      setError(cause instanceof Error ? cause.message : 'Cloudflare configuration check failed.');
    } finally {
      setBusy(false);
    }
  };

  const apply = async (): Promise<void> => {
    if (busy() || !zoneId() || !preview()) return;
    setBusy(true);
    setError(null);
    setNotice(null);
    try {
      const result = await provisionCloudflareOnboarding(credentials(), zoneId(), candidate());
      setPreview(null);
      setDiscovery(null);
      setNotice('Remote access is configured and verified for the selected Primary account.');
      await Promise.all([props.store.loadOnboarding(), props.store.loadConnectionHealth(true)]);
      await props.onProvisioned?.(result.account.id);
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : 'Remote access setup failed.');
    } finally {
      setBusy(false);
    }
  };

  if (!desktopAvailable()) {
    return (
      <Panel title="Remote access" hint="Remote-access provisioning is a local Desktop action.">
        <p class="rr-local-only">Open Developer Desktop on this PC to set up, move, or repair remote access.</p>
      </Panel>
    );
  }

  return (
    <Panel
      title="Remote access"
      hint={props.editableCredentials
        ? 'Enter and verify the Primary Cloudflare credential, then provision the Developer Worker/Tunnel path.'
        : 'Provision or repair the Developer Worker/Tunnel path using the selected Primary Cloudflare account. Ongoing credential editing stays in Tokens & proxy.'}
    >
      <div class="rr-stack">
        <Show when={props.editableCredentials}>
          <div class="rr-settings-card rr-token-card__editor">
            <label class="rr-field">
              <span class="rr-field__label">Cloudflare Account ID</span>
              <input
                class="rr-input rr-machine"
                dir="ltr"
                type="text"
                autocomplete="off"
                spellcheck={false}
                value={accountId()}
                disabled={busy()}
                onInput={event => {
                  setAccountId(event.currentTarget.value);
                  setDiscovery(null);
                  setPreview(null);
                }}
                placeholder="32-character account ID"
              />
            </label>
            <label class="rr-field">
              <span class="rr-field__label">API token</span>
              <input
                class="rr-input rr-machine"
                dir="ltr"
                type="text"
                autocomplete="off"
                spellcheck={false}
                value={apiToken()}
                disabled={busy()}
                onInput={event => {
                  setApiToken(event.currentTarget.value);
                  setDiscovery(null);
                  setPreview(null);
                }}
              />
            </label>
          </div>
        </Show>
        <div class="rr-settings-card rr-settings-row">
          <div>
            <strong>Primary Cloudflare account</strong>
            <span>
              <bdi class="rr-machine-inline" dir="ltr">{accountId() || 'Not configured'}</bdi>
            </span>
          </div>
          <Badge tone={accountId() && apiToken() ? 'ok' : 'neutral'}>
            {accountId() && apiToken() ? 'Credential ready' : 'Credential required'}
          </Badge>
        </div>

        <div class="rr-item__actions">
          <Button
            variant="primary"
            disabled={busy() || !accountId().trim() || !apiToken()}
            onClick={() => void verifyAccount()}
          >
            {busy() ? 'Checking…' : 'Verify & discover'}
          </Button>
        </div>

        <Show when={discovery()}>
          {verified => (
            <div class="rr-stack">
              <div class="rr-item">
                <div class="rr-item__main">
                  <div class="rr-item__actions">
                    <strong>{verified().account.name}</strong>
                    <Badge tone="ok">Credential verified</Badge>
                  </div>
                  <span class="rr-item__detail">
                    Account <bdi class="rr-machine-inline" dir="ltr">{verified().account.id}</bdi>
                    {' · '}{verified().zones.length} active domain{verified().zones.length === 1 ? '' : 's'}
                  </span>
                </div>
              </div>

              <label class="rr-field">
                <span class="rr-field__label">Domain / Cloudflare zone</span>
                <select
                  class="rr-select"
                  value={zoneId()}
                  disabled={busy()}
                  onChange={(event) => {
                    setZoneId(event.currentTarget.value);
                    setPreview(null);
                    setRunnerOrigin('');
                    setTunnelName('');
                    setTunnelId('');
                  }}
                >
                  <For each={verified().zones}>
                    {(zone) => <option value={zone.id}>{zone.name}</option>}
                  </For>
                </select>
              </label>

              <label class="rr-field">
                <span class="rr-field__label">Cloudflare Tunnel</span>
                <select
                  class="rr-select"
                  value={tunnelId()}
                  disabled={busy()}
                  onChange={(event) => {
                    const id = event.currentTarget.value;
                    setTunnelId(id);
                    const selected = verified().tunnels.find(tunnel => tunnel.id === id);
                    setTunnelName(selected?.name ?? '');
                    setPreview(null);
                  }}
                >
                  <option value="">Create a new Developer Tunnel</option>
                  <For each={verified().tunnels}>
                    {(tunnel) => (
                      <option value={tunnel.id} disabled={!tunnel.reusable}>
                        {tunnel.name || tunnel.id}
                        {tunnel.owned
                          ? ' · Developer-owned'
                          : tunnel.empty
                            ? ' · empty, reusable'
                            : ' · in use, unavailable'}
                      </option>
                    )}
                  </For>
                </select>
              </label>

              <details class="rr-disclosure">
                <summary>Machine provider identities</summary>
                <div class="rr-disclosure__body rr-stack">
                  <TextInput
                    label="Runner origin"
                    value={runnerOrigin()}
                    onValue={(value) => { setRunnerOrigin(value); setPreview(null); }}
                    direction="ltr"
                    placeholder="https://runner-username.example.com"
                    disabled={busy()}
                  />
                  <TextInput
                    label="Tunnel name"
                    value={tunnelName()}
                    onValue={(value) => {
                      setTunnelName(value);
                      setTunnelId('');
                      setPreview(null);
                    }}
                    direction="ltr"
                    disabled={busy() || Boolean(tunnelId())}
                  />
                </div>
              </details>

              <div class="rr-item__actions">
                <Button variant="primary" disabled={busy() || !zoneId()} onClick={() => void checkConfiguration()}>
                  {busy() ? 'Checking…' : 'Review configuration'}
                </Button>
              </div>
            </div>
          )}
        </Show>

        <Show when={preview()}>
          {review => (
            <div class="rr-context-callout rr-context-callout--strong">
              <div class="rr-stack">
                <div>
                  <strong>Ready to apply</strong>
                  <p>Required permissions and existing-resource ownership checks passed. No provider changes have been made yet.</p>
                </div>
                <div class="rr-item">
                  <div class="rr-item__main">
                    <strong>{review().zone.name}</strong>
                    <span class="rr-item__detail"><bdi class="rr-machine" dir="ltr">{review().plan.public_origin}</bdi></span>
                    <span class="rr-item__detail">Runner: <bdi class="rr-machine-inline" dir="ltr">{review().plan.runner_origin}</bdi></span>
                    <span class="rr-item__detail">Worker: <bdi class="rr-machine-inline" dir="ltr">{review().plan.worker_script}</bdi> · Tunnel: <bdi class="rr-machine-inline" dir="ltr">{review().plan.tunnel_name}</bdi></span>
                  </div>
                </div>
                <p>Applying keeps the Agent, repository history, open repository leases, repositories and runtime settings in place.</p>
                <div class="rr-item__actions">
                  <Button disabled={busy()} onClick={() => setPreview(null)}>Back</Button>
                  <Button variant="primary" disabled={busy()} onClick={() => void apply()}>
                    {busy() ? 'Applying…' : 'Apply remote access'}
                  </Button>
                </div>
              </div>
            </div>
          )}
        </Show>

        <Show when={notice()}>{message => <p class="rr-empty" role="status">{message()}</p>}</Show>
        <Show when={error()}>{message => <p class="rr-empty" role="alert">{message()}</p>}</Show>
      </div>
    </Panel>
  );
}
