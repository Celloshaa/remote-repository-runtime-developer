import { For, Match, Show, Switch, createMemo, createSignal } from 'solid-js';
import type { JSX } from 'solid-js';
import { Tabs } from '../design/composites/Tabs';
import { Badge } from '../design/primitives/Badge';
import { Button } from '../design/primitives/Button';
import { Icon } from '../design/primitives/Icon';
import { WorkspacePanel } from '../features/workspace/WorkspacePanel';
import { RepositoryManagementPanel } from '../features/repository/RepositoryManagementPanel';
import { CredentialCenterPanel } from '../features/machine/CredentialCenterPanel';
import { UsagePanel } from '../features/machine/UsagePanel';
import { DeploymentPanel } from '../features/machine/DeploymentPanel';
import { ConnectionHealthPanel } from '../features/machine/ConnectionHealthPanel';
import { NetworkProxyPanel } from '../features/machine/NetworkProxyPanel';
import { DesktopHostPanel } from '../features/machine/DesktopHostPanel';
import { RunnerPanel } from '../features/machine/RunnerPanel';
import { ExecutionsPanel } from '../features/executions/ExecutionsPanel';
import { ConsolePanel } from '../features/activity/ConsolePanel';
import { PushNotificationControl } from '../features/activity/PushNotificationControl';
import { RepositoryObservation } from '../features/activity/RepositoryObservation';
import { PreviewPanel } from '../features/activity/PreviewPanel';
import { BrowserPanel } from '../features/activity/BrowserPanel';
import { HandoffPanel } from '../features/activity/HandoffPanel';
import { PlanPanel } from '../features/plan/PlanPanel';
import { RunnerMemoryPanel } from '../features/memory/RunnerMemoryPanel';
import { CapabilitiesPanel } from '../features/capabilities/CapabilitiesPanel';
import { ExecutionEnvironmentPanel, ExecutionEnvironmentSummary } from '../features/execution/ExecutionEnvironmentPanel';
import { SetupWizard } from '../features/onboarding/SetupWizard';
import { readUiDirection, setUiDirection, type UiDirection } from '../app/direction';
import { desktopAvailable, pickRepositoryRoot } from '../app/desktop';
import { resolveManageSurface } from '../app/manageSurface';
import { writeRepositoryRoot } from '../api/projects';
import { readUiTheme, setUiTheme, type UiTheme } from '../app/theme';
import { MCP_REVISION, RELEASE_VERSION } from '../types/contract';
import type { AppStore } from '../app/store';

const REPOSITORY_TABS = [
  { id: 'overview', label: 'Overview' },
  { id: 'plan', label: 'Plan' },
  { id: 'console', label: 'Console' },
  { id: 'preview', label: 'Preview' },
  { id: 'handoff', label: 'Handoff' },
  { id: 'executions', label: 'Runs' },
  { id: 'repository-settings', label: 'Environment' },
];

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

