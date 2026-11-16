import { Show, createSignal } from 'solid-js';
import type { JSX } from 'solid-js';
import type { AppStore } from '../../app/store';
import {
  readActivity,
  readCompleteActivityPayload,
  type ActivitySnapshot,
} from '../../api/activity';
import { Button } from '../../design/primitives/Button';
import { sessionTitle } from './model';
import './observability.css';

function safeFilePart(value: string): string {
  const trimmed = value.trim().replace(/[^a-z0-9._-]+/gi, '-').replace(/^-+|-+$/g, '');
  return trimmed || 'session';
}

function mergeRows<T>(newer: T[], older: T[], key: (value: T) => string): T[] {
  const seen = new Set<string>();
  return [...newer, ...older].filter(value => {
    const identity = key(value);
    if (seen.has(identity)) return false;
    seen.add(identity);
    return true;
  });
}

function mergeSnapshot(current: ActivitySnapshot, page: ActivitySnapshot): ActivitySnapshot {
  return {
    ...current,
    revision: page.revision,
    events: mergeRows(current.events, page.events, value => value.event_id)
      .sort((left, right) => left.timestamp - right.timestamp || left.event_id.localeCompare(right.event_id)),
    metadata: {
      sessions: mergeRows(current.metadata.sessions, page.metadata.sessions, value => value.session_id),
      turns: mergeRows(current.metadata.turns, page.metadata.turns, value => value.turn_id),
    },
    spans: mergeRows(current.spans, page.spans, value => value.span_id),
    checkpoints: mergeRows(current.checkpoints, page.checkpoints, value => value.checkpoint_id),
    transport: mergeRows(current.transport, page.transport, value => value.event_id),
    operations: mergeRows(current.operations, page.operations, value => value.operation_ref),
    turns: mergeRows(current.turns, page.turns, value => value.turn_id),
    ending: current.ending ?? page.ending,
    pagination: { ...current.pagination, history: page.pagination.history },
  };
}

