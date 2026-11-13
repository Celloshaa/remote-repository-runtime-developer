import { managedPath } from '../app/environment';
import type { RunnerMemory, RunnerMemoryList } from '../app/store';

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
    throw new Error(`Runner Memory data unavailable (HTTP ${response.status}).`);
  }
}

export async function readRunnerMemory(runner: string): Promise<RunnerMemoryList> {
  const response = await fetch(`${managedPath(runner)}/memory`, {
    credentials: 'same-origin',
    cache: 'no-store',
  });
  const body = await responseJson(response);
  if (!response.ok) throw new Error(errorMessage(body, 'Runner Memory data unavailable.'));
  return body as RunnerMemoryList;
}

export async function writeRunnerMemory(
  runner: string,
  write: { id?: string; content: string; tags: string[] },
): Promise<RunnerMemory> {
  const response = await fetch(`${managedPath(runner)}/memory`, {
    method: 'PUT',
    credentials: 'same-origin',
    cache: 'no-store',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(write),
  });
  const body = await responseJson(response);
  if (!response.ok) throw new Error(errorMessage(body, 'Runner Memory change failed.'));
  const memory = (body as { memory?: RunnerMemory }).memory;
  if (!memory) throw new Error('Runner Memory change returned no record.');
  return memory;
}

export async function deleteRunnerMemory(runner: string, id: string): Promise<void> {
  const params = new URLSearchParams({ id });
  const response = await fetch(`${managedPath(runner)}/memory?${params.toString()}`, {
    method: 'DELETE',
    credentials: 'same-origin',
    cache: 'no-store',
  });
  const body = await responseJson(response);
  if (!response.ok) throw new Error(errorMessage(body, 'Runner Memory deletion failed.'));
}
