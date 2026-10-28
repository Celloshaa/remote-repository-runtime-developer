import { createEffect, createMemo, createSignal, For, Show } from 'solid-js';
import type { JSX } from 'solid-js';
import type { AppStore } from '../../app/store';
import { usageSnapshot, type ApiQuota, type CredentialUsage } from '../../api/usage';
import { Panel } from '../../design/composites/Panel';
import { Button } from '../../design/primitives/Button';

const reasonText: Record<string, string> = {
  not_configured: 'Not configured',
  provider_unreachable: 'Cloudflare could not be reached',
  provider_rejected: 'Cloudflare rejected this read',
  provider_response_invalid: 'Cloudflare returned an unreadable response',
  quota_headers_unavailable: 'Quota headers were not returned',
  plan_unavailable: 'Account plan was not returned',
  supported_provider_api_does_not_expose_account_total: 'Cloudflare exposes account-wide Neuron usage in its dashboard, but no supported account-total API is available here.',
};

const roleText: Record<string, string> = {
  owner_api: 'Owner API',
  workers_ai_primary: 'Workers AI primary',
  workers_ai_backup: 'Workers AI backup',
};

function Scope(props: { children: JSX.Element }): JSX.Element {
  return <span class="usage-scope">{props.children}</span>;
}

function QuotaMeter(props: { quota: ApiQuota }): JSX.Element {
  const percent = () => props.quota.limit ? Math.min(100, Math.max(0, props.quota.used / props.quota.limit * 100)) : 0;
  return <div class="usage-meter-wrap">
    <div
      class="usage-meter"
      role="progressbar"
      aria-label="Cloudflare REST API requests used in the current credential quota window"
      aria-valuemin={0}
      aria-valuemax={props.quota.limit}
      aria-valuenow={props.quota.used}
      aria-valuetext={`${props.quota.used} of ${props.quota.limit} REST API requests used; ${props.quota.remaining} remaining`}
    ><span style={{ width: `${percent()}%` }} /></div>
    <div class="usage-meter-meta">
      <strong>{props.quota.used.toLocaleString()} requests used</strong>
      <span>{props.quota.remaining.toLocaleString()} remaining</span>
      <span>resets in {props.quota.reset_seconds}s</span>
    </div>
  </div>;
}

function AiUsage(props: { credential: CredentialUsage }): JSX.Element {
  const workers = () => props.credential.workers_ai!;
  const observed = () => workers().observed_today;
  const freePlan = () => (props.credential.plan.value ?? '').toLowerCase().includes('free');
  return <section class="usage-section usage-product">
    <div class="usage-section-head"><strong>Workers AI — Developer observed today</strong><Scope>Developer-observed</Scope></div>
    <div class="usage-stat-grid">
      <div class="usage-stat"><span>Inference requests</span><strong>{observed().inference_requests.toLocaleString()}</strong></div>
      <div class="usage-stat"><span>Prompt tokens</span><strong>{observed().prompt_tokens.toLocaleString()}</strong></div>
      <div class="usage-stat"><span>Neurons</span><strong>{observed().neurons.toLocaleString(undefined, { maximumFractionDigits: 4 })}</strong></div>
      <div class="usage-stat"><span>Embedded items</span><strong>{observed().embedded_items.toLocaleString()}</strong></div>
    </div>
    <p class="rr-panel__hint">
      Exact values returned by Cloudflare for Developer inference requests observed since {new Date(observed().coverage_started_unix_ms).toLocaleString()}.
      They are not presented as the Cloudflare account's complete historical total.
    </p>
    <Show when={observed().unmetered_requests > 0}>
      <div class="usage-unavailable"><strong>Metering coverage gap</strong><span>{observed().unmetered_requests} successful request(s) did not return provider usage metadata, so token/Neuron totals are a lower bound.</span></div>
    </Show>
    <div class="usage-stat-grid">
      <div class="usage-stat"><span>Daily free allocation</span><strong>{workers().free_neurons_per_day.toLocaleString()} Neurons</strong></div>
      <div class="usage-stat"><span>Reset</span><strong>{workers().reset_utc} UTC</strong></div>
      <div class="usage-stat"><span>Account plan</span><strong>{props.credential.plan.value ?? 'Unavailable'}</strong></div>
      <div class="usage-stat"><span>Account-wide used today</span><strong>Not available via supported API</strong></div>
    </div>
    <Show when={freePlan()}>
      <p class="rr-panel__hint">This account reports a Cloudflare Free plan. The daily Workers AI allocation is a hard free-plan limit; this UI does not imply paid overage.</p>
    </Show>
    <p class="rr-panel__hint">Model: <code>{workers().model}</code>.</p>
  </section>;
}

