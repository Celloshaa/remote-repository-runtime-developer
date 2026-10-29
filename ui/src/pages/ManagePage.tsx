import { For, Match, Show, Switch, createEffect, createMemo, createSignal } from 'solid-js';
import type { JSX } from 'solid-js';
import { Tabs } from '../design/composites/Tabs';
import { Badge } from '../design/primitives/Badge';
import { Button } from '../design/primitives/Button';
import { Icon } from '../design/primitives/Icon';
import { WorkspacePanel } from '../features/workspace/WorkspacePanel';
import { RunnerPanel } from '../features/machine/RunnerPanel';
import { GitHubTokenPanel } from '../features/machine/GitHubTokenPanel';
import { UsagePanel } from '../features/machine/UsagePanel';
import { DeploymentPanel } from '../features/machine/DeploymentPanel';
import { ConnectionHealthPanel } from '../features/machine/ConnectionHealthPanel';
import { CloudflareOnboardingPanel } from '../features/machine/CloudflareOnboardingPanel';
import { NetworkProxyPanel } from '../features/machine/NetworkProxyPanel';
import { DesktopHostPanel } from '../features/machine/DesktopHostPanel';
import { ComponentsPanel } from '../features/machine/ComponentsPanel';
import { ExecutionsPanel } from '../features/executions/ExecutionsPanel';
import { ActivityPanel } from '../features/activity/ActivityPanel';
import { PlanPanel } from '../features/plan/PlanPanel';
import { LearningsPanel } from '../features/learnings/LearningsPanel';
import { CapabilitiesPanel } from '../features/capabilities/CapabilitiesPanel';
import { ExecutionEnvironmentPanel, ExecutionEnvironmentSummary } from '../features/execution/ExecutionEnvironmentPanel';
import { SetupWizard } from '../features/onboarding/SetupWizard';
import { readUiDirection, setUiDirection, type UiDirection } from '../app/direction';
import { desktopAvailable, pickRepositoryRoot } from '../app/desktop';
import { resolveManageSurface } from '../app/manageSurface';
import { writeRepositoryRoot, type OwnerActiveSession } from '../api/projects';
import { readUiTheme, setUiTheme, type UiTheme } from '../app/theme';
import type { ExecutionTargetConfig } from '../api/execution';
import type { ConnectionState } from '../api/connection';
import { MCP_REVISION, RELEASE_VERSION } from '../types/contract';
import type { AppStore } from '../app/store';

const REPOSITORY_TABS = [
  { id: 'overview', label: 'Overview' },
  { id: 'plan', label: 'Plan' },
  { id: 'activity', label: 'Activity' },
  { id: 'executions', label: 'Runs' },
  { id: 'repository-settings', label: 'Settings' },
];

const CONNECTION_LABELS: Record<ConnectionState, string> = {
  online: 'Online',
  connecting: 'Connecting',
  reconnecting: 'Reconnecting',
  degraded: 'Degraded',
  local_only: 'Local controls only',
  offline: 'Offline',
  needs_attention: 'Needs attention',
  not_configured: 'Not configured',
};

function connectionTone(state: ConnectionState): 'neutral' | 'ok' | 'warn' {
  if (state === 'online') return 'ok';
  if (state === 'local_only') return 'warn';
  if (state === 'connecting' || state === 'reconnecting' || state === 'not_configured') return 'neutral';
  return 'warn';
}

function nativeTargetLabel(platform: string | undefined): string {
  if (platform === 'windows') return 'Windows';
  if (platform === 'linux') return 'Linux';
  if (platform === 'macos') return 'macOS';
  return 'Native host';
}

function targetLabel(target: ExecutionTargetConfig | undefined, platform?: string): string {
  if (!target) return 'Not loaded';
  return target.kind === 'native' ? nativeTargetLabel(platform) : `WSL 2 · ${target.distribution}`;
}

function activeClientLabel(session: OwnerActiveSession): string | null {
  if (session.client === null || typeof session.client !== 'object' || Array.isArray(session.client)) return null;
  const context = session.client as Record<string, unknown>;
  const info = context.client;
  const client =
    info !== null && typeof info === 'object' && !Array.isArray(info)
      ? (info as Record<string, unknown>)
      : null;
  const name = typeof client?.name === 'string' ? client.name : null;
  const protocol = typeof context.protocol_version === 'string' ? context.protocol_version : null;
  if (name && protocol) return `${name} · MCP ${protocol}`;
  if (name) return name;
  return typeof context.host_session_hash === 'string' ? 'Known host session' : null;
}

function activeTaskLabel(session: OwnerActiveSession): string | null {
  const task = session.current_task;
  if (!task) return null;
  const name = task.name;
  return typeof name === 'string' && name.trim() ? name : null;
}

function activeStateLabel(session: OwnerActiveSession): string {
  if (session.running) return 'Working now';
  if (session.deferred) return 'Background work';
  return 'Ready';
}

