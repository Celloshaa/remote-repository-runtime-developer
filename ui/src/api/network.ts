import { managedPath } from '../app/environment';

export type NetworkMode = 'system' | 'direct' | 'manual';
export type ProxyScheme = 'http' | 'https';
export type TunnelProtocol = 'auto' | 'http2' | 'quic';
export type NetworkTestState = 'ready' | 'failed' | 'not_applicable' | 'not_configured' | 'unavailable';

export interface ManualProxyView {
  scheme: ProxyScheme;
  host: string;
  port: number;
  bypass: string[];
  username?: string;
  authentication_configured: boolean;
}

export interface NetworkSnapshot {
  mode: NetworkMode;
  tunnel_protocol: TunnelProtocol;
  manual?: ManualProxyView;
  mutation_scope: 'local_agent_only';
  application_http: string;
  tunnel_transport: string;
  wsl_networking: string;
  test_available: boolean;
}

export interface NetworkTestLayer {
  state: NetworkTestState;
  message: string;
}

export interface NetworkTestResult {
  mode: NetworkMode;
  application_http: NetworkTestLayer;
  windows_host: NetworkTestLayer;
  wsl: NetworkTestLayer;
  tunnel: NetworkTestLayer;
}

async function responseJson(response: Response, fallback: string): Promise<unknown> {
  try {
    return await response.json();
  } catch {
    throw new Error(`${fallback} (HTTP ${response.status}).`);
  }
}

function errorMessage(body: unknown, fallback: string): string {
  if (body && typeof body === 'object' && 'error' in body) {
    const error = (body as { error?: unknown }).error;
    if (typeof error === 'string' && error) return error;
  }
  return fallback;
}

export async function readNetworkSettings(runner: string): Promise<NetworkSnapshot> {
  const response = await fetch(`${managedPath(runner)}/network`, {
    credentials: 'same-origin',
    cache: 'no-store',
  });
  const body = await responseJson(response, 'Network settings unavailable');
  if (!response.ok) throw new Error(errorMessage(body, 'Network settings unavailable.'));
  return body as NetworkSnapshot;
}

export async function testNetwork(runner: string): Promise<NetworkTestResult> {
  const response = await fetch(`${managedPath(runner)}/network/test`, {
    method: 'POST',
    credentials: 'same-origin',
    cache: 'no-store',
    headers: { 'Content-Type': 'application/json' },
  });
  const body = await responseJson(response, 'Network diagnostic unavailable');
  if (!response.ok) throw new Error(errorMessage(body, 'Network diagnostic unavailable.'));
  return body as NetworkTestResult;
}

