import { createEffect, createSignal, Show } from 'solid-js';
import type { JSX } from 'solid-js';
import type { AppStore } from '../../app/store';
import { workersAiSettings, type WorkersAiAccount as Account, type WorkersAiSettings as Settings } from '../../api/workers-ai';
import { Panel } from '../../design/composites/Panel';
import { Button } from '../../design/primitives/Button';
import { TextInput } from '../../design/primitives/TextInput';

const empty = (): Account => ({ account_id: '' });

export function WorkersAiPanel(props: { store: AppStore; primaryConfigured: boolean; backupConfigured: boolean }): JSX.Element {
  const [primary, setPrimary] = createSignal<Account>(empty());
  const [backup, setBackup] = createSignal<Account>(empty());
  const [useBackup, setUseBackup] = createSignal(false);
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
      const settings = await workersAiSettings(runner, save);
      if (current !== generation) return;
      setPrimary(settings.primary);
      setBackup(settings.backup ?? empty());
      setUseBackup(settings.backup !== null);
      setState(settings.state);
      if (save) {
        setMessage(save.state === 'draft'
          ? 'Draft saved. Semantic retrieval is inactive.'
          : 'Settings verified and active.');
      }
    } catch (cause) {
      if (current === generation) {
        setError(cause instanceof Error ? cause.message : 'Settings unavailable. Refresh before saving again.');
      }
    } finally {
      if (current === generation) setBusy(false);
    }
  }

  createEffect(() => {
    const runner = props.store.state.selectedRunner;
    ++generation;
    setPrimary(empty());
    setBackup(empty());
    setUseBackup(false);
    setState('draft');
    setBusy(false);
    setError('');
    setMessage('');
    if (runner) void request();
  });

  const complete = (account: Account) => account.account_id.trim() !== '';
  const save = (activate: boolean) => void request({
    primary: primary(),
    backup: useBackup() ? backup() : null,
    state: activate ? (useBackup() ? 'active_with_backup' : 'active_primary_only') : 'draft',
  });

  return <Panel
    title="Workers AI retrieval"
    hint="Qwen semantic relevance complements local lexical search. Exact lookup and complete catalogs stay available during outages. These settings belong to the selected Runner."
    actions={<Button disabled={busy() || !props.store.state.selectedRunner} onClick={() => void request()}>Refresh settings</Button>}
  >
    <p role="status">Configuration: {state().replaceAll('_', ' ')}. Model: @cf/qwen/qwen3-embedding-0.6b.</p>
    <TextInput label="Primary Cloudflare Account ID" value={primary().account_id} onValue={value => setPrimary(account => ({ ...account, account_id: value }))} disabled={busy()} direction="ltr" />
    <p>Primary and backup tokens are managed above in Owner credentials.</p>
    <label>
      <input type="checkbox" checked={useBackup()} disabled={busy()} onChange={event => setUseBackup(event.currentTarget.checked)} />
      {' '}Use one optional backup account
    </label>
    <Show when={useBackup()}>
      <TextInput
        label="Backup Cloudflare Account ID"
        value={backup().account_id}
        onValue={value => setBackup(account => ({ ...account, account_id: value }))}
        disabled={busy()}
        direction="ltr"
        hint="Must be a distinct account with the same Qwen capability."
      />
    </Show>
    <div class="rr-item__actions">
      <Button disabled={busy() || !props.store.state.selectedRunner} onClick={() => save(false)}>Save draft</Button>
      <Button
        variant="primary"
        disabled={busy() || !props.store.state.selectedRunner || !props.primaryConfigured || !complete(primary()) || (useBackup() && (!props.backupConfigured || !complete(backup()) || backup().account_id.toLowerCase() === primary().account_id.toLowerCase()))}
        onClick={() => save(true)}
      >
        Verify and activate
      </Button>
    </div>
    <Show when={message()}><p role="status">{message()}</p></Show>
    <Show when={error()}><p role="alert">{error()}</p></Show>
    <p>Activation allows semantic ranking for globally scoped Learning. Project-scoped Learning always remains local and lexical-only.</p>
  </Panel>;
}