function PageHeader(props: {
  title: string;
  description?: JSX.Element;
  actions?: JSX.Element;
}): JSX.Element {
  return (
    <header class="rr-page-header">
      <div class="rr-page-header__copy">
        <h1>{props.title}</h1>
        <Show when={props.description}>
          <p>{props.description}</p>
        </Show>
      </div>
      <Show when={props.actions}>
        <div class="rr-page-header__actions">{props.actions}</div>
      </Show>
    </header>
  );
}

function HomeView(props: { store: AppStore }): JSX.Element {
  const state = props.store.state;
  const connection = () => state.connectionHealth;
  const execution = () => state.executionEnvironment;
  const projectCount = () => state.projects?.reduce((count, project) => count + project.working_dirs.length, 0) ?? 0;
  const pendingSelectedComponents = () =>
    state.components?.components.filter(component => component.selected && !component.installed_version).length ?? 0;

  return (
    <div class="rr-page rr-page--home">
      <PageHeader
        title="Home"
        description={<>See what is working now, where it is working, and move between repositories without opening a runtime first.</>}
        actions={<><Button onClick={() => props.store.navigate('repositories')}>Repositories</Button><Button onClick={() => props.store.navigate('usage')}>Usage & limits</Button></>}
      />

      <section class="rr-active-work" aria-labelledby="active-work-title">
        <div class="rr-section-heading">
          <div>
            <h2 id="active-work-title">Active work</h2>
            <p>Live semantic sessions on this Developer machine. Repository inspection never starts execution.</p>
          </div>
          <Badge tone={state.activeSessions.some(session => session.running || session.deferred) ? 'ok' : 'neutral'}>
            {state.activeSessions.length} active
          </Badge>
        </div>
        <Show
          when={state.activeSessions.length > 0}
          fallback={
            <div class="rr-active-work__empty">
              <strong>No active work sessions</strong>
              <p>Choose a repository to inspect its plan, activity, runs, and settings. A work session starts only when an execution action needs one.</p>
            </div>
          }
        >
          <div class="rr-active-work__list" role="list">
            <For each={state.activeSessions}>
              {session => {
                const repository = () =>
                  state.projects?.find(project => project.name === session.project)?.working_dirs[0]
                  ?? session.repository;
                const task = () => activeTaskLabel(session);
                const client = () => activeClientLabel(session);
                return (
                  <article class="rr-active-work__item" role="listitem" data-state={session.state}>
                    <div class="rr-active-work__heading">
                      <div>
                        <span class="rr-active-work__project">{session.project}</span>
                        <h3>{session.title}</h3>
                      </div>
                      <span class="rr-active-work__state" data-state={session.state}>{activeStateLabel(session)}</span>
                    </div>
                    <div class="rr-active-work__meta">
                      <span><b>Runs on</b> {session.execution_label}</span>
                      <Show when={client()}>{value => <span><b>Client</b> {value()}</span>}</Show>
                      <span><b>Last activity</b> {new Date(session.last_activity).toLocaleString()}</span>
                    </div>
                    <Show when={task() || session.next_action}>
                      <div class="rr-active-work__task">
                        <Show when={task()}>{value => <p><span>Current task</span><strong>{value()}</strong></p>}</Show>
                        <Show when={session.next_action}><p><span>Next action</span><strong>{session.next_action}</strong></p></Show>
                      </div>
                    </Show>
                    <div class="rr-active-work__actions">
                      <Button onClick={() => props.store.navigate('activity', repository(), true, { session: session.session_id })}>View activity</Button>
                      <Button onClick={() => props.store.navigate('overview', repository())}>Open repository</Button>
                    </div>
                  </article>
                );
              }}
            </For>
          </div>
        </Show>
      </section>

      <Show when={state.components?.supported && pendingSelectedComponents() > 0}>
        <section class="rr-context-callout rr-context-callout--strong" aria-label="Recommended Developer components">
          <div>
            <strong>Developer core is ready</strong>
            <p>
              {pendingSelectedComponents()} selected component(s) are available. Review the recommended
              selection first, deselect anything you do not want, then install the remaining components.
            </p>
          </div>
          <div class="rr-item__actions">
            <Button onClick={() => props.store.navigate('settings')}>Review components</Button>
            <Button
              variant="primary"
              disabled={state.componentsConnection === 'mutating'}
              onClick={() => void props.store.changeComponent('install-selected')}
            >
              Install selected
            </Button>
          </div>
        </section>
      </Show>

      <section class="rr-home-flow" aria-label="Developer status">
        <div class="rr-home-row">
          <div class="rr-home-row__icon" aria-hidden="true"><Icon name="connection" /></div>
          <div class="rr-home-row__body">
            <span class="rr-home-row__label">Connection</span>
            <strong>{connection()?.summary ?? (state.connectionHealthConnection === 'loading' ? 'Checking connection…' : 'Connection not checked')}</strong>
            <p>{connection()?.remote_configured ? 'Remote access is configured for this machine.' : 'Local controls are available for setup and recovery, but public model connectivity is not ready.'}</p>
          </div>
          <div class="rr-home-row__action">
            <Show when={connection()}>
              {current => <Badge tone={connectionTone(current().state)}>{CONNECTION_LABELS[current().state]}</Badge>}
            </Show>
            <Button onClick={() => props.store.navigate('connection')}>View connection</Button>
          </div>
        </div>

        <div class="rr-home-row">
          <div class="rr-home-row__icon" aria-hidden="true"><Icon name="settings" /></div>
          <div class="rr-home-row__body">
            <span class="rr-home-row__label">Execution environment</span>
            <strong>{targetLabel(execution()?.machine_default, execution()?.platform)}</strong>
            <p>New repository runtimes use this default unless that repository has its own setting.</p>
          </div>
          <div class="rr-home-row__action">
            <Show when={execution()?.capabilities.native === false}>
              <Badge tone="neutral">Native execution unavailable</Badge>
            </Show>
            <Button onClick={() => props.store.navigate('settings')}>Runtime settings</Button>
          </div>
        </div>

        <div class="rr-home-row">
          <div class="rr-home-row__icon" aria-hidden="true"><Icon name="repositories" /></div>
          <div class="rr-home-row__body">
            <span class="rr-home-row__label">Repositories</span>
            <strong>{state.projects === null ? 'Loading repositories…' : `${projectCount()} registered`}</strong>
            <p>
              <Show
                when={props.store.workspaceProject()}
                fallback={<>Choose a repository to inspect its plan, activity, runs, and settings.</>}
              >
                {selected => <>Current repository: <bdi class="rr-machine-inline" dir="ltr">{selected().name}</bdi>.</>}
              </Show>
            </p>
          </div>
          <div class="rr-home-row__action">
            <Button onClick={() => props.store.navigate('repositories')}>Browse repositories</Button>
          </div>
        </div>
      </section>

      <Show when={desktopAvailable() && connection() && !connection()?.remote_configured}>
        <section class="rr-context-callout rr-context-callout--strong" aria-label="Public model connectivity setup">
          <div>
            <strong>Public model connectivity needs setup</strong>
            <p>Local controls support setup and recovery. Model work requires the public Edge/Worker, Tunnel, Runner and MCP path.</p>
          </div>
          <Button variant="primary" onClick={() => props.store.navigate('connection')}>Set up remote access</Button>
        </section>
      </Show>

      <Show when={state.projects?.length === 0}>
        <section class="rr-empty-state" aria-labelledby="home-empty-title">
          <div class="rr-empty-state__icon" aria-hidden="true"><Icon name="repositories" size={24} /></div>
          <div>
            <h2 id="home-empty-title">Add your first repository</h2>
            <p>Register a workspace with this Developer machine. Registration does not open a runtime or start work.</p>
          </div>
          <Button variant="primary" onClick={() => props.store.navigate('repositories')}>Register repository</Button>
        </section>
      </Show>
    </div>
  );
}

