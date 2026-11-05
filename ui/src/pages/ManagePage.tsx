import { For, Match, Show, Switch, createEffect, createMemo, createSignal } from 'solid-js';
import type { JSX } from 'solid-js';
import { Tabs } from '../design/composites/Tabs';
import { Badge } from '../design/primitives/Badge';
import { Button } from '../design/primitives/Button';
import { Icon } from '../design/primitives/Icon';
import { WorkspacePanel } from '../features/workspace/WorkspacePanel';
import { CredentialCenterPanel } from '../features/machine/CredentialCenterPanel';
import { UsagePanel } from '../features/machine/UsagePanel';
import { DeploymentPanel } from '../features/machine/DeploymentPanel';
import { ConnectionHealthPanel } from '../features/machine/ConnectionHealthPanel';
import { CloudflareOnboardingPanel } from '../features/machine/CloudflareOnboardingPanel';
import { NetworkProxyPanel } from '../features/machine/NetworkProxyPanel';
import { DesktopHostPanel } from '../features/machine/DesktopHostPanel';
import { RunnerPanel } from '../features/machine/RunnerPanel';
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
import { writeRepositoryRoot } from '../api/projects';
import { readUiTheme, setUiTheme, type UiTheme } from '../app/theme';
import { MCP_REVISION, RELEASE_VERSION } from '../types/contract';
import type { AppStore } from '../app/store';

