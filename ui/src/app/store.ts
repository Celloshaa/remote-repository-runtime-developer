import { createStore } from 'solid-js/store';
import { ActivityRequestError, observeActivity, readActivity, writeActivityEnabled, deleteActivity, purgeActivityHistory, type ActivityObserver, type ActivitySnapshot, type ActivityPurgeRequest } from '../api/activity';
import {
  consoleEvents,
  findingReports,
  handoffHistory,
  handoffSummary,
  latestActiveFinding,
  latestConsoleEvent,
  type ActivityConnection,
  type ActivityEvent,
} from '../features/activity/model';
import { readPlan, type PlanSnapshot } from '../api/plan';
import { callTool } from '../api/mcp';
import type { ContentBlock, ToolFailure, ToolOutcome } from '../api/mcp';
import { readRunners } from '../api/runners';
import type { BrowserRunner } from '../api/runners';
import { managedPath } from './environment';
import { desktopAvailable } from './desktop';
import { handoffWorkspace, SourceUnavailable, type HandoffResult } from '../features/workspace/handoff';
import { readConnectionHealth, type ConnectionHealthSnapshot } from '../api/connection';
import { readNetworkSettings, testNetwork, type NetworkSnapshot, type NetworkTestResult } from '../api/network';
import { mutateCapability, readCapabilities, type OwnerCapabilityOperation } from '../api/capabilities';
import {
  mutateComponent,
  readComponents,
  type ComponentAction,
  type ComponentMutation,
  type ComponentSnapshot,
} from '../api/components';
import {
  readOnboarding,
  updateOnboarding,
  type OnboardingMutation,
  type OnboardingState,
} from '../api/onboarding';
import { readOwnerProjects, writeProjectVisibility, type OwnerActiveSession } from '../api/projects';
import { deleteRunnerMemory, readRunnerMemory, writeRunnerMemory } from '../api/memory';
import {
  readExecutionEnvironment,
  readRunOutput,
  readRuns,
  runWslProviderAction,
  writeExecutionEnvironment,
  type ExecutionEnvironmentSnapshot,
  type ExecutionJob,
  type ExecutionTargetConfig,
  type ProviderActionResponse,
  type WslProviderAction,
} from '../api/execution';
import type {
  GetLogsOutput,
  JsonObject,
  ManageProjectsInput,
  ManageProjectsOutput,
  ManageProjectsOutputRepositorySyncStatus,
  ManageProjectsOutputProjectListBrowser,
  ManageProjectsOutputProjectListProjectsItem,
  OpenRepositoryOutput,
  OpenRepositoryOutputHandoff,
  OpenRepositoryOutputHistoryTurnsItem,
  QueryHistoryOutput,
  ReadLogItemOutput,
  OwnerCapabilitiesResponse,
  OwnerCapabilityMutationResponse,
} from '../types/contract';

export interface RunnerMemory {
  id: string;
  runner: string;
  content: string;
  tags: string[];
  updated_at: number;
}

export interface RunnerMemoryList {
  kind: 'runner_memory_list';
  runner: string;
  memories: RunnerMemory[];
}

export interface RunnerMemoryWrite {
  id?: string;
  content: string;
  tags: string[];
}

export interface AppState {
  workspacePath: string | null;
  view: string;
  selectedRunner: string | null;
  runners: BrowserRunner[];
  runnersLoaded: boolean;
  busy: boolean;
  credentialsOpen: boolean;
  credentialsVersion: number;
  liveRevision: number;
  error: string | null;
  notice: string | null;
  projects: ManageProjectsOutputProjectListProjectsItem[] | null;
  browser: ManageProjectsOutputProjectListBrowser | null;
  repositoryRoot: string | null;
  githubCredentialConfigured: boolean;
  activeRepository: string | null;
  activeSessions: OwnerActiveSession[];
  repository: OpenRepositoryOutput | null;
  workspaceSyncStatus: ManageProjectsOutputRepositorySyncStatus | null;
  handoff: (Omit<HandoffResult, 'state'> & { state: HandoffResult['state'] | 'synchronizing' }) | null;
  capabilities: OwnerCapabilitiesResponse | null;
  capabilitiesConnection: 'idle' | 'loading' | 'ready' | 'mutating';
  capabilitiesError: string | null;
  capabilitiesMutation: OwnerCapabilityMutationResponse | null;
  components: ComponentSnapshot | null;
  componentsConnection: 'idle' | 'loading' | 'ready' | 'mutating';
  componentsError: string | null;
  componentsMutation: ComponentMutation | null;
  onboarding: OnboardingState | null;
  onboardingConnection: 'idle' | 'loading' | 'ready' | 'mutating';
  onboardingError: string | null;
  executionEnvironment: ExecutionEnvironmentSnapshot | null;
  executionEnvironmentConnection: 'idle' | 'loading' | 'ready' | 'mutating';
  executionEnvironmentError: string | null;
  executionEnvironmentAction: ProviderActionResponse | null;
  connectionHealth: ConnectionHealthSnapshot | null;
  connectionHealthConnection: 'idle' | 'loading' | 'ready';
  connectionHealthError: string | null;
  connectionHealthCheckedAt: number | null;
  networkSettings: NetworkSnapshot | null;
  networkConnection: 'idle' | 'loading' | 'ready' | 'testing';
  networkError: string | null;
  networkTest: NetworkTestResult | null;
  logs: GetLogsOutput | null;
  runnerMemory: RunnerMemoryList | null;
  plan: PlanSnapshot | null;
  planProject: string | null;
  planDocument: string;
  planConnection: 'idle' | 'loading' | 'live' | 'history' | 'paused';
  planError: string | null;
  executions: ExecutionJob[];
  activity: ActivitySnapshot | null;
  activityConnection: ActivityConnection;
  activityError: string | null;
  activityTask: string;
  activitySession: string | null;
  activityTurn: string | null;
  historyDetails: Record<string, ReadLogItemOutput | undefined>;
  historyDetailLoading: string[];
  historyLoading: boolean;
  historyError: string | null;
  executionOutput: { jobId: string; text: string; done: boolean } | null;
}

function toArgs(value: object): JsonObject {
  return value as JsonObject;
}

