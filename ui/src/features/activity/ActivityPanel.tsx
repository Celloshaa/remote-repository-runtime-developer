import { Show, createSignal, onCleanup } from 'solid-js';
import type { JSX } from 'solid-js';
import type { AppStore } from '../../app/store';
import {
  readActivity,
  readActivityPayloadPage,
  readCompleteActivityPayload,
} from '../../api/activity';
import { Button } from '../../design/primitives/Button';
import { tasksOf } from '../plan/model';
import { ActivityView } from './ActivityView';
import { sessionTitle } from './model';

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

export function ActivityPanel(props: { store: AppStore }): JSX.Element {
  const state = props.store.state;
  const [exporting, setExporting] = createSignal(false);
  const [exportError, setExportError] = createSignal<string | null>(null);
  onCleanup(() => {
    props.store.stopActivityObservation();
  });

  const exportSession = async () => {
    const snapshot = state.activity;
    const runner = state.selectedRunner;
    const project = props.store.workspaceProject()?.name;
    if (!snapshot || snapshot.project !== project || !snapshot.selected || !runner || !project) return;
    setExportError(null);
    setExporting(true);
    try {
      const session = snapshot.selected;
      const controller = new AbortController();
      let activity = snapshot;
      let historyCursor = activity.pagination.history.next_cursor;
      while (historyCursor) {
        const priorCursor = historyCursor;
        const page = await readActivity(runner, project, controller.signal, session, {
          historyCursor,
          sessionLimit: 1,
        });
        if (page.selected !== session) throw new Error('Activity export session changed while paging history.');
        activity = {
          ...activity,
          revision: page.revision,
          spans: mergeRows(activity.spans, page.spans, value => value.span_id),
          checkpoints: mergeRows(activity.checkpoints, page.checkpoints, value => value.checkpoint_id),
          transport: mergeRows(activity.transport, page.transport, value => value.event_id),
          operations: mergeRows(activity.operations, page.operations, value => value.operation_ref),
          ending: activity.ending ?? page.ending,
          pagination: { ...activity.pagination, history: page.pagination.history },
        };
        historyCursor = page.pagination.history.next_cursor;
        if (historyCursor === priorCursor) throw new Error('Activity export history cursor did not advance.');
      }

      const payloadRefs = new Set<string>();
      for (const boundary of activity.transport ?? []) {
        if (boundary.payload?.sha256) payloadRefs.add(boundary.payload.sha256);
      }
      for (const operation of activity.operations ?? []) {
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
        kind: 'developer_activity_diagnostic_bundle',
        exported_at: new Date().toISOString(),
        activity,
        payloads,
        durable_output: 'Managed job output remains canonical in Runs and is not duplicated here.',
      };
      const url = URL.createObjectURL(
        new Blob([JSON.stringify(bundle, null, 2)], { type: 'application/json' }),
      );
      const link = document.createElement('a');
      const selected = activity.sessions.find(candidate => candidate.session_id === session);
      link.href = url;
      link.download = `developer-activity-${safeFilePart(project)}-${safeFilePart(sessionTitle(selected))}.json`;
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

  const diagnosticContext = () => {
    const runner = state.selectedRunner;
    const project = props.store.workspaceProject()?.name;
    const session = state.activity?.selected;
    return runner && project && session ? { runner, project, session } : null;
  };

  return <>
    <Show when={state.activityError}>
      <p role="alert" class="activity-notice">{state.activityError}</p>
    </Show>
    <Show when={state.planError}>
      <p class="activity-notice">
        Current plan details are temporarily unavailable. Activity remains connected independently,
        and recorded task links remain visible.
      </p>
    </Show>
    <Show when={exportError()}>
      <p role="alert" class="activity-notice">{exportError()}</p>
    </Show>
    <ActivityView
      project={props.store.workspaceProject()?.name ?? ''}
      repository={state.workspacePath ?? ''}
      sessions={state.activity?.sessions ?? []}
      ownerControls={
        <Button
          aria-pressed={state.activity?.enabled ?? true}
          onClick={() => void props.store.setActivityEnabled(!(state.activity?.enabled ?? true))}
        >
          {(state.activity?.enabled ?? true) ? 'Turn Model Activity off' : 'Turn Model Activity on'}
        </Button>
      }
      session={state.activity?.selected ?? null}
      spans={state.activity?.spans ?? []}
      checkpoints={state.activity?.checkpoints ?? []}
      transport={state.activity?.transport ?? []}
      operations={state.activity?.operations ?? []}
      turns={state.activity?.turns ?? []}
      providers={state.capabilities?.mcp_servers ?? []}
      providerError={state.capabilitiesError}
      tasks={tasksOf(state.plan?.project === props.store.workspaceProject()?.name ? state.plan : null)}
      planRevision={
        state.plan?.project === props.store.workspaceProject()?.name
          ? state.plan?.revision ?? null
          : null
      }
      connection={state.activityConnection}
      modelActivityEnabled={state.activity?.enabled ?? true}
      taskFilter={state.activityTask}
      live={state.activity?.live ?? false}
      ending={state.activity?.ending}
      jobs={state.activity?.jobs ?? []}
      sessionsHasMore={state.activity?.pagination.sessions.has_more ?? false}
      historyHasMore={state.activity?.pagination.history.has_more ?? false}
      degradation={state.activity?.degraded ? 'Some Activity could not be recorded or read.' : null}
      onSession={session => props.store.activityLink(state.activityTask, session)}
      onMoreSessions={() => void props.store.loadOlderActivitySessions()}
      onMoreHistory={() => void props.store.loadOlderActivityHistory()}
      onTaskFilter={task => props.store.activityLink(task)}
      onPlan={props.store.planLink}
      onPayload={async (payload, offset) => {
        const context = diagnosticContext();
        if (!context) throw new Error('Activity diagnostic context is unavailable.');
        return readActivityPayloadPage(
          context.runner,
          context.project,
          context.session,
          payload,
          offset,
        );
      }}
      exporting={exporting()}
      onExport={() => void exportSession()}
      onDelete={() => void props.store.removeActivity()}
      onPurge={request => props.store.purgeActivity(request)}
    />
  </>;
}
