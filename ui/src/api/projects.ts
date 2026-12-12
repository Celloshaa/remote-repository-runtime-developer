import { managedPath } from '../app/environment';
import type {
  ManageProjectsInputCloneRepository,
  ManageProjectsInputFetchRepository,
  ManageProjectsInputInitializeRepository,
  ManageProjectsInputInspectRepository,
  ManageProjectsInputListRemoteRepositories,
  ManageProjectsInputPullRepository,
  ManageProjectsOutputProjectList,
  ManageProjectsOutputRemoteRepositoryList,
  ManageProjectsOutputRepositoryInspection,
  ManageProjectsOutputRepositoryOperation,
  JsonObject,
} from '../types/contract';

export interface OwnerActiveSession {
  branch?: string;
  workspace_id?: string;
  workspace_root?: string;
  active_turns?: Array<{session_id: string; turn_id?: string; branch?: string; workspace_id: string; state: string; title: string; last_activity: number}>;
  session_id: string;
  title: string;
  project: string;
  repository: string;
  execution_environment: JsonObject;
  execution_label: string;
  client: unknown;
  current_task: JsonObject | null;
  next_action: string;
  state: 'running' | 'deferred' | 'ready';
  started_at: number;
  last_activity: number;
  running: boolean;
  deferred: boolean;
}

export interface OwnerProjectsSnapshot extends ManageProjectsOutputProjectList {
  active_sessions: OwnerActiveSession[];
}

function errorMessage(value: unknown, fallback: string): string {
  if (value !== null && typeof value === 'object' && !Array.isArray(value)) {
    const error = (value as Record<string, unknown>).error;
    if (typeof error === 'string' && error) return error;
  }
  return fallback;
}

async function responseJson(response: Response): Promise<unknown> {
  try {
    return await response.json();
  } catch {
    throw new Error(`Repository directory unavailable (HTTP ${response.status}).`);
  }
}

export async function readOwnerProjects(runner: string): Promise<OwnerProjectsSnapshot> {
  const response = await fetch(`${managedPath(runner)}/projects`, {
    credentials: 'same-origin',
    cache: 'no-store',
  });
  const body = await responseJson(response);
  if (!response.ok) throw new Error(errorMessage(body, 'Repository directory unavailable.'));
  const value = body as ManageProjectsOutputProjectList & { active_sessions?: OwnerActiveSession[] };
  return {
    ...value,
    active_sessions: Array.isArray(value.active_sessions) ? value.active_sessions : [],
  };
}

export async function writeProjectVisibility(
  runner: string,
  project: string,
  visible: boolean,
): Promise<void> {
  const response = await fetch(`${managedPath(runner)}/projects`, {
    method: 'PUT',
    credentials: 'same-origin',
    cache: 'no-store',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ project, visible }),
  });
  const body = await responseJson(response);
  if (!response.ok) throw new Error(errorMessage(body, 'Repository visibility change failed.'));
}
async function postRepositoryAction<T>(runner: string, input: object, fallback: string): Promise<T> {
  const response = await fetch(`${managedPath(runner)}/projects`, {
    method: 'POST',
    credentials: 'same-origin',
    cache: 'no-store',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(input),
  });
  const body = await responseJson(response);
  if (!response.ok) throw new Error(errorMessage(body, fallback));
  return body as T;
}

export async function writeRepositoryRoot(runner: string, repositoryRoot: string): Promise<string> {
  const response = await fetch(`${managedPath(runner)}/projects`, {
    method: 'PUT',
    credentials: 'same-origin',
    cache: 'no-store',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ repository_root: repositoryRoot }),
  });
  const body = await responseJson(response);
  if (!response.ok) throw new Error(errorMessage(body, 'Repository root change failed.'));
  if (body === null || typeof body !== 'object' || Array.isArray(body) || typeof (body as Record<string, unknown>).repository_root !== 'string') {
    throw new Error('Repository root response was invalid.');
  }
  return (body as Record<string, string>).repository_root;
}

export function inspectRepository(runner: string, repository: string): Promise<ManageProjectsOutputRepositoryInspection> {
  const input: ManageProjectsInputInspectRepository = {
    action: 'inspect_repository',
    repository,
  };
  return postRepositoryAction(runner, input, 'Selected folder is not a Git repository.');
}

