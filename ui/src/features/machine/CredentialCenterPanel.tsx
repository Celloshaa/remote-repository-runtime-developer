import { For, Show, createEffect, createMemo, createSignal, untrack } from 'solid-js';
import type { JSX } from 'solid-js';
import type { AppStore } from '../../app/store';
import { ownerCredentials, type OwnerCredential, type CredentialMutation } from '../../api/credentials';
import { Panel } from '../../design/composites/Panel';
import { Badge } from '../../design/primitives/Badge';
import { Button } from '../../design/primitives/Button';

const CLOUDFLARE_MAIN = 'cloudflare.owner';
const GITHUB_OWNER = 'github.owner';
const BACKUP = 'workers_ai.backup';
const BACKUP_PREFIX = 'workers_ai.backup.';

function backupIndex(id: string): number {
  if (id === BACKUP) return 0;
  const suffix = Number.parseInt(id.slice(BACKUP_PREFIX.length), 10);
  return Number.isFinite(suffix) && suffix > 1 ? suffix - 1 : Number.MAX_SAFE_INTEGER;
}

function TokenEditor(props: {
  entry: OwnerCredential;
  purpose: string;
  busy: boolean;
  saveLabel?: string;
  removable?: boolean;
  onSave(value: string): void;
  onRemove?(): void;
}): JSX.Element {
  const [draft, setDraft] = createSignal(props.entry.value);
  const [revealed, setRevealed] = createSignal(false);
  createEffect(() => setDraft(props.entry.value));

  return (
    <section class="rr-settings-card rr-token-card">
      <div class="rr-token-card__heading">
        <div>
          <div class="rr-item__actions">
            <strong>{props.entry.label}</strong>
            <Badge tone={props.entry.value ? 'ok' : 'neutral'}>{props.entry.value ? 'Configured' : 'Not set'}</Badge>
          </div>
          <p>{props.purpose}</p>
        </div>
      </div>
      <div class="rr-token-card__editor">
        <label class="rr-field">
          <span class="rr-field__label">API token</span>
          <input
            class="rr-input rr-machine"
            dir="ltr"
            type={revealed() ? 'text' : 'password'}
            autocomplete="off"
            spellcheck={false}
            value={draft()}
            disabled={props.busy}
            onInput={event => setDraft(event.currentTarget.value)}
          />
        </label>
        <div class="rr-item__actions">
          <Button disabled={props.busy || !draft().trim()} onClick={() => setRevealed(value => !value)}>
            {revealed() ? 'Hide' : 'Show'}
          </Button>
          <Show when={props.removable && props.onRemove}>
            <Button disabled={props.busy} onClick={() => props.onRemove?.()}>Remove</Button>
          </Show>
          <Button
            variant="primary"
            disabled={props.busy || !draft().trim() || draft().trim() === props.entry.value}
            onClick={() => props.onSave(draft().trim())}
          >
            {props.saveLabel ?? 'Save token'}
          </Button>
        </div>
      </div>
    </section>
  );
}

