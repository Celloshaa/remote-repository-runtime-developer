import { managedPath } from '../app/environment';
export type ExecutionTargetConfig =
  | { kind: 'native' }
  | { kind: 'wsl'; distribution: string };

export type WslProviderState =
  | 'ready'
  | 'no_distribution'
  | 'not_installed'
  | 'restart_required'
  | 'update_required'
  | 'virtualization_unavailable'
  | 'unavailable'
  | 'unsupported';

export type TargetReadiness =
  | 'ready'
  | 'stopped'
  | 'missing_distribution'
  | 'wsl1'
  | 'not_installed'
  | 'restart_required'
  | 'update_required'
  | 'virtualization_unavailable'
  | 'dependency_failure'
  | 'cannot_start'
  | 'unavailable'
  | 'unsupported';

export interface WslDistributionView {
  name: string;
  state: string;
  version: number;
  readiness: TargetReadiness;
  message?: string;
}

export interface WslProviderView {
  state: WslProviderState;
  distributions: WslDistributionView[];
  online_distributions?: string[];
  message?: string;
}

export type ActiveExecutionTargetView =
  | { kind: 'native' }
  | { kind: 'wsl'; distribution: string; repository: string };

export interface ProjectExecutionView {
  project: string;
  repository: string;
  execution_override?: ExecutionTargetConfig;
  effective_target: ExecutionTargetConfig;
  readiness: TargetReadiness;
  readiness_message?: string;
  active_lease: boolean;
  active_target?: ActiveExecutionTargetView;
  requires_reopen: boolean;
  running_jobs: number;
  storage_warning?: 'wsl_tools_on_windows_filesystem' | 'windows_tools_on_wsl_filesystem';
}

export interface ExecutionEnvironmentCapabilities {
  native: boolean;
  wsl: boolean;
  wsl_setup: boolean;
}

export interface ExecutionEnvironmentSnapshot {
  platform: string;
  platform_supported: boolean;
  capabilities: ExecutionEnvironmentCapabilities;
  machine_default: ExecutionTargetConfig;
  wsl: WslProviderView;
  projects: ProjectExecutionView[];
}

export type ExecutionSettingsMutation =
  | { action: 'set_default'; target: ExecutionTargetConfig }
  | { action: 'set_project'; project: string; target?: ExecutionTargetConfig };

export type WslProviderAction =
  | { action: 'start_distribution'; distribution: string }
  | { action: 'install_wsl' }
  | { action: 'install_distribution'; distribution: string }
  | { action: 'update_wsl' }
  | { action: 'convert_distribution'; distribution: string }
  | { action: 'open_distribution'; distribution: string }
  | { action: 'open_windows_features' };

export interface ProviderActionResponse {
  accepted: boolean;
  action: string;
  message: string;
  refresh_required: boolean;
  restart_may_be_required: boolean;
  state?: TargetReadiness;
}

export interface ExecutionJob {
  job_id: string;
  command: string;
  state: string;
  pid: number;
  started_at: number;
  completed_at?: number | null;
  exit_code?: number | null;
  stdout_tail: string;
  stderr_tail: string;
}

export interface RunsSnapshot {
  state: 'jobs';
  jobs: ExecutionJob[];
}

export interface RunOutputSnapshot {
  state: 'output';
  job_id: string;
  offset: number;
  next_offset: number;
  output: string;
  done: boolean;
  job_state: string;
  exit_code?: number | null;
  completed_at?: number | null;
}

function errorMessage(value: unknown, fallback: string): string {
  if (value !== null && typeof value === 'object' && !Array.isArray(value)) {
    const error = (value as Record<string, unknown>).error;
    if (typeof error === 'string' && error) return error;
    const message = (value as Record<string, unknown>).message;
    if (typeof message === 'string' && message) return message;
  }
  return fallback;
}

async function responseJson(response: Response): Promise<unknown> {
  try {
    return await response.json();
  } catch {
    throw new Error(`Execution environment unavailable (HTTP ${response.status}).`);
  }
}

export async function readExecutionEnvironment(runner: string): Promise<ExecutionEnvironmentSnapshot> {
  const response = await fetch(`${managedPath(runner)}/execution`, {
    credentials: 'same-origin',
    cache: 'no-store',
  });
  const body = await responseJson(response);
  if (!response.ok) throw new Error(errorMessage(body, 'Execution environment unavailable.'));
  return body as ExecutionEnvironmentSnapshot;
}

export async function readRuns(
  runner: string,
  project: string,
  offset = 0,
  limit = 50,
): Promise<RunsSnapshot> {
  const params = new URLSearchParams({
    project,
    offset: String(offset),
    limit: String(limit),
  });
  const response = await fetch(`${managedPath(runner)}/runs?${params}`, {
    credentials: 'same-origin',
    cache: 'no-store',
  });
  const body = await responseJson(response);
  if (!response.ok) throw new Error(errorMessage(body, 'Managed Runs are unavailable.'));
  return body as RunsSnapshot;
}

export async function readRunOutput(
  runner: string,
  project: string,
  jobId: string,
  offset = 0,
  maxBytes = 65_536,
  signal?: AbortSignal,
): Promise<RunOutputSnapshot> {
  const params = new URLSearchParams({
    project,
    job: jobId,
    offset: String(offset),
    max_bytes: String(maxBytes),
  });
  const response = await fetch(`${managedPath(runner)}/runs?${params}`, {
    credentials: 'same-origin',
    cache: 'no-store',
    signal,
  });
  const body = await responseJson(response);
  if (!response.ok) throw new Error(errorMessage(body, 'Managed Run output is unavailable.'));
  return body as RunOutputSnapshot;
}

export async function writeExecutionEnvironment(
  runner: string,
  mutation: ExecutionSettingsMutation,
): Promise<ExecutionEnvironmentSnapshot> {
  const response = await fetch(`${managedPath(runner)}/execution`, {
    method: 'PUT',
    credentials: 'same-origin',
    cache: 'no-store',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(mutation),
  });
  const body = await responseJson(response);
  if (!response.ok) throw new Error(errorMessage(body, 'Execution environment setting could not be saved.'));
  return body as ExecutionEnvironmentSnapshot;
}

export async function runWslProviderAction(
  runner: string,
  action: WslProviderAction,
): Promise<ProviderActionResponse> {
  const response = await fetch(`${managedPath(runner)}/execution`, {
    method: 'POST',
    credentials: 'same-origin',
    cache: 'no-store',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(action),
  });
  const body = await responseJson(response);
  if (!response.ok && !(body as ProviderActionResponse).message) {
    throw new Error(errorMessage(body, 'WSL recovery action failed.'));
  }
  return body as ProviderActionResponse;
}
