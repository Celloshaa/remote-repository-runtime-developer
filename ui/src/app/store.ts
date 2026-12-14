import { createStore } from 'solid-js/store';
import { readPlan, type PlanSnapshot } from '../api/plan';
import { callTool } from '../api/mcp';
import type { ContentBlock, ToolFailure, ToolOutcome } from '../api/mcp';
import { readRunners, selectedRunner as ownerSelectedRunner } from '../api/runners';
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
import {
  closeRepositoryTurn,
  deleteRepositoryTurn,
  deleteRepositoryTurns,
  resetRepositoryHandoff,
  readRepositoryHistory,
  readRepositoryLogItem,
  type OwnerRepositoryHistorySnapshot,
  type RepositoryHistorySelector,
} from '../api/history';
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
  repositoryLiveConnection: 'idle' | 'connecting' | 'live' | 'reconnecting';
  error: string | null;
  notice: string | null;
  projects: ManageProjectsOutputProjectListProjectsItem[] | null;
  browser: ManageProjectsOutputProjectListBrowser | null;
  repositoryRoot: string | null;
  githubCredentialConfigured: boolean;
  activeRepository: string | null;
  activeSessions: OwnerActiveSession[];
  repository: OpenRepositoryOutput | null;
  historyRepository: OwnerRepositoryHistorySnapshot | null;
  repositoryConnection: 'idle' | 'opening' | 'ready' | 'error';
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
  historyTurn: string | null;
  historyDetails: Record<string, ReadLogItemOutput | undefined>;
  historyDetailLoading: string[];
  historyBranch: string;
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
    liveRevision: 0, repositoryLiveConnection: 'idle',
    error: null,
    notice: null,
    projects: null,
    browser: null,
    repositoryRoot: null,
    githubCredentialConfigured: false,
    activeRepository: null,
    activeSessions: [],
    repository: null,
    historyRepository: null,
    repositoryConnection: 'idle',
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
    historyTurn: null,
    historyBranch: '', historyDetails: {}, historyDetailLoading: [], historyLoading: false, historyError: null,
  });

  let capabilitiesGeneration = 0;
  let componentsGeneration = 0;

  function clearRepositoryViews(): void {
    capabilitiesGeneration += 1;
    setState({
      plan: null,
      executions: [],
      executionOutput: null,
      historyRepository: null,
      historyTurn: null,
      historyBranch: '', historyDetails: {}, historyDetailLoading: [], historyLoading: false, historyError: null,
    });
  }

  const workspaceProject = () => state.projects?.find(project => project.working_dirs.includes(state.workspacePath ?? ''));
  const activeWorkspace = (repositoryPath = state.workspacePath ?? '') =>
    state.activeSessions.find(session => session.workspace_root === repositoryPath);
  function repositoryHistorySelector(repositoryPath: string): RepositoryHistorySelector | null {
    const project = state.projects?.find(candidate => candidate.working_dirs.includes(repositoryPath));
    if (project) return project.name;
    if (repositoryPath && activeWorkspace(repositoryPath)) return { repository: repositoryPath };
    return null;
  }
  function repositoryHistorySelectorForSnapshot(
    snapshot: OwnerRepositoryHistorySnapshot,
    repositoryPath: string,
  ): RepositoryHistorySelector {
    const project = state.projects?.find(candidate => candidate.working_dirs.includes(repositoryPath));
    return project?.name ?? { repository: snapshot.repository || repositoryPath };
  }
  const workspaceLease = () => state.repository?.repository === state.workspacePath ? state.repository : null;
  const historyView = (view: string): boolean => ['overview', 'console', 'preview', 'handoff'].includes(view);
  let restoredUrl = '';

  function navigate(view: string, repository = state.workspacePath, push = true, context: Record<string, string> = {}): void {
    if (view === 'settings') view = 'environment';
    if (view === 'guidance') view = 'console';
    const previousView = state.view;
    const previousRepository = state.workspacePath;
    const historySurface = ['overview', 'console', 'preview', 'handoff'].includes(view);
    const scoped = [...['overview', 'console', 'preview', 'handoff'], 'plan', 'executions', 'repository-settings'].includes(view);
    const path = repository;

    if (path !== state.workspacePath) {
      stopPlanObservation();
      clearRepositoryViews();
      setState({ planProject: null, planDocument: 'current' });
    }
    if (push) {
      const params = new URLSearchParams({ runner: state.selectedRunner ?? '', view });
      if (path) params.set('repository', path);
      for (const [key,value] of Object.entries(context)) if (value) params.set(key,value);
      if (historySurface && !Object.hasOwn(context, 'turn') && state.historyTurn) params.set('turn', state.historyTurn);
      history.pushState(null, '', '#workspace?' + params.toString());
      restoredUrl = location.href;
    }
    setState({ workspacePath: path, view, error: null, notice: null });
    if ((view !== previousView || path !== previousRepository) && typeof window !== 'undefined') window.scrollTo(0, 0);
    const nativeConsole = view === 'console' && Boolean(path && activeWorkspace(path));
    if (scoped && !workspaceProject() && !nativeConsole) {
      setState({ error: 'This repository is not registered on the selected Runner.' });
      return;
    }
    if (historySurface) {
      const params = new URLSearchParams(location.hash.split('?')[1] ?? '');
      setState({ historyTurn: params.get('turn') });
      if (path) void refreshRepositoryHistory(path, context.conversation || undefined);
    }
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
      if (!desktopAvailable()) {
        void selectRunner(requestedRunner);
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
    const destination = view === 'guidance' ? 'console' : ['home','repositories','connection','environment','access','preferences','settings','help','usage','deployment','overview','plan','console','preview','handoff','executions','repository-settings','memory','capabilities','browser'].includes(view) ? view : 'home';
    restoredUrl = location.href;
    navigate(destination, path, false);
  }

  function clearRunnerContext(): void {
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
      repositoryConnection: 'idle',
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

    let current = state.selectedRunner ?? new URLSearchParams(window.location.hash.split('?')[1] ?? '').get('runner');
    if (!desktopAvailable()) {
      try { current = await ownerSelectedRunner(); }
      catch (cause) {
        setState({busy:false,runnersLoaded:true,error:cause instanceof Error?cause.message:'Runner selection unavailable.'});
        return false;
      }
      const restored = new URLSearchParams(window.location.hash.split('?')[1] ?? '');
      if (restored.get('runner') !== current) {
        restored.set('runner', current);
        restored.delete('repository');
        history.replaceState(null, '', '#workspace?' + restored.toString());
      }
    }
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
    if (!desktopAvailable()) {
      try { await ownerSelectedRunner(slug); }
      catch (cause) {
        setState({error:cause instanceof Error?cause.message:'Runner selection could not be saved.'});
        return false;
      }
    }
    clearRunnerContext();
    setState({ selectedRunner: slug, error: null, notice: `Selected ${slug} in this tab.` });
    navigate(['home', 'environment', 'access', 'preferences', 'connection', 'help', 'deployment', 'usage', 'repositories', 'memory', 'capabilities', 'browser'].includes(state.view) ? state.view : 'home', null);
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

  let connectionHealthInFlight = false;
  async function loadConnectionHealth(background = false): Promise<boolean> {
    const runner = state.selectedRunner;
    if (!runner || connectionHealthInFlight) return false;
    connectionHealthInFlight = true;
    if (!background || state.connectionHealthConnection !== 'ready') {
      setState({ connectionHealthConnection: 'loading' });
    }
    try {
      if (background && !desktopAvailable() && !state.repository) {
        const selected = await ownerSelectedRunner();
        if (selected !== runner) {
          await selectRunner(selected);
          return false;
        }
      }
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
    } finally {
      connectionHealthInFlight = false;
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
  let liveRefreshRunner: string | null = null;
  let liveRefreshDomains = new Set<string>();
  let liveRefreshAll = false;
  function refreshLiveState(domains: string[] = []): void {
    const runner = state.selectedRunner;
    if (runner !== liveRefreshRunner) {
      liveRefreshRunner = runner;
      liveRefreshDomains.clear();
      liveRefreshAll = false;
    }
    domains.forEach(domain => liveRefreshDomains.add(domain));
    liveRefreshAll ||= domains.length === 0;
    if (liveRefreshScheduled) return;
    liveRefreshScheduled = true;
    queueMicrotask(async () => {
      if (liveRefreshRunner !== state.selectedRunner) {
        liveRefreshDomains.clear();
        liveRefreshAll = false;
      }
      while (liveRefreshAll || liveRefreshDomains.size > 0) {
        const requested = liveRefreshDomains;
        const all = liveRefreshAll;
        liveRefreshDomains = new Set();
        liveRefreshAll = false;
        setState('liveRevision', value => value + 1);
        const tasks: Promise<unknown>[] = [];

        if (all || requested.has('projects') || requested.has('active_work')) {
          tasks.push(listProjects());
        }
        if (historyView(state.view) && state.workspacePath) {
          tasks.push(refreshRepositoryHistory());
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
        await Promise.allSettled(tasks);
        if (liveRefreshRunner !== state.selectedRunner) {
          liveRefreshDomains.clear();
          liveRefreshAll = false;
        }
      }
      liveRefreshScheduled = false;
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
        await handoffTool(source, 'close_repository', repositoryCloseArgs(session), session.lease);
        setState({ repository: null, repositoryConnection: 'idle', activeRepository: null, workspaceSyncStatus: null });
      },
      openTarget: (runner, repository) => handoffTool<OpenRepositoryOutput>(runner, 'open_repository', { repository, user_prompt: 'Open this repository in the Developer owner UI.' }),
      progress: reason => setState({ handoff: { state: 'synchronizing', reason, sourceUnverified: allowSourceUnverified } }),
    });
    if (result.state === 'ready' && result.targetSession) {
      if (!repositoryOutputConsistent(result.targetSession)) {
        clearRunnerContext();
        setState({
          selectedRunner: target,
          repositoryConnection: 'error',
          busy: false,
          handoff: result,
          error: 'Target repository open returned inconsistent Conversation/Turn identity.',
          notice: null,
        });
        return false;
      }
      clearRunnerContext();
      setState({
        selectedRunner: target,
        repository: result.targetSession,
        repositoryConnection: 'ready',
        activeRepository: result.targetSession.repository,
        busy: false,
        handoff: result,
        notice: result.reason,
      });
      navigate('overview', result.targetSession.repository, true);
      await Promise.all([listProjects(), loadOnboarding(), loadConnectionHealth(true), readWorkspaceSyncStatus()]);
      return true;
    }
    setState({ busy: false, handoff: result, ...(result.identity ? { workspaceSyncStatus: result.identity } : {}) });
    return false;
  }

  async function openRepository(repository: string, destinationView = 'overview'): Promise<void> {
    if (state.busy || state.handoff?.state === 'synchronizing') return;
    // Owner inspection uses bounded history reads; model Turns belong exclusively to MCP.
    navigate(destinationView, repository);
  }

  async function closeRepository(): Promise<void> {
    if (state.handoff?.state === 'synchronizing') return;
    const opened = state.repository;
    const lease = opened?.lease;
    if (!opened || !lease) return;
    const closed = await request<{ closed: true }>(
      'close_repository',
      repositoryCloseArgs(opened),
      lease,
      () => undefined,
    );
    if (!closed) return;
    setState({
      repository: null,
      repositoryConnection: 'idle',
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

  async function closeActiveWorkTurn(repositoryPath: string, conversationId: string, turnId: string): Promise<boolean> {
    const runner = state.selectedRunner;
    const selector = repositoryHistorySelector(repositoryPath);
    if (!runner || !selector || !conversationId || !turnId) return false;
    try {
      await closeRepositoryTurn(runner, selector, conversationId, turnId);
      await listProjects();
      setState({ notice: 'Turn closed.' });
      return true;
    } catch (cause) {
      setState({ error: cause instanceof Error ? cause.message : 'Turn could not be closed.' });
      throw cause;
    }
  }

  async function closeActiveRepositoryTurn(turnId: string): Promise<boolean> {
    const snapshot = state.historyRepository;
    const runner = state.selectedRunner;
    const repositoryPath = state.workspacePath;
    const target = snapshot?.history.turns.find(turn => turn.turn_id === turnId);
    const conversationId = target?.conversation_id;
    if (!snapshot || !runner || !repositoryPath || !conversationId || state.historyLoading) return false;
    if (target?.status !== 'active') return false;

    // Always take one authoritative snapshot before interrupting an apparently active Turn.
    // A model may have finalized completed_open just before the owner presses Close.
    await refreshRepositoryHistory(repositoryPath, conversationId);
    if (!historyIdentityCurrent(snapshot, runner, repositoryPath) || state.historyError) return false;
    const refreshed = state.historyRepository?.history.turns.find(turn => turn.turn_id === turnId);
    if (!refreshed || refreshed.status !== 'active') return true;

    setState({ historyLoading: true, historyError: null });
    try {
      await closeRepositoryTurn(
        runner,
        repositoryHistorySelectorForSnapshot(snapshot, repositoryPath),
        conversationId,
        turnId,
      );
      if (!historyIdentityCurrent(snapshot, runner, repositoryPath)) return false;
      await reloadRepositoryHistoryAfterMutation(snapshot, runner, repositoryPath);
      return true;
    } catch (cause) {
      if (historyIdentityCurrent(snapshot, runner, repositoryPath)) {
        setState({ historyError: cause instanceof Error ? cause.message : 'Repository Turn could not be closed.' });
      }
      throw cause;
    } finally {
      if (historyIdentityCurrent(snapshot, runner, repositoryPath)) setState({ historyLoading: false });
    }
  }



  function mergeRepositoryTurns(
    newer: OpenRepositoryOutputHistoryTurnsItem[],
    older: OpenRepositoryOutputHistoryTurnsItem[],
  ): OpenRepositoryOutputHistoryTurnsItem[] {
    const order: string[] = [];
    const byId = new Map<string, OpenRepositoryOutputHistoryTurnsItem>();
    for (const turn of [...newer, ...older]) {
      const existing = byId.get(turn.turn_id);
      if (!existing) {
        order.push(turn.turn_id);
        byId.set(turn.turn_id, turn);
        continue;
      }
      // Header refreshes retain requested evidence; newer status/counts/continuation remain authoritative.
      byId.set(turn.turn_id, {
        ...existing,
        hydrated: turn.hydrated || existing.hydrated,
        ...(existing.user_prompt === undefined && turn.user_prompt !== undefined ? { user_prompt: turn.user_prompt } : {}),
        ...(existing.log_items === undefined && turn.log_items !== undefined ? {
          log_items: turn.log_items,
          log_has_more: existing.log_has_more ?? turn.log_has_more,
          log_next_cursor: existing.log_has_more === undefined ? turn.log_next_cursor : existing.log_next_cursor,
        } : {}),
        ...(existing.artifacts === undefined && turn.artifacts !== undefined ? {
          artifacts: turn.artifacts,
          artifact_has_more: existing.artifact_has_more ?? turn.artifact_has_more,
          artifact_next_cursor: existing.artifact_has_more === undefined ? turn.artifact_next_cursor : existing.artifact_next_cursor,
        } : {}),
      });
    }
    return order.map(turnId => byId.get(turnId)!).filter(Boolean).sort((a, b) => b.started_at - a.started_at || b.turn_id.localeCompare(a.turn_id));
  }

  function repositoryOutputConsistent(opened: OpenRepositoryOutput): boolean {
    const activeTurn = opened.history.turns.find(turn => turn.turn_id === opened.turn_id);
    return Boolean(
      opened.conversation.current_turn_id === opened.turn_id
      && activeTurn
      && activeTurn.conversation_id === opened.conversation.conversation_id
    );
  }


  function repositoryCloseArgs(opened: OpenRepositoryOutput): JsonObject {
    const active = opened.history.turns.find(turn => turn.turn_id === opened.turn_id);
    const linked = [...(active?.log_items ?? [])].reverse().find(item => Boolean(item.tool));
    const initialHandoff = opened.handoff
      ? {}
      : {
          goal: `Maintain the current ${opened.project} repository work state.`,
          current_state: 'Repository session is closing from the owner UI before any Handoff update was recorded.',
          completed: [],
          next_actions: [],
          blockers: [],
          verification: [],
          changed_areas: [],
          relevant_artifacts: [],
        };
    const handoffChanged = Object.keys(initialHandoff).length > 0;
    return toArgs({
      lease: opened.lease,
      handoff_delta: initialHandoff,
      next_action: 'Close repository session.',
      ...(linked
        ? {
            review_of: linked.item_id,
            review: {
              finding: '',
              decision: '',
              milestone: '',
              verification: '',
              blocker: '',
              continuation: '',
              handoff_update: handoffChanged ? 'changed' : 'unchanged',
              turn_finalization: 'close',
              runner_memory: 'none',
            },
          }
        : {}),
    });
  }

  function historyIdentityCurrent(
    snapshot: OwnerRepositoryHistorySnapshot,
    runner: string,
    repositoryPath: string,
  ): boolean {
    const current = state.historyRepository;
    const sameRepository = Boolean(
      current
      && state.selectedRunner === runner
      && state.workspacePath === repositoryPath
      && current.project === snapshot.project
    );
    return sameRepository && (
      historyView(state.view)
      || current?.conversation?.conversation_id === snapshot.conversation?.conversation_id
    );
  }

  async function refreshRepositoryHistory(repositoryPath = state.workspacePath ?? '', conversationId?: string): Promise<void> {
    const runner = state.selectedRunner;
    const selector = repositoryHistorySelector(repositoryPath);
    if (!runner || !repositoryPath || !selector || state.historyLoading) return;
    setState({ historyLoading: true, historyError: null });
    try {
      const exactRepository = typeof selector !== 'string';
      const repositoryScope = historyView(state.view) && !exactRepository;
      const selectedConversation = exactRepository
        ? conversationId
          ?? activeWorkspace(repositoryPath)?.session_id
          ?? state.historyRepository?.conversation?.conversation_id
        : repositoryScope
          ? undefined
          : conversationId ?? state.historyRepository?.conversation?.conversation_id;
      const page = await readRepositoryHistory(runner, selector, {
        limit: 10,
        scope: repositoryScope ? 'repository' : 'conversation',
        branch: repositoryScope ? state.historyBranch || undefined : undefined,
        conversationId: selectedConversation,
      });
      if (state.selectedRunner !== runner || state.workspacePath !== repositoryPath) return;
      const current = state.historyRepository;
      if (
        current
        && current.project === page.project
        && (repositoryScope || current.conversation?.conversation_id === page.conversation?.conversation_id)
      ) {
        const alreadyPaged = current.history.turns.length > 10;
        setState({
          historyRepository: {
            ...page,
            history: {
              turns: mergeRepositoryTurns(page.history.turns, current.history.turns),
              has_more: alreadyPaged ? current.history.has_more : page.history.has_more,
              ...(alreadyPaged
                ? (current.history.next_cursor ? { next_cursor: current.history.next_cursor } : {})
                : (page.history.next_cursor ? { next_cursor: page.history.next_cursor } : {})),
            },
          },
          historyError: null,
        });
      } else {
        setState({
          historyRepository: page,
          historyDetails: {},
          historyDetailLoading: [],
          historyError: null,
        });
      }
    } catch (cause) {
      if (state.selectedRunner === runner && state.workspacePath === repositoryPath) {
        setState({ historyError: cause instanceof Error ? cause.message : 'Repository history refresh failed.' });
      }
    } finally {
      if (state.selectedRunner === runner && state.workspacePath === repositoryPath) setState({ historyLoading: false });
    }
  }

  async function filterRepositoryHistory(branch: string): Promise<void> {
    if (state.historyLoading) return;
    setState({historyBranch: branch.trim(), historyRepository: null, historyTurn: null});
    await refreshRepositoryHistory();
  }

  async function loadOlderRepositoryHistory(): Promise<void> {
    const snapshot = state.historyRepository;
    const runner = state.selectedRunner;
    const repositoryPath = state.workspacePath;
    const cursor = snapshot?.history.next_cursor;
    if (!snapshot || !runner || !repositoryPath || !cursor || state.historyLoading) return;
    setState({ historyLoading: true, historyError: null });
    try {
      const selector = repositoryHistorySelectorForSnapshot(snapshot, repositoryPath);
      const repositoryScope = historyView(state.view) && typeof selector === 'string';
      const page = await readRepositoryHistory(runner, selector, {
        scope: repositoryScope ? 'repository' : 'conversation',
        branch: repositoryScope ? state.historyBranch || undefined : undefined,
        conversationId: repositoryScope ? undefined : snapshot.conversation?.conversation_id,
        cursor,
        limit: 10,
      });
      const current = state.historyRepository;
      if (!current || !historyIdentityCurrent(snapshot, runner, repositoryPath)) return;
      setState({
        historyRepository: {
          ...current,
          history: {
            turns: mergeRepositoryTurns(current.history.turns, page.history.turns),
            has_more: page.history.has_more,
            ...(page.history.next_cursor ? { next_cursor: page.history.next_cursor } : {}),
          },
        },
        historyError: null,
      });
    } catch (cause) {
      if (historyIdentityCurrent(snapshot, runner, repositoryPath)) {
        setState({ historyError: cause instanceof Error ? cause.message : 'Older repository history could not be loaded.' });
      }
    } finally {
      if (historyIdentityCurrent(snapshot, runner, repositoryPath)) setState({ historyLoading: false });
    }
  }

  async function loadRepositoryLogItem(itemId: string): Promise<void> {
    const snapshot = state.historyRepository;
    const runner = state.selectedRunner;
    const repositoryPath = state.workspacePath;
    if (!snapshot || !runner || !repositoryPath || state.historyDetails[itemId] || state.historyDetailLoading.includes(itemId)) return;
    setState('historyDetailLoading', values => [...values, itemId]);
    setState({ historyError: null });
    try {
      const detail = await readRepositoryLogItem(runner, repositoryHistorySelectorForSnapshot(snapshot, repositoryPath), itemId);
      if (historyIdentityCurrent(snapshot, runner, repositoryPath)
        && state.historyRepository?.history.turns.some(turn => turn.log_items?.some(item => item.item_id === itemId))) {
        setState('historyDetails', itemId, detail);
      }
    } catch (cause) {
      if (historyIdentityCurrent(snapshot, runner, repositoryPath)) {
        setState({ historyError: cause instanceof Error ? cause.message : 'Log detail could not be loaded.' });
      }
    } finally {
      if (historyIdentityCurrent(snapshot, runner, repositoryPath)) {
        setState('historyDetailLoading', values => values.filter(value => value !== itemId));
      }
    }
  }

  function updateRepositoryTurn(
    snapshot: OwnerRepositoryHistorySnapshot,
    runner: string,
    repositoryPath: string,
    turnId: string,
    update: (turn: OpenRepositoryOutputHistoryTurnsItem) => OpenRepositoryOutputHistoryTurnsItem,
  ): void {
    const current = state.historyRepository;
    if (!current || !historyIdentityCurrent(snapshot, runner, repositoryPath)) return;
    setState({
      historyRepository: {
        ...current,
        history: {
          ...current.history,
          turns: current.history.turns.map(turn => turn.turn_id === turnId ? update(turn) : turn),
        },
      },
    });
  }

  async function loadRepositoryTurn(turnId: string, view?: 'prompt' | 'logs' | 'artifacts' | 'final_state'): Promise<void> {
    const snapshot = state.historyRepository;
    const runner = state.selectedRunner;
    const repositoryPath = state.workspacePath;
    if (!snapshot || !runner || !repositoryPath) return;
    const existing = snapshot.history.turns.find(turn => turn.turn_id === turnId);
    // Deep links carry the exact Conversation identity; never guess across Turns.
    const conversationId = existing?.conversation_id
      ?? new URLSearchParams(location.hash.split('?')[1] ?? '').get('conversation');
    if (!conversationId) {
      setState({ historyError: 'This Turn link is incomplete. Open the Turn from Console.' });
      return;
    }
    setState({ historyError: null });
    try {
      const page = await readRepositoryHistory(runner, repositoryHistorySelectorForSnapshot(snapshot, repositoryPath), {
        conversationId,
        turnId,
        view: view ?? 'details',
        logLimit: 20,
        artifactLimit: 20,
      });
      if (!historyIdentityCurrent(snapshot, runner, repositoryPath)) return;
      const hydrated = page.history.turns[0];
      if (!hydrated || hydrated.turn_id !== turnId || hydrated.conversation_id !== conversationId) {
        throw new Error('Targeted Turn hydration returned inconsistent Conversation/Turn identity.');
      }
      if (!existing) {
        if (state.historyTurn !== turnId) return;
        setState({ historyRepository: { ...state.historyRepository!, history: {
          ...state.historyRepository!.history,
          turns: mergeRepositoryTurns([{ ...hydrated, hydrated: view === undefined }], state.historyRepository!.history.turns),
        } } });
      } else {
        updateRepositoryTurn(snapshot, runner, repositoryPath, turnId, current => ({ ...current, ...hydrated, metadata: { ...current.metadata, ...hydrated.metadata }, hydrated: current.hydrated || view === undefined }));
      }
    } catch (cause) {
      if (historyIdentityCurrent(snapshot, runner, repositoryPath)) {
        setState({ historyError: cause instanceof Error ? cause.message : 'Repository Turn could not be loaded.' });
      }
    }
  }

  async function openRepositorySourceTurn(turnId: string, conversationId: string): Promise<void> {
    const snapshot = state.historyRepository;
    const runner = state.selectedRunner;
    const repositoryPath = state.workspacePath;
    if (!snapshot || !runner || !repositoryPath) return;
    historyLink('console', turnId, conversationId);
    try {
      const page = await readRepositoryHistory(runner, repositoryHistorySelectorForSnapshot(snapshot, repositoryPath), {
        conversationId, turnId, view: 'details', logLimit: 20, artifactLimit: 20,
      });
      if (!historyIdentityCurrent(snapshot, runner, repositoryPath)) return;
      const turn = page.history.turns[0];
      if (!turn || turn.turn_id !== turnId || turn.conversation_id !== conversationId) {
        throw new Error('Source Turn returned inconsistent Conversation/Turn identity.');
      }
      const current = state.historyRepository!;
      setState({ historyRepository: { ...current, history: { ...current.history,
        turns: mergeRepositoryTurns([{ ...turn, hydrated: true }], current.history.turns),
      } } });
    } catch (cause) {
      if (historyIdentityCurrent(snapshot, runner, repositoryPath)) {
        setState({ historyError: cause instanceof Error ? cause.message : 'Source Turn could not be loaded.' });
      }
    }
  }

  async function refreshRepositoryTurn(turnId: string): Promise<number> {
    const snapshot = state.historyRepository;
    const runner = state.selectedRunner;
    const repositoryPath = state.workspacePath;
    const existing = snapshot?.history.turns.find(turn => turn.turn_id === turnId);
    if (!snapshot || !runner || !repositoryPath || !existing || existing.log_items === undefined) return 0;

    const knownLogIds = new Set((existing.log_items ?? []).map(item => item.item_id));
    try {
      const options = {
        conversationId: existing.conversation_id,
        turnId,
        view: 'logs' as const,
        logLimit: 20,
        artifactLimit: 20,
      };
      const page = await readRepositoryHistory(runner, repositoryHistorySelectorForSnapshot(snapshot, repositoryPath), options);
      if (!historyIdentityCurrent(snapshot, runner, repositoryPath)) return 0;
      const fresh = page.history.turns[0];
      if (!fresh || fresh.turn_id !== turnId || fresh.conversation_id !== existing.conversation_id) {
        throw new Error('Live Turn refresh returned inconsistent Conversation/Turn identity.');
      }
      const incoming = [...(fresh.log_items ?? [])];
      const direct = state.connectionHealth?.runner === runner && state.connectionHealth?.transport === 'server';
      let cursor = fresh.log_next_cursor;
      let reachedKnown = incoming.some(item => knownLogIds.has(item.item_id));
      while (direct && cursor && !reachedKnown) {
        const older = await readRepositoryHistory(runner, repositoryHistorySelectorForSnapshot(snapshot, repositoryPath), { ...options, logCursor: cursor });
        if (!historyIdentityCurrent(snapshot, runner, repositoryPath)) return 0;
        const olderTurn = older.history.turns[0];
        if (!olderTurn || olderTurn.turn_id !== turnId || olderTurn.conversation_id !== existing.conversation_id) {
          throw new Error('Live Turn catch-up returned inconsistent Conversation/Turn identity.');
        }
        const olderItems = olderTurn.log_items ?? [];
        incoming.push(...olderItems);
        reachedKnown = olderItems.some(item => knownLogIds.has(item.item_id));
        if (olderTurn.log_next_cursor === cursor) throw new Error('Live Turn catch-up cursor did not advance.');
        cursor = olderTurn.log_next_cursor;
      }
      const newLogCount = incoming.filter(item => !knownLogIds.has(item.item_id)).length;
      updateRepositoryTurn(snapshot, runner, repositoryPath, turnId, currentTurn => {
        const logSeen = new Set<string>();
        const logItems = [...(currentTurn.log_items ?? []), ...incoming]
          .filter(item => !logSeen.has(item.item_id) && Boolean(logSeen.add(item.item_id)))
          .sort((left, right) => left.ordinal - right.ordinal);
        const preserveOlderLogs = direct ? reachedKnown : (currentTurn.log_items?.length ?? 0) > (fresh.log_items?.length ?? 0);
        return {
          ...currentTurn,
          ...fresh,
          hydrated: currentTurn.hydrated,
          metadata: { ...currentTurn.metadata, ...fresh.metadata },
          log_items: logItems,
          log_has_more: preserveOlderLogs ? currentTurn.log_has_more : Boolean(cursor),
          log_next_cursor: preserveOlderLogs ? currentTurn.log_next_cursor : cursor,
        };
      });
      return newLogCount;
    } catch (cause) {
      if (historyIdentityCurrent(snapshot, runner, repositoryPath)) {
        setState({ historyError: cause instanceof Error ? cause.message : 'Live Turn refresh failed.' });
      }
      return 0;
    }
  }

  async function reloadRepositoryHistoryAfterMutation(
    snapshot: OwnerRepositoryHistorySnapshot,
    runner: string,
    repositoryPath: string,
  ): Promise<void> {
    const selector = repositoryHistorySelectorForSnapshot(snapshot, repositoryPath);
    const repositoryScope = historyView(state.view) && typeof selector === 'string';
    const page = await readRepositoryHistory(runner, selector, {
      scope: repositoryScope ? 'repository' : 'conversation',
      conversationId: repositoryScope ? undefined : snapshot.conversation?.conversation_id,
      limit: 10,
    });
    if (!historyIdentityCurrent(snapshot, runner, repositoryPath)) return;
    const selectedTurn = state.historyTurn;
    const selectedStillExists = Boolean(
      selectedTurn && page.history.turns.some(turn => turn.turn_id === selectedTurn),
    );
    setState({
      historyRepository: page,
      historyDetails: {},
      historyDetailLoading: [],
      historyTurn: selectedStillExists ? selectedTurn : null,
      historyError: null,
    });
  }

  async function deleteRepositoryHistoryTurn(turnId: string): Promise<number> {
    const snapshot = state.historyRepository;
    const runner = state.selectedRunner;
    const repositoryPath = state.workspacePath;
    const target = snapshot?.history.turns.find(turn => turn.turn_id === turnId);
    const conversationId = target?.conversation_id;
    if (!snapshot || !runner || !repositoryPath || !conversationId || state.historyLoading) return 0;
    if (target?.status === 'active') {
      throw new Error('Close this active Turn before deleting it.');
    }
    setState({ historyLoading: true, historyError: null });
    try {
      const result = await deleteRepositoryTurn(runner, snapshot.project, conversationId, turnId);
      if (!historyIdentityCurrent(snapshot, runner, repositoryPath)) return result.deleted;
      await reloadRepositoryHistoryAfterMutation(snapshot, runner, repositoryPath);
      return result.deleted;
    } catch (cause) {
      if (historyIdentityCurrent(snapshot, runner, repositoryPath)) {
        setState({ historyError: cause instanceof Error ? cause.message : 'Repository Turn could not be deleted.' });
      }
      throw cause;
    } finally {
      if (historyIdentityCurrent(snapshot, runner, repositoryPath)) setState({ historyLoading: false });
    }
  }

  async function clearRepositoryHistoryTurns(): Promise<number> {
    const snapshot = state.historyRepository;
    const runner = state.selectedRunner;
    const repositoryPath = state.workspacePath;
    if (!snapshot || !runner || !repositoryPath || state.historyLoading) return 0;
    setState({ historyLoading: true, historyError: null });
    try {
      const result = await deleteRepositoryTurns(runner, snapshot.project);
      if (!historyIdentityCurrent(snapshot, runner, repositoryPath)) return result.deleted;
      await reloadRepositoryHistoryAfterMutation(snapshot, runner, repositoryPath);
      return result.deleted;
    } catch (cause) {
      if (historyIdentityCurrent(snapshot, runner, repositoryPath)) {
        setState({ historyError: cause instanceof Error ? cause.message : 'Repository Turns could not be cleared.' });
      }
      throw cause;
    } finally {
      if (historyIdentityCurrent(snapshot, runner, repositoryPath)) setState({ historyLoading: false });
    }
  }

  async function resetRepositoryHistoryHandoff(): Promise<boolean> {
    const snapshot = state.historyRepository;
    const runner = state.selectedRunner;
    const repositoryPath = state.workspacePath;
    if (!snapshot || !runner || !repositoryPath || state.historyLoading) return false;
    setState({ historyLoading: true, historyError: null });
    try {
      const result = await resetRepositoryHandoff(runner, snapshot.project);
      if (!historyIdentityCurrent(snapshot, runner, repositoryPath)) return result.deleted > 0;
      setState({
        historyRepository: { ...state.historyRepository!, handoff: result.handoff },
        notice: 'Repository Handoff reset. Turn history is unchanged.',
      });
      return true;
    } catch (cause) {
      if (historyIdentityCurrent(snapshot, runner, repositoryPath)) {
        setState({ historyError: cause instanceof Error ? cause.message : 'Repository Handoff could not be reset.' });
      }
      throw cause;
    } finally {
      if (historyIdentityCurrent(snapshot, runner, repositoryPath)) setState({ historyLoading: false });
    }
  }

  async function loadOlderRepositoryTurnLogs(turnId: string): Promise<void> {
    const snapshot = state.historyRepository;
    const runner = state.selectedRunner;
    const repositoryPath = state.workspacePath;
    const turn = snapshot?.history.turns.find(candidate => candidate.turn_id === turnId);
    const cursor = turn?.log_next_cursor;
    if (!snapshot || !runner || !repositoryPath || !turn || !cursor || state.historyLoading) return;
    setState({ historyLoading: true, historyError: null });
    try {
      const page = await readRepositoryHistory(runner, repositoryHistorySelectorForSnapshot(snapshot, repositoryPath), {
        conversationId: turn.conversation_id,
        turnId,
        view: 'logs',
        logCursor: cursor,
        logLimit: 20,
        artifactLimit: 1,
      });
      if (!historyIdentityCurrent(snapshot, runner, repositoryPath)) return;
      const older = page.history.turns[0];
      if (!older || older.turn_id !== turnId) throw new Error('Older log page returned the wrong Turn.');
      updateRepositoryTurn(snapshot, runner, repositoryPath, turnId, currentTurn => {
        const seen = new Set<string>();
        const logItems = [...(older.log_items ?? []), ...(currentTurn.log_items ?? [])]
          .filter(item => !seen.has(item.item_id) && Boolean(seen.add(item.item_id)))
          .sort((left, right) => left.ordinal - right.ordinal);
        return {
          ...currentTurn,
          log_items: logItems,
          log_has_more: older.log_has_more,
          log_next_cursor: older.log_next_cursor,
        };
      });
    } catch (cause) {
      if (historyIdentityCurrent(snapshot, runner, repositoryPath)) {
        setState({ historyError: cause instanceof Error ? cause.message : 'Older log page could not be loaded.' });
      }
    } finally {
      if (historyIdentityCurrent(snapshot, runner, repositoryPath)) setState({ historyLoading: false });
    }
  }

  async function loadOlderRepositoryTurnArtifacts(turnId: string): Promise<void> {
    const snapshot = state.historyRepository;
    const runner = state.selectedRunner;
    const repositoryPath = state.workspacePath;
    const turn = snapshot?.history.turns.find(candidate => candidate.turn_id === turnId);
    const cursor = turn?.artifact_next_cursor;
    if (!snapshot || !runner || !repositoryPath || !turn || !cursor || state.historyLoading) return;
    setState({ historyLoading: true, historyError: null });
    try {
      const page = await readRepositoryHistory(runner, repositoryHistorySelectorForSnapshot(snapshot, repositoryPath), {
        conversationId: turn.conversation_id,
        turnId,
        view: 'artifacts',
        logLimit: 1,
        artifactCursor: cursor,
        artifactLimit: 20,
      });
      if (!historyIdentityCurrent(snapshot, runner, repositoryPath)) return;
      const older = page.history.turns[0];
      if (!older || older.turn_id !== turnId) throw new Error('Older Artifact page returned the wrong Turn.');
      updateRepositoryTurn(snapshot, runner, repositoryPath, turnId, currentTurn => {
        const seen = new Set<string>();
        const artifacts = [...(older.artifacts ?? []), ...(currentTurn.artifacts ?? [])]
          .filter(item => !seen.has(item.artifact_id) && Boolean(seen.add(item.artifact_id)))
          .sort((left, right) => left.ordinal - right.ordinal);
        return {
          ...currentTurn,
          artifacts,
          artifact_has_more: older.artifact_has_more,
          artifact_next_cursor: older.artifact_next_cursor,
        };
      });
    } catch (cause) {
      if (historyIdentityCurrent(snapshot, runner, repositoryPath)) {
        setState({ historyError: cause instanceof Error ? cause.message : 'Older Artifact page could not be loaded.' });
      }
    } finally {
      if (historyIdentityCurrent(snapshot, runner, repositoryPath)) setState({ historyLoading: false });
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

  function historyLink(
    view = historyView(state.view) ? state.view : 'console',
    turn = state.historyTurn,
    conversationId = state.historyRepository?.history.turns.find(item => item.turn_id === turn)?.conversation_id,
  ): void {
    navigate(view, state.workspacePath, true, { turn: turn ?? '', conversation: turn ? conversationId ?? '' : '' });
  }

  function planLink(task: string): void {
    navigate('plan', state.workspacePath, true, { task, plan: 'current' });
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

  const repositoryTurns = (): OpenRepositoryOutputHistoryTurnsItem[] => {
    const turns = state.historyRepository?.history.turns ?? [];
    return state.historyTurn ? turns.filter(turn => turn.turn_id === state.historyTurn) : turns;
  };
  const currentRepositoryHistorySelector = (): RepositoryHistorySelector | null => {
    const snapshot = state.historyRepository;
    const repositoryPath = state.workspacePath;
    return snapshot && repositoryPath
      ? repositoryHistorySelectorForSnapshot(snapshot, repositoryPath)
      : null;
  };
  const currentRepositoryHandoff = (): OpenRepositoryOutputHandoff | null =>
    state.historyRepository?.handoff ?? null;
  const latestRepositoryTurn = (): OpenRepositoryOutputHistoryTurnsItem | null =>
    state.historyRepository?.history.turns[0] ?? null;
  const repositoryLogItemDetail = (itemId: string): ReadLogItemOutput | undefined =>
    state.historyDetails[itemId];

  return {
    state,
    navigate,
    restoreNavigation,
    workspaceProject,
    workspaceLease,
    loadRunners,
    credentialsChanged: () => setState('credentialsVersion', version => version + 1),
    refreshLiveState,
    repositoryChanged: () => setState('liveRevision', value => value + 1),
    setRepositoryLiveConnection: (value: AppState['repositoryLiveConnection']) => setState('repositoryLiveConnection', value),
    openCredentials: () => navigate('access', null),
    closeCredentials: () => undefined,
    selectRunner,
    switchWorkspaceMachine,
    listProjects, refreshProjects, setProjectVisibility,
    createProject,
    deleteProject,
    openRepository,
    closeRepository,
    closeActiveWorkTurn,
    closeActiveRepositoryTurn,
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
    filterRepositoryHistory, refreshRepositoryHistory, refreshRepositoryTurn, deleteRepositoryHistoryTurn, clearRepositoryHistoryTurns, resetRepositoryHistoryHandoff, loadOlderRepositoryHistory, loadRepositoryTurn, loadOlderRepositoryTurnLogs, loadOlderRepositoryTurnArtifacts, loadRepositoryLogItem,
    repositoryTurns, currentRepositoryHistorySelector, currentRepositoryHandoff, latestRepositoryTurn, repositoryLogItemDetail,
    historyLink, openRepositorySourceTurn, planLink,
    loadExecutions,
    loadExecutionOutput,
    getLogs,
    dismiss,
  };
}

export type AppStore = ReturnType<typeof createAppStore>;