function RepositoriesView(props: { store: AppStore }): JSX.Element {
  const state = props.store.state;
  let workspaceSection: HTMLDivElement | undefined;
  const [query, setQuery] = createSignal('');
  const paths = createMemo(() => (state.projects ?? []).flatMap(project => project.working_dirs.map(path => ({ project, path }))));
  const filteredPaths = createMemo(() => {
    const needle = query().trim().toLowerCase();
    if (!needle) return paths();
    return paths().filter(({ project, path }) =>
      `${project.name} ${path}`.toLowerCase().includes(needle),
    );
  });

  return (
    <div class="rr-page">
      <PageHeader
        title="Repositories"
        description={<>Registered workspaces on this machine. Opening a page never implies that an agent is executing work.</>}
        actions={
          <>
            <Button variant="primary" onClick={() => {
              workspaceSection?.scrollIntoView({ block: 'start' });
              workspaceSection?.focus();
            }}>Add workspace</Button>
            <Button disabled={state.busy} onClick={() => void props.store.refreshProjects()}>Refresh</Button>
          </>
        }
      />

      <Show when={paths().length > 0}>
        <label class="rr-repository-search">
          <span>Find repository</span>
          <input
            type="search"
            value={query()}
            placeholder="Search by name or path"
            onInput={event => setQuery(event.currentTarget.value)}
          />
        </label>
      </Show>

      <Show
        when={state.projects !== null}
        fallback={<div class="rr-loading-state" role="status"><span /><span /><span /></div>}
      >
        <Show
          when={filteredPaths().length > 0}
          fallback={
            <section class="rr-empty-state">
              <div class="rr-empty-state__icon" aria-hidden="true"><Icon name="repositories" size={24} /></div>
              <div>
                <h2>{paths().length > 0 ? 'No matching repositories' : 'No repositories yet'}</h2>
                <p>{paths().length > 0 ? 'Try a different name or path.' : 'Add a workspace below: browse a local Git repository or clone from GitHub.'}</p>
              </div>
            </section>
          }
        >
          <div class="rr-repository-list" role="list">
            <For each={filteredPaths()}>
              {({ project, path }) => (
                <article class="rr-repository-row" role="listitem">
                  <div class="rr-repository-row__main">
                    <div class="rr-repository-row__title">
                      <strong>{project.name}</strong>
                      <Badge tone={project.visible ? 'ok' : 'neutral'}>{project.visible ? 'Model visible' : 'Owner only'}</Badge>
                    </div>
                    <bdi class="rr-repository-row__path rr-machine" dir="ltr">{path}</bdi>
                  </div>
                  <div class="rr-repository-row__actions">
                    <Button variant="primary" disabled={state.busy} onClick={() => props.store.navigate('overview', path)}>
                      Select
                    </Button>
                    <details class="rr-row-menu">
                      <summary aria-label={`More actions for ${project.name}`}>More</summary>
                      <div class="rr-row-menu__items">
                        <button
                          type="button"
                          disabled={state.busy}
                          onClick={() => void props.store.setProjectVisibility(project.name, !project.visible)}
                        >
                          {project.visible ? 'Hide from model' : 'Show to model'}
                        </button>
                        <button type="button" onClick={() => void navigator.clipboard.writeText(path)}>Copy path</button>
                        <button
                          type="button"
                          disabled={state.busy}
                          onClick={() => {
                            if (window.confirm(`Remove ${project.name} from Developer? Repository files will not be deleted.`)) {
                              void props.store.deleteProject(project.name);
                            }
                          }}
                        >
                          Remove registration
                        </button>
                      </div>
                    </details>
                  </div>
                </article>
              )}
            </For>
          </div>
        </Show>
      </Show>

      <div ref={workspaceSection} tabIndex={-1} aria-label="Add workspace" style={{ 'scroll-margin-block-start': 'var(--rr-topbar-height)' }}>
        <WorkspacePanel store={props.store} />
      </div>
    </div>
  );
}

