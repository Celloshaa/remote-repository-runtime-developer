import { managedPath } from '../app/environment';
import {
  desktopAvailable,
  readDesktopAgentStatus,
  readDesktopConnectionHealth,
} from '../app/desktop';
import { readExecutionEnvironment } from './execution';

export type ConnectionState =
  | 'online'
  | 'connecting'
  | 'reconnecting'
  | 'degraded'
  | 'local_only'
  | 'offline'
  | 'needs_attention'
  | 'not_configured';

export type LayerState =
  | 'ready'
  | 'connecting'
  | 'reconnecting'
  | 'degraded'
  | 'offline'
  | 'needs_attention'
  | 'not_configured'
  | 'unknown';

export interface HealthLayer {
  state: LayerState;
  message: string;
}

export interface RuntimeTargetDiagnostic {
  project: string;
  effective_target: unknown;
  readiness: string;
  readiness_message?: string;
}

export interface ConnectionHealthSnapshot {
  kind: 'connection_health';
  runner: string;
  state: ConnectionState;
  summary: string;
  remote_configured: boolean;
  layers: {
    agent: HealthLayer;
    host: HealthLayer;
    runner: HealthLayer;
    tunnel: HealthLayer;
    edge: HealthLayer;
    mcp: HealthLayer;
    auth: HealthLayer;
    network: HealthLayer;
    runtime: HealthLayer;
  };
  runtime_targets: RuntimeTargetDiagnostic[];
  actions: Array<'retry' | 'reconnect_tunnel' | 'diagnose'>;
  evidence: {
    tunnel_status?: string;
    tunnel_connections?: number;
    mcp_http_status?: number;
    cloudflare_observability: 'ready' | 'unavailable';
  };
}

function isConnectionHealthSnapshot(value: unknown): value is ConnectionHealthSnapshot {
  if (value === null || typeof value !== 'object' || Array.isArray(value)) return false;
  const root = value as Record<string, unknown>;
  return root.kind === 'connection_health'
    && typeof root.runner === 'string'
    && typeof root.state === 'string'
    && typeof root.summary === 'string'
    && typeof root.remote_configured === 'boolean'
    && root.layers !== null
    && typeof root.layers === 'object'
    && !Array.isArray(root.layers)
    && Array.isArray(root.runtime_targets)
    && Array.isArray(root.actions)
    && root.evidence !== null
    && typeof root.evidence === 'object'
    && !Array.isArray(root.evidence);
}

function desktopTunnelState(value: unknown): string {
  if (value === null || typeof value !== 'object' || Array.isArray(value)) {
    throw new Error('Developer Agent returned an invalid local status.');
  }
  const status = (value as Record<string, unknown>).status;
  if (status === null || typeof status !== 'object' || Array.isArray(status)) {
    throw new Error('Developer Agent local status is unavailable.');
  }
  const tunnel = (status as Record<string, unknown>).tunnel;
  if (tunnel === null || typeof tunnel !== 'object' || Array.isArray(tunnel)) {
    throw new Error('Developer Agent Tunnel status is unavailable.');
  }
  return String((tunnel as Record<string, unknown>).state ?? 'unknown');
}

async function desktopLocalOnlyHealth(runner: string): Promise<ConnectionHealthSnapshot> {
  const [rawStatus, execution] = await Promise.all([
    readDesktopAgentStatus(),
    readExecutionEnvironment(runner),
  ]);
  const tunnelState = desktopTunnelState(rawStatus);
  if (tunnelState !== 'not_configured') {
    throw new Error('Remote access is configured; Edge health remains authoritative.');
  }

  const targets: RuntimeTargetDiagnostic[] = execution.projects.map(project => ({
    project: project.project,
    effective_target: project.effective_target,
    readiness: project.readiness,
    ...(project.readiness_message ? { readiness_message: project.readiness_message } : {}),
  }));
  const failures = targets.filter(target => !['ready', 'stopped'].includes(target.readiness));
  const runtime: HealthLayer = failures.length === 0
    ? {
        state: 'ready',
        message: targets.length === 0
          ? 'No repository runtime target requires attention.'
          : 'Configured repository execution targets are ready.',
      }
    : {
        state: 'needs_attention',
        message: `${failures.length} repository execution target${failures.length === 1 ? '' : 's'} require attention.`,
      };

  const notConfigured = (message: string): HealthLayer => ({
    state: 'not_configured',
    message,
  });

  return {
    kind: 'connection_health',
    runner,
    state: 'needs_attention',
    summary: 'Local setup controls are available; required public model connectivity is not configured.',
    remote_configured: false,
    layers: {
      host: { state: 'ready', message: 'Authenticated local Desktop control answered.' },
      runner: { state: 'unknown', message: 'Local control alone does not verify the Runner protocol listener.' },
      agent: {
        state: 'ready',
        message: 'Developer Agent is available through the authenticated local Desktop bridge.',
      },
      tunnel: notConfigured('Remote access is not configured.'),
      edge: notConfigured('Remote access is not configured.'),
      mcp: notConfigured('Public MCP is not configured; only setup and recovery controls are available.'),
      auth: notConfigured('Remote service authentication is not configured.'),
      network: notConfigured('No remote provider network path is configured.'),
      runtime,
    },
    runtime_targets: targets,
    actions: ['diagnose'],
    evidence: {
      tunnel_status: 'not_configured',
      cloudflare_observability: 'unavailable',
    },
  };
}

