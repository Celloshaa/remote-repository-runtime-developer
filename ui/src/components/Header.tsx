import { For, Show } from 'solid-js';
import type { JSX } from 'solid-js';
import { Icon } from '../design/primitives/Icon';
import type { AppStore } from '../app/store';
import { RunnerPanel } from '../features/machine/RunnerPanel';

const LABELS: Record<string, string> = {
  home: 'Repositories',
  repositories: 'Repositories',
  capabilities: 'Tools',
  memory: 'Runner Memory',
  connection: 'Connection',
  environment: 'Environment',
  access: 'Tokens & proxy',
  preferences: 'Preferences',
  settings: 'Environment',
  help: 'Help',
  usage: 'Usage & limits',
  deployment: 'Help & diagnostics',
  overview: 'Overview',
  plan: 'Plan',
  executions: 'Runs',
  'repository-settings': 'Environment',
};

export function Header(props: { store: AppStore; onMenu: () => void }): JSX.Element {
  const state = props.store.state;
  const pageLabel = () => LABELS[state.view] ?? 'Developer';
  const repositories = () =>
    (state.projects ?? []).flatMap(project =>
      project.working_dirs.map(repository => ({
        project: project.name,
        repository,
      })),
    );
  const repositoryValue = () => {
    const path = state.workspacePath ?? '';
    return repositories().some(item => item.repository === path) ? path : '';
  };

  return (
    <header class="rr-header">
      <button class="rr-header__menu" type="button" aria-label="Open navigation" onClick={props.onMenu}>
        <Icon name="menu" />
      </button>

      <div class="rr-header__location">
        <Show when={state.projects && ['activity', 'overview', 'plan', 'executions', 'repository-settings'].includes(state.view)}>
          <div class="rr-header__repository-context">
            <label for="rr-repository-context">Repository</label>
            <select
              id="rr-repository-context"
              aria-label="Current repository"
              value={repositoryValue()}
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

      <div class="rr-header__status">
        <div class="rr-header__machine"><RunnerPanel store={props.store} /></div>
        <Show when={state.busy}>
          <span class="rr-header__working" role="status">Working…</span>
        </Show>
      </div>
    </header>
  );
}