function ConnectionView(props: { store: AppStore }): JSX.Element {
  return (
    <div class="rr-page">
      <PageHeader
        title="Connection"
        description={<>Choose the outbound network path first, then verify Cloudflare and public MCP reachability. Runtime execution remains a separate concern.</>}
        actions={<Button onClick={() => void props.store.loadConnectionHealth()}>Refresh status</Button>}
      />
      <Show
        when={desktopAvailable()}
        fallback={
          <section class="rr-context-callout">
            <div>
              <strong>Proxy changes require Developer Desktop</strong>
              <p>Network and proxy settings are intentionally local-only so a remote session cannot disconnect the machine it is managing.</p>
            </div>
          </section>
        }
      >
        <NetworkProxyPanel store={props.store} />
      </Show>
      <ConnectionHealthPanel store={props.store} detail />
      <Show when={desktopAvailable()}>
        <CloudflareOnboardingPanel store={props.store} />
      </Show>
    </div>
  );
}

function SettingsView(props: { store: AppStore }): JSX.Element {
  const state = props.store.state;
  const [query, setQuery] = createSignal('');
  const [direction, setDirection] = createSignal<UiDirection>(readUiDirection());
  const [theme, setTheme] = createSignal<UiTheme>(readUiTheme());
  const [repositoryRootDraft, setRepositoryRootDraft] = createSignal(state.repositoryRoot ?? '');
  const [repositoryRootBusy, setRepositoryRootBusy] = createSignal(false);
  const [repositoryRootError, setRepositoryRootError] = createSignal<string | null>(null);
  const [repositoryRootNotice, setRepositoryRootNotice] = createSignal<string | null>(null);
  createEffect(() => setRepositoryRootDraft(state.repositoryRoot ?? ''));
  const normalized = () => query().trim().toLowerCase();
  const matches = (...terms: string[]): boolean => {
    const value = normalized();
    return value === '' || terms.some(term => term.toLowerCase().includes(value));
  };
  const hasMatch = () =>
    matches('runtime execution environment native linux windows powershell wsl distribution') ||
    matches('components workloads install update browser git gitnexus lsp pyright shrimp octofs terminal node') ||
    matches('repository storage root native linux windows github clone wsl performance') ||
    matches('remote access cloudflare account token domain zone tunnel setup onboarding') ||
    matches('network proxy system direct manual connection') ||
    matches('appearance theme dark light system language direction ltr rtl') ||
    matches('usage limits quotas ai tokens requests consumption') ||
    matches('integrations credentials github workers ai retrieval') ||
    matches('runner browser machine advanced');

  const chooseDirection = (next: UiDirection): void => {
    setDirection(next);
    setUiDirection(next);
  };

  const chooseTheme = (next: UiTheme): void => {
    setTheme(next);
    setUiTheme(next);
  };

  const browseRepositoryRoot = async (): Promise<void> => {
    if (repositoryRootBusy()) return;
    setRepositoryRootError(null);
    try {
      const selection = await pickRepositoryRoot();
      if (selection) setRepositoryRootDraft(selection.path);
    } catch (cause) {
      setRepositoryRootError(cause instanceof Error ? cause.message : 'Repository root picker unavailable.');
    }
  };

  const saveRepositoryRoot = async (): Promise<void> => {
    const runner = state.selectedRunner;
    const root = repositoryRootDraft().trim();
    if (!runner || !root || repositoryRootBusy()) return;
    setRepositoryRootBusy(true);
    setRepositoryRootError(null);
    setRepositoryRootNotice(null);
    try {
      const saved = await writeRepositoryRoot(runner, root);
      setRepositoryRootDraft(saved);
      await props.store.listProjects();
      setRepositoryRootNotice('Canonical host repository root updated. Existing repositories were not moved.');
    } catch (cause) {
      setRepositoryRootError(cause instanceof Error ? cause.message : 'Repository root change failed.');
    } finally {
      setRepositoryRootBusy(false);
    }
  };

  return (
    <div class="rr-page rr-page--settings">
      <PageHeader
        title="Settings"
        description={<>Machine defaults and owner preferences. Repository-specific settings stay with that repository.</>}
      />

      <label class="rr-settings-search">
        <Icon name="search" size={18} />
        <span class="rr-sr-only">Search settings</span>
        <input
          type="search"
          placeholder="Search settings"
          autocomplete="off"
          value={query()}
          onInput={event => setQuery(event.currentTarget.value)}
        />
        <Show when={query()}>
          <button type="button" onClick={() => setQuery('')}>Clear</button>
        </Show>
      </label>

      <div class="rr-settings-list">
        <Show when={matches('runtime execution environment native linux windows powershell wsl distribution')}>
          <details class="rr-settings-group rr-settings-disclosure" open={Boolean(normalized())} aria-labelledby="settings-runtime-title">
            <summary class="rr-settings-group__intro">
              <h2 id="settings-runtime-title">Runtime</h2>
              <p>Choose where new repository runtimes execute. Existing leases and jobs keep their captured environment.</p>
            </summary>
            <ExecutionEnvironmentPanel store={props.store} />
          </details>
        </Show>

        <Show when={matches('components workloads install update browser git gitnexus lsp pyright shrimp octofs terminal node')}>
          <details class="rr-settings-group rr-settings-disclosure" open={Boolean(normalized())} aria-labelledby="settings-components-title">
            <summary class="rr-settings-group__intro">
              <h2 id="settings-components-title">Components</h2>
              <p>
                Manage required file, terminal, browser and intelligence tools. Optional workloads can be selected separately.
              </p>
            </summary>
            <ComponentsPanel store={props.store} />
          </details>
        </Show>

        <Show when={matches('repository storage root native linux windows github clone wsl performance')}>
          <details class="rr-settings-group rr-settings-disclosure" open={Boolean(normalized())} aria-labelledby="settings-repository-storage-title">
            <summary class="rr-settings-group__intro">
              <h2 id="settings-repository-storage-title">Repository storage</h2>
              <p>Choose the canonical host folder used for newly cloned repositories. Existing registrations are never moved automatically.</p>
            </summary>
            <div class="rr-settings-card rr-stack">
              <label class="rr-field">
                <span class="rr-field__label">Canonical host repository root</span>
                <input
                  class="rr-input"
                  dir="ltr"
                  spellcheck={false}
                  value={repositoryRootDraft()}
                  placeholder={state.executionEnvironment?.platform === 'linux' ? '/home/user/DeveloperRepositories' : 'D:\\DeveloperRepositories'}
                  disabled={repositoryRootBusy()}
                  onInput={event => setRepositoryRootDraft(event.currentTarget.value)}
                />
              </label>
              <div class="rr-item__actions">
                <Show when={desktopAvailable()}>
                  <Button disabled={repositoryRootBusy()} onClick={() => void browseRepositoryRoot()}>
                    Browse…
                  </Button>
                </Show>
                <Button
                  variant="primary"
                  disabled={
                    repositoryRootBusy()
                    || !state.selectedRunner
                    || repositoryRootDraft().trim() === ''
                    || repositoryRootDraft().trim() === (state.repositoryRoot ?? '')
                  }
                  onClick={() => void saveRepositoryRoot()}
                >
                  Save root
                </Button>
              </div>
              <p class="rr-item__detail">
                Repositories stay on the selected host filesystem and are never mirrored automatically.
                {state.executionEnvironment?.platform === 'windows'
                  ? <> WSL execution translates the same Windows files to <code>/mnt/&lt;drive&gt;/...</code>; cross-filesystem I/O can be slower, but Developer never overrides the selected storage root.</>
                  : <> Native execution uses the same host path directly.</>}
              </p>
              <Show when={repositoryRootNotice()}>
                {(message) => <p class="rr-item__detail" role="status">{message()}</p>}
              </Show>
              <Show when={repositoryRootError()}>
                {(message) => <p class="rr-empty" role="alert">{message()}</p>}
              </Show>
            </div>
          </details>
        </Show>

        <Show when={matches('remote access cloudflare account token domain zone tunnel setup onboarding')}>
          <details class="rr-settings-group rr-settings-disclosure" open={Boolean(normalized())} aria-labelledby="settings-remote-title">
            <summary class="rr-settings-group__intro">
              <h2 id="settings-remote-title">Remote access</h2>
              <p>Manage the required public model connection or move this Runner to another Cloudflare account or domain.</p>
            </summary>
            <CloudflareOnboardingPanel store={props.store} />
          </details>
        </Show>

        <Show when={matches('network proxy system direct manual connection')}>
          <details class="rr-settings-group rr-settings-disclosure" open={Boolean(normalized())} aria-labelledby="settings-network-title">
            <summary class="rr-settings-group__intro">
              <h2 id="settings-network-title">Network</h2>
              <p>Application HTTP routing only. Tunnel and WSL networking remain separate.</p>
            </summary>
            <NetworkProxyPanel store={props.store} />
          </details>
        </Show>

        <Show when={matches('appearance theme dark light system language direction ltr rtl')}>
          <section class="rr-settings-group" aria-labelledby="settings-appearance-title">
            <div class="rr-settings-group__intro">
              <h2 id="settings-appearance-title">Appearance & language</h2>
              <p>Surface preferences for this owner interface.</p>
            </div>
            <div class="rr-settings-card">
              <div class="rr-settings-row">
                <label for="ui-theme">
                  <strong>Theme</strong>
                  <span>Use the Windows/system appearance automatically, or keep this owner surface light or dark.</span>
                </label>
                <select
                  id="ui-theme"
                  class="rr-select rr-settings-control"
                  value={theme()}
                  onChange={event => chooseTheme(event.currentTarget.value as UiTheme)}
                >
                  <option value="system">System</option>
                  <option value="light">Light</option>
                  <option value="dark">Dark</option>
                </select>
              </div>
              <div class="rr-settings-row">
                <label for="ui-direction">
                  <strong>Reading direction</strong>
                  <span>Machine text such as paths and IDs stays left-to-right.</span>
                </label>
                <select
                  id="ui-direction"
                  class="rr-select rr-settings-control"
                  value={direction()}
                  onChange={event => chooseDirection(event.currentTarget.value as UiDirection)}
                >
                  <option value="ltr">Left to right</option>
                  <option value="rtl">Right to left</option>
                </select>
              </div>
            </div>
          </section>
        </Show>

        <Show when={matches('usage limits quotas ai tokens requests consumption')}>
          <section class="rr-settings-group" aria-labelledby="settings-usage-title">
            <div class="rr-settings-group__intro">
              <h2 id="settings-usage-title">Usage & limits</h2>
              <p>AI request and prompt-token usage, provider quota windows and credential status.</p>
            </div>
            <Button onClick={() => props.store.navigate('usage')}>Open usage & limits</Button>
          </section>
        </Show>

        <Show when={matches('integrations credentials github workers ai retrieval')}>
          <section class="rr-settings-group" aria-labelledby="settings-integrations-title">
            <div class="rr-settings-group__intro">
              <h2 id="settings-integrations-title">Integrations</h2>
              <p>Credentials and optional services used by Developer.</p>
            </div>
            <details
              class="rr-settings-expander"
              open={normalized() !== ''}
            >
              <summary>
                <span><strong>Credentials & services</strong><small>GitHub, Cloudflare and Workers AI</small></span>
                <Icon name="arrow" size={16} class="rr-settings-expander__chevron" />
              </summary>
              <div class="rr-settings-expander__body">
                <GitHubTokenPanel store={props.store} />

              </div>
            </details>
          </section>
        </Show>

        <Show when={matches('runner browser machine advanced')}>
          <section class="rr-settings-group" aria-labelledby="settings-advanced-title">
            <div class="rr-settings-group__intro">
              <h2 id="settings-advanced-title">Advanced</h2>
              <p>Machine registration and selection.</p>
            </div>
            <details class="rr-settings-expander" open={normalized() !== ''}>
              <summary>
                <span><strong>Runner registration</strong><small>Advanced owner controls</small></span>
                <Icon name="arrow" size={16} class="rr-settings-expander__chevron" />
              </summary>
              <div class="rr-settings-expander__body"><RunnerPanel store={props.store} /></div>
            </details>
          </section>
        </Show>

        <Show when={!hasMatch()}>
          <section class="rr-empty-state rr-empty-state--compact" role="status">
            <div>
              <h2>No matching settings</h2>
              <p>Try a broader term such as runtime, network, appearance, or integrations.</p>
            </div>
          </section>
        </Show>
      </div>
    </div>
  );
}

