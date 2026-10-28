import { Show, createSignal, onCleanup, onMount } from 'solid-js';
import type { JSX } from 'solid-js';
import type { AppStore } from '../../app/store';
import {
  readActivityJobPage,
  readActivityPayloadPage,
  readCompleteActivityJobOutput,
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

export function ActivityPanel(props: { store: AppStore }): JSX.Element {
  const state = props.store.state;
  const [exporting, setExporting] = createSignal(false);
  const [exportError, setExportError] = createSignal<string | null>(null);
  const reconnect = () => {
    if (state.view === 'activity') void props.store.loadActivity(undefined, true);
  };
  onMount(() => window.addEventListener('online', reconnect));
  onCleanup(() => {
    window.removeEventListener('online', reconnect);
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
      const payloadRefs = new Set<string>();
      const jobRefs = new Set<string>();
      for (const boundary of snapshot.transport ?? []) {
        if (boundary.payload?.sha256) payloadRefs.add(boundary.payload.sha256);
        if (boundary.payload?.job_id) jobRefs.add(boundary.payload.job_id);
      }
      for (const operation of snapshot.operations ?? []) {
        if (operation.result?.sha256) payloadRefs.add(operation.result.sha256);
        if (operation.result?.job_id) jobRefs.add(operation.result.job_id);
      }

      const payloads: Record<string, { bytes: number; content: string }> = {};
      for (const digest of payloadRefs) {
        const bytes = await readCompleteActivityPayload(runner, project, snapshot.selected, digest);
        payloads[digest] = {
          bytes: bytes.length,
          content: new TextDecoder().decode(bytes),
        };
      }

      const jobs: Record<string, unknown> = {};
      for (const job of jobRefs) {
        jobs[job] = await readCompleteActivityJobOutput(runner, project, snapshot.selected, job);
      }

      const bundle = {
        kind: 'developer_activity_diagnostic_bundle',
        exported_at: new Date().toISOString(),
        activity: snapshot,
        payloads,
        jobs,
      };
      const url = URL.createObjectURL(
        new Blob([JSON.stringify(bundle, null, 2)], { type: 'application/json' }),
      );
      const link = document.createElement('a');
      const selected = snapshot.sessions.find(session => session.session_id === snapshot.selected);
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
      ownerControls={<>
        <Button
          aria-pressed={state.activity?.enabled ?? true}
          onClick={() => void props.store.setActivityEnabled(!(state.activity?.enabled ?? true))}
        >
          {(state.activity?.enabled ?? true) ? 'Turn Activity off' : 'Turn Activity on'}
        </Button>
        <Button onClick={reconnect}>Refresh</Button>
      </>}
      session={state.activity?.selected ?? null}
      spans={state.activity?.spans ?? []}
      checkpoints={state.activity?.checkpoints ?? []}
      transport={state.activity?.transport ?? []}
      operations={state.activity?.operations ?? []}
      providers={state.capabilities?.mcp_servers ?? []}
      providerError={state.capabilitiesError}
      tasks={tasksOf(state.plan?.project === props.store.workspaceProject()?.name ? state.plan : null)}
      planRevision={
        state.plan?.project === props.store.workspaceProject()?.name
          ? state.plan?.revision ?? null
          : null
      }
      connection={state.activityConnection}
      taskFilter={state.activityTask}
      planFresh={state.planConnection === 'live' && !state.planError}
      live={state.activity?.live ?? false}
      ending={state.activity?.ending}
      jobs={state.activity?.jobs ?? []}
      degradation={state.activity?.degraded ? 'Some Activity could not be recorded or read.' : null}
      onSession={session => props.store.activityLink(state.activityTask, session)}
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
      onJob={async (job, offset) => {
        const context = diagnosticContext();
        if (!context) throw new Error('Activity diagnostic context is unavailable.');
        return readActivityJobPage(
          context.runner,
          context.project,
          context.session,
          job,
          offset,
        );
      }}
      exporting={exporting()}
      onExport={() => void exportSession()}
      onDelete={() => void props.store.removeActivity()}
    />
  </>;
}
