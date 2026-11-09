import { managedPath } from '../app/environment';

export type ComponentClass = 'core' | 'baseline' | 'recommended' | 'optional';

export interface DeveloperComponent {
  id: string;
  name: string;
  description: string;
  class: ComponentClass;
  publisher: string;
  upstream: string[];
  providers: string[];
  status:
    | 'incompatible'
    | 'in_use'
    | 'update_available'
    | 'provided_by_system'
    | 'installed'
    | 'not_installed';
  installed_version: string | null;
  available_version: string;
  management: 'system' | 'developer' | null;
  source: string;
  update_available: boolean;
  compatible: boolean;
  selected: boolean;
  in_use: boolean;
  dependencies: string[];
}

export interface ComponentSnapshot {
  kind: 'component_snapshot';
  supported: boolean;
  catalog_version: string | null;
  core_version: string;
  components: DeveloperComponent[];
  update_count: number;
  recommended_selected: number;
}

export function requiredComponentsReady(snapshot: ComponentSnapshot | null): boolean {
  return Boolean(snapshot && (!snapshot.supported || snapshot.components.filter(item =>
    item.class === 'core' || item.class === 'baseline'
  ).every(
    item => item.compatible && ['installed', 'provided_by_system', 'in_use', 'update_available'].includes(item.status),
  )));
}

export type ComponentAction =
  | 'refresh'
  | 'select'
  | 'deselect'
  | 'install'
  | 'install-selected'
  | 'install-baseline'
  | 'update-all'
  | 'repair'
  | 'remove';

export interface ComponentMutation {
  kind: 'component_mutation';
  action: ComponentAction;
  changed: boolean;
  downloaded: number;
  reused: number;
  activated: string[];
}

async function responseJson<T>(response: Response): Promise<T> {
  let body: unknown;
  try {
    body = await response.json();
  } catch {
    throw new Error(`Component service unavailable (HTTP ${response.status}).`);
  }
  if (!response.ok) {
    const message =
      body !== null
      && typeof body === 'object'
      && !Array.isArray(body)
      && typeof (body as Record<string, unknown>).error === 'string'
        ? String((body as Record<string, unknown>).error)
        : `Component service unavailable (HTTP ${response.status}).`;
    throw new Error(message);
  }
  return body as T;
}

export async function readComponents(runner: string): Promise<ComponentSnapshot> {
  const response = await fetch(`${managedPath(runner)}/components`, {
    credentials: 'same-origin',
    cache: 'no-store',
  });
  return responseJson<ComponentSnapshot>(response);
}

export async function mutateComponent(
  runner: string,
  action: ComponentAction,
  id?: string,
): Promise<ComponentMutation> {
  const response = await fetch(`${managedPath(runner)}/components`, {
    method: 'PUT',
    credentials: 'same-origin',
    cache: 'no-store',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ action, ...(id ? { id } : {}) }),
  });
  return responseJson<ComponentMutation>(response);
}