function HelpView(props: { store: AppStore }): JSX.Element {
  const state = props.store.state;
  return (
    <div class="rr-page">
      <PageHeader
        title="Help & diagnostics"
        description={<>Recovery paths first, technical evidence second.</>}
      />

      <section class="rr-help-links" aria-label="Common recovery">
        <button type="button" onClick={() => props.store.navigate('connection')}>
          <Icon name="connection" />
          <span><strong>Connection health</strong><small>Check remote access and MCP reachability</small></span>
          <Icon name="arrow" size={18} />
        </button>
        <button type="button" onClick={() => props.store.navigate('settings')}>
          <Icon name="settings" />
          <span><strong>Runtime & network settings</strong><small>Review execution environment and proxy configuration</small></span>
          <Icon name="arrow" size={18} />
        </button>
      </section>

      <Show when={desktopAvailable()}>
        <section class="rr-help-section">
          <DesktopHostPanel />
        </section>
      </Show>

      <section class="rr-help-section" aria-labelledby="help-usage-title">
        <div class="rr-help-section__heading">
          <h2 id="help-usage-title">Usage & limits</h2>
          <p>Observed provider usage and configured capacity.</p>
        </div>
        <Button onClick={() => props.store.navigate('usage')}>Open usage & limits</Button>
      </section>

      <details class="rr-disclosure rr-disclosure--technical">
        <summary>Technical diagnostics and logs</summary>
        <div class="rr-disclosure__body rr-stack">
          <ConnectionHealthPanel store={props.store} detail />
          <DeploymentPanel store={props.store} />
        </div>
      </details>

      <details class="rr-disclosure rr-disclosure--technical">
        <summary>About Developer</summary>
        <div class="rr-disclosure__body">
          <dl class="rr-about-list">
            <div><dt>Version</dt><dd class="rr-machine">{RELEASE_VERSION}</dd></div>
            <div><dt>MCP revision</dt><dd class="rr-machine">{MCP_REVISION}</dd></div>
            <div><dt>Machine</dt><dd class="rr-machine">{state.selectedRunner ?? 'Not selected'}</dd></div>
          </dl>
        </div>
      </details>
    </div>
  );
}