/** One owner-facing credential authority. Token values are edited nowhere else. */
export function CredentialCenterPanel(props: { store: AppStore }): JSX.Element {
  const [entries, setEntries] = createSignal<OwnerCredential[]>([]);
  const [persistedIds, setPersistedIds] = createSignal<Set<string>>(new Set<string>());
  const [busy, setBusy] = createSignal(false);
  const [error, setError] = createSignal('');
  const [notice, setNotice] = createSignal('');
  let generation = 0;

  const visible = createMemo(() => entries().filter(entry =>
    entry.id === CLOUDFLARE_MAIN
    || entry.id === GITHUB_OWNER
    || entry.id === BACKUP
    || entry.id.startsWith(BACKUP_PREFIX)));

  const backups = createMemo(() => visible()
    .filter(entry => entry.id === BACKUP || entry.id.startsWith(BACKUP_PREFIX))
    .sort((left, right) => backupIndex(left.id) - backupIndex(right.id)));

  const request = async (mutation?: CredentialMutation): Promise<void> => {
    const runner = props.store.state.selectedRunner;
    if (!runner || busy()) return;
    const current = ++generation;
    setBusy(true); setError(''); setNotice('');
    try {
      const result = await ownerCredentials(runner, mutation);
      if (current !== generation) return;
      setPersistedIds(new Set(result.entries.filter(entry => entry.value).map(entry => entry.id)));
      setEntries(result.entries.filter(entry =>
        entry.id === CLOUDFLARE_MAIN
        || entry.id === GITHUB_OWNER
        || entry.id === BACKUP
        || entry.id.startsWith(BACKUP_PREFIX)));
      if (mutation) {
        props.store.credentialsChanged();
        setNotice(mutation.action === 'remove' ? 'Backup token removed.' : 'Token saved.');
        await Promise.all([
          props.store.listProjects(),
          props.store.loadOnboarding(),
          props.store.loadConnectionHealth(true),
        ]);
      }
    } catch (cause) {
      if (current === generation) setError(cause instanceof Error ? cause.message : 'Token operation failed.');
    } finally {
      if (current === generation) setBusy(false);
    }
  };

  createEffect(() => {
    const runner = props.store.state.selectedRunner;
    ++generation;
    setEntries([]); setPersistedIds(new Set<string>()); setError(''); setNotice(''); setBusy(false);
    if (runner) untrack(() => void request());
  });

  const save = (entry: OwnerCredential, value: string): void => {
    void request({ action: 'save', ...entry, value });
  };

  const addBackup = (): void => {
    const current = backups();
    const nextIndex = current.length;
    const id = nextIndex === 0 ? BACKUP : BACKUP_PREFIX + (nextIndex + 1);
    if (entries().some(entry => entry.id === id)) return;
    setEntries(items => [...items, {
      id,
      provider: 'cloudflare',
      label: 'Workers AI backup token ' + (nextIndex + 1),
      value: '',
    }]);
  };

  const removeLastBackup = (entry: OwnerCredential): void => {
    if (backupIndex(entry.id) !== backups().length - 1) return;
    if (persistedIds().has(entry.id)) {
      void request({ action: 'remove', id: entry.id });
    } else {
      setEntries(items => items.filter(item => item.id !== entry.id));
    }
  };

  const main = createMemo(() => visible().find(entry => entry.id === CLOUDFLARE_MAIN));
  const github = createMemo(() => visible().find(entry => entry.id === GITHUB_OWNER));

  return (
    <Panel
      title="Tokens"
      hint="One place for every owner-managed API token. Values stay in the protected Runner credential store and are never exposed to model tools or Activity."
    >
      <div class="rr-stack rr-token-list">
        <Show when={main()}>
          {entry => (
            <TokenEditor
              entry={entry()}
              purpose="Main Cloudflare credential for remote-access provisioning, Worker operations and Workers AI primary retrieval."
              busy={busy()}
              onSave={value => save(entry(), value)}
            />
          )}
        </Show>

        <For each={backups()}>
          {(entry, index) => (
            <TokenEditor
              entry={entry}
              purpose={'Workers AI fallback ' + (index() + 1) + '. Backups are tried in this order only when the main Cloudflare account is temporarily unavailable.'}
              busy={busy()}
              removable={index() === backups().length - 1 && Boolean(entry.value)}
              onRemove={() => removeLastBackup(entry)}
              onSave={value => save(entry, value)}
            />
          )}
        </For>

        <div class="rr-token-add">
          <Button
            disabled={busy() || backups().some(entry => !entry.value)}
            onClick={addBackup}
          >
            Add Workers AI backup token
          </Button>
        </div>

        <Show when={github()}>
          {entry => (
            <TokenEditor
              entry={entry()}
              purpose="GitHub credential for private repository and component-release access."
              busy={busy()}
              saveLabel="Validate & save"
              onSave={value => save(entry(), value)}
            />
          )}
        </Show>

        <Show when={notice()}>{message => <p role="status" class="rr-empty">{message()}</p>}</Show>
        <Show when={error()}>{message => <p role="alert" class="rr-empty">{message()}</p>}</Show>
      </div>
    </Panel>
  );
}
