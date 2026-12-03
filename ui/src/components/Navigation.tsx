import { For, Show } from 'solid-js';
import type { JSX } from 'solid-js';
import { Icon, type IconName } from '../design/primitives/Icon';
import type { AppStore } from '../app/store';
import { OperationalStatus } from './OperationalStatus';

const DEVELOPER_NAVIGATION: Array<{ id: string; label: string; icon: IconName }> = [
  { id: 'capabilities', label: 'Tools', icon: 'capabilities' },
  { id: 'browser', label: 'Browser', icon: 'browser' },
  { id: 'memory', label: 'Runner Memory', icon: 'learnings' },
];

const MACHINE_NAVIGATION: Array<{ id: string; label: string; icon: IconName }> = [
  { id: 'connection', label: 'Connection', icon: 'connection' },
  { id: 'environment', label: 'Environment', icon: 'settings' },
  { id: 'access', label: 'Tokens & proxy', icon: 'connection' },
  { id: 'usage', label: 'Usage & limits', icon: 'capabilities' },
];

const SECONDARY: Array<{ id: string; label: string; icon: IconName }> = [
  { id: 'preferences', label: 'Preferences', icon: 'settings' },
  { id: 'help', label: 'Help', icon: 'help' },
];

const REPOSITORY_VIEWS = new Set(['overview', 'plan', 'console', 'preview', 'handoff', 'executions', 'repository-settings']);

function activeDestination(view: string): string {
  if (REPOSITORY_VIEWS.has(view)) return 'repositories';
  if (view === 'deployment') return 'help';
  return view;
}

export function Navigation(props: {
  store: AppStore;
  open: boolean;
  mobile: boolean;
  onClose: () => void;
  onAddWorkspace: () => void;
}): JSX.Element {
  const state = props.store.state;
  const choose = (view: string): void => {
    props.store.navigate(view);
    props.onClose();
  };
  const navButton = (item: { id: string; label: string; icon: IconName }): JSX.Element => (
    <button
      type="button"
      class="rr-nav__item"
      classList={{ 'rr-nav__item--active': (item.id === 'repositories' ? state.view === item.id : activeDestination(state.view) === item.id) }}
      aria-current={(item.id === 'repositories' ? state.view === item.id : activeDestination(state.view) === item.id) ? 'page' : undefined}
      onClick={() => choose(item.id)}
    >
      <Icon name={item.icon} />
      <span>{item.label}</span>
    </button>
  );

  return (
    <aside
      class="rr-nav"
      data-open={props.open ? 'true' : 'false'}
      aria-label="Developer navigation"
      role={props.mobile ? 'dialog' : undefined}
      aria-modal={props.mobile && props.open ? 'true' : undefined}
      aria-hidden={props.mobile && !props.open ? 'true' : undefined}
      inert={props.mobile && !props.open}
    >
      <div class="rr-nav__brand">
        <span class="rr-nav__mark" aria-hidden="true">D</span>
        <div>
          <strong>Developer</strong>
          <span>Workbench</span>
        </div>
      </div>

      <Show when={props.mobile}>
        <button type="button" class="rr-nav__item" onClick={props.onClose}>Close navigation</button>
      </Show>
      <nav class="rr-nav__workspaces" aria-label="Repositories">
        <div class="rr-nav__workspace-heading">
          <strong>Repositories</strong>
          <button type="button" onClick={() => { props.onClose(); props.onAddWorkspace(); }}>Add</button>
        </div>
        {navButton({ id: 'repositories', label: 'Repositories', icon: 'repositories' })}
        <Show when={state.projects?.length} fallback={<p class="rr-nav__empty">Add a repository to begin.</p>}>
          <For each={state.projects}>{project =>
            <For each={project.working_dirs}>{repository =>
              <div>
                <button type="button" class="rr-nav__item rr-nav__workspace"
                  classList={{ 'rr-nav__item--active': state.workspacePath === repository }}
                  aria-current={state.workspacePath === repository ? 'location' : undefined}
                  title={repository}
                  onClick={() => { props.store.navigate('console', repository); props.onClose(); }}>
                  <Icon name="repositories" /><span>{project.name}</span>
                </button>
                <For each={state.activeSessions.filter(session => (state.projects?.find(item => item.name === session.project)?.working_dirs[0] ?? session.repository) === repository)}>{session =>
                  <button type="button" class="rr-nav__item rr-nav__work" title={session.title}
                    onClick={() => { props.store.navigate('console', repository, true, { session: session.session_id }); props.onClose(); }}>
                    <span>{session.title}</span><small>{session.state}</small>
                  </button>
                }</For>
              </div>
            }</For>
          }</For>
        </Show>
      </nav>
      <nav class="rr-nav__primary" aria-label="Developer">
        <span class="rr-nav__section-label">Developer</span>
        <For each={DEVELOPER_NAVIGATION}>{navButton}</For>
      </nav>

      <nav class="rr-nav__primary rr-nav__machine-tools" aria-label="Machine">
        <span class="rr-nav__section-label">Machine</span>
        <For each={MACHINE_NAVIGATION}>{navButton}</For>
      </nav>

      <div class="rr-nav__spacer" />

      <nav class="rr-nav__secondary" aria-label="Settings">
        <span class="rr-nav__section-label">Settings</span>
        <For each={SECONDARY}>{navButton}</For>
      </nav>

      <OperationalStatus store={props.store} />
    </aside>
  );
}