function RepositoryView(props: { store: AppStore }): JSX.Element {
  const state = props.store.state;
  const project = () => props.store.workspaceProject();
  const currentLease = () => props.store.workspaceLease();

  return (
    <div class="rr-page rr-page--repository">
      <div class="rr-breadcrumb" aria-label="Breadcrumb">
        <button type="button" onClick={() => props.store.navigate('repositories')}>Repositories</button>
        <span aria-hidden="true">/</span>
        <span>{project()?.name ?? 'Unavailable'}</span>
      </div>

      <Show
        when={project()}
        fallback={
          <section class="rr-empty-state" role="alert">
            <div>
              <h1>Repository unavailable</h1>
              <p>This workspace is no longer registered on the selected Developer machine.</p>
            </div>
            <Button disabled={state.busy} onClick={() => void props.store.refreshProjects()}>Refresh registrations</Button>
          </section>
        }
      >
        {currentProject => (
          <>
            <PageHeader
              title={currentProject().name}
              description={<bdi class="rr-machine rr-page-header__path" dir="ltr">{state.workspacePath}</bdi>}
              actions={
                <Show when={currentLease()}>
                  <Button disabled={state.busy} onClick={() => void props.store.closeRepository()}>End work session</Button>
                </Show>
              }
            />

            <Tabs tabs={REPOSITORY_TABS} active={state.view} onSelect={view => props.store.navigate(view)} />

            <div role="tabpanel" id={`rr-panel-${state.view}`} aria-labelledby={`rr-tab-${state.view}`} tabindex="0" class="rr-repository-content">
              <Switch>
                <Match when={state.view === 'overview'}>
                  <div class="rr-repository-overview">
                    <section class="rr-repository-summary">
                      <div>
                        <span class="rr-home-row__label">Work session</span>
                        <strong>{currentLease() ? 'Ready for repository-scoped execution' : 'Inspection only · no session started'}</strong>
                        <p>{currentLease() ? 'This tab has an execution session for this repository.' : 'Overview, Activity, Plan, Runs, and Settings remain available without starting execution.'}</p>
                      </div>
                      <div class="rr-repository-summary__actions">
                        <Button onClick={() => props.store.navigate('plan')}>Open plan</Button>
                        <Button onClick={() => props.store.navigate('activity')}>View activity</Button>
                      </div>
                    </section>
                    <ExecutionEnvironmentSummary store={props.store} project={currentProject().name} />
                  </div>
                </Match>
                <Match when={state.view === 'plan'}><PlanPanel store={props.store} /></Match>
                <Match when={state.view === 'activity'}><ActivityPanel store={props.store} /></Match>
                <Match when={state.view === 'executions'}>
                  <Show
                    when={currentLease()}
                    fallback={
                      <section class="rr-empty-state rr-empty-state--compact">
                        <div>
                          <h2>No live work session</h2>
                          <p>Opening Runs did not start execution. Start a work session only when you want repository-scoped tools or commands.</p>
                        </div>
                        <Button disabled={state.busy} onClick={() => void props.store.openRepository(state.workspacePath!, 'executions')}>Start work session</Button>
                      </section>
                    }
                  >
                    <ExecutionsPanel store={props.store} />
                  </Show>
                </Match>
                <Match when={state.view === 'repository-settings'}>
                  <div class="rr-repository-settings">
                    <div class="rr-settings-group__intro">
                      <h2>Repository settings</h2>
                      <p>Overrides apply to newly opened runtimes for this repository.</p>
                    </div>
                    <ExecutionEnvironmentPanel store={props.store} project={currentProject().name} />
                  </div>
                </Match>
              </Switch>
            </div>
          </>
        )}
      </Show>
    </div>
  );
}

