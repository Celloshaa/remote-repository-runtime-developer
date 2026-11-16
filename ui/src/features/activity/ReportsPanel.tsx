import { For, Show, createMemo, createSignal } from 'solid-js';
import type { JSX } from 'solid-js';
import type { AppStore } from '../../app/store';
import { Badge } from '../../design/primitives/Badge';
import { Button } from '../../design/primitives/Button';
import type { FindingReport, FindingReportState } from './model';
import { HistoryFilters } from './HistoryFilters';
import './observability.css';

type ReportFilter = 'active' | 'all' | FindingReportState;

function timestamp(value: number): string {
  return new Date(value).toLocaleString();
}

function stateTone(state: FindingReportState): 'neutral' | 'ok' | 'warn' {
  if (state === 'active') return 'ok';
  if (state === 'superseded') return 'warn';
  return 'neutral';
}

function stateLabel(state: FindingReportState): string {
  return state.replace(/^./, value => value.toUpperCase());
}

export function ReportsPanel(props: { store: AppStore }): JSX.Element {
  const state = props.store.state;
  const [filter, setFilter] = createSignal<ReportFilter>('active');
  const reports = createMemo(() => {
    const values = props.store.findingReportItems();
    return filter() === 'all'
      ? [...values].reverse()
      : values.filter(report => report.state === filter()).reverse();
  });

  const openConsole = (report: FindingReport): void => {
    if (!report.linked_event_id) return;
    props.store.navigate('console', state.workspacePath, true, {
      session: report.session_id,
      turn: report.turn_id ?? '',
      event: report.linked_event_id,
    });
  };

  return (
    <section class="observability-surface reports-surface" aria-labelledby="reports-heading">
      <header class="observability-header">
        <div>
          <p class="observability-eyebrow">Repository findings</p>
          <h2 id="reports-heading">Reports</h2>
          <p>Validated finding records with append-only correction and resolution history.</p>
        </div>
      </header>

      <HistoryFilters store={props.store} surface="reports" />

      <div class="reports-toolbar">
        <label>
          <span>Show</span>
          <select
            aria-label="Finding report status"
            value={filter()}
            onChange={event => setFilter(event.currentTarget.value as ReportFilter)}
          >
            <option value="active">Active findings</option>
            <option value="all">All history</option>
            <option value="superseded">Superseded</option>
            <option value="resolved">Resolved</option>
          </select>
        </label>
        <Show when={state.activity?.pagination.history.has_more}>
          <Button onClick={() => void props.store.loadOlderActivityHistory()}>
            Load older reports
          </Button>
        </Show>
      </div>

      <Show when={state.activityError}>
        {message => <p class="observability-notice" role="alert">{message()}</p>}
      </Show>

      <div class="reports-list" role="list" aria-label="Finding reports">
        <Show
          when={reports().length > 0}
          fallback={
            <div class="observability-empty">
              {filter() === 'active'
                ? 'No active findings match this Work Session and turn.'
                : 'No finding reports match this filter.'}
            </div>
          }
        >
          <For each={reports()}>
            {report => (
              <article class="report-card" role="listitem">
                <header>
                  <div>
                    <Badge tone={stateTone(report.state)}>{stateLabel(report.state)}</Badge>
                    <time datetime={new Date(report.created_at).toISOString()}>
                      {timestamp(report.created_at)}
                    </time>
                  </div>
                  <code>{report.report_id}</code>
                </header>
                <h3>{report.title || 'Finding'}</h3>
                <p>{report.text}</p>
                <Show when={report.supersedes_report_id}>
                  {id => (
                    <p class="report-card__relation">
                      Supersedes <code>{id()}</code>
                    </p>
                  )}
                </Show>
                <div class="report-card__actions">
                  <Show when={report.linked_event_id}>
                    <Button onClick={() => openConsole(report)}>
                      Open Console event
                    </Button>
                  </Show>
                  <Button
                   
                    onClick={() => void navigator.clipboard.writeText(report.report_id)}
                  >
                    Copy report ID
                  </Button>
                  <Show when={report.linked_event_id}>
                    {id => (
                      <Button onClick={() => void navigator.clipboard.writeText(id())}>
                        Copy event ID
                      </Button>
                    )}
                  </Show>
                </div>
              </article>
            )}
          </For>
        </Show>
      </div>
    </section>
  );
}