export function HistoryDiagnosticsPanel(props: { store: AppStore }): JSX.Element {
  const state = props.store.state;
  const [exporting, setExporting] = createSignal(false);
  const [exportError, setExportError] = createSignal<string | null>(null);
  const [purgeFrom, setPurgeFrom] = createSignal('');
  const [purgeTo, setPurgeTo] = createSignal('');
  const [purging, setPurging] = createSignal(false);
  const [purgeStatus, setPurgeStatus] = createSignal<string | null>(null);

  const exportSession = async (): Promise<void> => {
    const runner = state.selectedRunner;
    const project = props.store.workspaceProject()?.name;
    const session = state.activity?.selected;
    if (!runner || !project || !session) return;

    setExportError(null);
    setExporting(true);
    const controller = new AbortController();
    try {
      let history = await readActivity(runner, project, controller.signal, session);
      let cursor = history.pagination.history.next_cursor;
      while (cursor) {
        const prior = cursor;
        const page = await readActivity(runner, project, controller.signal, session, {
          historyCursor: cursor,
          sessionLimit: 1,
        });
        if (page.selected !== session) {
          throw new Error('Diagnostic export changed Work Session while paging history.');
        }
        history = mergeSnapshot(history, page);
        cursor = page.pagination.history.next_cursor;
        if (cursor === prior) throw new Error('Diagnostic export cursor did not advance.');
      }

      const payloadRefs = new Set<string>();
      for (const boundary of history.transport) {
        if (boundary.payload?.sha256) payloadRefs.add(boundary.payload.sha256);
      }
      for (const operation of history.operations) {
        if (operation.result?.sha256) payloadRefs.add(operation.result.sha256);
      }

      const payloads: Record<string, { bytes: number; content: string }> = {};
      for (const digest of payloadRefs) {
        const bytes = await readCompleteActivityPayload(runner, project, session, digest);
        payloads[digest] = {
          bytes: bytes.length,
          content: new TextDecoder().decode(bytes),
        };
      }

      const bundle = {
        kind: 'developer_history_diagnostic_bundle',
        exported_at: new Date().toISOString(),
        history,
        payloads,
        durable_output: 'Managed job output remains canonical in Runs and is not duplicated here.',
      };
      const url = URL.createObjectURL(
        new Blob([JSON.stringify(bundle, null, 2)], { type: 'application/json' }),
      );
      const link = document.createElement('a');
      const selected = history.sessions.find(candidate => candidate.session_id === session);
      link.href = url;
      link.download = `developer-history-${safeFilePart(project)}-${safeFilePart(sessionTitle(selected))}.json`;
      link.click();
      URL.revokeObjectURL(url);
    } catch (cause) {
      setExportError(
        cause instanceof Error
          ? `Diagnostic export could not be completed: ${cause.message}`
          : 'Diagnostic export could not be completed.',
      );
    } finally {
      setExporting(false);
    }
  };

  const purgeRange = async (): Promise<void> => {
    const from = new Date(purgeFrom()).getTime();
    const to = new Date(purgeTo()).getTime();
    if (!Number.isFinite(from) || !Number.isFinite(to) || from >= to) {
      setPurgeStatus('Choose a valid start and end date.');
      return;
    }
    if (!window.confirm('Delete recorded repository history in this date range? Live sessions, tasks, code, Runner Memory and managed job output are kept.')) return;
    setPurging(true);
    setPurgeStatus(null);
    try {
      const deleted = await props.store.purgeActivity({ from, to });
      setPurgeStatus(`Deleted ${deleted} recorded Work Session${deleted === 1 ? '' : 's'}.`);
    } catch (cause) {
      setPurgeStatus(cause instanceof Error ? cause.message : 'History cleanup failed.');
    } finally {
      setPurging(false);
    }
  };

  return (
    <div class="history-diagnostics">
      <div class="history-diagnostics__status">
        <div>
          <strong>Repository history authority</strong>
          <p>Owner-only export and cleanup over the existing journal. Runs, tasks, code and Runner Memory remain separate authorities.</p>
        </div>
        <span>{state.activityConnection.replaceAll('-', ' ')}</span>
      </div>

      <div class="history-diagnostics__actions">
        <Button
          aria-pressed={state.activity?.enabled ?? true}
          onClick={() => void props.store.setActivityEnabled(!(state.activity?.enabled ?? true))}
        >
          {(state.activity?.enabled ?? true) ? 'Turn model history recording off' : 'Turn model history recording on'}
        </Button>
        <Button
          disabled={!state.activity?.selected || exporting()}
          onClick={() => void exportSession()}
        >
          {exporting() ? 'Exporting…' : 'Export selected Work Session'}
        </Button>
        <Button
          disabled={!state.activity?.selected}
          onClick={() => void props.store.removeActivity()}
        >
          Delete selected Work Session history
        </Button>
      </div>

      <Show when={state.activity?.selected}>
        {session => (
          <p class="history-diagnostics__identity">
            Selected session <code>{session()}</code>
          </p>
        )}
      </Show>
      <Show when={exportError()}>
        {message => <p class="observability-notice" role="alert">{message()}</p>}
      </Show>

      <div class="history-diagnostics__purge">
        <div>
          <strong>Purge recorded history by date range</strong>
          <p>Only non-live journal history and private diagnostic payloads in the selected range are removed.</p>
        </div>
        <label>
          <span>From</span>
          <input type="datetime-local" value={purgeFrom()} onInput={event => setPurgeFrom(event.currentTarget.value)} />
        </label>
        <label>
          <span>To</span>
          <input type="datetime-local" value={purgeTo()} onInput={event => setPurgeTo(event.currentTarget.value)} />
        </label>
        <Button disabled={purging()} onClick={() => void purgeRange()}>
          {purging() ? 'Deleting…' : 'Delete range'}
        </Button>
      </div>
      <Show when={purgeStatus()}>
        {message => <p class="observability-notice" role="status">{message()}</p>}
      </Show>
    </div>
  );
}