export function ManagePage(props: { store: AppStore }): JSX.Element {
  const state = props.store.state;
  const surface = createMemo(() => resolveManageSurface({
    desktop: desktopAvailable(),
    runnersLoaded: state.runnersLoaded,
    selectedRunner: state.selectedRunner,
    onboarding: state.onboarding,
    onboardingError: state.onboardingError,
    connectionHealth: state.connectionHealth,
    connectionHealthError: state.connectionHealthError,
  }));

  const retrySetup = (): void => {
    if (state.selectedRunner) {
      void props.store.loadOnboarding();
      return;
    }
    void props.store.loadRunners();
  };

  return (
    <Switch>
      <Match when={surface() === 'setup-loading'}>
        <div class="rr-page">
          <PageHeader title="Developer setup" description={<>Preparing the local Developer machine and resumable setup state.</>} />
          <section class="rr-empty-state">
            <div>
              <h2>Starting Developer…</h2>
              <p>The local shell is ready. Developer is connecting setup services before normal workspace navigation is available.</p>
            </div>
          </section>
        </div>
      </Match>

      <Match when={surface() === 'setup-recovery'}>
        <div class="rr-page">
          <PageHeader title="Developer setup" description={<>Setup is still active. Local service recovery does not verify the required public model connection.</>} />
          <section class="rr-empty-state">
            <div>
              <h2>Setup needs the local Developer service</h2>
              <p role="alert">{state.onboardingError ?? state.error ?? 'The local Developer service is not ready yet.'}</p>
            </div>
            <Button
              disabled={state.onboardingConnection === 'loading' || state.busy}
              onClick={retrySetup}
            >
              {state.onboardingConnection === 'loading' || state.busy ? 'Retrying…' : 'Retry setup'}
            </Button>
          </section>
        </div>
      </Match>

      <Match when={surface() === 'runner-loading'}>
        <div class="rr-page">
          <PageHeader title="Developer" description={<>Choose a Developer machine to continue.</>} />
          <section class="rr-empty-state">
            <div>
              <h2>Finding Developer machines…</h2>
              <p>This should only take a moment.</p>
            </div>
          </section>
        </div>
      </Match>

      <Match when={surface() === 'runner-unavailable'}>
        <div class="rr-page">
          <PageHeader title="Developer" description={<>Choose a Developer machine to continue.</>} />
          <section class="rr-empty-state">
            <div>
              <h2>No machine available</h2>
              <p>Check the local Developer service or remote connection, then try again.</p>
            </div>
            <Button onClick={() => void props.store.loadRunners()}>Try again</Button>
          </section>
        </div>
      </Match>

      <Match when={surface() === 'setup-wizard'}>
        <SetupWizard store={props.store} />
      </Match>

      <Match when={surface() === 'product'}>
        <Switch>
          <Match when={state.view === 'home'}><HomeView store={props.store} /></Match>
          <Match when={state.view === 'repositories'}><RepositoriesView store={props.store} /></Match>
          <Match when={state.view === 'capabilities'}>
            <div class="rr-page">
              <PageHeader title="Capabilities" description={<>Skills and MCP servers available to Developer and its registered repositories.</>} />
              <CapabilitiesPanel store={props.store} />
            </div>
          </Match>
          <Match when={state.view === 'learnings'}>
            <div class="rr-page">
              <PageHeader title="Learnings" description={<>Verified reusable engineering knowledge, separated by global and project scope.</>} />
              <LearningsPanel store={props.store} />
            </div>
          </Match>
          <Match when={state.view === 'connection'}><ConnectionView store={props.store} /></Match>
          <Match when={state.view === 'settings'}><SettingsView store={props.store} /></Match>
          <Match when={state.view === 'usage'}>
            <div class="rr-page rr-page--usage">
              <PageHeader title="Usage & limits" description={<>AI consumption and provider quotas for the selected machine. Authentication credentials are separate from AI usage tokens.</>} />
              <UsagePanel store={props.store} />
            </div>
          </Match>
          <Match when={state.view === 'help' || state.view === 'deployment'}><HelpView store={props.store} /></Match>
          <Match when={state.workspacePath}><RepositoryView store={props.store} /></Match>
        </Switch>
      </Match>
    </Switch>
  );
}
