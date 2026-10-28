// Shared normalized connection-health semantics for owner surfaces.
// This is a pure projection: it stores no health state and schedules no retry.
// Provider/client retry remains authoritative.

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

export interface ConnectionProjectionInput {
  runner: string;
  remoteConfigured: boolean;
  localAgentReady?: boolean;
  localTunnelRunning?: boolean;
  canReconnectTunnel?: boolean;
  tunnelStatus?: string;
  tunnelConnections?: number;
  tunnelWasActive?: boolean;
  observabilityReady: boolean;
  mcpOk: boolean;
  mcpHttpStatus: number | null;
  mcpCause: string | null;
  executionProjects?: Array<{
    project?: unknown;
    effective_target?: unknown;
    readiness?: unknown;
    readiness_message?: unknown;
  }>;
}

function layer(state: LayerState, message: string): HealthLayer {
  return { state, message };
}

function runtimeTargets(input: ConnectionProjectionInput): RuntimeTargetDiagnostic[] {
  return (input.executionProjects ?? []).flatMap((project) => {
    if (typeof project.project !== 'string' || typeof project.readiness !== 'string') return [];
    return [{
      project: project.project,
      effective_target: project.effective_target ?? null,
      readiness: project.readiness,
      ...(typeof project.readiness_message === 'string'
        ? { readiness_message: project.readiness_message }
        : {}),
    }];
  });
}

function runtimeLayer(targets: RuntimeTargetDiagnostic[]): HealthLayer {
  const failures = targets.filter((target) => !['ready', 'stopped'].includes(target.readiness));
  if (failures.length === 0) {
    return layer('ready', targets.length === 0
      ? 'No repository runtime target requires attention.'
      : 'Configured repository execution targets are ready.');
  }
  return layer(
    'needs_attention',
    `${failures.length} repository execution target${failures.length === 1 ? '' : 's'} require attention.`,
  );
}

