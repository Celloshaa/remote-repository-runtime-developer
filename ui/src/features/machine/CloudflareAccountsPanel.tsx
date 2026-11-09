import { For, Show, createEffect, createSignal, untrack } from 'solid-js';
import type { JSX } from 'solid-js';
import type { AppStore } from '../../app/store';
import { ownerCredentials } from '../../api/credentials';
import { workersAiSettings } from '../../api/workers-ai';
import { desktopAvailable, type CloudflareCredentials } from '../../app/desktop';
import { Panel } from '../../design/composites/Panel';
import { Badge } from '../../design/primitives/Badge';
import { Button } from '../../design/primitives/Button';
import { CloudflareOnboardingPanel } from './CloudflareOnboardingPanel';

const MAIN_ID = 'cloudflare.owner';
const BACKUP_ID = 'workers_ai.backup';
const BACKUP_PREFIX = 'workers_ai.backup.';

interface CloudflarePair {
  account_id: string;
  api_token: string;
}

function backupCredentialId(index: number): string {
  return index === 0 ? BACKUP_ID : BACKUP_PREFIX + (index + 1);
}

function complete(pair: CloudflarePair): boolean {
  return pair.account_id.trim() !== '' && pair.api_token.trim() !== '';
}

function validAccountId(value: string): boolean {
  return /^[0-9a-fA-F]{32}$/.test(value.trim());
}

