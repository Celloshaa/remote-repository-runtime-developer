import { For, Show, createMemo, createSignal, createEffect, onMount } from 'solid-js';
import type { JSX } from 'solid-js';
import type { AppStore } from '../../app/store';
import { ownerCredentials, type OwnerCredential } from '../../api/credentials';
import {
  activateCloudflareProfile,
  desktopAvailable,
  discoverCloudflareAccount,
  discoverCloudflareAccounts,
  previewCloudflareOnboarding,
  provisionCloudflareOnboarding,
  readCloudflareOnboardingStatus,
  readCloudflareProfiles,
  type CloudflareAccountSummary,
  type CloudflareCandidate,
  type CloudflareCurrentRemote,
  type CloudflareDiscovery,
  type CloudflarePreview,
  type CloudflareProfileSummary,
} from '../../app/desktop';
import { Panel } from '../../design/composites/Panel';
import { Badge } from '../../design/primitives/Badge';
import { Button } from '../../design/primitives/Button';
import { TextInput } from '../../design/primitives/TextInput';

export function CloudflareOnboardingPanel(props: { store: AppStore }): JSX.Element {
  const [current, setCurrent] = createSignal<CloudflareCurrentRemote | null>(null);
  const [accounts, setAccounts] = createSignal<CloudflareAccountSummary[]>([]);
  const [accountId, setAccountId] = createSignal('');
  const [savedCredentials,setSavedCredentials]=createSignal<OwnerCredential[]>([]);
  const [credentialId,setCredentialId]=createSignal('');
  const apiToken=()=>savedCredentials().find(entry=>entry.id===credentialId())?.value??'';
  let credentialGeneration=0;
  createEffect(()=>{
    const runner=props.store.state.selectedRunner;
    void props.store.state.credentialsVersion;
    const generation=++credentialGeneration;
    setSavedCredentials([]);setCredentialId('');
    if(runner) void ownerCredentials(runner).then(snapshot=>{
      if(generation!==credentialGeneration)return;
      const entries=snapshot.entries.filter(entry=>entry.provider==='cloudflare'&&entry.value&& !entry.id.endsWith('.tunnel'));
      setSavedCredentials(entries);
      if(entries.length===1)setCredentialId(entries[0].id);
    }).catch(()=>{if(generation===credentialGeneration)setError('Saved credentials unavailable. Open Owner credentials to review them.');});
  });
  const [discovery, setDiscovery] = createSignal<CloudflareDiscovery | null>(null);
  const [zoneId, setZoneId] = createSignal('');
  const [preview, setPreview] = createSignal<CloudflarePreview | null>(null);
  const [publicOrigin, setPublicOrigin] = createSignal('');
  const [runnerOrigin, setRunnerOrigin] = createSignal('');
  const [workerScript, setWorkerScript] = createSignal('');
  const [tunnelName, setTunnelName] = createSignal('');
  const [tunnelId, setTunnelId] = createSignal('');
  const [profiles, setProfiles] = createSignal<CloudflareProfileSummary[]>([]);
  const [profileId, setProfileId] = createSignal(crypto.randomUUID());
  const [profileLabel, setProfileLabel] = createSignal('');
  const [busy, setBusy] = createSignal(false);
  const [error, setError] = createSignal<string | null>(null);
  const [notice, setNotice] = createSignal<string | null>(null);

  const changingAccount = createMemo(() => {
    const before = current()?.account_id;
    const after = discovery()?.account.id;
    return Boolean(before && after && before.toLowerCase() !== after.toLowerCase());
  });

  const credentials = () => ({
    account_id: accountId().trim(),
    api_token: apiToken(),
  });

  const candidate = (): CloudflareCandidate => ({
    ...(publicOrigin().trim() ? { public_origin: publicOrigin().trim() } : {}),
    ...(runnerOrigin().trim() ? { runner_origin: runnerOrigin().trim() } : {}),
    ...(workerScript().trim() ? { worker_script: workerScript().trim() } : {}),
    ...(tunnelName().trim() ? { tunnel_name: tunnelName().trim() } : {}),
    ...(tunnelId().trim() ? { tunnel_id: tunnelId().trim() } : {}),
  });

  const loadProfiles = async (): Promise<void> => {
    if (!desktopAvailable()) return;
    const result = await readCloudflareProfiles();
    setProfiles(result.profiles);
  };

  const loadStatus = async (): Promise<void> => {
    if (!desktopAvailable()) return;
    try {
      const [result] = await Promise.all([
        readCloudflareOnboardingStatus(),
        loadProfiles(),
      ]);
      setCurrent(result.current);
      if (result.current.account_id) setAccountId(result.current.account_id);
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : 'Remote access status is unavailable.');
    }
  };

  const activateProfile = async (id: string): Promise<void> => {
    if (busy()) return;
    setBusy(true);
    setError(null);
    setNotice(null);
    try {
      const result = await activateCloudflareProfile(id);
      setProfiles(result.profiles);
      await loadStatus();
      setNotice('Cloudflare profile activated. The Agent and open repository leases stayed in place.');
      await Promise.all([props.store.loadOnboarding(), props.store.loadConnectionHealth()]);
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : 'Cloudflare profile activation failed.');
    } finally {
      setBusy(false);
    }
  };

  const discoverAccounts = async (): Promise<void> => {
    if (busy()) return;
    if (!apiToken()) {
      setError('Choose a saved Cloudflare API token first.');
      return;
    }
    setBusy(true);
    setError(null);
    setNotice(null);
    setDiscovery(null);
    setPreview(null);
    try {
      const result = await discoverCloudflareAccounts(apiToken());
      setAccounts(result.accounts);
      setCurrent(result.current);
      const currentAccount = result.current.account_id
        ? result.accounts.find(account => account.id.toLowerCase() === result.current.account_id?.toLowerCase())
        : undefined;
      const selected = currentAccount ?? (result.accounts.length === 1 ? result.accounts[0] : undefined);
      if (selected) setAccountId(selected.id);
      if (result.accounts.length === 0) {
        setError('This token does not expose any Cloudflare accounts.');
      }
    } catch (cause) {
      setAccounts([]);
      setError(cause instanceof Error ? cause.message : 'Cloudflare account discovery failed.');
    } finally {
      setBusy(false);
    }
  };

  const verifyAccount = async (): Promise<void> => {
    if (busy()) return;
    if (!accountId().trim() || !apiToken()) {
      setError('Enter the Cloudflare Account ID and an API token.');
      return;
    }
    setBusy(true);
    setError(null);
    setNotice(null);
    setPreview(null);
    try {
      const result = await discoverCloudflareAccount(credentials());
      setDiscovery(result);
      setCurrent(result.current);
      if (!profileLabel().trim()) setProfileLabel(result.account.name);
      const matching = result.current.zone_id
        ? result.zones.find(zone => zone.id.toLowerCase() === result.current.zone_id?.toLowerCase())
        : undefined;
      setZoneId(matching?.id ?? result.zones[0]?.id ?? '');
      const ownedTunnel = result.tunnels.find(tunnel => tunnel.owned);
      setTunnelId(ownedTunnel?.id ?? '');
      setTunnelName(ownedTunnel?.name ?? '');
      if (result.zones.length === 0) {
        setError('This account has no active zones available to the supplied token.');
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
      setPublicOrigin(result.plan.public_origin);
      setRunnerOrigin(result.plan.runner_origin);
      setWorkerScript(result.plan.worker_script);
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
      const label = profileLabel().trim();
      if (!label) {
        setError('Give this Cloudflare profile a name before applying.');
        return;
      }
      const result = await provisionCloudflareOnboarding(
        credentials(),
        zoneId(),
        candidate(),
        {
          id: profileId(),
          label,
          account_name: discovery()?.account.name ?? label,
        },
      );
      setCredentialId('');
      setPreview(null);
      setDiscovery(null);
      setCurrent({
        configured: true,
        account_id: result.account.id,
        zone_id: result.zone.id,
        zone_name: result.zone.name,
        public_origin: result.plan.public_origin,
        runner_origin: result.plan.runner_origin,
        worker_script: result.plan.worker_script,
        tunnel_name: result.plan.tunnel_name,
      });
      setAccountId(result.account.id);
      setProfileId(crypto.randomUUID());
      setProfileLabel('');
      await loadProfiles();
      setNotice('Remote access is configured and saved as a named profile. The local Agent and open repository leases stayed in place while the Tunnel moved to the selected Cloudflare account.');
      await Promise.all([props.store.loadOnboarding(), props.store.loadConnectionHealth()]);
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : 'Remote access setup failed.');
    } finally {
      setBusy(false);
    }
  };

  onMount(() => void loadStatus());

  if (!desktopAvailable()) {
    return (
      <Panel
        title="Cloudflare remote access"
        hint="Remote-access provisioning is performed from Developer Desktop. The protected Online surface remains available for normal remote use."
      >
        <p class="rr-empty">Open Developer Desktop on the Windows machine to configure or move this Runner to another Cloudflare account.</p>
      </Panel>
    );
  }

  return (
    <Panel
      title="Cloudflare remote access"
      hint="The public Edge/Worker and Cloudflare Tunnel path is required for model connectivity. Local controls remain available for setup and recovery."
      actions={
        <Show when={current()}>
          {value => (
            <Badge tone={value().configured ? 'ok' : 'neutral'}>
              {value().configured ? 'Configured' : 'Public connectivity not configured'}
            </Badge>
          )}
        </Show>
      }
    >
      <div class="rr-stack">
        <Show when={current()?.configured}>
          <div class="rr-item">
            <div class="rr-item__main">
              <strong>Current remote access</strong>
              <span class="rr-item__detail">
                {current()?.zone_name ?? 'Cloudflare zone'}
                {' · '}
                <bdi class="rr-machine-inline" dir="ltr">{current()?.public_origin ?? ''}</bdi>
              </span>
              <span class="rr-item__detail">
                Account <bdi class="rr-machine-inline" dir="ltr">{current()?.account_id ?? ''}</bdi>
              </span>
            </div>
          </div>
        </Show>

        <Show when={profiles().length > 0}>
          <div class="rr-settings-card rr-stack" aria-label="Saved Cloudflare profiles">
            <div>
              <strong>Saved Cloudflare profiles</strong>
              <p class="rr-item__detail">
                Exactly one profile is active. Switching uses the DPAPI-protected credentials already saved on this Windows account.
              </p>
            </div>
            <For each={profiles()}>
              {(profile, index) => (
                <div class="rr-item">
                  <div class="rr-item__main">
                    <div class="rr-item__actions">
                      <strong>{profile.label}</strong>
                      <Show when={profile.active}><Badge tone="ok">Active</Badge></Show>
                      <Show when={profile.activation_ready === false}><span>Imported credentials; provision an isolated connection on this machine before activation.</span></Show>
                    </div>
                    <span class="rr-item__detail">Saved order {index() + 1} of {profiles().length}</span>
                    <span class="rr-item__detail">
                      {profile.account_name} · {profile.zone_name}
                    </span>
                    <span class="rr-item__detail">
                      <bdi class="rr-machine-inline" dir="ltr">{profile.public_origin}</bdi>
                    </span>
                  </div>
                  <Show when={!profile.active}>
                    <Button disabled={busy() || profile.activation_ready === false} onClick={() => void activateProfile(profile.id)}>
                      Activate
                    </Button>
                  </Show>
                </div>
              )}
            </For>
          </div>
        </Show>

        <div class="rr-context-callout">
          <div>
            <strong>{current()?.configured ? 'Change or repair remote access' : 'Set up remote access'}</strong>
            <p>
              The token is validated before any Cloudflare resource is changed. Developer then shows the account, active domains,
              proposed hostnames and provider identities for review.
            </p>
          </div>
        </div>

        <div class="rr-settings-card">
          <TextInput
            label="Cloudflare Account ID"
            value={accountId()}
            onValue={(value) => {
              setAccountId(value);
              setDiscovery(null);
              setPreview(null);
            }}
            direction="ltr"
            placeholder="32-character account ID"
            hint="Developer verifies that this token can access the selected account."
            disabled={busy()}
          />
          <TextInput
            label="Profile name"
            value={profileLabel()}
            onValue={setProfileLabel}
            placeholder="Work, Personal, Production…"
            hint="A local label only. It is stored without the token and can be switched later."
            disabled={busy()}
          />
          <label class="rr-field">
            <span class="rr-field__label">Saved Cloudflare credential</span>
            <select class="rr-select" value={credentialId()} disabled={busy()}
              onChange={event=>{setCredentialId(event.currentTarget.value);setAccounts([]);setDiscovery(null);setPreview(null);}}>
              <option value="">Choose a saved API token</option>
              <For each={savedCredentials()}>{entry=><option value={entry.id}>{entry.label}</option>}</For>
            </select>
          </label>
          <Button onClick={()=>props.store.openCredentials()}>Manage owner credentials</Button>
          <Show when={accounts().length > 0}>
            <label class="rr-field">
              <span class="rr-field__label">Accessible Cloudflare account</span>
              <select
                class="rr-select"
                value={accountId()}
                disabled={busy()}
                onChange={(event) => {
                  setAccountId(event.currentTarget.value);
                  setDiscovery(null);
                  setPreview(null);
                }}
              >
                <option value="">Choose an account…</option>
                <For each={accounts()}>
                  {(account) => <option value={account.id}>{account.name}</option>}
                </For>
              </select>
              <span class="rr-field__hint">Accounts are discovered from the token before zone or Tunnel mutation.</span>
            </label>
          </Show>
          <div class="rr-item__actions">
            <Button disabled={busy() || !apiToken()} onClick={() => void discoverAccounts()}>
              {busy() ? 'Checking…' : 'Discover accounts'}
            </Button>
            <Button variant="primary" disabled={busy() || !accountId().trim() || !apiToken()} onClick={() => void verifyAccount()}>
              {busy() ? 'Checking…' : 'Verify selected account'}
            </Button>
          </div>
        </div>

        <Show when={discovery()}>
          {verified => (
            <div class="rr-stack">
              <div class="rr-item">
                <div class="rr-item__main">
                  <div class="rr-item__actions">
                    <strong>{verified().account.name}</strong>
                    <Badge tone="ok">Token verified</Badge>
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
                    setPublicOrigin('');
                    setRunnerOrigin('');
                    setWorkerScript('');
                    setTunnelName('');
                    setTunnelId('');
                  }}
                >
                  <For each={verified().zones}>
                    {(zone) => <option value={zone.id}>{zone.name}</option>}
                  </For>
                </select>
                <span class="rr-field__hint">Only active zones visible to this token are listed.</span>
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
                <span class="rr-field__hint">
                  Developer enumerates Tunnels before mutation. Existing Tunnels are reusable only when
                  this instance already owns them or Cloudflare reports no hostname ingress rules.
                </span>
              </label>

              <details class="rr-disclosure">
                <summary>Advanced provider identities</summary>
                <div class="rr-disclosure__body rr-stack">
                  <p class="rr-empty">Leave these blank to use Developer's safe suggestions for the selected domain. Review them before apply.</p>
                  <TextInput label="Public origin" value={publicOrigin()} onValue={(value) => { setPublicOrigin(value); setPreview(null); }} direction="ltr" placeholder="https://developer.example.com" disabled={busy()} />
                  <TextInput label="Runner origin" value={runnerOrigin()} onValue={(value) => { setRunnerOrigin(value); setPreview(null); }} direction="ltr" placeholder="https://runner-developer.example.com" disabled={busy()} />
                  <TextInput label="Worker script name" value={workerScript()} onValue={(value) => { setWorkerScript(value); setPreview(null); }} direction="ltr" disabled={busy()} />
                  <TextInput
                    label="Tunnel name"
                    value={tunnelName()}
                    onValue={(value) => {
                      setTunnelName(value);
                      setTunnelId('');
                      setPreview(null);
                    }}
                    direction="ltr"
                    hint={tunnelId()
                      ? 'The selected existing Tunnel name is fixed.'
                      : 'Leave blank for Developer’s collision-resistant suggested name.'}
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
                  <p>Required Cloudflare permissions and existing-resource ownership checks passed. No provider changes have been made yet.</p>
                </div>
                <div class="rr-item">
                  <div class="rr-item__main">
                    <strong>{review().zone.name}</strong>
                    <span class="rr-item__detail"><bdi class="rr-machine" dir="ltr">{review().plan.public_origin}</bdi></span>
                    <span class="rr-item__detail">Runner: <bdi class="rr-machine-inline" dir="ltr">{review().plan.runner_origin}</bdi></span>
                    <span class="rr-item__detail">Worker: <bdi class="rr-machine-inline" dir="ltr">{review().plan.worker_script}</bdi> · Tunnel: <bdi class="rr-machine-inline" dir="ltr">{review().plan.tunnel_name}</bdi></span>
                  </div>
                </div>
                <p>
                  Applying keeps the native Agent, open repository leases, repositories and runtime settings in place.
                  Existing Cloudflare resources from the previous account are not deleted automatically.
                </p>
                <Show when={changingAccount()}>
                  <p class="rr-empty">
                    You are moving to a different Cloudflare account. The central GitHub token cannot be copied out of the old Worker secret;
                    set it again from the protected Online Settings after the new remote surface is reachable.
                  </p>
                </Show>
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