export function createAppStore() {
  const [state, setState] = createStore<AppState>({
    workspacePath: null,
    view: 'home',
    selectedRunner: null,
    runners: [],
    runnersLoaded: false,
    busy: false,
    credentialsOpen: false,
    credentialsVersion: 0,
    liveRevision: 0,
    error: null,
    notice: null,
    projects: null,
    browser: null,
    repositoryRoot: null,
    githubCredentialConfigured: false,
    activeRepository: null,
    activeSessions: [],
    repository: null,
    workspaceSyncStatus: null,
    handoff: null,
    capabilities: null,
    capabilitiesConnection: 'idle',
    capabilitiesError: null,
    capabilitiesMutation: null,
    components: null,
    componentsConnection: 'idle',
    componentsError: null,
    componentsMutation: null,
    onboarding: null,
    onboardingConnection: 'idle',
    onboardingError: null,
    executionEnvironment: null,
    executionEnvironmentConnection: 'idle',
    executionEnvironmentError: null,
    executionEnvironmentAction: null,
    connectionHealth: null,
    connectionHealthConnection: 'idle',
    connectionHealthError: null,
    connectionHealthCheckedAt: null,
    networkSettings: null,
    networkConnection: 'idle',
    networkError: null,
    networkTest: null,
    logs: null,
    runnerMemory: null,
    plan: null,
    planProject: null,
    planDocument: 'current',
    planConnection: 'idle',
    planError: null,
    executions: [],
    executionOutput: null,
    activity: null, activityConnection: 'loading', activityError: null, activityTask: '', activitySession: null, activityTurn: null,
    historyDetails: {}, historyDetailLoading: [], historyLoading: false, historyError: null,
  });

  let capabilitiesGeneration = 0;
  let componentsGeneration = 0;

  function clearRepositoryViews(): void {
    capabilitiesGeneration += 1;
    setState({
      plan: null,
      executions: [],
      executionOutput: null,
      activity: null, activityConnection: 'loading', activityError: null, activityTask: '', activitySession: null, activityTurn: null,
      historyDetails: {}, historyDetailLoading: [], historyLoading: false, historyError: null,
    });
  }

  const workspaceProject = () => state.projects?.find(project => project.working_dirs.includes(state.workspacePath ?? ''));
  const workspaceLease = () => state.repository?.repository === state.workspacePath ? state.repository : null;
  const historyView = (view: string): boolean => ['overview', 'console', 'handoff'].includes(view);
  const historyLiveView = (view: string): boolean => view === 'console';
  const historyConsumer = (view: string): boolean => historyView(view) || view === 'repository-settings';
  let restoredUrl = '';

  function navigate(view: string, repository = state.workspacePath, push = true, context: Record<string, string> = {}): void {
    if (view === 'settings') view = 'environment';
    const previousView = state.view;
    const previousRepository = state.workspacePath;
    const previousTurn = state.activityTurn;
    const historySurface = ['overview', 'console', 'handoff'].includes(view);
    const historyOwned = historySurface || view === 'repository-settings';
    const previousHistorySurface = ['overview', 'console', 'handoff'].includes(previousView);
    const scoped = [...['overview', 'console', 'handoff'], 'plan', 'executions', 'repository-settings'].includes(view);
    // Repository selection is persistent UI context, not a runtime-open ceremony.
    // Callers may pass explicit null only when the context truly must be cleared.
    const path = repository;
    const leavingLiveHistory = historyLiveView(previousView) && !historyLiveView(view);
    if (!historyOwned || path !== state.workspacePath || leavingLiveHistory) {
      stopActivityObservation();
      if (leavingLiveHistory && historyOwned && path === state.workspacePath && state.activity) {
        setState({ activityConnection: 'history' });
      }
    }
    if (path !== state.workspacePath) {
      stopPlanObservation();
      clearRepositoryViews();
      setState({ planProject: null, planDocument: 'current' });
    }
    if (push) {
      const params = new URLSearchParams({ runner: state.selectedRunner ?? '', view });
      if (path) params.set('repository', path);
      for (const [key,value] of Object.entries(context)) if (value) params.set(key,value);
      if (historySurface && !Object.hasOwn(context, 'turn') && state.activityTurn) params.set('turn', state.activityTurn);
      history.pushState(null, '', '#workspace?' + params.toString());
      restoredUrl = location.href;
    }
    // Publish URL before mounting a view: its initial exact selection reads this authority.
    setState({ workspacePath: path, view, error: null, notice: null });
    if ((view !== previousView || path !== previousRepository) && typeof window !== 'undefined') window.scrollTo(0, 0);
    if (scoped && !workspaceProject()) {
      setState({ error: 'This repository is not registered on the selected Runner.' });
      return;
    }
    if (historySurface) {
      const params = new URLSearchParams(location.hash.split('?')[1] ?? '');
      const turn = params.get('turn');
      setState({ activityTask: params.get('task') ?? '', activityTurn: turn });
      if (path && state.repository?.repository !== path) {
        void openRepository(path, view);
        return;
      }
      const selectionChanged = turn !== previousTurn;
      const needsSnapshot = !state.activity || !previousHistorySurface || selectionChanged;
      const needsLiveConsole = historyLiveView(view) && !activityObserverLive;
      if (needsSnapshot || needsLiveConsole) void loadActivity(null, false, null);
      if (state.repository?.repository === path) void refreshRepositoryHistory();
    }
    if (view === 'repository-settings' && !activityObserver) void loadActivity(null, false, null);
    if (view === 'plan') {
      const params = new URLSearchParams(location.hash.split('?')[1] ?? '');
      void loadPlan(workspaceProject()?.name, params.get('plan') ?? 'current', true, params.get('task') ?? undefined);
    }
    if (view === 'executions' && workspaceProject()) void loadExecutions();
    if (view === 'memory') void loadRunnerMemory();
    if (view === 'capabilities') void loadCapabilities();
    if (view === 'home') {
      void listProjects();
      void loadComponents();
      void loadOnboarding();
    }
    if (view === 'home' || view === 'environment' || view === 'overview' || view === 'repository-settings') void loadExecutionEnvironment();
    if (view === 'home' || view === 'connection' || view === 'help' || view === 'overview' || view === 'deployment') void loadConnectionHealth();
    if (view === 'access') void loadNetworkSettings();
    if (!desktopAvailable() && (view === 'help' || view === 'deployment')) void getLogs();
  }

  function restoreNavigation(): void {
    if (restoredUrl === location.href) return;
    const params = new URLSearchParams(location.hash.split('?')[1] ?? '');
    const requestedRunner = params.get('runner');
    if (requestedRunner && requestedRunner !== state.selectedRunner) {
      if (state.busy) {
        setState({ error: 'Wait for the current request before changing Runner.' });
        return;
      }
      // Use the normal Runner transition; no hidden fallback to another machine.
      if (!state.runners.some(runner => runner.slug === requestedRunner)) {
        navigate('repositories', null, false);
        setState({ error: 'The linked Runner is not registered.' });
        return;
      }
      if (state.repository) {
        setState({ error: 'Close this tab\'s repository lease before navigating to another Runner.' });
        return;
      }
      clearRunnerContext();
      setState({ selectedRunner: requestedRunner });
      void listProjects().then(() => restoreNavigation());
      return;
    }
    // Preserve existing #plan links using the authoritative registered project paths.
    const oldProject = state.projects?.find(project => project.name === params.get('project'));
    const path = params.get('repository') ?? oldProject?.working_dirs[0] ?? null;
    const view = params.get('view') ?? (location.hash.startsWith('#plan') ? 'plan' : 'home');
    restoredUrl = location.href;
    navigate(['home','repositories','connection','environment','access','preferences','settings','help','usage','deployment','overview','plan','console','handoff','executions','repository-settings','memory','capabilities'].includes(view) ? view : 'home', path, false);
  }

  function clearRunnerContext(): void {
    stopActivityObservation();
    componentsGeneration += 1;
    setState({
      credentialsOpen: false,
      projects: null,
      browser: null,
      repositoryRoot: null,
      githubCredentialConfigured: false,
      activeRepository: null,
      activeSessions: [],
      repository: null,
      workspaceSyncStatus: null,
      handoff: null,
      workspacePath: null,
      logs: null,
      runnerMemory: null,
      capabilities: null,
      capabilitiesConnection: 'idle',
      capabilitiesError: null,
      capabilitiesMutation: null,
      components: null,
      componentsConnection: 'idle',
      componentsError: null,
      componentsMutation: null,
      onboarding: null,
      onboardingConnection: 'idle',
      onboardingError: null,
      executionEnvironment: null,
      executionEnvironmentConnection: 'idle',
      executionEnvironmentError: null,
      executionEnvironmentAction: null,
      connectionHealth: null,
      connectionHealthConnection: 'idle',
      connectionHealthError: null,
      connectionHealthCheckedAt: null,
      networkSettings: null,
      networkConnection: 'idle',
      networkError: null,
      networkTest: null,
    });
    stopPlanObservation();
    setState({ planProject: null });
    clearRepositoryViews();
  }

  async function request<T>(
    name: string,
    args: JsonObject,
    lease: string | undefined,
    apply: (structured: T | undefined, content: ContentBlock[]) => void,
    applyFailure?: (failure: ToolFailure) => void,
  ): Promise<boolean> {
    if (state.handoff?.state === 'synchronizing') {
      setState({ error: 'Wait for workspace handoff before starting another request.' });
      return false;
    }
    const slug = state.selectedRunner;
    const context = state.workspacePath;
    if (!slug) {
      setState({ error: 'Select a Runner first.' });
      return false;
    }

    setState({ busy: true, error: null, notice: null });
    let outcome: ToolOutcome<T>;
    try {
      outcome = await callTool<T>(managedPath(slug), name, args, { lease });
    } catch (cause) {
      if (slug !== state.selectedRunner || (name === 'invoke' && context !== state.workspacePath)) {
        setState({ busy: false });
        return false;
      }
      setState({
        busy: false,
        error: cause instanceof Error ? cause.message : 'request failed',
      });
      return false;
    }

    setState({ busy: false });
    if (slug !== state.selectedRunner || (name === 'invoke' && context !== state.workspacePath)) return false;
    if (outcome.kind === 'ok') {
      apply(outcome.structured, outcome.content);
      return true;
    }
    if (outcome.kind === 'error') {
      setState({ busy: false });
      if (applyFailure) applyFailure(outcome);
      else setState({ error: `${outcome.code}: ${outcome.message}` });
      return false;
    }
    setState({
      busy: false,
      error: `transport ${outcome.status}/${outcome.code}: ${outcome.message}`,
    });
    return false;
  }


  async function loadRunners(): Promise<boolean> {
    setState({ busy: true, error: null });
    let outcome;
    try { outcome = await readRunners(); }
    catch (cause) {
      setState({ busy: false, runnersLoaded: true, error: cause instanceof Error ? cause.message : 'Runner discovery failed' });
      return false;
    }
    if (outcome.kind === 'error') {
      setState({ busy: false, runnersLoaded: true, error: outcome.error });
      return false;
    }

    const current = state.selectedRunner ?? new URLSearchParams(window.location.hash.split('?')[1] ?? '').get('runner');
    const selectedRunner =
      current && outcome.runners.some((runner) => runner.slug === current)
        ? current
        : outcome.runners[0]?.slug ?? null;
    if (selectedRunner !== current) clearRunnerContext();
    setState({
      busy: false,
      runners: outcome.runners,
      selectedRunner,
      runnersLoaded: true,
    });
    if (selectedRunner) {
      await Promise.all([
        listProjects(),
        loadOnboarding(),
        loadConnectionHealth(true),
      ]);
      restoreNavigation();
    }
    return true;
  }

  async function selectRunner(slug: string): Promise<boolean> {
    if (state.busy || state.handoff?.state === 'synchronizing') {
      setState({ error: 'Wait for the current request before changing Runner.' });
      return false;
    }
    if (state.repository) {
      setState({ error: 'Close this tab\'s repository lease before selecting another Runner.' });
      return false;
    }
    if (!state.runners.some((runner) => runner.slug === slug)) {
      setState({ error: `Runner ${slug} is not registered.` });
      return false;
    }
    if (slug === state.selectedRunner) return true;
    clearRunnerContext();
    setState({ selectedRunner: slug, error: null, notice: `Selected ${slug} in this tab.` });
    navigate(['home', 'environment', 'access', 'preferences', 'connection', 'help', 'deployment', 'usage', 'repositories', 'memory', 'capabilities'].includes(state.view) ? state.view : 'home', null);
    const [projectsLoaded, onboardingLoaded] = await Promise.all([
      listProjects(),
      loadOnboarding(),
      loadConnectionHealth(true),
    ]);
    return projectsLoaded && onboardingLoaded;
  }

  function projectsCall(input: ManageProjectsInput): Promise<boolean> {
    return request<ManageProjectsOutput>(
      'manage_projects',
      toArgs(input),
      undefined,
      (structured) => {
        if (structured?.kind === 'project_list') {
          setState({
            projects: structured.projects,
            browser: structured.browser ?? null,
          });
        }
      },
    );
  }

  async function loadConnectionHealth(background = false): Promise<boolean> {
    const runner = state.selectedRunner;
    if (!runner || state.connectionHealthConnection === 'loading') return false;
    if (!background || state.connectionHealthConnection !== 'ready') {
      setState({ connectionHealthConnection: 'loading' });
    }
    try {
      const health = await readConnectionHealth(runner);
      if (runner !== state.selectedRunner) return false;
      setState({
        connectionHealth: health,
        connectionHealthConnection: 'ready',
        connectionHealthError: null,
        connectionHealthCheckedAt: Date.now(),
      });
      return true;
    } catch (cause) {
      if (runner !== state.selectedRunner) return false;
      setState({
        connectionHealthConnection: state.connectionHealth ? 'ready' : 'idle',
        connectionHealthError: cause instanceof Error ? cause.message : 'Connection health unavailable.',
        connectionHealthCheckedAt: Date.now(),
      });
      return false;
    }
  }

  async function loadNetworkSettings(): Promise<boolean> {
    const runner = state.selectedRunner;
    if (!runner || state.networkConnection === 'loading') return false;
    setState({ networkConnection: 'loading', networkError: null });
    try {
      const snapshot = await readNetworkSettings(runner);
      if (runner !== state.selectedRunner) return false;
      setState({
        networkSettings: snapshot,
        networkConnection: 'ready',
        networkError: null,
      });
      return true;
    } catch (cause) {
      if (runner !== state.selectedRunner) return false;
      setState({
        networkSettings: null,
        networkConnection: 'idle',
        networkError: cause instanceof Error ? cause.message : 'Network settings unavailable.',
      });
      return false;
    }
  }

  async function runNetworkTest(): Promise<boolean> {
    const runner = state.selectedRunner;
    if (!runner || state.networkConnection === 'testing') return false;
    setState({ networkConnection: 'testing', networkError: null, networkTest: null });
    try {
      const result = await testNetwork(runner);
      if (runner !== state.selectedRunner) return false;
      setState({
        networkTest: result,
        networkConnection: 'ready',
        networkError: null,
      });
      return true;
    } catch (cause) {
      if (runner !== state.selectedRunner) return false;
      setState({
        networkConnection: 'ready',
        networkError: cause instanceof Error ? cause.message : 'Network diagnostic unavailable.',
      });
      return false;
    }
  }

  async function listProjects(): Promise<boolean> {
    const runner = state.selectedRunner;
    if (!runner) return false;
    try {
      const structured = await readOwnerProjects(runner);
      setState({
        projects: structured.projects,
        browser: structured.browser ?? null,
        repositoryRoot: structured.repository_root ?? null,
        githubCredentialConfigured: structured.github_credential_configured,
        activeRepository: structured.active_repository ?? null,
        activeSessions: structured.active_sessions,
        error: null,
      });
      return true;
    } catch (cause) {
      setState({ error: cause instanceof Error ? cause.message : 'Repository directory unavailable.' });
      return false;
    }
  }


  let liveRefreshScheduled = false;
  function refreshLiveState(domains: string[] = []): void {
    setState('liveRevision', value => value + 1);
    if (liveRefreshScheduled) return;
    liveRefreshScheduled = true;
    queueMicrotask(() => {
      liveRefreshScheduled = false;
      const requested = new Set(domains);
      const all = requested.size === 0;
      const tasks: Promise<unknown>[] = [];

      if (all || requested.has('projects') || requested.has('active_work')) {
        tasks.push(listProjects());
      }
      if (all || requested.has('connection')) {
        tasks.push(loadConnectionHealth(true));
      }
      if (state.view === 'executions' && state.workspacePath && (all || requested.has('runs'))) {
        tasks.push(loadExecutions());
      }
      if (
        (state.view === 'environment' || state.view === 'repository-settings')
        && (all || requested.has('execution'))
      ) {
        tasks.push(loadExecutionEnvironment());
      }
      if (state.view === 'access' && (all || requested.has('network'))) {
        tasks.push(loadNetworkSettings());
      }
      if (state.view === 'capabilities' && (all || requested.has('capabilities'))) {
        tasks.push(loadCapabilities(), loadComponents());
      }
      if (state.view === 'memory') {
        tasks.push(loadRunnerMemory());
      }
      void Promise.allSettled(tasks);
    });
  }

  async function setProjectVisibility(project: string, visible: boolean): Promise<boolean> {
    const runner = state.selectedRunner;
    if (!runner || state.busy) return false;
    setState({ busy: true, error: null, notice: null });
    try {
      await writeProjectVisibility(runner, project, visible);
      setState({
        busy: false,
        notice: visible
          ? `${project} is visible to model repository discovery again.`
          : `${project} is hidden from model repository discovery. Files and registration were preserved.`,
      });
      await listProjects();
      return true;
    } catch (cause) {
      setState({
        busy: false,
        error: cause instanceof Error ? cause.message : 'Repository visibility change failed.',
      });
      return false;
    }
  }

  async function refreshProjects(): Promise<void> {
    if (await listProjects()) navigate(state.view, state.workspacePath, false);
  }

  async function projectsMutation(
    input: ManageProjectsInput,
    notice: string,
  ): Promise<boolean> {
    if (!(await projectsCall(input))) return false;
    if (!(await listProjects())) return false;
    setState({ notice, error: null });
    return true;
  }

  function createProject(project: string, workingDirs: string[]): Promise<boolean> {
    return projectsMutation(
      { action: 'create', project, working_dirs: workingDirs },
      `Registered ${project}.`,
    );
  }

  function deleteProject(project: string): Promise<boolean> {
    return projectsMutation(
      { action: 'delete', project },
      `Removed ${project}.`,
    );
  }

  async function handoffTool<T>(runner: string, name: string, args: object, lease?: string): Promise<T> {
    let outcome: ToolOutcome<T>;
    try { outcome = await callTool<T>(managedPath(runner), name, toArgs(args), { lease }); }
    catch (cause) {
      if (cause instanceof TypeError) throw new SourceUnavailable(`Runner ${runner} is unavailable.`);
      throw cause;
    }
    if (outcome.kind === 'ok' && outcome.structured) return outcome.structured;
    if ((outcome.kind === 'transport' && outcome.status >= 500) || (outcome.kind === 'error' && outcome.code === 'RunnerUnreachable')) {
      throw new SourceUnavailable(`Runner ${runner} is unavailable.`);
    }
    throw new Error(outcome.kind === 'ok' ? 'Runner returned no handoff result.' : outcome.message);
  }

  async function readWorkspaceSyncStatus(): Promise<void> {
    const runner = state.selectedRunner;
    const session = state.repository;
    if (!runner || !session) return;
    try {
      const status = await handoffTool<ManageProjectsOutputRepositorySyncStatus>(runner, 'manage_projects', { action: 'repository_sync_status', project: session.project });
      if (state.repository?.lease === session.lease && state.selectedRunner === runner) setState({ workspaceSyncStatus: status });
    } catch { /* Missing evidence blocks source-unverified continuation; ordinary work remains available. */ }
  }

  async function switchWorkspaceMachine(target: string, allowSourceUnverified = false): Promise<boolean> {
    const source = state.selectedRunner;
    const session = state.repository;
    if (state.busy || state.handoff?.state === 'synchronizing' || !source || !session) return false;
    if (!state.runners.some(runner => runner.slug === target)) {
      setState({ error: 'Target machine is not registered.' });
      return false;
    }
    setState({ busy: true, error: null, handoff: null });
    const inspect = (runner: string, selector: { project: string } | { github_repository: string }) =>
      handoffTool<ManageProjectsOutputRepositorySyncStatus>(runner, 'manage_projects', { action: 'repository_sync_status', ...selector });
    const result = await handoffWorkspace({ source, target, project: session.project, cachedIdentity: state.workspaceSyncStatus, allowSourceUnverified }, {
      inspect,
      fetchRepository: async (runner, project) => { await handoffTool(runner, 'manage_projects', { action: 'fetch_repository', project }); },
      clone: (runner, github_repository) => handoffTool<{ project: string }>(runner, 'manage_projects', { action: 'clone_repository', github_repository }),
      pull: async (runner, project) => { await handoffTool(runner, 'manage_projects', { action: 'pull_repository', project }); },
      pushRepository: async (runner, project) => { await handoffTool(runner, 'manage_projects', { action: 'push_repository', project }); },
      closeSource: async () => {
        await handoffTool(source, 'close_repository', { lease: session.lease }, session.lease);
        setState({ repository: null, activeRepository: null, workspaceSyncStatus: null });
      },
      openTarget: (runner, repository) => handoffTool<OpenRepositoryOutput>(runner, 'open_repository', { repository }),
      progress: reason => setState({ handoff: { state: 'synchronizing', reason, sourceUnverified: allowSourceUnverified } }),
    });
    if (result.state === 'ready' && result.targetSession) {
      clearRunnerContext();
      setState({ selectedRunner: target, repository: result.targetSession, activeRepository: result.targetSession.repository, busy: false, handoff: result, notice: result.reason });
      navigate('overview', result.targetSession.repository, true);
      await Promise.all([listProjects(), loadOnboarding(), loadConnectionHealth(true), readWorkspaceSyncStatus()]);
      return true;
    }
    setState({ busy: false, handoff: result, ...(result.identity ? { workspaceSyncStatus: result.identity } : {}) });
    return false;
  }

  async function openRepository(repository: string, destinationView = 'overview'): Promise<void> {
    if (state.busy || state.handoff?.state === 'synchronizing') return;
    if (state.repository && state.repository.repository !== repository) {
      setState({ error: 'Close this tab\'s existing runtime lease before opening another repository lease.' });
      return;
    }
    if (state.workspacePath !== repository || state.view !== destinationView) {
      navigate(destinationView, repository, true);
    }
    const opened = await request<OpenRepositoryOutput>(
      'open_repository',
      toArgs({ repository }),
      undefined,
      (structured) => {
        if (!structured) return;
        if (state.workspacePath === structured.repository) setState({ runnerMemory: null, executions: [], executionOutput: null });
        setState({
          repository: structured,
          activeRepository: structured.repository,
          historyDetails: {},
          historyDetailLoading: [],
          historyLoading: false,
          historyError: null,
          notice: `Repository lease opened for ${structured.project}.`,
        });
      },
    );
    if (opened) await Promise.all([listProjects(), readWorkspaceSyncStatus()]);
    if (opened && (state.view === 'capabilities' || state.capabilities)) await loadCapabilities();
  }

  async function closeRepository(): Promise<void> {
    if (state.handoff?.state === 'synchronizing') return;
    const lease = state.repository?.lease;
    if (!lease) return;
    const closed = await request<{ closed: true }>(
      'close_repository',
      toArgs({ lease }),
      lease,
      () => undefined,
    );
    if (!closed) return;
    setState({
      repository: null,
      activeRepository: null,
      historyDetails: {},
      historyDetailLoading: [],
      historyLoading: false,
      historyError: null,
      notice: 'Repository lease closed.',
    });
    setState({ runnerMemory: null, executions: [], executionOutput: null });
    await listProjects();
    if (state.view === 'capabilities' || state.capabilities) await loadCapabilities();
  }


  async function repositoryHistoryCall<T>(
    name: 'query_history' | 'read_log_item',
    args: JsonObject,
    lease: string,
  ): Promise<T> {
    const runner = state.selectedRunner;
    if (!runner) throw new Error('Select a Runner first.');
    const outcome = await callTool<T>(managedPath(runner), name, args, { lease });
    if (outcome.kind === 'ok' && outcome.structured) return outcome.structured;
    if (outcome.kind === 'ok') throw new Error(`${name} returned no structured result.`);
    throw new Error(outcome.message);
  }

  function mergeRepositoryTurns(
    newer: OpenRepositoryOutputHistoryTurnsItem[],
    older: OpenRepositoryOutputHistoryTurnsItem[],
  ): OpenRepositoryOutputHistoryTurnsItem[] {
    const seen = new Set<string>();
    return [...newer, ...older].filter(turn => {
      if (seen.has(turn.turn_id)) return false;
      seen.add(turn.turn_id);
      return true;
    });
  }

  async function refreshRepositoryHistory(): Promise<void> {
    const opened = state.repository;
    if (!opened || state.historyLoading) return;
    setState({ historyLoading: true, historyError: null });
    try {
      const page = await repositoryHistoryCall<QueryHistoryOutput>(
        'query_history',
        toArgs({ lease: opened.lease, repository: opened.repository, limit: 20 }),
        opened.lease,
      );
      if (state.repository?.lease !== opened.lease) return;
      const current = state.repository;
      const alreadyPaged = current.history.turns.length > 20;
      const turns = mergeRepositoryTurns(
        page.turns as OpenRepositoryOutputHistoryTurnsItem[],
        current.history.turns,
      );
      setState({
        repository: {
          ...current,
          history: {
            turns,
            has_more: alreadyPaged ? current.history.has_more : page.has_more,
            ...(alreadyPaged
              ? (current.history.next_cursor ? { next_cursor: current.history.next_cursor } : {})
              : (page.next_cursor ? { next_cursor: page.next_cursor } : {})),
          },
        },
        historyError: null,
      });
    } catch (cause) {
      if (state.repository?.lease === opened.lease) {
        setState({ historyError: cause instanceof Error ? cause.message : 'Repository history refresh failed.' });
      }
    } finally {
      if (state.repository?.lease === opened.lease) setState({ historyLoading: false });
    }
  }

  async function loadOlderRepositoryHistory(): Promise<void> {
    const opened = state.repository;
    const cursor = opened?.history.next_cursor;
    if (!opened || !cursor || state.historyLoading) return;
    setState({ historyLoading: true, historyError: null });
    try {
      const page = await repositoryHistoryCall<QueryHistoryOutput>(
        'query_history',
        toArgs({ lease: opened.lease, repository: opened.repository, cursor, limit: 20 }),
        opened.lease,
      );
      if (state.repository?.lease !== opened.lease) return;
      const current = state.repository;
      setState({
        repository: {
          ...current,
          history: {
            turns: mergeRepositoryTurns(
              current.history.turns,
              page.turns as OpenRepositoryOutputHistoryTurnsItem[],
            ),
            has_more: page.has_more,
            ...(page.next_cursor ? { next_cursor: page.next_cursor } : {}),
          },
        },
        historyError: null,
      });
    } catch (cause) {
      if (state.repository?.lease === opened.lease) {
        setState({ historyError: cause instanceof Error ? cause.message : 'Older repository history could not be loaded.' });
      }
    } finally {
      if (state.repository?.lease === opened.lease) setState({ historyLoading: false });
    }
  }

  async function loadRepositoryLogItem(itemId: string): Promise<void> {
    const opened = state.repository;
    if (!opened || state.historyDetails[itemId] || state.historyDetailLoading.includes(itemId)) return;
    setState('historyDetailLoading', values => [...values, itemId]);
    setState({ historyError: null });
    try {
      const detail = await repositoryHistoryCall<ReadLogItemOutput>(
        'read_log_item',
        toArgs({ lease: opened.lease, repository: opened.repository, item_id: itemId }),
        opened.lease,
      );
      if (state.repository?.lease === opened.lease) setState('historyDetails', itemId, detail);
    } catch (cause) {
      if (state.repository?.lease === opened.lease) {
        setState({ historyError: cause instanceof Error ? cause.message : 'Log detail could not be loaded.' });
      }
    } finally {
      setState('historyDetailLoading', values => values.filter(value => value !== itemId));
    }
  }
  async function loadExecutionEnvironment(): Promise<boolean> {
    const runner = state.selectedRunner;
    if (!runner) {
      setState({
        executionEnvironment: null,
        executionEnvironmentConnection: 'idle',
        executionEnvironmentError: null,
        executionEnvironmentAction: null,
      });
      return false;
    }
    setState({
      executionEnvironmentConnection: 'loading',
      executionEnvironmentError: null,
    });
    try {
      const snapshot = await readExecutionEnvironment(runner);
      if (state.selectedRunner !== runner) return false;
      setState({
        executionEnvironment: snapshot,
        executionEnvironmentConnection: 'ready',
        executionEnvironmentError: null,
      });
      return true;
    } catch (cause) {
      if (state.selectedRunner === runner) {
        setState({
          executionEnvironment: null,
          executionEnvironmentConnection: 'idle',
          executionEnvironmentError: cause instanceof Error
            ? cause.message
            : 'Execution environment unavailable.',
        });
      }
      return false;
    }
  }

  async function saveMachineExecutionTarget(target: ExecutionTargetConfig): Promise<boolean> {
    const runner = state.selectedRunner;
    if (!runner || state.executionEnvironmentConnection === 'mutating') return false;
    setState({
      executionEnvironmentConnection: 'mutating',
      executionEnvironmentError: null,
      executionEnvironmentAction: null,
    });
    try {
      const snapshot = await writeExecutionEnvironment(runner, { action: 'set_default', target });
      if (state.selectedRunner !== runner) return false;
      setState({
        executionEnvironment: snapshot,
        executionEnvironmentConnection: 'ready',
        notice: 'Default execution environment saved. Existing runtime leases and running jobs were not changed.',
      });
      return true;
    } catch (cause) {
      setState({
        executionEnvironmentConnection: 'ready',
        executionEnvironmentError: cause instanceof Error
          ? cause.message
          : 'Default execution environment could not be saved.',
      });
      return false;
    }
  }

  async function saveProjectExecutionTarget(
    project: string,
    target?: ExecutionTargetConfig,
  ): Promise<boolean> {
    const runner = state.selectedRunner;
    if (!runner || state.executionEnvironmentConnection === 'mutating') return false;
    setState({
      executionEnvironmentConnection: 'mutating',
      executionEnvironmentError: null,
      executionEnvironmentAction: null,
    });
    try {
      const snapshot = await writeExecutionEnvironment(runner, {
        action: 'set_project',
        project,
        ...(target ? { target } : {}),
      });
      if (state.selectedRunner !== runner) return false;
      setState({
        executionEnvironment: snapshot,
        executionEnvironmentConnection: 'ready',
        notice: 'Repository execution environment saved. Existing runtime leases and running jobs were not changed.',
      });
      return true;
    } catch (cause) {
      setState({
        executionEnvironmentConnection: 'ready',
        executionEnvironmentError: cause instanceof Error
          ? cause.message
          : 'Repository execution environment could not be saved.',
      });
      return false;
    }
  }

  async function runExecutionProviderAction(action: WslProviderAction): Promise<boolean> {
    const runner = state.selectedRunner;
    if (!runner || state.executionEnvironmentConnection === 'mutating') return false;
    setState({
      executionEnvironmentConnection: 'mutating',
      executionEnvironmentError: null,
      executionEnvironmentAction: null,
    });
    try {
      const result = await runWslProviderAction(runner, action);
      if (state.selectedRunner !== runner) return false;
      setState({
        executionEnvironmentConnection: 'ready',
        executionEnvironmentAction: result,
        notice: result.accepted ? result.message : null,
        executionEnvironmentError: null,
      });
      if (action.action === 'start_distribution') {
        // A failed readiness check can still mean WSL successfully transitioned the distro
        // to Running (for example, Git is missing). Refresh so lifecycle state never stays stale.
        await loadExecutionEnvironment();
      }
      return result.accepted;
    } catch (cause) {
      setState({
        executionEnvironmentConnection: 'ready',
        executionEnvironmentError: cause instanceof Error ? cause.message : 'WSL recovery action failed.',
      });
      return false;
    }
  }

  async function reopenWorkspaceRuntime(): Promise<boolean> {
    const repository = state.workspacePath;
    if (!repository || !workspaceLease()) return false;
    await closeRepository();
    if (state.repository) return false;
    await openRepository(repository, 'repository-settings');
    const reopened = workspaceLease() !== null;
    await loadExecutionEnvironment();
    if (reopened) {
      setState({ notice: 'Runtime reopened with the saved execution environment. Existing managed jobs continue on the target captured when they started.' });
    }
    return reopened;
  }

  async function loadRunnerMemory(): Promise<boolean> {
    const runner = state.selectedRunner;
    if (!runner) return false;
    try {
      const snapshot = await readRunnerMemory(runner);
      setState({ runnerMemory: snapshot, error: null });
      return true;
    } catch (cause) {
      setState({ error: cause instanceof Error ? cause.message : 'Runner Memory data unavailable.' });
      return false;
    }
  }

  async function refreshRunnerMemoryAfterMutation(successNotice: string): Promise<void> {
    const refreshed = await loadRunnerMemory();
    if (refreshed) {
      setState({ notice: successNotice });
      return;
    }
    setState({
      notice: `${successNotice} The authoritative Runner Memory reload failed; Developer will retry automatically on the next live state update.`,
    });
  }

  async function recordOrUpdateRunnerMemory(write: RunnerMemoryWrite): Promise<boolean> {
    const content = write.content.trim();
    if (!content) {
      setState({ error: 'Runner Memory content cannot be empty.' });
      return false;
    }
    const tags = write.tags.map(tag => tag.trim()).filter((tag, index, values) =>
      tag.length > 0 && values.indexOf(tag) === index
    );
    const runner = state.selectedRunner;
    if (!runner) return false;
    setState({ busy: true, error: null, notice: null });
    try {
      await writeRunnerMemory(runner, {
        ...(write.id ? { id: write.id } : {}),
        content,
        tags,
      });
      setState({ busy: false });
      const action = write.id ? 'updated' : 'created';
      await refreshRunnerMemoryAfterMutation(`Runner Memory ${action} on ${runner}.`);
      return true;
    } catch (cause) {
      setState({ busy: false, error: cause instanceof Error ? cause.message : 'Runner Memory change failed.' });
      return false;
    }
  }

  async function forgetRunnerMemory(id: string): Promise<boolean> {
    const runner = state.selectedRunner;
    if (!runner) return false;
    setState({ busy: true, error: null, notice: null });
    try {
      await deleteRunnerMemory(runner, id);
      setState({ busy: false });
      await refreshRunnerMemoryAfterMutation(
        `Runner Memory ${id} was permanently deleted from ${runner}.`,
      );
      return true;
    } catch (cause) {
      setState({ busy: false, error: cause instanceof Error ? cause.message : 'Runner Memory deletion failed.' });
      return false;
    }
  }

  async function loadOnboarding(): Promise<boolean> {
    const runner = state.selectedRunner;
    if (!runner || state.onboardingConnection === 'loading') return false;
    setState({ onboardingConnection: 'loading', onboardingError: null });
    try {
      const onboarding = await readOnboarding(runner);
      if (runner !== state.selectedRunner) return false;
      setState({
        onboarding,
        onboardingConnection: 'ready',
        onboardingError: null,
      });
      return true;
    } catch (cause) {
      if (runner !== state.selectedRunner) return false;
      setState({
        onboardingConnection: state.onboarding ? 'ready' : 'idle',
        onboardingError: cause instanceof Error ? cause.message : 'Onboarding state unavailable.',
      });
      return false;
    }
  }

  async function updateOnboardingState(mutation: OnboardingMutation): Promise<boolean> {
    const runner = state.selectedRunner;
    if (!runner || state.onboardingConnection === 'mutating') return false;
    setState({ onboardingConnection: 'mutating', onboardingError: null });
    try {
      const onboarding = await updateOnboarding(runner, mutation);
      if (runner !== state.selectedRunner) return false;
      setState({
        onboarding,
        onboardingConnection: 'ready',
        onboardingError: null,
      });
      return true;
    } catch (cause) {
      if (runner !== state.selectedRunner) return false;
      setState({
        onboardingConnection: state.onboarding ? 'ready' : 'idle',
        onboardingError: null,
        error: cause instanceof Error ? cause.message : 'Onboarding update failed.',
      });
      return false;
    }
  }

  async function loadComponents(): Promise<boolean> {
    const runner = state.selectedRunner;
    const generation = ++componentsGeneration;
    if (!runner) {
      setState({
        components: null,
        componentsConnection: 'idle',
        componentsError: null,
        componentsMutation: null,
      });
      return false;
    }
    setState({
      componentsConnection: 'loading',
      componentsError: null,
      componentsMutation: null,
    });
    try {
      const snapshot = await readComponents(runner);
      if (generation !== componentsGeneration || state.selectedRunner !== runner) return false;
      setState({
        components: snapshot,
        componentsConnection: 'ready',
        componentsError: null,
      });
      return true;
    } catch (cause) {
      if (generation === componentsGeneration && state.selectedRunner === runner) {
        setState({
          components: null,
          componentsConnection: 'idle',
          componentsError: cause instanceof Error ? cause.message : 'Components unavailable.',
        });
      }
      return false;
    }
  }

  async function changeComponent(action: ComponentAction, id?: string): Promise<boolean> {
    const runner = state.selectedRunner;
    if (!runner || state.componentsConnection === 'mutating') return false;
    const generation = ++componentsGeneration;
    setState({
      componentsConnection: 'mutating',
      componentsError: null,
      componentsMutation: null,
      notice: null,
    });
    try {
      const mutation = await mutateComponent(runner, action, id);
      if (generation !== componentsGeneration || state.selectedRunner !== runner) return false;
      const snapshot = await readComponents(runner);
      if (generation !== componentsGeneration || state.selectedRunner !== runner) return false;
      const effect = mutation.changed
        ? mutation.activated.length > 0
          ? `${mutation.activated.length} component(s) activated. Existing work keeps its captured component versions.`
          : 'Component selection updated.'
        : mutation.reused > 0
          ? 'Existing compatible local component files were reused.'
          : 'Components already matched the requested state.';
      setState({
        components: snapshot,
        componentsConnection: 'ready',
        componentsError: null,
        componentsMutation: mutation,
        notice: effect,
      });
      await loadOnboarding();
      return true;
    } catch (cause) {
      if (generation === componentsGeneration && state.selectedRunner === runner) {
        setState({
          componentsConnection: 'ready',
          componentsError: cause instanceof Error ? cause.message : 'Component change failed.',
          componentsMutation: null,
        });
      }
      return false;
    }
  }

  async function loadCapabilities(): Promise<boolean> {
    const runner = state.selectedRunner;
    const generation = ++capabilitiesGeneration;
    if (!runner) {
      setState({
        capabilities: null,
        capabilitiesConnection: 'idle',
        capabilitiesError: null,
        capabilitiesMutation: null,
      });
      return false;
    }
    setState({
      capabilitiesConnection: 'loading',
      capabilitiesError: null,
      capabilitiesMutation: null,
    });
    try {
      const snapshot = await readCapabilities(runner);
      if (generation !== capabilitiesGeneration || state.selectedRunner !== runner) return false;
      setState({
        capabilities: snapshot,
        capabilitiesConnection: 'ready',
        capabilitiesError: null,
      });
      return true;
    } catch (cause) {
      if (generation === capabilitiesGeneration && state.selectedRunner === runner) {
        setState({
          capabilities: null,
          capabilitiesConnection: 'idle',
          capabilitiesError: cause instanceof Error ? cause.message : 'Capabilities unavailable.',
        });
      }
      return false;
    }
  }

  async function changeCapability(operation: OwnerCapabilityOperation, project: string): Promise<boolean> {
    const runner = state.selectedRunner;
    const runnerWide = operation.action !== 'test-mcp';
    if (!runner || (!project && !runnerWide) || state.capabilitiesConnection === 'mutating') return false;
    const generation = ++capabilitiesGeneration;
    setState({
      capabilitiesConnection: 'mutating',
      capabilitiesError: null,
      capabilitiesMutation: null,
      notice: null,
    });
    try {
      const result = await mutateCapability(runner, project, operation);
      if (generation !== capabilitiesGeneration || state.selectedRunner !== runner) return false;
      const snapshot = await readCapabilities(runner);
      if (generation !== capabilitiesGeneration || state.selectedRunner !== runner) return false;
      const effect = runnerWide
        ? result.changed
          ? result.requires_lease_reopen
            ? 'Runner capability settings changed. Existing work keeps its captured capabilities; reopen active work to use the new state.'
            : 'Runner capability settings updated.'
          : 'Runner capability settings already match the requested state.'
        : result.test
          ? `MCP test passed for ${project}: ${result.test.tool_count} tool(s) available through ${result.test.execution_binding} binding${result.test.repository_execution_target ? ` on ${result.test.repository_execution_target}` : ''}.`
          : 'MCP test completed.';
      setState({
        capabilities: snapshot,
        capabilitiesConnection: 'ready',
        capabilitiesError: null,
        capabilitiesMutation: result,
        notice: effect,
      });
      return true;
    } catch (cause) {
      if (generation === capabilitiesGeneration && state.selectedRunner === runner) {
        setState({
          capabilities: null,
          capabilitiesConnection: 'idle',
          capabilitiesError: cause instanceof Error ? cause.message : 'Capability change failed.',
          capabilitiesMutation: null,
        });
      }
      return false;
    }
  }

  let planObserver: AbortController | null = null;
  function stopPlanObservation(): void {
    planObserver?.abort();
    planObserver = null;
    setState({ planConnection: 'idle' });
  }

  async function loadPlan(project = workspaceProject()?.name,
    document = state.planDocument, live = false, exactTask?: string): Promise<boolean> {
    stopPlanObservation();
    const runner = state.selectedRunner;
    if (!runner || !project) return false;
    const observer = new AbortController();
    planObserver = observer;
    if (state.plan?.project !== project || state.plan?.selected !== document) setState({ plan: null });
    setState({ planProject: project, planDocument: document, planConnection: 'loading', planError: null });
    try {
      let snapshot = await readPlan(runner, project, document, observer.signal);
      if (exactTask && !snapshot.tasks.some(task => task.id === exactTask)) {
        // An explicit historical task link may resolve to Shrimp's own archived document.
        // Search only existing native documents, without copying task authority or adding a cap.
        for (const candidate of snapshot.plans) {
          if (candidate.id === document) continue;
          const historical = await readPlan(runner, project, candidate.id, observer.signal);
          if (observer.signal.aborted) return false;
          if (historical.tasks.some(task => task.id === exactTask)) { snapshot = historical; document = candidate.id; break; }
        }
      }
      if (observer.signal.aborted) return false;
      const missing = exactTask && !snapshot.tasks.some(task => task.id === exactTask);
      setState({ plan: snapshot, planDocument: document, planError: missing ? 'The exact linked task is not present in the existing Shrimp plans. No other task was substituted.' : null,
        planConnection: live && document === 'current' ? 'live' : 'history' });
      if (state.view === 'plan' && state.workspacePath && exactTask) {
        const params = new URLSearchParams(location.hash.split('?')[1] ?? ''); params.set('plan', document);
        history.replaceState(null, '', '#workspace?' + params.toString());
      }
      if (live && document === 'current') void observePlan(runner, project, document, snapshot.revision, observer, exactTask);
      return true;
    } catch (cause) {
      if (!observer.signal.aborted) setState({ planConnection: 'paused', planError: cause instanceof Error ? cause.message : 'Plan request failed' });
      return false;
    }
  }

  async function observePlan(runner: string, project: string, document: string, revision: string, observer: AbortController, exactTask?: string): Promise<void> {
    try {
      while (!observer.signal.aborted) {
        const snapshot = await readPlan(runner, project, document, observer.signal, revision);
        if (observer.signal.aborted) return;
        revision = snapshot.revision;
        setState({ plan: snapshot, planConnection: 'live', planError: exactTask && !snapshot.tasks.some(task => task.id === exactTask) ? 'The exact linked task is not present in the existing Shrimp plans. No other task was substituted.' : null });
      }
    } catch (cause) {
      if (!observer.signal.aborted) setState({ planConnection: 'paused', planError: cause instanceof Error ? cause.message : 'Live observation disconnected' });
    }
  }

  let activityObserver: ActivityObserver | null = null;
  let activityObserverLive = false;
  let activityRequest: AbortController | null = null;
  let activityRefresh: AbortController | null = null;
  let activityPaging: AbortController | null = null;
  let activityRefreshQueued = false;
  let activityEpoch = 0;
  function stopActivityObservation(): void {
    activityEpoch += 1;
    activityRequest?.abort();
    activityRequest = null;
    activityRefresh?.abort();
    activityRefresh = null;
    activityPaging?.abort();
    activityPaging = null;
    activityRefreshQueued = false;
    activityObserver?.close();
    activityObserver = null;
    activityObserverLive = false;
  }
  function activityOrientation(snapshot: ActivitySnapshot): ActivityConnection {
    return snapshot.live ? 'live' : 'history';
  }
  function activityFailure(cause: unknown): ActivityConnection {
    return cause instanceof ActivityRequestError ? cause.kind : 'origin-unavailable';
  }
  async function refreshActivity(
    runner: string,
    project: string,
    session: string | null,
    turn: string | null,
    epoch: number,
  ): Promise<void> {
    if (activityRefresh) {
      activityRefreshQueued = true;
      return;
    }
    do {
      activityRefreshQueued = false;
      const request = new AbortController();
      activityRefresh = request;
      try {
        const value = await readActivity(runner, project, request.signal, session, { turn });
        if (request.signal.aborted || epoch !== activityEpoch || !historyConsumer(state.view)) return;
        const activity = mergeRefreshedActivity(state.activity, value);
        setState({
          activity,
          activityConnection: activityOrientation(activity),
          activityError: null,
        });
        if (state.repository?.repository === state.workspacePath && historyView(state.view)) {
          void refreshRepositoryHistory();
        }
        if (!value.live) {
          activityObserver?.close();
          activityObserver = { close() {} };
        }
      } catch (cause) {
        if (!request.signal.aborted && epoch === activityEpoch) {
          setState({
            activityConnection: activityFailure(cause),
            activityError: cause instanceof Error
              ? cause.message
              : 'Repository history refresh failed. The last valid observation is retained.',
          });
        }
      } finally {
        if (activityRefresh === request) activityRefresh = null;
      }
    } while (activityRefreshQueued && epoch === activityEpoch);
  }

  async function loadActivity(
    session: string | null = state.activitySession,
    reconnect = false,
    turn: string | null = state.activityTurn,
  ): Promise<void> {
    const previousSession = state.activitySession;
    const previousTurn = state.activityTurn;
    stopActivityObservation();
    const epoch = activityEpoch;
    const runner = state.selectedRunner;
    const project = workspaceProject()?.name;
    if (!runner || !project || !historyConsumer(state.view)) return;

    const request = new AbortController();
    activityRequest = request;
    // Marks the shared repository-history surface as owned while the initial snapshot is in flight.
    activityObserver = { close() {} };
    setState({
      activitySession: session,
      activityTurn: turn,
      activityError: null,
      activityConnection: reconnect ? 'reconnecting' : 'loading',
    });
    if (
      state.activity?.project !== project
      || (!reconnect && (previousSession !== session || previousTurn !== turn))
    ) {
      setState({ activity: null });
    }

    try {
      const value = await readActivity(runner, project, request.signal, session, { turn });
      if (request.signal.aborted || epoch !== activityEpoch) return;
      activityRequest = null;
      const wantsLiveTail = historyLiveView(state.view);
      setState({
        activity: value,
        activityConnection: wantsLiveTail ? activityOrientation(value) : 'history',
        activityError: null,
      });
      if (!value.live || !wantsLiveTail) {
        activityObserver = { close() {} };
        activityObserverLive = false;
        return;
      }

      const stream = observeActivity(runner, project, session, value.revision, {
        onOpen() {
          if (epoch !== activityEpoch) return;
          setState({ activityConnection: 'live', activityError: null });
        },
        onChanged() {
          if (epoch !== activityEpoch) return;
          void refreshActivity(runner, project, session, turn, epoch);
        },
        onReconnecting() {
          if (epoch !== activityEpoch) return;
          setState({
            activityConnection: 'reconnecting',
            activityError: 'Live repository history is reconnecting. The last valid observation remains visible.',
          });
        },
        onDataIncompatible(error) {
          if (epoch !== activityEpoch) return;
          activityObserver = null;
          activityObserverLive = false;
          setState({
            activityConnection: 'data-incompatible',
            activityError: error.message,
          });
        },
      });
      if (epoch !== activityEpoch) {
        stream.close();
        return;
      }
      activityObserver = stream;
      activityObserverLive = true;
    } catch (cause) {
      if (!request.signal.aborted && epoch === activityEpoch) {
        activityRequest = null;
        activityObserver = null;
        activityObserverLive = false;
        setState({
          activityConnection: activityFailure(cause),
          activityError:
            cause instanceof Error
              ? cause.message
              : 'Repository history is unavailable. The last valid observation is retained.',
        });
      }
    }
  }

  function mergeActivityRows<T>(
    newer: T[],
    older: T[],
    key: (value: T) => string,
  ): T[] {
    const seen = new Set<string>();
    return [...newer, ...older].filter(value => {
      const identity = key(value);
      if (seen.has(identity)) return false;
      seen.add(identity);
      return true;
    });
  }

  function mergeActivityEvents(newer: ActivityEvent[], older: ActivityEvent[]): ActivityEvent[] {
    return mergeActivityRows(newer, older, value => value.event_id)
      .sort((left, right) =>
        left.timestamp - right.timestamp || left.event_id.localeCompare(right.event_id),
      );
  }

  function mergeRefreshedActivity(previous: ActivitySnapshot | null, next: ActivitySnapshot): ActivitySnapshot {
    if (
      !previous
      || previous.project !== next.project
      || previous.selected !== next.selected
      || !next.selected
    ) return next;
    return {
      ...next,
      sessions: mergeActivityRows(next.sessions, previous.sessions, value => value.session_id),
      events: mergeActivityEvents(next.events, previous.events),
      metadata: {
        sessions: mergeActivityRows(next.metadata.sessions, previous.metadata.sessions, value => value.session_id),
        turns: mergeActivityRows(next.metadata.turns, previous.metadata.turns, value => value.turn_id),
      },
      spans: mergeActivityRows(next.spans, previous.spans, value => value.span_id),
      checkpoints: mergeActivityRows(next.checkpoints, previous.checkpoints, value => value.checkpoint_id),
      transport: mergeActivityRows(next.transport, previous.transport, value => value.event_id),
      operations: mergeActivityRows(next.operations, previous.operations, value => value.operation_ref),
      turns: mergeActivityRows(next.turns, previous.turns, value => value.turn_id),
      ending: next.ending ?? previous.ending,
      pagination: {
        sessions: previous.pagination.sessions,
        history: previous.pagination.history,
      },
    };
  }

  async function loadOlderActivitySessions(): Promise<void> {
    const snapshot = state.activity;
    const runner = state.selectedRunner;
    const project = workspaceProject()?.name;
    const cursor = snapshot?.pagination.sessions.next_cursor;
    if (!snapshot || !runner || !project || !cursor || activityPaging) return;
    const epoch = activityEpoch;
    const request = new AbortController();
    activityPaging = request;
    try {
      const page = await readActivity(runner, project, request.signal, snapshot.selected, {
        sessionsCursor: cursor,
        historyLimit: 1,
      });
      if (request.signal.aborted || epoch !== activityEpoch || state.activity !== snapshot) return;
      setState({
        activity: {
          ...snapshot,
          revision: page.revision,
          current: page.current,
          enabled: page.enabled,
          degraded: snapshot.degraded || page.degraded,
          sessions: mergeActivityRows(snapshot.sessions, page.sessions, value => value.session_id),
          pagination: {
            ...snapshot.pagination,
            sessions: page.pagination.sessions,
          },
        },
        activityError: null,
      });
    } catch (cause) {
      if (!request.signal.aborted && epoch === activityEpoch) {
        setState({ activityError: cause instanceof Error ? cause.message : 'Older Work Sessions could not be loaded.' });
      }
    } finally {
      if (activityPaging === request) activityPaging = null;
    }
  }

  async function loadOlderActivityHistory(): Promise<void> {
    const snapshot = state.activity;
    const runner = state.selectedRunner;
    const project = workspaceProject()?.name;
    const cursor = snapshot?.pagination.history.next_cursor;
    if (!snapshot || !snapshot.selected || !runner || !project || !cursor || activityPaging) return;
    const epoch = activityEpoch;
    const request = new AbortController();
    activityPaging = request;
    try {
      const page = await readActivity(runner, project, request.signal, snapshot.selected, {
        historyCursor: cursor,
        sessionLimit: 1,
        turn: state.activityTurn,
      });
      if (request.signal.aborted || epoch !== activityEpoch || state.activity !== snapshot) return;
      setState({
        activity: {
          ...snapshot,
          revision: page.revision,
          current: page.current,
          enabled: page.enabled,
          degraded: snapshot.degraded || page.degraded,
          events: mergeActivityEvents(snapshot.events, page.events),
          metadata: {
            sessions: mergeActivityRows(snapshot.metadata.sessions, page.metadata.sessions, value => value.session_id),
            turns: mergeActivityRows(snapshot.metadata.turns, page.metadata.turns, value => value.turn_id),
          },
          spans: mergeActivityRows(snapshot.spans, page.spans, value => value.span_id),
          checkpoints: mergeActivityRows(snapshot.checkpoints, page.checkpoints, value => value.checkpoint_id),
          transport: mergeActivityRows(snapshot.transport, page.transport, value => value.event_id),
          operations: mergeActivityRows(snapshot.operations, page.operations, value => value.operation_ref),
          turns: mergeActivityRows(snapshot.turns, page.turns, value => value.turn_id),
          ending: snapshot.ending ?? page.ending,
          pagination: {
            ...snapshot.pagination,
            history: page.pagination.history,
          },
        },
        activityError: null,
      });
    } catch (cause) {
      if (!request.signal.aborted && epoch === activityEpoch) {
        setState({ activityError: cause instanceof Error ? cause.message : 'Older repository history could not be loaded.' });
      }
    } finally {
      if (activityPaging === request) activityPaging = null;
    }
  }
  function historyLink(
    view = historyView(state.view) ? state.view : 'console',
    turn = state.activityTurn,
  ): void {
    navigate(view, state.workspacePath, true, {
      turn: turn ?? '',
    });
  }
  function activityLink(task = '', session = state.activitySession): void {
    navigate('console', state.workspacePath, true, {
      task,
      session: session ?? '',
      turn: state.activityTurn ?? '',
    });
  }
  function planLink(task: string): void {
    navigate('plan', state.workspacePath, true, { task, plan: 'current' });
  }
  async function setActivityEnabled(enabled: boolean): Promise<void> {
    const runner = state.selectedRunner, project = workspaceProject()?.name;
    if (!runner || !project) return;
    try {
      await writeActivityEnabled(runner, project, enabled);
      if (state.activity?.project === project) setState('activity', 'enabled', enabled);
      setState({ activityError: null });
    } catch (cause) {
      setState({ activityError: cause instanceof Error ? cause.message : 'Repository history recording setting could not be saved.' });
    }
  }
  function resetHistoryAfterCleanup(): void {
    stopActivityObservation();
    setState({
      activity: null,
      activitySession: null,
      activityTurn: null,
      activityError: null,
    });
    if (state.view === 'repository-settings') {
      void loadActivity(null, false, null);
      return;
    }
    navigate(historyView(state.view) ? state.view : 'console', state.workspacePath, true, {
      session: '',
      turn: '',
    });
  }

  async function removeActivity(): Promise<void> {
    const snapshot = state.activity, runner = state.selectedRunner, project = workspaceProject()?.name;
    if (!runner || !project || !snapshot?.selected || snapshot.project !== project) return;
    if (!window.confirm('Delete this recorded Work Session history? Tasks, code, Runner Memory and managed job output remain available.')) return;
    try {
      await deleteActivity(runner, project, snapshot.selected);
      resetHistoryAfterCleanup();
    } catch (cause) {
      setState({ activityError: cause instanceof Error ? cause.message : 'Delete failed.' });
    }
  }

  async function purgeActivity(request: ActivityPurgeRequest): Promise<number> {
    const runner = state.selectedRunner, project = workspaceProject()?.name;
    if (!runner || !project) return 0;
    const deleted = await purgeActivityHistory(runner, project, request);
    resetHistoryAfterCleanup();
    return deleted;
  }

  async function loadExecutions(): Promise<boolean> {
    const runner = state.selectedRunner;
    const project = workspaceProject()?.name;
    if (!runner || !project) return false;
    setState({ busy: true, error: null });
    try {
      const snapshot = await readRuns(runner, project);
      setState({ executions: snapshot.jobs });
      return true;
    } catch (cause) {
      setState({ error: cause instanceof Error ? cause.message : 'Managed Runs are unavailable.' });
      return false;
    } finally {
      setState({ busy: false });
    }
  }

  async function loadExecutionOutput(jobId: string, offset = 0): Promise<boolean> {
    const runner = state.selectedRunner;
    const project = workspaceProject()?.name;
    if (!runner || !project) return false;
    setState({ busy: true, error: null });
    try {
      const output = await readRunOutput(runner, project, jobId, offset);
      setState({
        executionOutput: {
          jobId: output.job_id,
          text: output.output,
          done: output.done,
        },
      });
      return true;
    } catch (cause) {
      setState({ error: cause instanceof Error ? cause.message : 'Managed Run output is unavailable.' });
      return false;
    } finally {
      setState({ busy: false });
    }
  }

  function getLogs(): Promise<boolean> {
    return request<GetLogsOutput>('get_logs', {}, undefined, (structured) => {
      if (structured) setState({ logs: structured });
    });
  }

  function dismiss(): void {
    setState({ error: null, notice: null });
  }

  const selectedHistorySession = (): string | null =>
    state.activity?.selected ?? state.activitySession;
  const repositoryTurns = (): OpenRepositoryOutputHistoryTurnsItem[] => {
    const turns = state.repository?.history.turns ?? [];
    return state.activityTurn ? turns.filter(turn => turn.turn_id === state.activityTurn) : turns;
  };
  const currentRepositoryHandoff = (): OpenRepositoryOutputHandoff | null =>
    state.repository?.handoff ?? null;
  const latestRepositoryTurn = (): OpenRepositoryOutputHistoryTurnsItem | null =>
    state.repository?.history.turns[0] ?? null;
  const repositoryLogItemDetail = (itemId: string): ReadLogItemOutput | undefined =>
    state.historyDetails[itemId];
  const consoleItems = () =>
    consoleEvents(state.activity?.events ?? [], selectedHistorySession(), state.activityTurn);
  const handoffItems = () =>
    handoffHistory(state.activity?.events ?? [], selectedHistorySession(), state.activityTurn);
  const currentHandoffSummary = () =>
    handoffSummary(state.activity?.events ?? [], selectedHistorySession(), state.activityTurn);
  const findingReportItems = () =>
    findingReports(state.activity?.events ?? [], selectedHistorySession(), state.activityTurn);
  const selectLatestConsoleEvent = () =>
    latestConsoleEvent(state.activity?.events ?? [], selectedHistorySession(), state.activityTurn);
  const selectLatestActiveFinding = () =>
    latestActiveFinding(state.activity?.events ?? [], selectedHistorySession(), state.activityTurn);

  return {
    state,
    navigate,
    restoreNavigation,
    workspaceProject,
    workspaceLease,
    loadRunners,
    credentialsChanged: () => setState('credentialsVersion', version => version + 1),
    refreshLiveState,
    openCredentials: () => navigate('access', null),
    closeCredentials: () => undefined,
    selectRunner,
    switchWorkspaceMachine,
    listProjects, refreshProjects, setProjectVisibility,
    createProject,
    deleteProject,
    openRepository,
    closeRepository,
    loadConnectionHealth,
    loadNetworkSettings,
    runNetworkTest,
    loadExecutionEnvironment,
    saveMachineExecutionTarget,
    saveProjectExecutionTarget,
    runExecutionProviderAction,
    reopenWorkspaceRuntime,
    loadRunnerMemory, recordOrUpdateRunnerMemory, forgetRunnerMemory,
    loadOnboarding, updateOnboardingState,
    loadComponents, changeComponent,
    loadCapabilities, changeCapability,
    loadPlan,
    stopPlanObservation,
    loadActivity, loadOlderActivitySessions, loadOlderActivityHistory, stopActivityObservation,
    refreshRepositoryHistory, loadOlderRepositoryHistory, loadRepositoryLogItem,
    repositoryTurns, currentRepositoryHandoff, latestRepositoryTurn, repositoryLogItemDetail,
    historyLink, activityLink, consoleItems, handoffItems, currentHandoffSummary,
    findingReportItems, selectLatestConsoleEvent, selectLatestActiveFinding,
    planLink, setActivityEnabled, removeActivity, purgeActivity,
    loadExecutions,
    loadExecutionOutput,
    getLogs,
    dismiss,
  };
}

export type AppStore = ReturnType<typeof createAppStore>;
