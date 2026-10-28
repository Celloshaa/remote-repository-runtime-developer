import { managedPath } from '../app/environment';

export type OnboardingStep =
  | 'network'
  | 'cloudflare'
  | 'github'
  | 'workspace'
  | 'components'
  | 'review'
  | 'ready';

export interface OnboardingRequirements {
  network_ready: boolean;
  cloudflare_credential_ready: boolean;
  remote_configured: boolean;
  github_credential_ready: boolean;
  workspace_ready: boolean;
  components_ready: boolean;
}

export interface OnboardingState {
  schema: 1;
  completed: boolean;
  step: OnboardingStep;
  completed_steps: OnboardingStep[];
  updated_at: number;
  install_path?: string;
  requirements: OnboardingRequirements;
}

export interface OnboardingMutation {
  step?: OnboardingStep;
  complete_step?: OnboardingStep;
  completed?: boolean;
}

async function responseJson(response: Response): Promise<OnboardingState> {
  let body: unknown;
  try {
    body = await response.json();
  } catch {
    throw new Error(`Onboarding service unavailable (HTTP ${response.status}).`);
  }
  if (!response.ok) {
    const message =
      body !== null
      && typeof body === 'object'
      && !Array.isArray(body)
      && typeof (body as Record<string, unknown>).error === 'string'
        ? String((body as Record<string, unknown>).error)
        : `Onboarding service unavailable (HTTP ${response.status}).`;
    throw new Error(message);
  }
  return body as OnboardingState;
}

export async function readOnboarding(runner: string): Promise<OnboardingState> {
  return responseJson(await fetch(`${managedPath(runner)}/onboarding`, {
    credentials: 'same-origin',
    cache: 'no-store',
  }));
}

export async function updateOnboarding(
  runner: string,
  mutation: OnboardingMutation,
): Promise<OnboardingState> {
  return responseJson(await fetch(`${managedPath(runner)}/onboarding`, {
    method: 'PUT',
    credentials: 'same-origin',
    cache: 'no-store',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(mutation),
  }));
}