function CredentialCard(props: { credential: CredentialUsage }): JSX.Element {
  const quota = () => props.credential.api_quota.value;
  const tokenGood = () => props.credential.token.provider_status === 'active';
  return <article class="rr-panel usage-card">
    <header class="rr-panel__head">
      <div>
        <h3 class="rr-panel__title" dir="auto">{props.credential.label}</h3>
        <p class="rr-panel__hint">{props.credential.account_hint ? <>Account …<bdi class="rr-machine-inline" dir="ltr">{props.credential.account_hint}</bdi></> : 'Account unavailable'}</p>
        <div class="usage-role-list"><For each={props.credential.roles}>{role => <Scope>{roleText[role] ?? role}</Scope>}</For></div>
      </div>
      <span class="rr-badge" classList={{ 'rr-badge--ok': tokenGood(), 'rr-badge--warn': !tokenGood() }}>
        {props.credential.token.provider_status ?? (props.credential.configured ? 'Unavailable' : 'Not configured')}
      </span>
    </header>
    <div class="rr-panel__body">
      <Show when={props.credential.workers_ai}><AiUsage credential={props.credential} /></Show>

      <section class="usage-section">
        <div class="usage-section-head"><strong>Cloudflare REST API request window</strong><Scope>Credential API quota</Scope></div>
        <p class="rr-panel__hint">This is ordinary Cloudflare REST API rate-limit usage for this credential. It is not a count of Workers AI inferences, tokens or Neurons.</p>
        <Show when={quota()} fallback={<div class="usage-unavailable"><strong>Unavailable</strong><span>{reasonText[props.credential.api_quota.reason ?? ''] ?? props.credential.api_quota.reason ?? 'No quota data returned'}</span></div>}>
          {value => <><QuotaMeter quota={value()} /><p class="rr-panel__hint">{value().limit.toLocaleString()} requests per {Math.round(value().window_seconds / 60)} minute window. Refreshing this page uses read-only API requests and therefore changes this number.</p></>}
        </Show>
      </section>

      <section class="usage-section">
        <div class="usage-section-head"><strong>API credential</strong><Scope>Credential identity</Scope></div>
        <div class="usage-stat-grid">
          <div class="usage-stat"><span>Status</span><strong>{props.credential.token.provider_status ?? 'Unavailable'}</strong></div>
          <div class="usage-stat"><span>Expires</span><strong>{props.credential.token.expires_on ? new Date(props.credential.token.expires_on).toLocaleString() : 'No expiry returned'}</strong></div>
        </div>
        <Show when={props.credential.token.reason}><p class="rr-panel__hint">{reasonText[props.credential.token.reason!] ?? props.credential.token.reason}</p></Show>
      </section>
    </div>
  </article>;
}

