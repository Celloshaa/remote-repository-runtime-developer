import { For, Show, createEffect, createMemo, createSignal, on } from 'solid-js';
import type { JSX } from 'solid-js';
import type { AppStore } from '../../app/store';
import {
  createRepositoryBackup,
  createRepositoryZip,
  fetchRegisteredRepository,
  pushRegisteredRepository,
  repositoryStatus,
  readRepositoryPolicy,
  saveRepositoryPolicy,
  type RepositoryPolicy,
  switchRepositoryBranch,
  type RepositoryStatusSummary,
} from '../../api/projects';
import { Panel } from '../../design/composites/Panel';
import { Badge } from '../../design/primitives/Badge';
import { Button } from '../../design/primitives/Button';
import { TextArea } from '../../design/primitives/TextArea';

function changeLabel(line: string): string {
  const code = line.slice(0, 2);
  if (code.includes('?')) return 'Untracked';
  if (code.includes('A')) return 'Added';
  if (code.includes('D')) return 'Deleted';
  if (code.includes('R')) return 'Renamed';
  if (code.includes('M')) return 'Modified';
  return code.trim() || 'Changed';
}

function changePath(line: string): string {
  return line.length > 3 ? line.slice(3).trim() : line.trim();
}

export function RepositoryManagementPanel(props: {
  store: AppStore;
  project: string;
}): JSX.Element {
  const [status, setStatus] = createSignal<RepositoryStatusSummary | null>(null);
  const [branch, setBranch] = createSignal('');
  const [busy, setBusy] = createSignal(false);
  const [error, setError] = createSignal('');
  const [notice, setNotice] = createSignal('');
  let generation = 0;

  const runner = (): string | null => props.store.state.selectedRunner;

  const [policy, setPolicy] = createSignal<RepositoryPolicy | null>(null);
  const [policyDraft, setPolicyDraft] = createSignal('');
  const [policyBusy, setPolicyBusy] = createSignal(false);
  const [policyError, setPolicyError] = createSignal('');
  const [policyNotice, setPolicyNotice] = createSignal('');
  let policyGeneration = 0;
  // Repository live revisions must never replace an owner's in-progress draft/focus.
  createEffect(on([runner, () => props.project], ([selectedRunner, project]) => {
    const current = ++policyGeneration;
    setPolicy(null);
    setPolicyDraft('');
    setPolicyError('');
    setPolicyNotice('');
    if (!selectedRunner || !project) return;
    setPolicyBusy(true);
    void readRepositoryPolicy(selectedRunner, project).then(value => {
      if (current !== policyGeneration) return;
      setPolicy(value);
      setPolicyDraft(value.content);
    }).catch(cause => {
      if (current === policyGeneration) setPolicyError(cause instanceof Error ? cause.message : 'Repository Policy unavailable.');
    }).finally(() => { if (current === policyGeneration) setPolicyBusy(false); });
  }));

  const savePolicy = async (): Promise<void> => {
    const selectedRunner = runner();
    if (!selectedRunner || policyBusy() || !policy()) return;
    const current = policyGeneration;
    setPolicyBusy(true);
    setPolicyError('');
    setPolicyNotice('');
    try {
      const saved = await saveRepositoryPolicy(selectedRunner, props.project, policyDraft());
      if (current !== policyGeneration) return;
      setPolicy(saved);
      setPolicyDraft(saved.content);
      setPolicyNotice('Saved to the repository working tree. Not committed or pushed. Models receive it on their next repository open.');
      props.store.repositoryChanged();
    } catch (cause) {
      if (current === policyGeneration) setPolicyError(cause instanceof Error ? cause.message : 'Repository Policy save failed.');
    } finally {
      if (current === policyGeneration) setPolicyBusy(false);
    }
  };

  const load = async (): Promise<void> => {
    const selectedRunner = runner();
    if (!selectedRunner) return;
    const current = ++generation;
    setBusy(true);
    setError('');
    try {
      const next = await repositoryStatus(selectedRunner, props.project);
      if (current !== generation) return;
      setStatus(next);
      setBranch(next.branch ?? '');
    } catch (cause) {
      if (current === generation) {
        setError(cause instanceof Error ? cause.message : 'Repository status unavailable.');
      }
    } finally {
      if (current === generation) setBusy(false);
    }
  };

  createEffect(() => {
    const selectedRunner = runner();
    const project = props.project;
    void props.store.state.liveRevision;
    ++generation;
    setStatus(null);
    setBranch('');
    setBusy(false);
    setError('');
    setNotice('');
    if (selectedRunner && project) void load();
  });

  const run = async (
    action: (selectedRunner: string) => Promise<unknown>,
    success: string,
  ): Promise<void> => {
    const selectedRunner = runner();
    if (!selectedRunner || busy()) return;
    setBusy(true);
    setError('');
    setNotice('');
    try {
      await action(selectedRunner);
      setNotice(success);
      const next = await repositoryStatus(selectedRunner, props.project);
      setStatus(next);
      setBranch(next.branch ?? '');
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : 'Repository action failed.');
    } finally {
      setBusy(false);
    }
  };

  const createArtifact = async (
    kind: 'zip' | 'backup',
  ): Promise<void> => {
    const selectedRunner = runner();
    if (!selectedRunner || busy()) return;
    setBusy(true);
    setError('');
    setNotice('');
    try {
      const result = kind === 'zip'
        ? await createRepositoryZip(selectedRunner, props.project)
        : await createRepositoryBackup(selectedRunner, props.project);
      setNotice(
        (kind === 'zip' ? 'ZIP created: ' : 'Git backup created: ') + result.path,
      );
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : 'Repository archive failed.');
    } finally {
      setBusy(false);
    }
  };

  const canSwitch = createMemo(() => {
    const current = status();
    return Boolean(
      current
      && branch()
      && branch() !== current.branch
      && !current.dirty
      && !current.busy,
    );
  });

  return (
    <Panel
      title="Repository management"
      hint="Git status, branches, safe GitHub synchronization, and portable backups for this repository. Status updates automatically."
    >
      <section class="rr-settings-card rr-stack">
        <div class="rr-settings-group__intro">
          <h3>Repository Policy</h3>
          <p>Advisory instructions for models opening this repository.</p>
          <p class="rr-machine">.developer/PROJECT_POLICY.md</p>
        </div>
        <Show when={policy()}>
          {current => <>
            <p>{current().exists ? 'Repository policy is defined.' : 'No repository policy is defined.'}</p>
            <TextArea label="Policy (Markdown)" value={policyDraft()} onValue={setPolicyDraft}
              rows={10} disabled={policyBusy()} hint={`Up to ${current().max_bytes} UTF-8 bytes. This file is the only policy source.`} />
            <div class="rr-item__actions">
              <Button disabled={policyBusy() || new TextEncoder().encode(policyDraft()).length > current().max_bytes}
                onClick={() => void savePolicy()}>
                {policyBusy() ? 'Saving…' : current().exists ? 'Save' : 'Create Repository Policy'}
              </Button>
            </div>
          </>}
        </Show>
        <Show when={!policy() && policyBusy()}><p>Loading repository policy…</p></Show>
        <Show when={policyNotice()}>{message => <p role="status">{message()}</p>}</Show>
        <Show when={policyError()}>{message => <p role="alert">{message()}</p>}</Show>
      </section>
      <Show
        when={status()}
        fallback={<p class="rr-empty">{busy() ? 'Loading repository status…' : 'Repository status unavailable.'}</p>}
      >
        {current => (
          <div class="rr-stack">
            <section class="rr-repo-management-summary">
              <div class="rr-item">
                <div class="rr-item__main">
                  <div class="rr-item__actions">
                    <strong>{current().branch ?? 'Detached HEAD'}</strong>
                    <Badge tone={current().dirty ? 'warn' : 'ok'}>
                      {current().dirty ? 'Changes' : 'Clean'}
                    </Badge>
                    <Show when={(current().ahead ?? 0) > 0}>
                      <Badge tone="neutral">↑ {current().ahead}</Badge>
                    </Show>
                    <Show when={(current().behind ?? 0) > 0}>
                      <Badge tone="neutral">↓ {current().behind}</Badge>
                    </Show>
                    <Show when={current().busy}>
                      <Badge tone="warn">Busy</Badge>
                    </Show>
                  </div>
                  <span class="rr-item__detail rr-machine">{current().repository}</span>
                  <Show when={current().origin}>
                    {origin => <span class="rr-item__detail rr-machine">{origin()}</span>}
                  </Show>
                </div>
              </div>
            </section>

            <section class="rr-settings-card rr-stack">
              <div class="rr-settings-group__intro">
                <h3>Branches</h3>
                <p>Local branches for this repository. Switching is allowed only with a clean worktree and no active managed execution.</p>
              </div>
              <div class="rr-row">
                <label class="rr-field rr-repository-branch-field">
                  <span class="rr-field__label">Branch</span>
                  <select
                    class="rr-select rr-machine"
                    value={branch()}
                    disabled={busy()}
                    onChange={event => setBranch(event.currentTarget.value)}
                  >
                    <For each={current().branches}>
                      {item => (
                        <option value={item.name}>
                          {item.name}{item.current ? ' · current' : ''}
                        </option>
                      )}
                    </For>
                  </select>
                </label>
                <Button
                  disabled={busy() || !canSwitch()}
                  onClick={() => void run(
                    selectedRunner => switchRepositoryBranch(selectedRunner, props.project, branch()),
                    'Branch switched.',
                  )}
                >
                  Switch branch
                </Button>
              </div>
            </section>

            <section class="rr-settings-card rr-stack">
              <div class="rr-settings-group__intro">
                <h3>GitHub</h3>
                <p>Fetch remote refs or publish already committed local work. Push never auto-commits or force-pushes.</p>
              </div>
              <div class="rr-item__actions">
                <Button
                  disabled={busy()}
                  onClick={() => void run(
                    selectedRunner => fetchRegisteredRepository(selectedRunner, props.project),
                    'Fetched origin.',
                  )}
                >
                  Fetch
                </Button>
                <Button
                  variant="primary"
                  disabled={busy() || current().dirty || current().busy}
                  onClick={() => void run(
                    selectedRunner => pushRegisteredRepository(selectedRunner, props.project),
                    'Committed local work pushed safely.',
                  )}
                >
                  Push
                </Button>
              </div>
            </section>

            <section class="rr-settings-card rr-stack">
              <div class="rr-settings-group__intro">
                <h3>Backup & export</h3>
                <p>ZIP exports the committed HEAD source snapshot. Git backup creates a portable bundle containing all committed refs and history.</p>
              </div>
              <div class="rr-item__actions">
                <Button disabled={busy()} onClick={() => void createArtifact('zip')}>Create ZIP</Button>
                <Button disabled={busy()} onClick={() => void createArtifact('backup')}>Create Git backup</Button>
              </div>
            </section>

            <section class="rr-settings-card rr-stack">
              <div class="rr-settings-group__intro">
                <h3>Changes</h3>
                <p>{current().changes.length === 0 ? 'Working tree is clean.' : current().changes.length + ' changed path(s).'}</p>
              </div>
              <Show when={current().changes.length > 0}>
                <div class="rr-repository-change-list">
                  <For each={current().changes}>
                    {change => (
                      <div class="rr-item rr-repository-change">
                        <Badge tone="neutral">{changeLabel(change)}</Badge>
                        <span class="rr-machine">{changePath(change)}</span>
                      </div>
                    )}
                  </For>
                </div>
              </Show>
            </section>

            <Show when={notice()}>
              {message => (
                <div class="rr-context-callout rr-context-callout--compact">
                  <div>
                    <strong>Done</strong>
                    <p class="rr-machine">{message()}</p>
                  </div>
                  <Button onClick={() => void navigator.clipboard.writeText(message())}>Copy result</Button>
                </div>
              )}
            </Show>
            <Show when={error()}>{message => <p class="rr-empty" role="alert">{message()}</p>}</Show>
          </div>
        )}
      </Show>
    </Panel>
  );
}