export function CloudflareAccountsPanel(props: { store: AppStore }): JSX.Element {
  const [pairs, setPairs] = createSignal<CloudflarePair[]>([{ account_id: '', api_token: '' }]);
  const [persistedPrimaryId, setPersistedPrimaryId] = createSignal('');
  const [revealed, setRevealed] = createSignal<Set<number>>(new Set());
  const [busy, setBusy] = createSignal(false);
  const [error, setError] = createSignal('');
  const [notice, setNotice] = createSignal('');
  const [promotion, setPromotion] = createSignal<CloudflareCredentials | null>(null);
  let generation = 0;

  const load = async (): Promise<void> => {
    const runner = props.store.state.selectedRunner;
    if (!runner) return;
    const current = ++generation;
    setBusy(true);
    setError('');
    try {
      const [credentials, settings] = await Promise.all([
        ownerCredentials(runner),
        workersAiSettings(runner),
      ]);
      if (current !== generation) return;
      const main = credentials.entries.find(entry => entry.id === MAIN_ID)?.value ?? '';
      const backups = settings.backups.map((account, index) => ({
        account_id: account.account_id,
        api_token: credentials.entries.find(entry => entry.id === backupCredentialId(index))?.value ?? '',
      }));
      setPairs([{ account_id: settings.primary.account_id, api_token: main }, ...backups]);
      setPersistedPrimaryId(settings.primary.account_id);
    } catch (cause) {
      if (current === generation) setError(cause instanceof Error ? cause.message : 'Cloudflare accounts are unavailable.');
    } finally {
      if (current === generation) setBusy(false);
    }
  };

  const remoteConfigured = (): boolean => Boolean(
    props.store.state.onboarding?.requirements.remote_configured
    || props.store.state.connectionHealth?.remote_configured,
  );

  const toggleReveal = (index: number): void => {
    setRevealed(current => {
      const next = new Set(current);
      if (next.has(index)) next.delete(index);
      else next.add(index);
      return next;
    });
  };

  createEffect(() => {
    void props.store.state.credentialsVersion;
    const runner = props.store.state.selectedRunner;
    ++generation;
    setPairs([{ account_id: '', api_token: '' }]);
    setPersistedPrimaryId('');
    setError('');
    setNotice('');
    setPromotion(null);
    setRevealed(new Set<number>());
    if (runner) untrack(() => void load());
  });

  const updatePair = (index: number, patch: Partial<CloudflarePair>): void => {
    setPairs(current => current.map((pair, position) => position === index ? { ...pair, ...patch } : pair));
  };

  const persistBackups = async (nextPairs: CloudflarePair[]): Promise<void> => {
    const runner = props.store.state.selectedRunner;
    if (!runner) return;
    const backups = nextPairs.slice(1).map(pair => ({
      account_id: pair.account_id.trim(),
      api_token: pair.api_token.trim(),
    }));
    if (backups.some(pair => !complete(pair) || !validAccountId(pair.account_id))) {
      throw new Error('Every fallback requires a valid Cloudflare Account ID and API token.');
    }
    await ownerCredentials(runner, { action: 'replace_cloudflare_backups', backups });
  };

  const savePair = async (index: number): Promise<void> => {
    const runner = props.store.state.selectedRunner;
    const pair = pairs()[index];
    if (!runner || !pair || busy()) return;
    if (!complete(pair) || !validAccountId(pair.account_id)) {
      setError('Enter a valid 32-character Cloudflare Account ID and API token.');
      return;
    }

    const remoteConfiguredNow = remoteConfigured();
    if (index === 0 && remoteConfiguredNow && pair.account_id.trim().toLowerCase() !== persistedPrimaryId().trim().toLowerCase()) {
      if (!desktopAvailable()) {
        setError('Changing the Primary Cloudflare account must be completed from Developer Desktop.');
        return;
      }
      setPromotion({ account_id: pair.account_id.trim(), api_token: pair.api_token.trim() });
      setNotice('Review and deploy this account below. The current Primary remains active until deployment succeeds.');
      return;
    }

    setBusy(true);
    setError('');
    setNotice('');
    try {
      if (index === 0) {
        await ownerCredentials(runner, {
          action: 'save',
          id: MAIN_ID,
          provider: 'cloudflare',
          label: 'Cloudflare main API token',
          value: pair.api_token.trim(),
        });
        const settings = await workersAiSettings(runner);
        await workersAiSettings(runner, {
          ...settings,
          primary: { account_id: pair.account_id.trim() },
          state: settings.state,
        });
      } else {
        await persistBackups(pairs());
      }
      props.store.credentialsChanged();
      await Promise.all([props.store.loadOnboarding(), props.store.loadConnectionHealth(true)]);
      await load();
      if (index === 0 && !remoteConfiguredNow && desktopAvailable()) {
        setPromotion({ account_id: pair.account_id.trim(), api_token: pair.api_token.trim() });
        setNotice('Primary Cloudflare credential saved. Set up remote access below using this same account.');
      } else if (index === 0 && !remoteConfiguredNow) {
        setNotice('Primary Cloudflare credential saved. Open Developer Desktop on this PC to set up remote access.');
      } else {
        setNotice(index === 0 ? 'Primary Cloudflare credential saved.' : 'Cloudflare fallback saved.');
      }
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : 'Cloudflare credential could not be saved.');
    } finally {
      setBusy(false);
    }
  };

  const addFallback = (): void => {
    setPairs(current => [...current, { account_id: '', api_token: '' }]);
    setNotice('');
  };

  const removeFallback = async (index: number): Promise<void> => {
    if (index <= 0 || busy()) return;
    const next = pairs().filter((_, position) => position !== index);
    setBusy(true);
    setError('');
    setNotice('');
    try {
      await persistBackups(next);
      setPairs(next);
      props.store.credentialsChanged();
      await load();
      setNotice('Cloudflare fallback removed.');
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : 'Cloudflare fallback could not be removed.');
    } finally {
      setBusy(false);
    }
  };

  const makePrimary = (index: number): void => {
    const pair = pairs()[index];
    if (index <= 0 || !pair || !complete(pair) || !validAccountId(pair.account_id)) {
      setError('Save a valid Account ID and API token before making this account Primary.');
      return;
    }
    if (!desktopAvailable()) {
      setError('Primary deployment must be completed from Developer Desktop.');
      return;
    }
    setPromotion({ account_id: pair.account_id.trim(), api_token: pair.api_token.trim() });
    setNotice('Review and deploy this account below. The current Primary remains active until deployment succeeds.');
  };

  const promotionComplete = async (): Promise<void> => {
    setPromotion(null);
    props.store.credentialsChanged();
    await Promise.all([
      load(),
      props.store.loadOnboarding(),
      props.store.loadConnectionHealth(true),
    ]);
    setNotice('Primary Cloudflare account and remote access are active. The previous Primary is retained as a Workers AI fallback when applicable.');
  };

  return (
    <Panel
      title="Cloudflare accounts"
      hint="One simple account list. Primary backs Developer remote access and Workers AI; the remaining accounts are ordered Workers AI fallbacks."
    >
      <div class="rr-stack rr-token-list">
        <For each={pairs()}>
          {(pair, index) => (
            <section class="rr-settings-card rr-token-card">
              <div class="rr-token-card__heading">
                <div class="rr-item__actions">
                  <strong>{index() === 0 ? 'Primary' : 'Fallback ' + index()}</strong>
                  <Badge tone={complete(pair) ? 'ok' : 'neutral'}>{complete(pair) ? 'Configured' : 'Incomplete'}</Badge>
                </div>
                <p>{index() === 0
                  ? 'Used by Developer Remote Access and tried first by Workers AI.'
                  : 'Used only when Workers AI needs a fallback account.'}</p>
              </div>

              <div class="rr-token-card__editor">
                <label class="rr-field">
                  <span class="rr-field__label">Cloudflare Account ID</span>
                  <input
                    class="rr-input rr-machine"
                    dir="ltr"
                    type="text"
                    autocomplete="off"
                    spellcheck={false}
                    value={pair.account_id}
                    disabled={busy()}
                    onInput={event => updatePair(index(), { account_id: event.currentTarget.value })}
                    placeholder="32-character account ID"
                  />
                </label>

                <div class="rr-field">
                  <span class="rr-field__label">API token</span>
                  <div class="rr-token-secret">
                    <input
                      class="rr-input rr-machine"
                      dir="ltr"
                      type={revealed().has(index()) ? 'text' : 'password'}
                      autocomplete="off"
                      spellcheck={false}
                      value={pair.api_token}
                      disabled={busy()}
                      onInput={event => updatePair(index(), { api_token: event.currentTarget.value })}
                    />
                    <Button disabled={busy() || !pair.api_token} onClick={() => toggleReveal(index())}>
                      {revealed().has(index()) ? 'Hide' : 'Reveal'}
                    </Button>
                  </div>
                </div>
              </div>

              <div class="rr-token-card__roles">
                <Show when={index() === 0} fallback={<Badge>Workers AI · Fallback {index()}</Badge>}>
                  <Badge tone={remoteConfigured() ? 'ok' : 'neutral'}>
                    Remote access · {remoteConfigured() ? 'Active' : 'Not configured'}
                  </Badge>
                  <Badge tone="neutral">Workers AI · Primary</Badge>
                </Show>
              </div>

              <div class="rr-item__actions rr-token-card__actions">
                <Show when={index() > 0}>
                  <Button disabled={busy() || !complete(pair)} onClick={() => makePrimary(index())}>Make primary</Button>
                  <Button disabled={busy()} onClick={() => void removeFallback(index())}>Remove</Button>
                </Show>
                <Button
                  variant="primary"
                  disabled={busy() || !complete(pair) || !validAccountId(pair.account_id)}
                  onClick={() => void savePair(index())}
                >
                  {index() === 0 && remoteConfigured() && pair.account_id.trim().toLowerCase() !== persistedPrimaryId().trim().toLowerCase()
                    ? 'Deploy as primary'
                    : 'Save changes'}
                </Button>
              </div>
            </section>
          )}
        </For>

        <div class="rr-token-add">
          <Button disabled={busy() || pairs().slice(1).some(pair => !complete(pair))} onClick={addFallback}>
            Add Cloudflare account
          </Button>
        </div>

        <Show when={promotion()}>
          {candidate => (
            <div class="rr-stack">
              <CloudflareOnboardingPanel
                store={props.store}
                credentialsOverride={() => candidate()}
                onProvisioned={() => promotionComplete()}
              />
              <Button disabled={busy()} onClick={() => setPromotion(null)}>Cancel primary change</Button>
            </div>
          )}
        </Show>

        <Show when={notice()}>{message => <p role="status">{message()}</p>}</Show>
        <Show when={error()}>{message => <p role="alert" class="rr-empty">{message()}</p>}</Show>
      </div>
    </Panel>
  );
}
