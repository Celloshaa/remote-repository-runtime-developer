import type { ConnectionHealthSnapshot } from '../api/connection';

export type ManageSurface =
  | 'runner-loading'
  | 'runner-unavailable'
  | 'setup-loading'
  | 'setup-recovery'
  | 'setup-wizard'
  | 'product';

export interface ManageSurfaceInput {
  desktop: boolean;
  runnersLoaded: boolean;
  selectedRunner: string | null;
  onboarding: { completed: boolean } | null;
  onboardingError: string | null;
  connectionHealth?: ConnectionHealthSnapshot | null;
  connectionHealthError?: string | null;
}

export function resolveManageSurface(input: ManageSurfaceInput): ManageSurface {
  if (!input.runnersLoaded)
    return input.desktop ? 'setup-loading' : 'runner-loading';

  if (!input.selectedRunner)
    return input.desktop ? 'setup-recovery' : 'runner-unavailable';

  if (input.onboardingError && input.onboarding === null) return 'setup-recovery';

  if (input.onboarding === null) return 'setup-loading';

  return input.onboarding.completed && !input.connectionHealthError
    && modelConnectivityReady(input.connectionHealth, input.selectedRunner)
    ? 'product' : 'setup-wizard';
}
export function modelConnectivityReady(
  health: ConnectionHealthSnapshot | null | undefined,
  runner: string | null,
): boolean {
  return Boolean(health && health.runner === runner && health.remote_configured
    && health.state === 'online'
    && ['agent', 'runner', 'edge', 'tunnel', 'auth', 'mcp', 'network', 'runtime'].every(
      key => health.layers[key as keyof typeof health.layers]?.state === 'ready',
    ));
}
