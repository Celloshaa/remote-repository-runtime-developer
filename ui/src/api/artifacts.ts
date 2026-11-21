import { managedPath } from '../app/environment';

export interface ArtifactRoot {
  root: string;
  provenance: string;
  indexed_at: number;
}

export interface ArtifactItem {
  id: string;
  version: string | null;
  sha256: string | null;
  path: string;
  package_type: string;
  provenance: string;
  source_root: string | null;
  relative_path: string | null;
  stale: boolean;
}

export interface ArtifactSnapshot {
  kind: 'artifact_inventory';
  action: string;
  changed: boolean;
  artifacts: ArtifactItem[];
  roots: ArtifactRoot[];
}

async function responseJson<T>(response: Response): Promise<T> {
  const body = await response.json().catch(() => null) as Record<string, unknown> | null;
  if (!response.ok) {
    throw new Error(typeof body?.error === 'string' ? body.error : `Artifact service unavailable (HTTP ${response.status}).`);
  }
  return body as T;
}

export async function readArtifacts(runner: string): Promise<ArtifactSnapshot> {
  return responseJson<ArtifactSnapshot>(await fetch(`${managedPath(runner)}/artifacts`, {
    credentials: 'same-origin',
    cache: 'no-store',
  }));
}

export async function indexArtifactRoot(runner: string, root: string): Promise<ArtifactSnapshot> {
  return responseJson<ArtifactSnapshot>(await fetch(`${managedPath(runner)}/artifacts`, {
    method: 'PUT',
    credentials: 'same-origin',
    cache: 'no-store',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ action: 'index-root', root }),
  }));
}

export function artifactContentUrl(runner: string, artifactId: string, origin?: string): string {
  const path = managedPath(runner) + '/artifacts/content?id=' + encodeURIComponent(artifactId);
  return origin ? origin.replace(/\/+$/, '') + path : path;
}
