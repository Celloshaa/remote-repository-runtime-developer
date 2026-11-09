import { Show, createEffect, createSignal, untrack } from 'solid-js';
import type { JSX } from 'solid-js';
import type { AppStore } from '../../app/store';
import { ownerCredentials, type OwnerCredential } from '../../api/credentials';
import { Panel } from '../../design/composites/Panel';
import { Button } from '../../design/primitives/Button';
import { CloudflareAccountsPanel } from './CloudflareAccountsPanel';

const GITHUB_OWNER = 'github.owner';

export function CredentialCenterPanel(props: { store: AppStore }): JSX.Element {
  const [github, setGithub] = createSignal<OwnerCredential | null>(null);
  const [draft, setDraft] = createSignal('');
  const [revealed, setRevealed] = createSignal(false);
  const [busy, setBusy] = createSignal(false);
  const [error, setError] = createSignal('');
  const [notice, setNotice] = createSignal('');
  let generation = 0;

  const loadGithub = async (): Promise<void> => {
    const runner = props.store.state.selectedRunner;
    if (!runner) return;
    const current = ++generation;
    setBusy(true);
    try {
      const snapshot = await ownerCredentials(runner);
      if (current !== generation) return;
      const entry = snapshot.entries.find(item => item.id === GITHUB_OWNER) ?? null;
      setGithub(entry);
      setDraft(entry?.value ?? '');
    } catch (cause) {
      if (current === generation) setError(cause instanceof Error ? cause.message : 'GitHub credential is unavailable.');
    } finally {
      if (current === generation) setBusy(false);
    }
  };

  createEffect(() => {
    void props.store.state.credentialsVersion;
    const runner = props.store.state.selectedRunner;
    ++generation;
    setGithub(null);
    setDraft('');
    setError('');
    setNotice('');
    if (runner) untrack(() => void loadGithub());
  });

  const saveGithub = async (): Promise<void> => {
    const runner = props.store.state.selectedRunner;
    const entry = github();
    if (!runner || !entry || busy() || !draft().trim()) return;
    setBusy(true);
    setError('');
    setNotice('');
    try {
      await ownerCredentials(runner, {
        action: 'save',
        id: entry.id,
        provider: entry.provider,
        label: entry.label,
        value: draft().trim(),
      });
      props.store.credentialsChanged();
      await Promise.all([props.store.listProjects(), props.store.loadOnboarding()]);
      await loadGithub();
      setNotice('GitHub credential validated and saved.');
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : 'GitHub credential could not be saved.');
    } finally {
      setBusy(false);
    }
  };

  return (
    <div class="rr-stack">
      <CloudflareAccountsPanel store={props.store} />
      <Panel
        title="GitHub token"
        hint="GitHub remains a separate owner credential. It does not participate in Cloudflare Primary/Fallback ordering."
      >
        <Show when={github()} fallback={<p class="rr-empty">GitHub credential is unavailable.</p>}>
          {entry => (
            <section class="rr-settings-card rr-token-card">
              <label class="rr-field">
                <span class="rr-field__label">API token</span>
                <input
                  class="rr-input rr-machine"
                  dir="ltr"
                  type={revealed() ? 'text' : 'password'}
                  autocomplete="off"
                  spellcheck={false}
                  value={draft()}
                  disabled={busy()}
                  onInput={event => setDraft(event.currentTarget.value)}
                />
              </label>
              <div class="rr-item__actions">
                <Button disabled={busy() || !draft().trim()} onClick={() => setRevealed(value => !value)}>
                  {revealed() ? 'Hide' : 'Reveal'}
                </Button>
                <Button
                  variant="primary"
                  disabled={busy() || !draft().trim() || draft().trim() === entry().value}
                  onClick={() => void saveGithub()}
                >
                  Validate & save
                </Button>
              </div>
            </section>
          )}
        </Show>
        <Show when={notice()}>{message => <p role="status">{message()}</p>}</Show>
        <Show when={error()}>{message => <p role="alert" class="rr-empty">{message()}</p>}</Show>
      </Panel>
    </div>
  );
}
