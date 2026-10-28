import { For, Show } from 'solid-js';
import type { JSX } from 'solid-js';
import { Icon } from '../design/primitives/Icon';
import type { AppStore } from '../app/store';

const LABELS: Record<string, string> = {
  home: 'Home',
  repositories: 'Repositories',
  capabilities: 'Capabilities',
  learnings: 'Learnings',
  connection: 'Connection',
  settings: 'Settings',
  help: 'Help & diagnostics',
  usage: 'Usage & limits',
  deployment: 'Help & diagnostics',
  overview: 'Overview',
  plan: 'Plan',
  activity: 'Activity',
  executions: 'Runs',
  'repository-settings': 'Settings',
};

export function Header(props: { store: AppStore; onMenu: () => void; onAddWorkspace: () => void }): JSX.Element {
  const state = props.store.state;
  const pageLabel = () => LABELS[state.view] ?? 'Developer';
  const repositories = () =>
    (state.projects ?? []).flatMap(project =>
      project.working_dirs.map(repository => ({
        project: project.name,
        repository,
      })),
    );

  return (
    <header class="rr-header">
      <button class="rr-header__menu" type="button" aria-label="Open navigation" onClick={props.onMenu}>
        <Icon name="menu" />
      </button>

      <div class="rr-header__location">
        <Show when={state.projects}>
          <div class="rr-header__repository-context">
            <label for="rr-repository-context">Workspace</label>
            <select
              id="rr-repository-context"
              aria-label="Current repository"
              value={state.workspacePath ?? ''}
              disabled={state.busy}
              onChange={event => {
                const repository = event.currentTarget.value;
                if (repository) props.store.navigate('overview', repository);
              }}
            >
              <option value="" disabled>Select repository</option>
              <For each={repositories()}>
                {item => <option value={item.repository}>{item.project}</option>}
              </For>
            </select>
          </div>
        </Show>
        <span class="rr-header__title">{pageLabel()}</span>
      </div>

      <button type="button" class="rr-header__add" onClick={props.onAddWorkspace}>Add workspace</button>
      <div class="rr-header__status">
        <Show when={state.selectedRunner}>
          {runner => <span class="rr-header__runner">{runner()}</span>}
        </Show>
        <Show when={state.busy}>
          <span class="rr-header__working" role="status">Working…</span>
        </Show>
      </div>
    </header>
  );
}