const REPOSITORY_TABS = [
  { id: 'overview', label: 'Overview' },
  { id: 'plan', label: 'Plan' },
  { id: 'activity', label: 'Activity' },
  { id: 'executions', label: 'Runs' },
  { id: 'repository-settings', label: 'Settings' },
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
  const paths = createMemo(() => (state.projects ?? []).flatMap(project => project.working_dirs.map(path => ({ project, path }))));

  return (
    <div class="rr-page">
      <PageHeader
        title="Repositories"
        description={<>Choose a repository to inspect Activity, Plan, Runs and Settings. Opening it does not start execution.</>}
        actions={
          <>
            <Button variant="primary" data-add-workspace onClick={() => {
              setAdding(true);
              queueMicrotask(() => { workspaceSection?.scrollIntoView({ block: 'start' }); workspaceSection?.focus(); });
            }}>Add repository</Button>
            <Button disabled={state.busy} onClick={() => void props.store.refreshProjects()}>Refresh</Button>
          </>
        }
      />

      <Show when={state.activeSessions.length > 0}>
        <section class="rr-return-work" aria-label="Active work"><h2>Active work</h2>
          <For each={state.activeSessions}>{session => {
            const path = () => state.projects?.find(project => project.name === session.project)?.working_dirs[0];
            return <article class="rr-work-row"><Icon name="repositories" /><div><strong>{session.title || session.project}</strong><p>{session.project} · {session.execution_label}</p><Show when={session.next_action}><span>Next: {session.next_action}</span></Show></div>
              <Badge tone={session.running ? 'warn' : 'neutral'}>{session.running ? 'Working' : session.deferred ? 'Background work' : 'Ready to continue'}</Badge>
              <Button disabled={!path()} onClick={() => props.store.navigate('activity', path(), true, {session:session.session_id})}>View activity</Button>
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
                    <Button variant="primary" disabled={state.busy} onClick={() => props.store.navigate('activity', path)}>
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
  const [direction, setDirection] = createSignal<UiDirection>(readUiDirection());
  const [theme, setTheme] = createSignal<UiTheme>(readUiTheme());
  const [repositoryRootDraft, setRepositoryRootDraft] = createSignal(state.repositoryRoot ?? '');
  const [repositoryRootBusy, setRepositoryRootBusy] = createSignal(false);
  const [repositoryRootError, setRepositoryRootError] = createSignal<string | null>(null);
  const [repositoryRootNotice, setRepositoryRootNotice] = createSignal<string | null>(null);
  createEffect(() => setRepositoryRootDraft(state.repositoryRoot ?? ''));
  createEffect(() => {
    const section = new URLSearchParams(window.location.hash.split('?')[1] ?? '').get('setting');
    if (!section) return;
    queueMicrotask(() => document.querySelector<HTMLElement>(`[data-setting-section="${section}"]`)?.scrollIntoView({ block: 'start' }));
  });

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

      <div class="rr-settings-list">
        <section class="rr-settings-group" data-setting-section="runtime">
            <div class="rr-settings-group__intro">
              <h2 id="settings-runtime-title">Runtime</h2>
              <p>Choose where new repository runtimes execute. Existing leases and jobs keep their captured environment.</p>
            </div>
            <ExecutionEnvironmentPanel store={props.store} />
        </section>

        <section class="rr-settings-group" data-setting-section="repository-storage">
            <div class="rr-settings-group__intro">
              <h2 id="settings-repository-storage-title">Repository storage</h2>
              <p>Choose the canonical host folder used for newly cloned repositories. Existing registrations are never moved automatically.</p>
            </div>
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
                  <Button disabled={repositoryRootBusy()} onClick={() => void browseRepositoryRoot()}>Browse…</Button>
                </Show>
                <Button
                  variant="primary"
                  disabled={repositoryRootBusy() || !state.selectedRunner || repositoryRootDraft().trim() === '' || repositoryRootDraft().trim() === (state.repositoryRoot ?? '')}
                  onClick={() => void saveRepositoryRoot()}
                >Save root</Button>
              </div>
              <p class="rr-item__detail">
                Repositories stay on the selected host filesystem and are never mirrored automatically.
                {state.executionEnvironment?.platform === 'windows'
                  ? <> WSL execution translates the same Windows files to <code>/mnt/&lt;drive&gt;/...</code>; cross-filesystem I/O can be slower, but Developer never overrides the selected storage root.</>
                  : <> Native execution uses the same host path directly.</>}
              </p>
              <Show when={repositoryRootNotice()}>{message => <p class="rr-item__detail" role="status">{message()}</p>}</Show>
              <Show when={repositoryRootError()}>{message => <p class="rr-empty" role="alert">{message()}</p>}</Show>
            </div>
        </section>

        <section class="rr-settings-group" data-setting-section="accounts-credentials">
            <div class="rr-settings-group__intro">
              <h2 id="settings-credentials-title">Accounts &amp; Credentials</h2>
              <p>The single owner-managed home for GitHub, Cloudflare, Workers AI and integration token credentials.</p>
            </div>
            <CredentialCenterPanel store={props.store} />
        </section>

        <section class="rr-settings-group" data-setting-section="connectivity">
            <div class="rr-settings-group__intro">
              <h2 id="settings-connectivity-title">Connectivity</h2>
              <p>Persistent Machine network and Remote Access Profile configuration. Connection shows current operational status and recovery only.</p>
            </div>
            <Show when={desktopAvailable()} fallback={<p class="rr-local-only">Configure persistent connectivity from Developer Desktop on the Machine.</p>}>
              <div class="rr-stack">
                <NetworkProxyPanel store={props.store} />
                <details class="rr-settings-expander">
                  <summary>
                    <span><strong>Remote access profile</strong><small>Cloudflare account, zone, Tunnel and public route</small></span>
                    <Icon name="arrow" size={16} class="rr-settings-expander__chevron" />
                  </summary>
                  <div class="rr-settings-expander__body"><CloudflareOnboardingPanel store={props.store} /></div>
                </details>
              </div>
            </Show>
        </section>

        <section class="rr-settings-group" data-setting-section="appearance-language" aria-labelledby="settings-appearance-title">
            <div class="rr-settings-group__intro">
              <h2 id="settings-appearance-title">Appearance &amp; language</h2>
              <p>Surface preferences for this owner interface.</p>
            </div>
            <div class="rr-settings-card">
              <div class="rr-settings-row">
                <label for="ui-theme"><strong>Theme</strong><span>Use the Windows/system appearance automatically, or keep this owner surface light or dark.</span></label>
                <select id="ui-theme" class="rr-select rr-settings-control" value={theme()} onChange={event => chooseTheme(event.currentTarget.value as UiTheme)}>
                  <option value="system">System</option><option value="light">Light</option><option value="dark">Dark</option>
                </select>
              </div>
              <div class="rr-settings-row">
                <label for="ui-direction"><strong>Reading direction</strong><span>Machine text such as paths and IDs stays left-to-right.</span></label>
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
          <DesktopHostPanel />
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
                    <WorkspacePanel store={props.store} mode="storage" />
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
        <Switch>

          <Match when={state.view === 'repositories'}><RepositoriesView store={props.store} /></Match>
          <Match when={state.view === 'home'}><RepositoriesView store={props.store} /></Match>
          <Match when={state.view === 'capabilities'}>
            <div class="rr-page">
              <PageHeader title="Tools" description={<>Make a tool ready, then use it through your AI client.</>} />
              <CapabilitiesPanel store={props.store} />
            </div>
          </Match>
          <Match when={state.view === 'learnings'}>
            <div class="rr-page">
              <PageHeader title="Knowledge" description={<>Browse and maintain verified reusable Knowledge items. Semantic retrieval is optional secondary configuration.</>} />
              <LearningsPanel store={props.store} />
            </div>
          </Match>
          <Match when={state.view === 'connection'}><ConnectionView store={props.store} /></Match>
          <Match when={state.view === 'settings'}><SettingsView store={props.store} /></Match>
          <Match when={state.view === 'usage'}>
            <div class="rr-page rr-page--usage">
              <PageHeader title="Usage & limits" description={<>Read-only usage observations and provider limits for the selected Machine. Configuration stays in its owning surface.</>} />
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
