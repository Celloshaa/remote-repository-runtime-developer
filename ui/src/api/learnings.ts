import { managedPath } from '../app/environment';
import type { DeveloperLearning, LearningList } from '../app/store';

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
    throw new Error(`Learning data unavailable (HTTP ${response.status}).`);
  }
}

export async function readOwnerLearnings(runner: string): Promise<LearningList> {
  const response = await fetch(`${managedPath(runner)}/learnings`, {
    credentials: 'same-origin',
    cache: 'no-store',
  });
  const body = await responseJson(response);
  if (!response.ok) throw new Error(errorMessage(body, 'Learning data unavailable.'));
  return body as LearningList;
}

export async function writeOwnerLearning(
  runner: string,
  write: { id?: string; scope: string; content: string; tags: string[] },
): Promise<DeveloperLearning> {
  const response = await fetch(`${managedPath(runner)}/learnings`, {
    method: 'PUT',
    credentials: 'same-origin',
    cache: 'no-store',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(write),
  });
  const body = await responseJson(response);
  if (!response.ok) throw new Error(errorMessage(body, 'Learning change failed.'));
  const learning = (body as { learning?: DeveloperLearning }).learning;
  if (!learning) throw new Error('Learning change returned no record.');
  return learning;
}

export async function deleteOwnerLearning(runner: string, id: string): Promise<void> {
  const params = new URLSearchParams({ id });
  const response = await fetch(`${managedPath(runner)}/learnings?${params.toString()}`, {
    method: 'DELETE',
    credentials: 'same-origin',
    cache: 'no-store',
  });
  const body = await responseJson(response);
  if (!response.ok) throw new Error(errorMessage(body, 'Learning deletion failed.'));
}