async function desktopConnectionHealth(runner: string): Promise<ConnectionHealthSnapshot> {
  try {
    const value = await readDesktopConnectionHealth();
    if (!isConnectionHealthSnapshot(value)) {
      throw new Error('Developer Desktop returned an invalid connection-health snapshot.');
    }
    return value;
  } catch (cause) {
    try {
      return await desktopLocalOnlyHealth(runner);
    } catch {
      throw cause;
    }
  }
}

export async function readConnectionHealth(runner: string): Promise<ConnectionHealthSnapshot> {
  if (desktopAvailable()) return desktopConnectionHealth(runner);

  const response = await fetch(`${managedPath(runner)}/connection`, {
    credentials: 'same-origin',
    cache: 'no-store',
  });
  let body: unknown;
  try {
    body = await response.json();
  } catch {
    throw new Error(`Connection health unavailable (HTTP ${response.status}).`);
  }
  if (!response.ok) {
    const error = typeof body === 'object' && body !== null && 'error' in body
      ? String((body as { error: unknown }).error)
      : 'Connection health unavailable.';
    throw new Error(error);
  }
  if (!isConnectionHealthSnapshot(body)) {
    throw new Error('Connection health returned an invalid response.');
  }
  return body;
}

// One observer, moved from ConnectionHealthPanel; this retains its existing cadence.
export function observeConnectionHealth(refresh: () => void): () => void {
  const visibleRefresh = (): void => { if (document.visibilityState === 'visible') refresh(); };
  const interval = window.setInterval(visibleRefresh, 30_000);
  window.addEventListener('online', visibleRefresh);
  window.addEventListener('focus', visibleRefresh);
  document.addEventListener('visibilitychange', visibleRefresh);
  return () => {
    window.clearInterval(interval);
    window.removeEventListener('online', visibleRefresh);
    window.removeEventListener('focus', visibleRefresh);
    document.removeEventListener('visibilitychange', visibleRefresh);
  };
}

export function operationalHealth(health: ConnectionHealthSnapshot | null, error: string | null,
  loading: boolean, network: import('./network').NetworkTestResult | null): { label: string; tone: 'ok' | 'warn' | 'neutral'; detail: string } {
  if (network?.application_http.state === 'failed') return { label: 'Degraded', tone: 'warn', detail: `Application HTTP / ${network.mode} proxy mode: ${network.application_http.message}` };
  if (error && /(HTTP 401|HTTP 403|unauthori[sz]ed|forbidden|authentication)/i.test(error)) {
    return { label: 'Authentication required', tone: 'neutral', detail: 'The public endpoint is reachable; complete sign-in to verify protected MCP access.' };
  }
  if (error && network?.application_http.state === 'ready') return { label: 'Needs attention', tone: 'warn', detail: error };
  if (error) return { label: 'Offline', tone: 'warn', detail: error };
  if (!health) return { label: loading ? 'Connecting' : 'Needs setup/attention', tone: 'neutral', detail: 'Public model connectivity has not been verified.' };
  const required = ['agent','runner','edge','tunnel','auth','mcp','network','runtime'] as const;
  if (health.remote_configured && health.state === 'online' && required.every(key => health.layers[key]?.state === 'ready')) return { label: 'Ready', tone: 'ok', detail: health.summary };
  const failure = required.find(key => health.layers[key]?.state !== 'ready');
  const detail = failure ? `${failure}: ${health.layers[failure]?.message ?? 'Not verified'}` : health.summary;
  if (!health.remote_configured || ['local_only','needs_attention','not_configured'].includes(health.state)) return { label: 'Needs setup/attention', tone: 'warn', detail };
  if (['connecting','reconnecting'].includes(health.state)) return { label: 'Connecting', tone: 'neutral', detail };
  return { label: health.state === 'offline' ? 'Offline' : 'Degraded', tone: 'warn', detail };
}
