import { managedPath } from '../app/environment';
import type {
  OwnerCapabilitiesResponse,
  OwnerCapabilityMutationRequest,
  OwnerCapabilityMutationResponse,
} from '../types/contract';

export type OwnerCapabilityOperation = OwnerCapabilityMutationRequest['operation'];
export type McpCapabilityOperation = Extract<
  OwnerCapabilityOperation,
  { action: `${string}-mcp` }
>;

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
    throw new Error(`Capabilities unavailable (HTTP ${response.status}).`);
  }
}

export async function readCapabilities(
  runner: string,
  project?: string,
): Promise<OwnerCapabilitiesResponse> {
  const suffix = project ? `?${new URLSearchParams({ project }).toString()}` : '';
  const response = await fetch(`${managedPath(runner)}/capabilities${suffix}`, {
    credentials: 'same-origin',
    cache: 'no-store',
  });
  const body = await responseJson(response);
  if (!response.ok) throw new Error(errorMessage(body, 'Capabilities unavailable.'));
  return body as OwnerCapabilitiesResponse;
}

export async function mutateCapability(
  runner: string,
  project: string,
  operation: OwnerCapabilityOperation,
): Promise<OwnerCapabilityMutationResponse> {
  const request: OwnerCapabilityMutationRequest = { ...(project ? { project } : {}), operation };
  const response = await fetch(`${managedPath(runner)}/capabilities`, {
    method: 'PUT',
    credentials: 'same-origin',
    cache: 'no-store',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(request),
  });
  const body = await responseJson(response);
  if (!response.ok) throw new Error(errorMessage(body, 'Capability change failed.'));
  return body as OwnerCapabilityMutationResponse;
}
