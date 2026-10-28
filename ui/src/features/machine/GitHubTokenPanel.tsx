import { Show, createSignal, onMount } from 'solid-js';
import type { JSX } from 'solid-js';
import type { AppStore } from '../../app/store';
import { ownerCredentials } from '../../api/credentials';
import { Panel } from '../../design/composites/Panel';
import { Button } from '../../design/primitives/Button';

export function GitHubTokenPanel(props: { store: AppStore }): JSX.Element {
  const [token, setToken] = createSignal('');
  const [busy, setBusy] = createSignal(false);
  const [error, setError] = createSignal('');
  const [notice, setNotice] = createSignal('');

  const load = async (): Promise<void> => {
    const runner = props.store.state.selectedRunner;
    if (!runner || busy()) return;
    setBusy(true);
    setError('');
    try {
      const snapshot = await ownerCredentials(runner);
      setToken(snapshot.entries.find(entry => entry.id === 'github.owner')?.value ?? '');
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : 'GitHub credential could not be loaded.');
    } finally {
      setBusy(false);
    }
  };

  const save = async (): Promise<void> => {
    const runner = props.store.state.selectedRunner;
    const value = token().trim();
    if (!runner || !value || busy()) return;
    setBusy(true);
    setError('');
    setNotice('');
    try {
      await ownerCredentials(runner, {
        action: 'save',
        id: 'github.owner',
        provider: 'github',
        label: 'Developer GitHub token',
        value,
      });
      props.store.credentialsChanged();
      await Promise.all([props.store.listProjects(), props.store.loadOnboarding()]);
      setNotice('GitHub credential validated and saved. The Workspace stage is now available.');
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : 'GitHub rejected the credential.');
    } finally {
      setBusy(false);
    }
  };

  onMount(() => void load());

  return (
    <Panel
      title="GitHub access"
      hint="Required for private Marketplace release assets and repository workflows. Developer validates this token with GitHub before saving it."
      actions={<Button disabled={busy()} onClick={() => void load()}>Refresh</Button>}
    >
      <div class="rr-stack">
        <label class="rr-field">
          <span class="rr-field__label">GitHub token</span>
          <textarea
            class="rr-input"
            dir="ltr"
            rows={2}
            autocomplete="off"
            spellcheck={false}
            value={token()}
            disabled={busy()}
            onInput={event => setToken(event.currentTarget.value)}
          />
        </label>
        <div class="rr-item__actions">
          <Button variant="primary" disabled={busy() || !token().trim()} onClick={() => void save()}>
            {busy() ? 'Validating…' : 'Validate & save'}
          </Button>
          <Show when={props.store.state.onboarding?.requirements.github_credential_ready}>
            <span class="rr-item__detail">Validated credential is stored in the Runner Vault.</span>
          </Show>
        </div>
        <Show when={notice()}>{message => <p role="status">{message()}</p>}</Show>
        <Show when={error()}>{message => <p role="alert">{message()}</p>}</Show>
      </div>
    </Panel>
  );
}
