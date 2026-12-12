import { createEffect, createMemo, createSignal, For, onCleanup, Show } from 'solid-js';
import { GuidanceConversation, relativeAge } from './GuidancePanel';
import { repositoryStatus } from '../../api/projects';
import { artifactContentUrl } from '../../api/artifacts';
import type {
  JsonObject,
  OpenRepositoryOutputHistoryTurnsItem,
  OpenRepositoryOutputHistoryTurnsItemLogItemsItem,
  ReadLogItemOutput,
} from '../../types/contract';
import type { AppStore } from '../../app/store';

type Props = {
  store: AppStore;
};

function metaNumber(metadata: JsonObject | undefined, key: string): number | undefined {
  const value = metadata?.[key];
  return typeof value === 'number' ? value : undefined;
}

function metaString(metadata: JsonObject | undefined, key: string): string | undefined {
  const value = metadata?.[key];
  return typeof value === 'string' ? value : undefined;
}

function intlParts(value: number, milliseconds: boolean): Record<string, string> {
  const options: Intl.DateTimeFormatOptions = {
    year: 'numeric',
    month: '2-digit',
    day: '2-digit',
    hour: '2-digit',
    minute: '2-digit',
    second: '2-digit',
    timeZoneName: 'short',
    hour12: false,
  };
  if (milliseconds) {
    (options as Intl.DateTimeFormatOptions & { fractionalSecondDigits: 3 }).fractionalSecondDigits = 3;
  }
  return Object.fromEntries(
    new Intl.DateTimeFormat('en-US', options)
      .formatToParts(new Date(value))
      .filter(part => part.type !== 'literal')
      .map(part => [part.type, part.value]),
  );
}

function exactDateTime(value: number, milliseconds = false): string {
  const parts = intlParts(value, milliseconds);
  return `${parts.year}-${parts.month}-${parts.day} ${parts.hour}:${parts.minute}:${parts.second}${milliseconds && parts.fractionalSecond ? `.${parts.fractionalSecond}` : ''} ${parts.timeZoneName ?? ''}`.trim();
}

function exactTime(value: number): string {
  const parts = intlParts(value, true);
  return `${parts.hour}:${parts.minute}:${parts.second}${parts.fractionalSecond ? `.${parts.fractionalSecond}` : ''} ${parts.timeZoneName ?? ''}`.trim();
}

function elapsedLabel(startedAt: number, now: number): string {
  const total = Math.max(0, Math.floor((now - startedAt) / 1000));
  const hours = Math.floor(total / 3600);
  const minutes = Math.floor((total % 3600) / 60);
  const seconds = total % 60;
  return hours > 0
    ? `${hours}:${String(minutes).padStart(2, '0')}:${String(seconds).padStart(2, '0')}`
    : `${String(minutes).padStart(2, '0')}:${String(seconds).padStart(2, '0')}`;
}

function nearTop(element: HTMLElement, threshold = 56): boolean {
  return element.scrollTop <= threshold;
}

function isRtl(text: string): boolean {
  return /[\u0590-\u08ff]/.test(text);
}

function verbLabel(kind: string): string {
  const normalized = kind.trim().toLowerCase();
  if (normalized === 'called') return 'Called';
  if (normalized === 'ran') return 'Ran';
  if (normalized === 'viewed') return 'Viewed';
  if (normalized === 'added') return 'Added';
  return normalized ? normalized.charAt(0).toUpperCase() + normalized.slice(1) : 'Log';
}

function printable(value: unknown): string {
  if (typeof value === 'string') return value;
  if (value === null || value === undefined) return '';
  return JSON.stringify(value, null, 2);
}

function detailText(value: ReadLogItemOutput | undefined): string {
  if (!value) return 'Loading detail…';
  const detail = value.detail;
  if (!detail) return value.summary;
  const ordered = ['command', 'request', 'arguments', 'result', 'output', 'stdout', 'stderr', 'diff'];
  const lines: string[] = [];
  const seen = new Set<string>();
  for (const key of ordered) {
    if (!(key in detail)) continue;
    seen.add(key);
    const rendered = printable(detail[key]);
    if (rendered) lines.push(rendered);
  }
  for (const [key, raw] of Object.entries(detail)) {
    if (seen.has(key) || ['duration_ms', 'tool', 'status'].includes(key)) continue;
    const rendered = printable(raw);
    if (rendered) lines.push(`${key}: ${rendered}`);
  }
  return lines.join('\n') || value.summary;
}

function detailDuration(value: ReadLogItemOutput | undefined): string {
  const duration = value?.detail?.duration_ms;
  return typeof duration === 'number' ? `${duration} ms` : '—';
}