export function UsagePanel(props: { store: AppStore }): JSX.Element {
  const [snapshot, setSnapshot] = createSignal<Awaited<ReturnType<typeof usageSnapshot>> | null>(null);
  const [busy, setBusy] = createSignal(false);
  const [error, setError] = createSignal('');
  let generation = 0;

  async function refresh(): Promise<void> {
    const runner = props.store.state.selectedRunner;
    if (!runner) return;
    const current = ++generation;
    setBusy(true);
    setError('');
    try {
      const next = await usageSnapshot(runner);
      if (current === generation) setSnapshot(next);
    } catch (cause) {
      if (current === generation) setError(cause instanceof Error ? cause.message : 'Usage snapshot unavailable');
    } finally {
      if (current === generation) setBusy(false);
    }
  }

  createEffect(() => {
    const runner = props.store.state.selectedRunner;
    ++generation;
    setSnapshot(null);
    setError('');
    setBusy(false);
    if (runner) void refresh();
  });

  const aiTotals = createMemo(() => {
    const entries = snapshot()?.credentials.flatMap(item => item.workers_ai ? [item.workers_ai.observed_today] : []) ?? [];
    return entries.reduce((sum, item) => ({
      requests: sum.requests + item.inference_requests,
      sources: sum.sources + 1,
      unmetered: sum.unmetered + item.unmetered_requests,
      promptTokens: sum.promptTokens + item.prompt_tokens,
      neurons: sum.neurons + item.neurons,
    }), { requests: 0, promptTokens: 0, neurons: 0, sources: 0, unmetered: 0 });
  });

  return <div class="rr-stack">
    <div class="usage-heading">
      <div>
        <h2>Provider usage</h2>
        <p>Provider-backed operational usage for the selected Runner. Identity, REST API quota and Workers AI consumption are shown as separate concepts.</p>
      </div>
      <div class="rr-item__actions"><Button disabled={busy() || !props.store.state.selectedRunner} onClick={() => void refresh()}>{busy() ? 'Refreshing…' : 'Refresh usage'}</Button><Button onClick={() => props.store.openCredentials()}>Manage owner credentials</Button></div>
    </div>

    <Show when={error()}><p role="alert">{error()}<Show when={snapshot()}> Last successful snapshot retained; current provider values could not be refreshed.</Show></p></Show>
    <Show when={snapshot()} fallback={<p class="rr-empty">{busy() ? 'Reading Cloudflare usage…' : 'Usage has not been loaded.'}</p>}>{data => <>
      <div class="usage-summary" aria-label="Usage summary">
        <div class="usage-summary-card"><span>Distinct API credentials</span><strong>{data().distinct_credentials}</strong><small>{data().credential_roles} configured roles</small></div>
        <div class="usage-summary-card"><span>Developer AI requests today</span><strong>{aiTotals().sources ? aiTotals().requests.toLocaleString() : 'Unavailable'}</strong><small>{aiTotals().sources ? `${aiTotals().promptTokens.toLocaleString()} prompt tokens` : 'No AI metering returned'}</small></div>
        <div class="usage-summary-card"><span>Developer AI Neurons today</span><strong>{aiTotals().sources ? aiTotals().neurons.toLocaleString(undefined, { maximumFractionDigits: 4 }) : 'Unavailable'}</strong><small>{aiTotals().sources ? (aiTotals().unmetered ? 'Partial metering · see provider details' : 'Developer-observed · provider-reported') : 'Provider data unavailable'}</small></div>
        <div class="usage-summary-card"><span>Last refresh</span><strong>{new Date(data().generated_at_unix_ms).toLocaleTimeString()}</strong><small>{data().workers_ai_state.replaceAll('_', ' ')}</small></div>
      </div>
      <Show when={data().credentials.length} fallback={<p class="rr-empty">No provider credentials are configured. Add credentials in the owner credential center, then refresh usage.</p>}>
        <div class="usage-grid"><For each={data().credentials}>{credential =>
          <details class="usage-provider" open={data().credentials.length === 1}>
            <summary><strong>{credential.label}</strong><span>{credential.token.provider_status ?? 'Status unavailable'} · {credential.roles.map(role => roleText[role] ?? role).join(', ')}</span></summary>
            <CredentialCard credential={credential} />
          </details>
        }</For></div>
      </Show>
      <Panel title="Measurement scope" hint="How to read these numbers">
        <div class="usage-scope-notes">
          <p><strong>Workers AI observed usage</strong> is exact metering returned by Cloudflare on Developer's own successful inference responses since monitoring began. It is not claimed as the complete account history.</p>
          <p><strong>REST API request window</strong> is Cloudflare API rate limiting for the credential and is unrelated to AI token/Neuron consumption.</p>
          <p><strong>Roles</strong> describe what a credential is used for. One credential can have multiple roles, so role count is not token count.</p>
          <p>This usage API returns status metadata only. Manage authentication token values in the canonical owner credential center.</p>
        </div>
      </Panel>
    </>}</Show>
  </div>;
}
