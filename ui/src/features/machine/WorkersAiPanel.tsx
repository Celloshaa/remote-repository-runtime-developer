import { For, Show, createEffect, createSignal } from 'solid-js';
import type { JSX } from 'solid-js';
import type { AppStore } from '../../app/store';
import { ownerCredentials } from '../../api/credentials';
import { workersAiSettings, type WorkersAiAccount as Account, type WorkersAiSettings as Settings } from '../../api/workers-ai';
import { Panel } from '../../design/composites/Panel';
import { Badge } from '../../design/primitives/Badge';
import { Button } from '../../design/primitives/Button';


const empty = (): Account => ({ account_id: '' });
const BACKUP = 'workers_ai.backup';
const BACKUP_PREFIX = 'workers_ai.backup.';

function backupOrder(id: string): number {
  if (id === BACKUP) return 0;
  const suffix = Number.parseInt(id.slice(BACKUP_PREFIX.length), 10);
  return Number.isFinite(suffix) && suffix > 1 ? suffix - 1 : Number.MAX_SAFE_INTEGER;
}

export function WorkersAiPanel(props: { store: AppStore }): JSX.Element {
  const [primary, setPrimary] = createSignal<Account>(empty());
  const [backups, setBackups] = createSignal<Account[]>([]);
  const [mainTokenConfigured, setMainTokenConfigured] = createSignal(false);
  const [backupTokenCount, setBackupTokenCount] = createSignal(0);
  const [state, setState] = createSignal<Settings['state']>('draft');
  const [busy, setBusy] = createSignal(false);
  const [message, setMessage] = createSignal('');
  const [error, setError] = createSignal('');
  let generation = 0;

  async function request(save?: Settings): Promise<void> {
    const runner = props.store.state.selectedRunner;
    if (!runner) return;
    const current = ++generation;
    setBusy(true); setError(''); setMessage('');
    try {
      const [settings, credentials] = await Promise.all([
        workersAiSettings(runner, save),
        ownerCredentials(runner),
      ]);
      if (current !== generation) return;
      const backupCredentials = credentials.entries
        .filter(entry => entry.value && (entry.id === BACKUP || entry.id.startsWith(BACKUP_PREFIX)))
        .sort((left, right) => backupOrder(left.id) - backupOrder(right.id));
      const configuredCount = backupCredentials.length;
      setMainTokenConfigured(credentials.entries.some(entry => entry.id === 'cloudflare.owner' && Boolean(entry.value)));
      setBackupTokenCount(configuredCount);
      setPrimary(settings.primary);
      setBackups(Array.from({ length: configuredCount }, (_, index) => settings.backups[index] ?? empty()));
      setState(settings.state);
      if (save) {
        setMessage(save.state === 'draft'
          ? 'Workers AI account settings saved as a draft.'
          : 'Workers AI accounts verified and active.');
      }
    } catch (cause) {
      if (current === generation) {
        setError(cause instanceof Error ? cause.message : 'Workers AI settings unavailable.');
      }
    } finally {
      if (current === generation) setBusy(false);
    }
  }

  createEffect(() => {
    const runner = props.store.state.selectedRunner;
    void props.store.state.credentialsVersion;
    ++generation;
    setPrimary(empty());
    setBackups([]);
    setMainTokenConfigured(false);
    setBackupTokenCount(0);
    setState('draft');
    setBusy(false);
    setError('');
    setMessage('');
    if (runner) void request();
  });

  const complete = (account: Account) => account.account_id.trim() !== '';
  const distinctAccounts = (): boolean => {
    const ids = [primary(), ...backups()]
      .map(account => account.account_id.trim().toLowerCase())
      .filter(Boolean);
    return new Set(ids).size === ids.length;
  };
  const canActivate = (): boolean =>
    mainTokenConfigured()
    && complete(primary())
    && backups().length === backupTokenCount()
    && backups().every(complete)
    && distinctAccounts();

  const activate = (): void => void request({
    primary: primary(),
    backups: backups(),
    state: backups().length > 0 ? 'active_with_backup' : 'active_primary_only',
  });

  return (
    <Panel
      title="Workers AI"
      hint="Review and activate the Cloudflare credentials used for semantic retrieval. Account IDs and token values are edited only in Tokens & proxy."
      actions={<Badge tone={state() === 'draft' ? 'neutral' : 'ok'}>{state().replaceAll('_', ' ')}</Badge>}
    >
      <div class="rr-stack">
        <div class="rr-context-callout rr-context-callout--compact">
          <div>
            <strong>Cloudflare credentials are managed in Tokens & proxy</strong>
            <p>
              The main Cloudflare account/token pair is used first. Configured backup pairs are tried in order only when the primary account is temporarily unavailable.
            </p>
          </div>
          <Button onClick={() => props.store.openCredentials()}>Open Tokens & proxy</Button>
        </div>

        <div class="rr-settings-card">
          <div class="rr-item">
            <div class="rr-item__main">
              <div class="rr-item__actions">
                <strong>Primary Cloudflare account</strong>
                <Badge tone={mainTokenConfigured() && primary().account_id ? 'ok' : 'neutral'}>
                  {mainTokenConfigured() && primary().account_id ? 'Configured' : 'Not set'}
                </Badge>
              </div>
              <span class="rr-item__detail rr-machine">
                {primary().account_id || 'Set the Account ID and token in Tokens & proxy.'}
              </span>
            </div>
          </div>

          <For each={backups()}>
            {(backup, index) => (
              <div class="rr-item">
                <div class="rr-item__main">
                  <div class="rr-item__actions">
                    <strong>{'Backup Cloudflare account ' + (index() + 1)}</strong>
                    <Badge tone={backup.account_id ? 'ok' : 'neutral'}>{backup.account_id ? 'Configured' : 'Not set'}</Badge>
                  </div>
                  <span class="rr-item__detail rr-machine">{backup.account_id || 'Account ID not set.'}</span>
                </div>
              </div>
            )}
          </For>

          <Show when={backupTokenCount() === 0}>
            <p class="rr-item__detail">No Workers AI backup credential is configured. Primary-only retrieval remains available.</p>
          </Show>
        </div>

        <div class="rr-item__actions">
          <Button
            variant="primary"
            disabled={busy() || !props.store.state.selectedRunner || !canActivate()}
            onClick={activate}
          >
            Verify & activate
          </Button>
        </div>

        <Show when={message()}><p role="status">{message()}</p></Show>
        <Show when={error()}><p role="alert">{error()}</p></Show>
        <p class="rr-item__detail">
          Model: <span class="rr-machine">@cf/qwen/qwen3-embedding-0.6b</span>. Semantic ranking applies only to globally scoped Knowledge; project Knowledge remains local and lexical.
        </p>
      </div>
    </Panel>
  );
}
