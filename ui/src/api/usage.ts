import { managedPath } from '../app/environment';

export type UsageAvailability = 'available' | 'unavailable';

export type ApiQuota = {
  used: number;
  remaining: number;
  limit: number;
  reset_seconds: number;
  window_seconds: number;
};

export type UsageMetric<T> = {
  scope: string;
  status: UsageAvailability;
  value: T | null;
  reason: string | null;
};

export type TokenUsage = {
  scope: 'credential';
  status: UsageAvailability;
  provider_status: string | null;
  expires_on: string | null;
  not_before: string | null;
  reason: string | null;
};

export type ObservedAiUsage = {
  inference_requests: number;
  embedded_items: number;
  metered_requests: number;
  prompt_tokens: number;
  neurons: number;
  unmetered_requests: number;
  coverage_started_unix_ms: number;
};

export type WorkersAiUsage = {
  scope: 'developer_observed_today';
  model: string;
  free_neurons_per_day: number;
  reset_utc: string;
  observed_today: ObservedAiUsage;
  account_total: UsageMetric<number>;
};

export type CredentialUsage = {
  roles: Array<'owner_api' | 'workers_ai_primary' | 'workers_ai_backup'>;
  label: string;
  configured: boolean;
  account_hint: string | null;
  token: TokenUsage;
  api_quota: UsageMetric<ApiQuota>;
  plan: UsageMetric<string>;
  workers_ai: WorkersAiUsage | null;
};

export type UsageSnapshot = {
  generated_at_unix_ms: number;
  workers_ai_state: string;
  workers_ai_model: string;
  monitoring_started_unix_ms: number;
  distinct_credentials: number;
  credential_roles: number;
  credentials: CredentialUsage[];
};

export async function usageSnapshot(runner: string): Promise<UsageSnapshot> {
  const response = await fetch(`${managedPath(runner)}/usage`, {
    credentials: 'same-origin',
    cache: 'no-store',
  });
  let body: UsageSnapshot | { error?: string };
  try {
    body = await response.json() as UsageSnapshot | { error?: string };
  } catch {
    throw new Error('Usage snapshot unavailable. Query provider usage again.');
  }
  if (!response.ok || !('credentials' in body)) {
    throw new Error('error' in body && body.error ? body.error : 'Usage snapshot unavailable');
  }
  return body;
}