function RepositoriesView(props: { store: AppStore }): JSX.Element {
  const state = props.store.state;
  let workspaceSection: HTMLDivElement | undefined;
  const [adding, setAdding] = createSignal(false);
  const [closingTurn, setClosingTurn] = createSignal<string | null>(null);
  const paths = createMemo(() => (state.projects ?? []).flatMap(project => project.working_dirs.map(path => ({ project, path }))));

  return (
    <div class="rr-page">
      <PageHeader
        title="Repositories"
        description={<>Choose a repository to inspect Overview, Plan, Console, Preview, Handoff, Runs and Environment. Opening it does not start execution.</>}
        actions={
          <Button variant="primary" data-add-workspace onClick={() => {
            setAdding(true);
            queueMicrotask(() => { workspaceSection?.scrollIntoView({ block: 'start' }); workspaceSection?.focus(); });
          }}>Add repository</Button>
        }
      />

      <Show when={state.activeSessions.length > 0}>
        <section class="rr-return-work" aria-label="Active work">
          <div class="rr-settings-group__intro">
            <h2>Active work</h2>
            <p>Live Turns grouped by repository. Open a Turn to follow its conversation, evidence and logs.</p>
          </div>
          <For each={state.activeSessions}>{session => {
            const path = () => state.projects?.find(project => project.name === session.project)?.working_dirs[0] ?? session.workspace_root;
            const firstTurn = () => session.active_turns?.[0];
            return <article class="rr-active-project">
              <header class="rr-active-project__header">
                <Icon name="repositories" />
                <div><strong>{session.project}</strong><p>{session.execution_label}</p></div>
                <Badge>{session.active_turns?.length ?? 0} open Turns</Badge>
                <Button disabled={!path()} onClick={() => {
                  const turn = firstTurn();
                  props.store.navigate('console', path(), true, turn
                    ? {session: turn.session_id, conversation: turn.session_id, turn: ''}
                    : {turn: ''});
                }}>Open console</Button>
              </header>
              <ul class="rr-active-turns" aria-label={`${session.project} active Turns`}>
                <For each={session.active_turns}>{turn => <li class="rr-active-turn">
                  <div class="rr-active-turn__copy">
                    <span class="rr-active-turn__branch">{turn.branch ?? 'Repository workspace'}</span>
                    <strong>{turn.title}</strong>
                  </div>
                  <Badge tone={turn.state === 'running' ? 'warn' : 'neutral'}>{turn.state === 'running' ? 'Working' : turn.state === 'deferred' ? 'Background job' : 'Idle · Turn open'}</Badge>
                  <Button disabled={!path() || !turn.turn_id} onClick={() => props.store.navigate('console', path(), true, {session: turn.session_id, conversation: turn.session_id, turn: turn.turn_id ?? ''})}>Open Turn</Button>
                  <Show when={turn.state === 'ready' && path() && turn.turn_id}>
                    <Button disabled={closingTurn() === turn.turn_id} onClick={() => {
                      const repositoryPath = path();
                      const turnId = turn.turn_id;
                      if (!repositoryPath || !turnId || !window.confirm('Close this Turn? It will be finalized as interrupted and remain in history.')) return;
                      setClosingTurn(turnId);
                      void props.store.closeActiveWorkTurn(repositoryPath, turn.session_id, turnId)
                        .finally(() => setClosingTurn(current => current === turnId ? null : current));
                    }}>{closingTurn() === turn.turn_id ? 'Closing…' : 'Close Turn'}</Button>
                  </Show>
                </li>}</For>
              </ul>
            </article>;
          }}</For>
        </section>
      </Show>
      <h2 class="rr-section-heading">Your repositories</h2>
      <Show
        when={state.projects !== null}
        fallback={<div class="rr-loading-state" role="status"><span /><span /><span /></div>}
      >
        <Show
          when={paths().length > 0}
          fallback={
            <section class="rr-empty-state">
              <div class="rr-empty-state__icon" aria-hidden="true"><Icon name="repositories" size={24} /></div>
              <div>
                <h2>No repositories yet</h2>
                <p>Add a repository below: browse a local Git repository or clone from GitHub.</p>
              </div>
            </section>
          }
        >
          <div class="rr-repository-list" role="list">
            <For each={paths()}>
              {({ project, path }) => (
                <article class="rr-repository-row" role="listitem">
                  <div class="rr-repository-row__main">
                    <div class="rr-repository-row__title">
                      <strong>{project.name}</strong>
                      <Show when={!project.visible}><Badge>Owner only</Badge></Show>
                    </div>
                    <bdi class="rr-repository-row__path rr-machine" dir="ltr">{path}</bdi>

                  </div>
                  <div class="rr-repository-row__actions">
                    <Button variant="primary" disabled={state.busy} onClick={() => props.store.navigate('overview', path)}>
                      Open repository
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

      <Show when={adding() || paths().length === 0}><div ref={workspaceSection} tabIndex={-1} aria-label="Add repository" style={{ 'scroll-margin-block-start': 'var(--rr-topbar-height)' }}>
        <Show when={paths().length > 0}><Button onClick={() => setAdding(false)}>Cancel adding repository</Button></Show>
        <WorkspacePanel store={props.store} mode="all" />
      </div></Show>
    </div>
  );
}

function ConnectionView(props: { store: AppStore }): JSX.Element {
  return (
    <div class="rr-page">
      <PageHeader
        title="Connection"
        description={<>Current public reachability and recovery controls for this Developer machine. Credentials are managed only in Tokens & proxy.</>}
      />
      <ConnectionHealthPanel store={props.store} detail />
    </div>
  );
}

function EnvironmentView(props: { store: AppStore }): JSX.Element {
  const state = props.store.state;
  const [repositoryRootBusy, setRepositoryRootBusy] = createSignal(false);
  const [repositoryRootError, setRepositoryRootError] = createSignal<string | null>(null);
  const [repositoryRootNotice, setRepositoryRootNotice] = createSignal<string | null>(null);

  const changeRepositoryRoot = async (): Promise<void> => {
    const runner = state.selectedRunner;
    if (!runner || repositoryRootBusy() || !desktopAvailable()) return;
    setRepositoryRootError(null);
    setRepositoryRootNotice(null);
    try {
      const selection = await pickRepositoryRoot();
      if (!selection || selection.path.trim() === '' || selection.path.trim() === (state.repositoryRoot ?? '')) return;
      setRepositoryRootBusy(true);
      await writeRepositoryRoot(runner, selection.path.trim());
      await props.store.listProjects();
      setRepositoryRootNotice('Repository folder updated. Existing repositories were not moved.');
    } catch (cause) {
      setRepositoryRootError(cause instanceof Error ? cause.message : 'Repository folder could not be changed.');
    } finally {
      setRepositoryRootBusy(false);
    }
  };

  return (
    <div class="rr-page rr-page--settings">
      <PageHeader
        title="Environment"
        description={<>Choose where Developer runs repository work and where new repositories are created.</>}
      />
      <div class="rr-settings-list">
        <section class="rr-settings-group">
          <div class="rr-settings-group__intro">
            <h2>Execution environment</h2>
            <p>Choose the machine execution target for new repository runtimes. Existing leases and jobs keep their captured environment.</p>
          </div>
          <ExecutionEnvironmentPanel store={props.store} />
        </section>

        <section class="rr-settings-group">
          <div class="rr-settings-group__intro">
            <h2>Repository folder</h2>
            <p>New repositories are created here. Existing repositories are never moved automatically.</p>
          </div>
          <div class="rr-settings-card rr-repository-root-row">
            <div class="rr-repository-root-row__path">
              <Icon name="repositories" />
              <bdi dir="ltr" class="rr-machine">{state.repositoryRoot ?? 'Not selected'}</bdi>
            </div>
            <Show when={desktopAvailable()}>
              <Button variant="primary" disabled={repositoryRootBusy() || !state.selectedRunner} onClick={() => void changeRepositoryRoot()}>
                {repositoryRootBusy() ? 'Changing…' : 'Change…'}
              </Button>
            </Show>
          </div>
          <Show when={!desktopAvailable()}>
            <p class="rr-local-only">Repository-folder changes are available in Developer Desktop on this PC.</p>
          </Show>
          <Show when={repositoryRootNotice()}>{message => <p class="rr-item__detail" role="status">{message()}</p>}</Show>
          <Show when={repositoryRootError()}>{message => <p class="rr-empty" role="alert">{message()}</p>}</Show>
        </section>
      </div>
    </div>
  );
}

function AccessView(props: { store: AppStore }): JSX.Element {
  return (
    <div class="rr-page rr-page--settings">
      <PageHeader
        title="Tokens & proxy"
        description={<>Set Cloudflare account/token pairs, other API tokens and the machine outbound proxy in one clear place.</>}
      />
      <div class="rr-settings-list">
        <section class="rr-settings-group">
          <CredentialCenterPanel store={props.store} />
        </section>
        <section class="rr-settings-group">
          <Show
            when={desktopAvailable()}
            fallback={<p class="rr-local-only">Proxy changes are available only in Developer Desktop on this PC.</p>}
          >
            <NetworkProxyPanel store={props.store} />
          </Show>
        </section>
      </div>
    </div>
  );
}

function PreferencesView(): JSX.Element {
  const [direction, setDirection] = createSignal<UiDirection>(readUiDirection());
  const [theme, setTheme] = createSignal<UiTheme>(readUiTheme());

  const chooseDirection = (next: UiDirection): void => {
    setDirection(next);
    setUiDirection(next);
  };
  const chooseTheme = (next: UiTheme): void => {
    setTheme(next);
    setUiTheme(next);
  };

  return (
    <div class="rr-page rr-page--settings">
      <PageHeader title="Preferences" description={<>General appearance and reading preferences for this owner interface.</>} />
      <div class="rr-settings-list">
        <section class="rr-settings-group">
          <div class="rr-settings-card">
            <div class="rr-settings-row">
              <label for="ui-theme"><strong>Theme</strong><span>Follow Windows automatically, or keep Developer light or dark.</span></label>
              <select id="ui-theme" class="rr-select rr-settings-control" value={theme()} onChange={event => chooseTheme(event.currentTarget.value as UiTheme)}>
                <option value="system">System</option><option value="light">Light</option><option value="dark">Dark</option>
              </select>
            </div>
            <div class="rr-settings-row">
              <label for="ui-direction"><strong>Reading direction</strong><span>Machine text such as paths and IDs always remains left-to-right.</span></label>
              <select id="ui-direction" class="rr-select rr-settings-control" value={direction()} onChange={event => chooseDirection(event.currentTarget.value as UiDirection)}>
                <option value="ltr">Left to right</option><option value="rtl">Right to left</option>
              </select>
            </div>
          </div>
        </section>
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
          <span><strong>Connection or remote access problem</strong><small>Check current reachability and follow the canonical connection recovery path</small></span>
          <Icon name="arrow" size={18} />
        </button>
        <button type="button" onClick={() => props.store.openCredentials()}>
          <Icon name="settings" />
          <span><strong>Credential rejected or expired</strong><small>Edit the owner-managed value in Accounts & Credentials</small></span>
          <Icon name="arrow" size={18} />
        </button>
      </section>

      <Show when={desktopAvailable()}>
        <section class="rr-help-section">
          <DesktopHostPanel store={props.store} />
        </section>
      </Show>

      <details class="rr-disclosure rr-disclosure--technical">
        <summary>Technical diagnostics and logs</summary>
        <div class="rr-disclosure__body rr-stack">
          <Show when={!desktopAvailable()} fallback={<section class="rr-stack"><p>Cloudflare logs are available from the authenticated Online Developer interface. Local connection evidence is under Connection → Technical diagnostics.</p></section>}>
            <DeploymentPanel store={props.store} />
          </Show>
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
              <p>This repository is no longer registered on the selected Developer machine.</p>
            </div>
            <Button onClick={() => props.store.navigate('repositories', null)}>Back to repositories</Button>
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
            <RepositoryObservation store={props.store} />

            <div role="tabpanel" id={`rr-panel-${state.view}`} aria-labelledby={`rr-tab-${state.view}`} tabindex="0" class="rr-repository-content">
              <Switch>

                <Match when={state.view === 'overview'}>
                  <div class="rr-repository-overview">
                    <section class="rr-repository-summary">
                      <div>
                        <span class="rr-home-row__label">Work session</span>
                        <strong>{
                          state.repositoryConnection === 'opening'
                            ? 'Opening repository work session…'
                            : state.repositoryConnection === 'error'
                              ? 'Repository work session could not be opened'
                              : currentLease()
                                ? 'Ready for repository-scoped execution'
                                : 'Inspection only · no session started'
                        }</strong>
                        <p>{
                          state.repositoryConnection === 'opening'
                            ? 'Previous repository state has been cleared while the selected repository opens.'
                            : state.repositoryConnection === 'error'
                              ? (state.historyError ?? state.error ?? 'Repository open failed without replacing the selected repository state.')
                              : currentLease()
                                ? 'This tab has an execution session for this repository.'
                                : 'Overview, Plan, Console, Preview, Handoff, Runs, and Environment remain available without starting execution.'
                        }</p>
                      </div>
                      <div class="rr-repository-summary__actions">
                        <Button onClick={() => props.store.navigate('plan')}>Open plan</Button>
                        <Button onClick={() => props.store.navigate('console')}>Open console</Button>
                      </div>
                    </section>

                    <section class="rr-current-context" aria-labelledby="current-context-heading">
                      <div class="rr-settings-group__intro">
                        <h2 id="current-context-heading">Current context</h2>
                        <p>Current repository Handoff and latest Conversation Turn state.</p>
                      </div>
                      <div class="rr-current-context__grid">
                        <article class="rr-current-context__card">
                          <span>Handoff</span>
                          <Show
                            when={props.store.currentRepositoryHandoff()}
                            fallback={<p>No current Handoff yet.</p>}
                          >
                            {handoff => (
                              <>
                                <strong>{handoff().next_actions[0] ?? handoff().current_state ?? handoff().goal}</strong>
                                <p>{handoff().goal}</p>
                                <Button onClick={() => props.store.navigate('handoff')}>Open Handoff</Button>
                              </>
                            )}
                          </Show>
                        </article>
                        <article class="rr-current-context__card">
                          <span>Console</span>
                          <Show
                            when={props.store.latestRepositoryTurn()}
                            fallback={<p>No repository turn yet.</p>}
                          >
                            {turn => (
                              <>
                                <strong>{turn().title?.trim() || turn().user_prompt || 'Repository turn'}</strong>
                                <p>{new Date(turn().started_at).toLocaleString()} · {turn().log_items?.length ?? 0} log item{(turn().log_items?.length ?? 0) === 1 ? '' : 's'}</p>
                                <Button
                                  onClick={() => props.store.navigate('console', state.workspacePath, true, {
                                    turn: turn().turn_id,
                                  })}
                                >
                                  Open turn
                                </Button>
                              </>
                            )}
                          </Show>
                        </article>
                      </div>
                    </section>

                    <ExecutionEnvironmentSummary store={props.store} project={currentProject().name} />
                  </div>
                </Match>
                <Match when={state.view === 'plan'}><PlanPanel store={props.store} /></Match>
                <Match when={state.view === 'console'}><ConsolePanel store={props.store} /></Match>
                <Match when={state.view === 'preview'}><PreviewPanel store={props.store} project={currentProject().name} /></Match>
                <Match when={state.view === 'handoff'}><HandoffPanel store={props.store} /></Match>
                <Match when={state.view === 'executions'}>
                  <ExecutionsPanel store={props.store} />
                </Match>
                <Match when={state.view === 'repository-settings'}>
                  <div class="rr-repository-settings">
                    <div class="rr-settings-group__intro">
                      <h2>Repository environment</h2>
                      <p>Overrides apply to newly opened runtimes for this repository.</p>
                    </div>
                    <ExecutionEnvironmentPanel store={props.store} project={currentProject().name} />
                    <RepositoryManagementPanel store={props.store} project={currentProject().name} />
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
              <p>The local shell is ready. Developer is connecting setup services before normal repository navigation is available.</p>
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
              <h2>{state.selectedRunner ? 'Connecting to ' + state.selectedRunner + '…' : 'Finding Developer machines…'}</h2>
              <p>{state.selectedRunner ? 'Loading this machine state without changing the linked Runner.' : 'This should only take a moment.'}</p>
            </div>
          </section>
        </div>
      </Match>


      <Match when={surface() === 'runner-unavailable'}>
        <div class="rr-page">
          <PageHeader title="Developer" description={<>Choose a Developer machine to continue.</>} />
          <section class="rr-empty-state">
            <div>
              <h2>{state.runners.length > 1 ? 'Choose a machine' : 'No machine available'}</h2>
              <p role={state.error ? 'alert' : undefined}>
                {state.error ?? (state.runners.length > 1
                  ? 'More than one Developer machine is registered. Choose the machine for this tab.'
                  : 'Check the local Developer service or remote connection, then try again.')}
              </p>
            </div>
            <div class="rr-empty-state__actions">
              <Show when={state.runners.length > 1}>
                <RunnerPanel store={props.store} />
              </Show>
              <Button onClick={() => void props.store.loadRunners()}>Try again</Button>
            </div>
          </section>
        </div>
      </Match>

      <Match when={surface() === 'setup-wizard'}>
        <SetupWizard store={props.store} />
      </Match>

      <Match when={surface() === 'product'}>
        <>
          <div class="rr-pwa-tools" aria-label="Developer app and notifications">
            <PushNotificationControl runner={state.selectedRunner} />
          </div>
          <Switch>

            <Match when={state.view === 'repositories'}><RepositoriesView store={props.store} /></Match>
          <Match when={state.view === 'home'}><RepositoriesView store={props.store} /></Match>
          <Match when={state.view === 'capabilities'}>
            <div class="rr-page">
              <PageHeader title="Tools" description={<>Make a tool ready, then use it through your AI client.</>} />
              <CapabilitiesPanel store={props.store} />
            </div>
          </Match>
          <Match when={state.view === 'browser'}>
            <div class="rr-page">
              <PageHeader title="Browser" description={<>Developer-managed browser tabs across repositories.</>} />
              <BrowserPanel store={props.store} />
            </div>
          </Match>
          <Match when={state.view === 'memory'}>
            <div class="rr-page">
              <PageHeader title="Runner Memory" description={<>Verified machine-specific procedures and facts for the selected Runner.</>} />
              <RunnerMemoryPanel store={props.store} />
            </div>
          </Match>
          <Match when={state.view === 'connection'}><ConnectionView store={props.store} /></Match>
          <Match when={state.view === 'environment'}><EnvironmentView store={props.store} /></Match>
          <Match when={state.view === 'access'}><AccessView store={props.store} /></Match>
          <Match when={state.view === 'preferences'}><PreferencesView /></Match>
          <Match when={state.view === 'usage'}>
            <div class="rr-page rr-page--usage">
              <PageHeader title="Usage & limits" description={<>Read-only usage observations and provider limits for the selected Machine. Configuration stays in its owning surface.</>} />
              <UsagePanel store={props.store} />
            </div>
          </Match>
          <Match when={state.view === 'help' || state.view === 'deployment'}><HelpView store={props.store} /></Match>
          <Match when={state.workspacePath}><RepositoryView store={props.store} /></Match>
          </Switch>
        </>
      </Match>
    </Switch>
  );
}