export function ConsolePanel(props: Props) {
  const { state } = props.store;
  const [page, setPage] = createSignal(0);
  const [turnSection, setTurnSection] = createSignal<'overview' | 'conversation' | 'logs' | 'details'>('overview');
  const [loadingTurns, setLoadingTurns] = createSignal<Record<string, boolean>>({});
  const [expandedItems, setExpandedItems] = createSignal<Record<string, boolean>>({});
  const logWindows = new Map<string, HTMLDivElement>();
  const initializedLogWindows = new Set<string>();
  const liveConnection = () => state.repositoryLiveConnection;
  const [newActivity, setNewActivity] = createSignal<Record<string, number>>({});
  const [guidanceNeedsOwnerInput, setGuidanceNeedsOwnerInput] = createSignal<Record<string, number>>({});
  const [deletingTurnId, setDeletingTurnId] = createSignal<string | null>(null);
  const [confirmDeleteTurnId, setConfirmDeleteTurnId] = createSignal<string | null>(null);
  const [expandedPrompts, setExpandedPrompts] = createSignal<Record<string, boolean>>({});
  const [loadingPrompts, setLoadingPrompts] = createSignal<Record<string, boolean>>({});
  const [closingTurnId, setClosingTurnId] = createSignal<string | null>(null);
  const [clearingTurns, setClearingTurns] = createSignal(false);
  const [clock, setClock] = createSignal(Date.now());
  let repositoryIdentity = '';
  let selectedIdentity = '';
  const requestedReviews = new Set<string>();

  const repository = () => state.historyRepository;
  const turns = () => repository()?.history.turns ?? [];
  const [availableBranches, setAvailableBranches] = createSignal<string[]>([]);
  const [branchListError, setBranchListError] = createSignal<string | null>(null);
  const branchRepository = createMemo(() => repository() && state.selectedRunner
    ? `${state.selectedRunner}\0${repository()!.project}` : '');
  const branchOptions = createMemo(() => [...new Set([
    ...availableBranches(), state.historyBranch,
    ...turns().map(turn => metaString(turn.metadata, 'git_branch') ?? ''),
  ].filter(Boolean))].sort((a, b) => a.localeCompare(b)));
  async function refreshBranches(): Promise<void> {
    const identity = branchRepository();
    if (!identity) return;
    const [runner, project] = identity.split('\0');
    try {
      const status = await repositoryStatus(runner, project);
      if (identity !== branchRepository()) return;
      setAvailableBranches(status.branches.map(branch => branch.name));
      setBranchListError(null);
    } catch (error) {
      if (identity === branchRepository()) setBranchListError(error instanceof Error ? error.message : 'Branch list unavailable.');
    }
  }
  createEffect(() => {
    const identity = branchRepository();
    setAvailableBranches([]);
    setBranchListError(null);
    if (identity) void refreshBranches();
  });
  const totalTurns = () => turns().length;
  const pageTurns = createMemo(() => turns().slice(page() * 10, page() * 10 + 10));
  // History refresh replaces snapshots, but the focused composer belongs to the Turn ID.
  const selectedTurnId = () => state.historyTurn;
  const pageTurnIds = () => turns().filter(turn => turn.turn_id === selectedTurnId()).map(turn => turn.turn_id);
  const rangeStart = () => totalTurns() === 0 ? 0 : page() * 10 + 1;
  const rangeEnd = () => Math.min((page() + 1) * 10, totalTurns());
  const canNewer = () => page() > 0;
  const canOlder = () => rangeEnd() < totalTurns() || Boolean(repository()?.history.has_more);

  createEffect(() => {
    const opened = repository();
    if (!opened) return;
    const identity = `${state.selectedRunner ?? ''}\u0000${opened.repository}`;
    if (!identity || identity === repositoryIdentity) return;
    repositoryIdentity = identity;
    setPage(0);
    selectedIdentity = '';
    requestedReviews.clear();
    setExpandedItems({});
    setExpandedPrompts({});
    setConfirmDeleteTurnId(null);
    setNewActivity({});
    initializedLogWindows.clear();
  });

  createEffect(() => {
    if (!repository()) return;
    const id = selectedTurnId() ?? '';
    if (id === selectedIdentity) return;
    selectedIdentity = id;
    setTurnSection(new URLSearchParams(location.hash.split('?')[1] ?? '').get('section') === 'conversation' ? 'conversation' : 'overview');
    if (id) {
      const turn = turns().find(item => item.turn_id === id);
      if (!turn?.hydrated) void loadTurn(id);
    }
  });

  const openNotificationConversation = () => {
    const params = new URLSearchParams(location.hash.split('?')[1] ?? '');
    if (params.get('turn') === selectedTurnId() && params.get('section') === 'conversation') {
      setTurnSection('conversation');
    }
  };
  window.addEventListener('hashchange', openNotificationConversation);
  onCleanup(() => window.removeEventListener('hashchange', openNotificationConversation));

  createEffect(() => {
    if (turnSection() !== 'overview') return;
    const turn = turns().find(item => item.turn_id === selectedTurnId());
    for (const item of turn?.log_items ?? []) {
      if (item.kind !== 'review' || !item.detail_available
        || props.store.repositoryLogItemDetail(item.item_id) || requestedReviews.has(item.item_id)) continue;
      requestedReviews.add(item.item_id);
      void props.store.loadRepositoryLogItem(item.item_id);
    }
  });

  const clockTimer = typeof window !== 'undefined'
    ? window.setInterval(() => setClock(Date.now()), 1000)
    : undefined;

  onCleanup(() => {
    if (clockTimer !== undefined) window.clearInterval(clockTimer);
  });

  function clearNewActivity(turnId: string): void {
    if (!newActivity()[turnId]) return;
    setNewActivity(current => ({ ...current, [turnId]: 0 }));
  }

  function scrollToLatest(turnId: string): void {
    const element = logWindows.get(turnId);
    if (!element) return;
    element.scrollTop = 0;
    clearNewActivity(turnId);
  }

  function handleLogScroll(turnId: string): void {
    const element = logWindows.get(turnId);
    if (element && nearTop(element)) clearNewActivity(turnId);
  }


  const seenLogs = new Map<string, Set<string>>();
  createEffect(() => {
    for (const turn of turns()) {
      const ids = new Set((turn.log_items ?? []).map(item => item.item_id));
      const previous = seenLogs.get(turn.turn_id);
      seenLogs.set(turn.turn_id, ids);
      const count = previous ? [...ids].filter(id => !previous.has(id)).length : 0;
      if (!count) continue;
      const element = logWindows.get(turn.turn_id);
      const follow = !element || nearTop(element);
      requestAnimationFrame(() => {
        if (follow) scrollToLatest(turn.turn_id);
        else setNewActivity(current => ({...current, [turn.turn_id]:(current[turn.turn_id] ?? 0)+count}));
      });
    }
  });

  function registerLogWindow(turnId: string, element: HTMLDivElement): void {
    logWindows.set(turnId, element);
    if (initializedLogWindows.has(turnId)) return;
    initializedLogWindows.add(turnId);
    requestAnimationFrame(() => {
      element.scrollTop = 0;
    });
  }

  async function loadTurn(turnId: string): Promise<void> {
    if (loadingTurns()[turnId]) return;
    setLoadingTurns(current => ({ ...current, [turnId]: true }));
    try { await props.store.loadRepositoryTurn(turnId); }
    finally { setLoadingTurns(current => ({ ...current, [turnId]: false })); }
  }

  function openTurn(turnId: string): void {
    props.store.historyLink('console', turnId);
    if (typeof window !== 'undefined') window.scrollTo(0, 0);
  }

  async function loadOlderLogs(turnId: string): Promise<void> {
    const window = logWindows.get(turnId);
    if (!window) return;
    const bottomOffset = window.scrollHeight - window.scrollTop - window.clientHeight;
    await props.store.loadOlderRepositoryTurnLogs(turnId);
    requestAnimationFrame(() => requestAnimationFrame(() => {
      window.scrollTop = Math.max(0, window.scrollHeight - window.clientHeight - bottomOffset);
    }));
  }

  async function toggleDetail(item: OpenRepositoryOutputHistoryTurnsItemLogItemsItem): Promise<void> {
    const next = !expandedItems()[item.item_id];
    if (next && item.detail_available && !props.store.repositoryLogItemDetail(item.item_id)) {
      await props.store.loadRepositoryLogItem(item.item_id);
    }
    setExpandedItems(current => ({ ...current, [item.item_id]: next }));
  }

  async function olderPage(): Promise<void> {
    if (!canOlder()) return;
    const nextPage = page() + 1;
    const requiredStart = nextPage * 10;
    if (turns().length <= requiredStart && repository()?.history.has_more) {
      await props.store.loadOlderRepositoryHistory();
    }
    if (props.store.repositoryTurns().length > requiredStart) setPage(nextPage);
  }

  function newerPage(): void {
    if (canNewer()) setPage(value => Math.max(0, value - 1));
  }

  function turnLogCount(turn: OpenRepositoryOutputHistoryTurnsItem): number {
    return metaNumber(turn.metadata, 'log_count') ?? (turn.log_items?.length ?? 0);
  }

  function turnArtifactCount(turn: OpenRepositoryOutputHistoryTurnsItem): number {
    return metaNumber(turn.metadata, 'artifact_count') ?? (turn.artifacts?.length ?? 0);
  }

  function promptPreview(turn: OpenRepositoryOutputHistoryTurnsItem): string {
    return (metaString(turn.metadata, 'prompt_preview') ?? turn.title ?? 'Prompt unavailable').slice(0, 240);
  }

  async function togglePrompt(turn: OpenRepositoryOutputHistoryTurnsItem): Promise<void> {
    const id = turn.turn_id;
    if (loadingPrompts()[id]) return;
    if (expandedPrompts()[id]) {
      setExpandedPrompts(current => ({ ...current, [id]: false }));
      return;
    }
    if (turn.user_prompt === undefined) {
      setLoadingPrompts(current => ({ ...current, [id]: true }));
      try { await props.store.loadRepositoryTurn(id, 'prompt'); }
      finally { setLoadingPrompts(current => ({ ...current, [id]: false })); }
    }
    if (props.store.repositoryTurns().some(candidate => candidate.turn_id === id && candidate.user_prompt !== undefined)) {
      setExpandedPrompts(current => ({ ...current, [id]: true }));
    }
  }

  function compactId(value: string): string {
    return value.length > 14 ? `${value.slice(0, 8)}…${value.slice(-4)}` : value;
  }

  function continuationState(turn: OpenRepositoryOutputHistoryTurnsItem): string | null {
    const continuation = turn.metadata?.continuation;
    if (!continuation || typeof continuation !== 'object' || Array.isArray(continuation)) return null;
    const value = (continuation as { state?: unknown }).state;
    return typeof value === 'string' ? value : null;
  }

  async function copyIdentity(event: MouseEvent, value: string): Promise<void> {
    event.stopPropagation();
    await navigator.clipboard.writeText(value);
  }

  async function closeTurn(turnId: string): Promise<void> {
    if (closingTurnId() || deletingTurnId() || clearingTurns()) return;
    setClosingTurnId(turnId);
    try {
      await props.store.closeActiveRepositoryTurn(turnId);
    } catch {
      // The store keeps the authoritative error in historyError and Console renders it below.
    } finally {
      setClosingTurnId(null);
    }
  }

  async function deleteTurn(turnId: string): Promise<void> {
    if (confirmDeleteTurnId() !== turnId || deletingTurnId() || clearingTurns()) return;
    const logIds = new Set(repository()?.history.turns.find(turn => turn.turn_id === turnId)?.log_items?.map(item => item.item_id) ?? []);
    setDeletingTurnId(turnId);
    try {
      await props.store.deleteRepositoryHistoryTurn(turnId);
      setConfirmDeleteTurnId(null);
      setExpandedPrompts(current => { const next = { ...current }; delete next[turnId]; return next; });
      setExpandedItems(current => Object.fromEntries(Object.entries(current).filter(([id]) => !logIds.has(id))));
      logWindows.delete(turnId);
      initializedLogWindows.delete(turnId);
      if (selectedTurnId() === turnId) props.store.historyLink('console', null);
      setNewActivity(current => {
        const next = { ...current };
        delete next[turnId];
        return next;
      });
      if (pageTurns().length === 0 && page() > 0) setPage(value => Math.max(0, value - 1));
    } catch {
      // The store exposes the authoritative mutation error in the Console.
    } finally {
      setDeletingTurnId(null);
    }
  }

  async function clearTurns(): Promise<void> {
    const opened = repository();
    if (!opened || clearingTurns() || deletingTurnId()) return;
    const message = 'Clear stored Turn history for this repository? Any live Turn will be preserved. Logs and Guidance for deleted Turns will be removed. Retained outputs remain in Preview.';
    if (!window.confirm(message)) return;
    setClearingTurns(true);
    try {
      await props.store.clearRepositoryHistoryTurns();
      setPage(0);
      setExpandedItems({});
      setNewActivity({});
      if (selectedTurnId() && !repository()?.history.turns.some(turn => turn.turn_id === selectedTurnId())) props.store.historyLink('console', null);
    } finally {
      setClearingTurns(false);
    }
  }

  function pager() {
    return (
      <div class="pager">
        <button type="button" disabled={!canNewer()} onClick={newerPage}>← Newer</button>
        <span class="range">{rangeStart()}–{rangeEnd()} of {turns().length}{repository()?.history.has_more ? '+' : ''} {repository()?.project ?? 'repository'} turns</span>
        <button type="button" disabled={!canOlder()} onClick={() => void olderPage()}>Older →</button>
      </div>
    );
  }

  return (
    <section class="console-oracle" aria-labelledby="console-heading">
      <Show when={repository()} fallback={<div class="oracle"><b>CONSOLE</b> Open a repository to inspect its Conversation history.</div>}>
        {opened => (
          <>
            <Show when={!selectedTurnId()}>
            <div class="bar">
              <div>
                <h2 id="console-heading">Console</h2>
                <span class="sub">{opened().project} · {turns().filter(turn => turn.status === 'active').length} open Turns in this view · {state.historyBranch || 'All branches'}</span>
              </div>
              <div class="console-actions">
                <label class="console-branch-filter"><span>Branch</span>
                  <select value={state.historyBranch} aria-label="Filter history by branch" disabled={state.historyLoading}
                    onFocus={() => void refreshBranches()}
                    onChange={event => void props.store.filterRepositoryHistory(event.currentTarget.value)}>
                    <option value="">All branches</option>
                    <For each={branchOptions()}>{branch => <option value={branch}>{branch}</option>}</For>
                  </select>
                </label>
                <Show when={branchListError()}>{message => <span class="console-branch-error" role="status">{message()}</span>}</Show>
                <details class="console-history-actions">
                  <summary>History actions</summary>
                  <div class="console-history-actions__body">
                    <div>
                      <strong>Clear Turn history</strong>
                      <small>Deletes stored Turns, logs and Guidance. Any live Turn is preserved. Retained outputs stay in Preview.</small>
                    </div>
                    <button
                      class="danger-action"
                      type="button"
                      disabled={state.historyLoading || clearingTurns() || totalTurns() === 0}
                      title="Delete stored Turn history. Any live Turn is preserved."
                      onClick={() => void clearTurns()}
                    >
                      {clearingTurns() ? 'Clearing…' : 'Clear history…'}
                    </button>
                  </div>
                </details>
              </div>
            </div>
            <div class="console-list-toolbar"><span>Turn history · newest first</span>{pager()}</div>

            </Show>

            <Show when={state.historyError}>{message=><div class="console-history-error" role="alert">{message()}</div>}</Show>

            <Show when={!selectedTurnId()}>
              <div class="turn-index" aria-label="Turn list">
                <Show when={pageTurns().length} fallback={<p class="turn-empty">No Turns recorded yet. Work in this repository will appear here.</p>}>
                  <For each={pageTurns()}>{turn => <button type="button" class="turn-row" onClick={() => openTurn(turn.turn_id)} aria-label={`Open Turn: ${turn.title ?? promptPreview(turn)}`}>
                    <span class="turn-row__meta"><span class="turn-status" data-status={turn.status}>{turn.status.replaceAll('_', ' ')}</span><Show when={metaString(turn.metadata, 'git_branch')}>{branch => <span class="turn-branch" title={`Branch: ${branch()}`}>⑂ {branch()}</span>}</Show><time class="turn-date">{exactDateTime(turn.started_at)}</time></span>
                    <strong class="turn-row__title">{turn.title ?? promptPreview(turn)}</strong>
                    <Show when={turn.title && turn.title !== promptPreview(turn)}><span class="excerpt">{promptPreview(turn)}</span></Show>
                    <span class="turn-row__footer"><span>{turnLogCount(turn)} evidence items · {turnArtifactCount(turn)} outputs</span><span aria-hidden="true">Open Turn →</span></span>
                  </button>}</For>
                </Show>
              </div>
            </Show>
            <Show when={selectedTurnId() && !pageTurnIds().length}>
              <button type="button" class="turn-back" onClick={() => props.store.historyLink('console', null)}>← All Turns</button>
              <p role="status">{loadingTurns()[selectedTurnId()!] || state.historyLoading ? 'Loading Turn…' : 'This Turn is unavailable. Return to Console to choose another Turn.'}</p>
            </Show>
            <section class="turns" aria-label="Repository Conversation turns">
              <For each={pageTurnIds()}>
                {(turnId) => {
                  const turn = createMemo<OpenRepositoryOutputHistoryTurnsItem>(
                    previous => turns().find(item => item.turn_id === turnId) ?? previous,
                    turns().find(item => item.turn_id === turnId)!,
                  );
                  const active = () => turn().status === 'active';
                  const open = () => selectedTurnId() === turnId;
                  const logs = () => [...(turn().log_items ?? [])].sort((left, right) => right.ordinal - left.ordinal);
                  const position = () => turn().ordinal + 1;
                  const finalState = () => {
                    const value = turn().metadata?.final_state;
                    return value && typeof value === 'object' && !Array.isArray(value) ? value as JsonObject : undefined;
                  };
                  const elapsed = () => elapsedLabel(turn().started_at, clock());
                  const liveLabel = () => {
                    if (liveConnection() === 'idle') return 'NOT LIVE';
                    if (liveConnection() === 'connecting') return 'CONNECTING';
                    if (liveConnection() === 'reconnecting') return 'RECONNECTING';
                    return 'LIVE';
                  };
                  return (
                    <article
                      class="turn turn-page"
                      classList={{ active: active(), open: open() }}
                      data-repo={opened().project}
                    >
                      <nav class="turn-breadcrumb" aria-label="Turn breadcrumb">
                        <button type="button" class="turn-back" onClick={() => props.store.historyLink('console', null)}>← All Turns</button>
                        <span aria-hidden="true">/</span><span>Turn {position()}</span>
                      </nav>
                      <header class="turn-page-heading">
                        <div class="turn-page-heading__meta">
                          <span class="turn-status" data-status={turn().status}>{turn().status.replaceAll('_', ' ')}</span>
                          <Show when={metaString(turn().metadata, 'git_branch')}>{branch => <span class="turn-branch" title={`Branch: ${branch()}`}>⑂ {branch()}</span>}</Show><time class="turn-date">{exactDateTime(turn().started_at)}</time>
                          <Show when={active()}><span class="turn-live" data-connection={liveConnection()}><span class="live-spinner" aria-hidden="true" />{liveLabel()} · {elapsed()}</span></Show>
                        </div>
                        <h2 id="console-heading">{turn().title ?? promptPreview(turn())}</h2>
                        <p class="turn-page-heading__context">{opened().project} · Turn {position()} · {turnLogCount(turn())} evidence items · {turnArtifactCount(turn())} outputs</p>
                        <Show when={active() && continuationState(turn()) === 'awaiting_model_continuation'}><p class="turn-attention">Waiting for the model to continue.</p></Show>
                        <Show when={(guidanceNeedsOwnerInput()[turnId] ?? 0) > 0}><button class="turn-attention" type="button" onClick={() => setTurnSection('conversation')}>Needs you {guidanceNeedsOwnerInput()[turnId]} · Open conversation →</button></Show>
                      </header>

                      <Show when={open()}>
                        <nav class="turn-sections" aria-label="Turn sections">
                          <For each={['overview', 'conversation', 'logs', 'details'] as const}>{section =>
                            <button type="button" aria-pressed={turnSection() === section} onClick={() => setTurnSection(section)}>{section === 'logs' ? 'Activity' : section.charAt(0).toUpperCase() + section.slice(1)}</button>
                          }</For>
                        </nav>
                      </Show>
                      <div style={{ display: open() && turnSection() === 'conversation' ? '' : 'none' }}>
                      <Show when={open()}><GuidanceConversation
                        store={props.store}
                        turn={turn()}
                        active={active()}
                        now={clock()}
                        onNeedsOwnerInput={count => setGuidanceNeedsOwnerInput(values => {
                          if ((values[turnId] ?? 0) === count) return values;
                          const next = {...values};
                          if (count > 0) next[turnId] = count; else delete next[turnId];
                          return next;
                        })}
                      /></Show></div>

                      <Show when={open() && turnSection() === 'overview'}>
                        <section class="turn-progress" aria-label="Task progress">
                          <div class="turn-awareness">
                            <article><span class="turn-eyebrow">Latest activity</span><Show when={logs().find(item => item.kind !== 'review')} fallback={<p>No tool activity recorded yet.</p>}>{item => <><p>{item().summary}</p><time dateTime={new Date(item().occurred_at).toISOString()} title={exactDateTime(item().occurred_at)}>{relativeAge(item().occurred_at, clock())}</time></>}</Show></article>
                            <article><span class="turn-eyebrow">Latest model progress</span><Show when={logs().find(item => item.kind === 'review')} fallback={<p>Waiting for the first model review.</p>}>{item => <><p>{item().summary}</p><time dateTime={new Date(item().occurred_at).toISOString()} title={exactDateTime(item().occurred_at)}>{relativeAge(item().occurred_at, clock())}</time></>}</Show></article>
                          </div>
                          <h3>Progress &amp; decisions</h3>
                          <Show when={finalState()}><article class="progress-entry">
                            <h4>Turn outcome</h4><p>{String(finalState()?.summary ?? '')}</p>
                            <Show when={finalState()?.verification}><p>{String(finalState()?.verification)}</p></Show>
                            <Show when={finalState()?.next_action}><p>Next: {String(finalState()?.next_action)}</p></Show>
                          </article></Show>
                          <Show when={logs().some(item => item.kind === 'review')} fallback={<p>No model progress review has been recorded yet.</p>}>
                            <For each={logs().filter(item => item.kind === 'review')}>{item => {
                              const review = () => props.store.repositoryLogItemDetail(item.item_id)?.detail?.review as JsonObject | undefined;
                              return <article class="progress-entry" data-status={item.status}>
                                <time dateTime={new Date(item.occurred_at).toISOString()} title={exactDateTime(item.occurred_at)}>{relativeAge(item.occurred_at, clock())} · {exactTime(item.occurred_at)}</time><p>{item.summary}</p>
                                <Show when={review()}><div class="review-evidence"><For each={['finding','decision','milestone','verification','blocker','continuation']}>{key =>
                                  <Show when={typeof review()?.[key] === 'string' && String(review()?.[key]).trim()}><section class="evidence-card" data-field={key}><h4>{key}</h4><p>{String(review()?.[key])}</p></section></Show>
                                }</For></div></Show>
                                <Show when={!review() && item.detail_available}>
                                  <Show when={state.historyDetailLoading.includes(item.item_id)} fallback={<button type="button" onClick={() => void props.store.loadRepositoryLogItem(item.item_id)}>Retry loading evidence</button>}><p role="status">Loading evidence…</p></Show>
                                </Show>
                              </article>;
                            }}</For>
                          </Show>
                          <Show when={turn().log_has_more}><button type="button" onClick={() => void loadOlderLogs(turnId)}>Load earlier progress</button></Show>
                        </section>
                      </Show>
                      <div class="bodyhost" id={`turn-details-${turnId}`}>
                        <Show when={open() && loadingTurns()[turnId]}><p role="status">Loading from Runner…</p></Show>
                        <Show when={open() && turn().hydrated}>
                          <div class="body">
                            <section class="turn-management" style={{ display: turnSection() === 'details' ? '' : 'none' }}>
                              <h3>Turn controls</h3><p>Ending this Turn stops its temporary jobs and browser tabs. Deployed services and retained outputs are preserved.</p>
                              <Show when={active()}><button class="turn-close" type="button" disabled={Boolean(closingTurnId()) || state.historyLoading} onClick={() => void closeTurn(turnId)}>{closingTurnId() === turnId ? 'Closing…' : 'Close turn'}</button></Show>
                              <Show when={!active()}><Show when={confirmDeleteTurnId() === turnId} fallback={<button class="danger-link" type="button" disabled={Boolean(deletingTurnId())} onClick={() => setConfirmDeleteTurnId(turnId)}>Delete Turn…</button>}>
                                <p>Delete this Turn, its logs and Guidance? Retained outputs remain in Preview.</p>
                                <button class="danger-link" type="button" disabled={Boolean(deletingTurnId())} onClick={() => void deleteTurn(turnId)}>{deletingTurnId() === turnId ? 'Deleting…' : 'Confirm delete'}</button>
                                <button type="button" onClick={() => setConfirmDeleteTurnId(null)}>Cancel</button>
                              </Show></Show>
                              <details class="turn-identities"><summary>Technical details</summary><div class="identityline">
                                <button class="id-copy" type="button" aria-label={`C ${compactId(turn().conversation_id)} — Copy Conversation ID ${turn().conversation_id}`} onClick={event => void copyIdentity(event, turn().conversation_id)}>Copy Conversation ID</button>
                                <button class="id-copy" type="button" aria-label={`T ${compactId(turnId)} — Copy Turn ID ${turnId}`} onClick={event => void copyIdentity(event, turnId)}>Copy Turn ID</button>
                              </div></details>
                            </section>
                            <section class="prompt" style={{ display: turnSection() === 'details' ? '' : 'none' }}>
                              <div class="label">User prompt</div>
                              <div class="prompttext" classList={{ rtl: isRtl(promptPreview(turn())) }}>
                                {expandedPrompts()[turnId] ? turn().user_prompt : promptPreview(turn())}
                              </div>
                              <button type="button" disabled={loadingPrompts()[turnId]} onClick={() => void togglePrompt(turn())}>
                                {loadingPrompts()[turnId] ? 'Loading prompt…' : expandedPrompts()[turnId] ? 'Show less' : 'Show more'}
                              </button>
                              <div class="foot">
                                <span>repository {opened().project}</span>
                                <span>{turnId}</span>
                                <span>{expandedPrompts()[turnId] ? 'exact host prompt bytes' : 'compact preview · full prompt loads on request'}</span>
                              </div>
                            </section>

                            <section class="logsection" style={{ display: turnSection() === 'logs' ? '' : 'none' }}>
                              <div class="loghead">
                                <div><strong>Execution log</strong> <span>{logs().length} loaded of {turnLogCount(turn())}</span></div>
                                <span>newest first · older below</span>
                              </div>
                              <div
                                class="logwindow"
                                ref={element => registerLogWindow(turnId, element)}
                                onScroll={() => handleLogScroll(turnId)}
                              >
                                <div class="latestbar">
                                  <button
                                    class="showlatest"
                                    classList={{ 'showlatest--new': (newActivity()[turnId] ?? 0) > 0 }}
                                    type="button"
                                    onClick={() => scrollToLatest(turnId)}
                                  >
                                    ↑ Show latest{(newActivity()[turnId] ?? 0) > 0 ? ` · ${newActivity()[turnId]} new` : ''}
                                  </button>
                                  <Show when={active()}>
                                    <div class="latest-live" aria-live="polite">
                                      <span class="live-dot" aria-hidden="true" />
                                      <span>{liveLabel()} · {elapsed()}</span>
                                    </div>
                                  </Show>
                                </div>
                                <div class="terminal">
                                  <For each={logs().filter(item => item.kind !== 'review')}>
                                    {item => {
                                      const expanded = () => Boolean(expandedItems()[item.item_id]);
                                      const detail = () => props.store.repositoryLogItemDetail(item.item_id);
                                      const command = () => item.request_preview ?? item.summary;
                                      const output = () => item.result_preview ?? (item.request_preview ? item.summary : '');
                                      const verb = () => verbLabel(item.kind);
                                      const metadata = () => [
                                        ['repository', opened().project],
                                        ['timestamp', exactDateTime(item.occurred_at, true)],
                                        ['tool', item.tool ?? '—'],
                                        ['status', item.status ?? '—'],
                                        ['duration', detailDuration(detail())],
                                        ['turn_id', turnId],
                                        ['item_id', item.item_id],
                                        ['detail', item.detail_available ? (detail() ? 'loaded · read_log_item()' : 'lazy · read_log_item()') : 'inline'],
                                      ];
                                      return (
                                        <div class="entry" data-kind={item.kind} data-status={item.status} classList={{ expanded: expanded() }}>
                                          <div class="line">
                                            <span class="bullet">•</span>
                                            <span class={`verb ${verb()}`}>{verb()}</span>
                                            <span class="cmd">{command()}</span>
                                            <span class="time" title={exactDateTime(item.occurred_at)}>{relativeAge(item.occurred_at, clock())} · {exactTime(item.occurred_at)}</span>
                                          </div>
                                          <Show when={output()}>
                                            <div class="out">{output()}</div>
                                          </Show>
                                          <Show when={item.detail_available}>
                                            <Show when={!expanded()}>
                                              <div class="truncate">… detail available · lazy</div>
                                            </Show>
                                            <button class="show" type="button" onClick={() => void toggleDetail(item)}>
                                              {expanded() ? '− Show less' : '+ Show more'}
                                            </button>
                                            <Show when={expanded()}>
                                              <div class="full">{detailText(detail())}</div>
                                            </Show>
                                          </Show>
                                          <details class="meta">
                                            <summary>metadata</summary>
                                            <div class="metagrid">
                                              <For each={metadata()}>
                                                {([label, value]) => <div><span>{label}</span><code>{value}</code></div>}
                                              </For>
                                            </div>
                                          </details>
                                        </div>
                                      );
                                    }}
                                  </For>
                                </div>
                                <div class="loadolder">
                                  <Show
                                    when={turn().log_has_more}
                                    fallback={<span class="begin">beginning of Turn log</span>}
                                  >
                                    <button type="button" disabled={state.historyLoading} onClick={() => void loadOlderLogs(turnId)}>
                                      ↓ Load 20 older · lazy
                                    </button>
                                  </Show>
                                </div>
                              </div>
                            </section>

                            <Show when={turnSection() === 'overview'}><section class="turn-outputs"><h3>Turn outputs</h3>
                              <Show when={turn().artifacts?.length} fallback={<p>No outputs registered for this Turn.</p>}>
                                <For each={turn().artifacts}>{item => <article><strong>{item.label}</strong><div><span>{item.stale ? 'Stale' : 'Ready'}</span><Show when={state.selectedRunner}>{runner => <a href={artifactContentUrl(runner(), item.artifact_id)} target="_blank" rel="noopener noreferrer">Open output ↗</a>}</Show></div></article>}</For>
                              </Show>
                              <Show when={turn().artifact_has_more}><button type="button" onClick={() => void props.store.loadOlderRepositoryTurnArtifacts(turnId)}>Load earlier outputs</button></Show>
                              <button type="button" onClick={() => props.store.historyLink('preview', null)}>View in Preview</button>
                            </section></Show>
                            <div class="turnfoot" style={{ display: turnSection() === 'details' ? '' : 'none' }}>
                              <span>Turn-scoped history · retained repository outputs stay in Preview</span>
                              <div class="turnfoot-actions">
                                <span>repo: {opened().project}</span>
                              </div>
                            </div>
                          </div>
                        </Show>
                      </div>
                    </article>
                  );
                }}
              </For>
            </section>

            <Show when={!selectedTurnId()}><div class="bottom">{pager()}</div></Show>

          </>
        )}
      </Show>
    </section>
  );
}