export function deriveConnectionHealth(input: ConnectionProjectionInput): ConnectionHealthSnapshot {
  const targets = runtimeTargets(input);
  const runtime = runtimeLayer(targets);
  const status = input.tunnelStatus?.toLowerCase();

  const tunnel = !input.remoteConfigured
    ? layer('not_configured', 'Remote access is not configured.')
    : status === 'healthy'
      ? layer('ready', 'Cloudflare Tunnel is healthy.')
      : status === 'degraded'
        ? layer('degraded', 'Cloudflare Tunnel is serving traffic in a degraded state.')
        : (status === 'inactive' || status === 'down') && input.mcpOk
          ? layer('degraded', 'Provider Tunnel status conflicts with a successful end-to-end MCP probe.')
          : status === 'inactive'
            ? layer('connecting', 'Cloudflare Tunnel has not established an active connection yet.')
            : status === 'down' && input.localTunnelRunning
              ? layer(input.tunnelWasActive ? 'reconnecting' : 'connecting',
                input.tunnelWasActive
                  ? 'cloudflared is running and provider connectivity is being re-established.'
                  : 'cloudflared is running and establishing its first provider connection.')
              : status === 'down'
                ? layer('offline', 'Cloudflare Tunnel has no active provider connection.')
                : input.mcpOk
                  ? layer('ready', 'End-to-end MCP traffic confirms the Tunnel path while provider observability is unavailable.')
                  : input.localTunnelRunning
                    ? layer(input.tunnelWasActive ? 'reconnecting' : 'connecting',
                      input.tunnelWasActive
                        ? 'cloudflared is running; remote provider status is unavailable while it reconnects.'
                        : 'cloudflared is running; remote provider status is not yet available.')
                    : layer('unknown', 'Cloudflare Tunnel status is unavailable.');

  const mcp = input.mcpOk
    ? layer('ready', 'End-to-end MCP protocol probe succeeded.')
    : input.mcpHttpStatus === 403
      ? layer('needs_attention', 'Runner Access rejected the authenticated MCP probe.')
      : input.mcpHttpStatus !== null
        ? layer('degraded', `End-to-end MCP probe returned HTTP ${input.mcpHttpStatus}.`)
        : layer('offline', input.mcpCause
          ? 'End-to-end MCP probe could not reach the Runner.'
          : 'End-to-end MCP probe is unavailable.');

  const auth = input.mcpHttpStatus === 403
    ? layer('needs_attention', 'Cloudflare Access authentication to the Runner requires attention.')
    : input.mcpOk || input.mcpHttpStatus !== null
      ? layer('ready', 'Runner service authentication was accepted.')
      : layer('unknown', 'Runner service authentication could not be verified.');

  const agent = input.mcpOk || input.mcpHttpStatus !== null
    ? layer(input.mcpOk ? 'ready' : 'degraded',
      input.mcpOk ? 'Developer Agent answered the protocol probe.' : 'Developer Agent path answered but MCP is unhealthy.')
    : input.localAgentReady === true
      ? layer('ready', 'Developer Agent is available locally.')
      : input.localAgentReady === false
        ? layer('offline', 'Developer Agent is not available locally.')
        : layer('unknown', 'Remote evidence cannot determine local Agent process health.');

  const edge = layer('ready', 'Developer Edge is serving this owner health request.');

  const network = input.mcpOk || status === 'healthy' || status === 'degraded'
    ? layer(status === 'degraded' ? 'degraded' : 'ready',
      status === 'degraded'
        ? 'Provider network path is available but degraded.'
        : 'Provider network path is reachable.')
    : status === 'inactive'
      ? layer('connecting', 'Provider network path is waiting for the first Tunnel connection.')
      : status === 'down'
        ? layer(input.localTunnelRunning ? 'reconnecting' : 'offline',
          input.localTunnelRunning
            ? 'cloudflared is retrying provider connectivity.'
            : 'No provider network path to the Runner is active.')
        : layer(input.observabilityReady ? 'unknown' : 'offline',
          input.observabilityReady
            ? 'Network status is not yet conclusive.'
            : 'Provider observability and end-to-end connectivity are both unavailable.');

  let state: ConnectionState;
  if (!input.remoteConfigured) {
    state = input.localAgentReady ? 'needs_attention' : 'not_configured';
  } else if (auth.state === 'needs_attention' || runtime.state === 'needs_attention') {
    state = 'needs_attention';
  } else if (tunnel.state === 'reconnecting' || network.state === 'reconnecting') {
    state = 'reconnecting';
  } else if (tunnel.state === 'connecting' || network.state === 'connecting') {
    state = 'connecting';
  } else if (
    agent.state === 'ready'
    && tunnel.state === 'ready'
    && edge.state === 'ready'
    && mcp.state === 'ready'
    && auth.state === 'ready'
    && network.state === 'ready'
  ) {
    state = 'online';
  } else if (
    tunnel.state === 'degraded'
    || mcp.state === 'degraded'
    || agent.state === 'degraded'
    || network.state === 'degraded'
  ) {
    state = 'degraded';
  } else {
    state = 'offline';
  }

  const summary: Record<ConnectionState, string> = {
    online: 'Developer is online and the end-to-end MCP path is healthy.',
    connecting: 'Developer is connecting remote access.',
    reconnecting: 'Developer is reconnecting remote access; provider-native retry remains in control.',
    degraded: 'Remote access is available but one or more connection layers are degraded.',
    local_only: 'Local control is available; required public model connectivity is not configured.',
    offline: 'Developer remote access is offline.',
    needs_attention: 'Developer needs attention before the connection can be considered healthy.',
    not_configured: 'Developer remote access is not configured.',
  };

  const actions: ConnectionHealthSnapshot['actions'] = ['diagnose'];
  if (state === 'offline' || state === 'degraded') actions.unshift('retry');
  if (
    input.canReconnectTunnel
    && input.remoteConfigured
    && ['connecting', 'reconnecting', 'degraded', 'offline'].includes(state)
  ) {
    actions.unshift('reconnect_tunnel');
  }

  return {
    kind: 'connection_health',
    runner: input.runner,
    state,
    summary: summary[state],
    remote_configured: input.remoteConfigured,
    layers: { agent, host: layer(input.localAgentReady === true ? 'ready' : input.localAgentReady === false ? 'offline' : 'unknown', 'Local Agent/host control is separate from public model connectivity.'), runner: layer(agent.state, input.mcpOk ? 'Runner answered the public protocol probe.' : 'Runner process health cannot be established from the public path.'), tunnel, edge, mcp, auth, network, runtime },
    runtime_targets: targets,
    actions: [...new Set(actions)],
    evidence: {
      ...(input.tunnelStatus ? { tunnel_status: input.tunnelStatus } : {}),
      ...(typeof input.tunnelConnections === 'number'
        ? { tunnel_connections: input.tunnelConnections }
        : {}),
      ...(input.mcpHttpStatus === null ? {} : { mcp_http_status: input.mcpHttpStatus }),
      cloudflare_observability: input.observabilityReady ? 'ready' : 'unavailable',
    },
  };
}
