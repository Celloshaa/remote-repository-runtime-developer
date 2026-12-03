import {managedPath} from '../app/environment';

export interface Preview {
  id: string;
  kind: 'browser' | 'local_app';
  public_url: string;
  local_url: string;
  title: string;
  job: string;
  target_id?: string;
  repository?: string;
  project?: string;
  work_session?: string;
  state: 'open' | 'closed';
}

export async function readPreviews(runner: string, project?: string, signal?: AbortSignal): Promise<Preview[]> {
  const query = project ? `?project=${encodeURIComponent(project)}` : '';
  const response = await fetch(`${managedPath(runner)}/previews${query}`, {
    credentials: 'same-origin', cache: 'no-store', signal,
  });
  if (response.status === 409 || response.status === 404) return [];
  if (!response.ok) throw new Error('Previews could not be loaded.');
  const value = await response.json() as {previews?: Preview[]};
  return value.previews ?? [];
}

export async function setPreviewOpen(runner: string, id: string, open: boolean): Promise<{id:string;state:'open'|'closed'}> {
  const response = await fetch(`${managedPath(runner)}/previews/${id}/${open ? 'open' : 'close'}`, {
    method: 'POST', credentials: 'same-origin',
  });
  if (response.status === 404) throw new Error('Preview is no longer available.');
  if (!response.ok) throw new Error(`Preview could not be ${open ? 'reopened' : 'closed'}.`);
  return response.json() as Promise<{id:string;state:'open'|'closed'}>;
}

export async function closeBrowserTab(runner: string, id: string): Promise<void> {
  const response = await fetch(`${managedPath(runner)}/previews/${id}/close-tab`, {
    method: 'POST', credentials: 'same-origin',
  });
  if (response.status === 404) throw new Error('Browser tab is no longer available.');
  if (!response.ok) throw new Error('Browser tab could not be closed.');
}