export function initializeRepository(runner: string, repository: string): Promise<ManageProjectsOutputRepositoryInspection> {
  const input: ManageProjectsInputInitializeRepository = {
    action: 'initialize_repository',
    repository,
  };
  return postRepositoryAction(runner, input, 'Git initialization failed.');
}

export function listRemoteRepositories(runner: string, page = 1, perPage = 50, filter?: string): Promise<ManageProjectsOutputRemoteRepositoryList> {
  const input: ManageProjectsInputListRemoteRepositories = {
    action: 'list_remote_repositories',
    page,
    per_page: perPage,
    ...(filter?.trim() ? { filter: filter.trim() } : {}),
  };
  return postRepositoryAction(runner, input, 'GitHub repository catalog unavailable.');
}

export function cloneRemoteRepository(runner: string, githubRepository: string, project?: string): Promise<ManageProjectsOutputRepositoryOperation> {
  const input: ManageProjectsInputCloneRepository = {
    action: 'clone_repository',
    github_repository: githubRepository,
    ...(project?.trim() ? { project: project.trim() } : {}),
  };
  return postRepositoryAction(runner, input, 'Repository clone failed.');
}

export function fetchRegisteredRepository(runner: string, project: string): Promise<ManageProjectsOutputRepositoryOperation> {
  const input: ManageProjectsInputFetchRepository = { action: 'fetch_repository', project };
  return postRepositoryAction(runner, input, 'Repository fetch failed.');
}

export function pullRegisteredRepository(runner: string, project: string): Promise<ManageProjectsOutputRepositoryOperation> {
  const input: ManageProjectsInputPullRepository = { action: 'pull_repository', project };
  return postRepositoryAction(runner, input, 'Repository pull failed.');
}


export interface RepositoryBranchSummary {
  name: string;
  upstream: string | null;
  current: boolean;
}

export interface RepositoryStatusSummary {
  project: string;
  repository: string;
  branch: string | null;
  upstream: string | null;
  origin: string | null;
  dirty: boolean;
  changes: string[];
  ahead: number | null;
  behind: number | null;
  busy: boolean;
  branches: RepositoryBranchSummary[];
}

export interface RepositoryArtifactResult {
  kind: 'repository_archive' | 'repository_backup';
  format: 'zip' | 'git-bundle';
  path: string;
  scope: string;
}

export function repositoryStatus(runner: string, project: string): Promise<RepositoryStatusSummary> {
  return postRepositoryAction(runner, { action: 'repository_status', project }, 'Repository status unavailable.');
}

export function switchRepositoryBranch(
  runner: string,
  project: string,
  branch: string,
): Promise<RepositoryStatusSummary> {
  return postRepositoryAction(
    runner,
    { action: 'switch_branch', project, branch },
    'Branch switch failed.',
  );
}

export function createRepositoryZip(runner: string, project: string): Promise<RepositoryArtifactResult> {
  return postRepositoryAction(
    runner,
    { action: 'create_zip', project },
    'Repository ZIP creation failed.',
  );
}

export function createRepositoryBackup(runner: string, project: string): Promise<RepositoryArtifactResult> {
  return postRepositoryAction(
    runner,
    { action: 'create_backup', project },
    'Repository backup failed.',
  );
}

export function pushRegisteredRepository(
  runner: string,
  project: string,
): Promise<ManageProjectsOutputRepositoryOperation> {
  return postRepositoryAction(
    runner,
    { action: 'push_repository', project },
    'Repository push failed.',
  );
}

export interface RepositoryPolicy {
  path: '.developer/PROJECT_POLICY.md';
  exists: boolean;
  content: string;
  max_bytes: number;
}

export function readRepositoryPolicy(runner: string, project: string): Promise<RepositoryPolicy> {
  return postRepositoryAction(runner, { action: 'repository_policy', project }, 'Repository Policy unavailable.');
}

export function saveRepositoryPolicy(runner: string, project: string, content: string): Promise<RepositoryPolicy> {
  return postRepositoryAction(runner, { action: 'repository_policy', project, content }, 'Repository Policy save failed.');
}
