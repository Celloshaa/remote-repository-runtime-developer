import { managedPath } from '../app/environment';

export type WorkersAiAccount = { account_id: string };
export type WorkersAiSettings = {
  primary: WorkersAiAccount;
  backups: WorkersAiAccount[];
  state: 'draft' | 'active_primary_only' | 'active_with_backup';
};

interface WorkersAiResponse {
  settings?: WorkersAiSettings;
  error?: string;
}

export async function workersAiSettings(runner: string, save?: WorkersAiSettings): Promise<WorkersAiSettings> {
  const response = await fetch(`${managedPath(runner)}/workers-ai`, {
    credentials: 'same-origin',
    cache: 'no-store',
    ...(save ? {
      method: 'PUT',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(save),
    } : {}),
  });
  let body: WorkersAiResponse;
  try {
    body = await response.json() as WorkersAiResponse;
  } catch {
    throw new Error('Workers AI settings are temporarily unavailable. Try saving again.');
  }
  if (!response.ok || !body.settings) {
    throw new Error(body.error ?? 'Workers AI settings unavailable');
  }
  return body.settings;
}
