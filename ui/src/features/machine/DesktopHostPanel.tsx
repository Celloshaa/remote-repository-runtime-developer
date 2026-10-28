import { Show, createSignal, onMount } from 'solid-js';
import type { JSX } from 'solid-js';
import {
  readDesktopAgentStatus,
  restartDesktopAgent,
  showDesktopNotification,
} from '../../app/desktop';
import { Panel } from '../../design/composites/Panel';
import { Badge } from '../../design/primitives/Badge';
import { Button } from '../../design/primitives/Button';

interface AgentStatus {
  state: string;
  pid: number;
  release_version: string;
  lease_count: number;
  running_jobs: number;
  startup_at_sign_in: boolean;
  service_mode: boolean;
  tunnel: {
    state: string;
    message?: string;
  };
}

function statusOf(value: unknown): AgentStatus {
  if (value === null || typeof value !== 'object' || Array.isArray(value)) {
    throw new Error('Developer Agent returned an invalid status.');
  }
  const status = (value as Record<string, unknown>).status;
  if (status === null || typeof status !== 'object' || Array.isArray(status)) {
    throw new Error('Developer Agent status is unavailable.');
  }
  const record = status as Record<string, unknown>;
  const tunnel = record.tunnel;
  if (tunnel === null || typeof tunnel !== 'object' || Array.isArray(tunnel)) {
    throw new Error('Developer Agent Tunnel status is unavailable.');
  }
  const tunnelRecord = tunnel as Record<string, unknown>;
  return {
    state: String(record.state ?? 'unknown'),
    pid: Number(record.pid ?? 0),
    release_version: String(record.release_version ?? ''),
    lease_count: Number(record.lease_count ?? 0),
    running_jobs: Number(record.running_jobs ?? 0),
    startup_at_sign_in: record.startup_at_sign_in === true,
    service_mode: record.service_mode === true,
    tunnel: {
      state: String(tunnelRecord.state ?? 'unknown'),
      ...(typeof tunnelRecord.message === 'string' ? { message: tunnelRecord.message } : {}),
    },
  };
}

export function DesktopHostPanel(): JSX.Element {
  const [status, setStatus] = createSignal<AgentStatus | null>(null);
  const [busy, setBusy] = createSignal(false);
  const [error, setError] = createSignal<string | null>(null);
  const [notice, setNotice] = createSignal<string | null>(null);
  const [confirmRestart, setConfirmRestart] = createSignal(false);

  const refresh = async (): Promise<void> => {
    if (busy()) return;
    setBusy(true);
    setError(null);
    try {
      setStatus(statusOf(await readDesktopAgentStatus()));
    } catch (cause) {
      setStatus(null);
      setError(cause instanceof Error ? cause.message : 'Developer Agent status unavailable.');
    } finally {
      setBusy(false);
    }
  };

  const restart = async (): Promise<void> => {
    if (busy()) return;
    setBusy(true);
    setError(null);
    setNotice(null);
    try {
      await restartDesktopAgent();
      setConfirmRestart(false);
      setNotice('Agent restart requested. In-memory repository leases will need to reopen; durable managed jobs continue independently.');
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : 'Developer Agent restart failed.');
    } finally {
      setBusy(false);
    }
  };

  const testNotification = async (): Promise<void> => {
    setError(null);
    try {
      await showDesktopNotification(
        'Developer Desktop',
        'Native notifications are available. Closing Developer quits the Agent; active managed jobs trigger an explicit close decision.',
      );
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : 'Native notification failed.');
    }
  };

  onMount(() => void refresh());

  return (
    <Panel
      title="Desktop host"
      hint="Visible Developer Desktop owns the local Agent lifecycle. Minimize stays on the taskbar; Close is a real quit."
      actions={
        <Button disabled={busy()} onClick={() => void refresh()}>
          {busy() ? 'Checking…' : 'Refresh'}
        </Button>
      }
    >
      <Show
        when={status()}
        fallback={<p class="rr-empty" role={error() ? 'alert' : undefined}>{error() ?? 'Checking the local Developer Agent…'}</p>}
      >
        {current => (
          <div class="rr-stack">
            <div class="rr-item">
              <div class="rr-item__main">
                <div class="rr-item__actions">
                  <strong>Developer</strong>
                  <Badge tone={current().state === 'ready' && current().tunnel.state === 'running' ? 'ok' : 'warn'}>
                    {current().state === 'ready' && current().tunnel.state === 'running' ? 'Ready' : 'Needs attention'}
                  </Badge>
                </div>
                <span class="rr-item__detail">Desktop is open and owns model availability on this machine.</span>
              </div>
            </div>

            <div class="rr-item">
              <div class="rr-item__main">
                <div class="rr-item__actions">
                  <strong>Developer Agent</strong>
                  <Badge tone={current().state === 'ready' ? 'ok' : 'warn'}>{current().state}</Badge>
                </div>
                <span class="rr-item__detail">
                  Process <bdi class="rr-machine-inline" dir="ltr">{current().pid}</bdi>
                  {' · '}Version <bdi class="rr-machine-inline" dir="ltr">{current().release_version}</bdi>
                </span>
                <span class="rr-item__detail">
                  {current().lease_count} in-memory repository lease{current().lease_count === 1 ? '' : 's'}
                  {' · '}{current().running_jobs} active managed job{current().running_jobs === 1 ? '' : 's'}
                  {current().service_mode ? ' · Service Control Manager owned' : ' · Desktop-owned per-user mode'}
                </span>
              </div>
            </div>

            <div class="rr-item">
              <div class="rr-item__main">
                <div class="rr-item__actions">
                  <strong>Native Tunnel process</strong>
                  <Badge tone={current().tunnel.state === 'running' ? 'ok' : 'neutral'}>{current().tunnel.state.replaceAll('_', ' ')}</Badge>
                </div>
                <Show when={current().tunnel.message}>
                  {message => <span class="rr-item__detail">{message()}</span>}
                </Show>
              </div>
            </div>

            <div class="rr-item">
              <div class="rr-item__main">
                <strong>Windows integration</strong>
                <span class="rr-item__detail">
                  Closing Developer quits the local Agent and makes model access unavailable. If managed jobs are active, Developer asks whether to keep running, quit after jobs, or cancel. This WebView2 profile remains isolated from Developer Browser automation and personal browser profiles.
                </span>
              </div>
              <div class="rr-item__actions">
                <Button onClick={() => void testNotification()}>Test notification</Button>
                <Show when={!current().service_mode}>
                  <Button variant="danger" onClick={() => setConfirmRestart(true)}>Restart Agent…</Button>
                </Show>
              </div>
            </div>

            <Show when={confirmRestart()}>
              <div class="rr-context-callout">
                <div>
                  <strong>Restart the Developer Agent?</strong>
                  <p>Open in-memory repository leases are dropped and must be reopened. Durable managed jobs continue on their captured execution targets. Desktop itself stays open.</p>
                </div>
                <div class="rr-item__actions">
                  <Button disabled={busy()} onClick={() => setConfirmRestart(false)}>Cancel</Button>
                  <Button variant="danger" disabled={busy()} onClick={() => void restart()}>Restart Agent now</Button>
                </div>
              </div>
            </Show>

            <Show when={notice()}>{message => <p class="rr-empty" role="status">{message()}</p>}</Show>
            <Show when={error()}>{message => <p class="rr-empty" role="alert">{message()}</p>}</Show>
          </div>
        )}
      </Show>
    </Panel>
  );
}
