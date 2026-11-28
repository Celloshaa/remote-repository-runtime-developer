import { managedPath } from '../app/environment';
import {
  desktopAvailable,
  readDesktopAgentStatus,
  readDesktopConnectionHealth,
} from '../app/desktop';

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

export interface ConnectionHealthSnapshot {
  kind: 'connection_health';
  runner: string;
  transport?: 'server' | 'tunnel';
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
  };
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
  const rawStatus = await readDesktopAgentStatus();
  const tunnelState = desktopTunnelState(rawStatus);
  if (tunnelState !== 'not_configured') {
    throw new Error('Remote access is configured; Edge health remains authoritative.');
  }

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
    },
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

export function connectionIssueDetail(health: ConnectionHealthSnapshot): string | undefined {
  if (!health.remote_configured || health.state === 'online') return undefined;
  const { tunnel, network, mcp, runner, edge, auth } = health.layers;
  return [tunnel, network, mcp, runner, edge, auth]
    .find(layer => layer && !['ready', 'unknown', 'not_configured'].includes(layer.state)
      && layer.message !== health.summary)?.message;
}

export function operationalHealth(health: ConnectionHealthSnapshot | null, error: string | null,
  loading: boolean, network: import('./network').NetworkTestResult | null): { label: string; tone: 'ok' | 'warn' | 'neutral'; detail: string } {
  if (health) {
    const networkDetail = network?.application_http.state === 'failed'
      ? `Application HTTP / ${network.mode} proxy mode: ${network.application_http.message}`
      : null;
    const detail = error ?? networkDetail ?? health.summary;
    switch (health.state) {
      case 'online':
        return { label: 'Online', tone: 'ok', detail };
      case 'connecting':
      case 'reconnecting':
        return { label: 'Connecting', tone: 'neutral', detail };
      case 'degraded':
        return { label: 'Degraded', tone: 'warn', detail };
      case 'offline':
        return { label: 'Offline', tone: 'warn', detail };
      case 'needs_attention':
        return { label: 'Needs attention', tone: 'warn', detail };
      case 'local_only':
      case 'not_configured':
        return { label: 'Needs setup/attention', tone: 'warn', detail };
    }
  }
  if (error && /(HTTP 401|HTTP 403|unauthori[sz]ed|forbidden|authentication)/i.test(error)) {
    return { label: 'Needs attention', tone: 'warn', detail: 'Connection verification failed.' };
  }
  if (error) return { label: 'Offline', tone: 'warn', detail: error };
  return {
    label: loading ? 'Connecting' : 'Needs setup/attention',
    tone: 'neutral',
    detail: 'Public model connectivity has not been verified.',
  };
}
