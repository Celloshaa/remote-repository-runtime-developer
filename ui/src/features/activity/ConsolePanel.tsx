import { createEffect, createMemo, createSignal, For, onCleanup, Show } from 'solid-js';
import { observeRepositoryTurn, readRepositoryConversations, type RepositoryTurnObserver } from '../../api/history';
import type {
  JsonObject,
  OpenRepositoryOutputConversation,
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
  const [openTurns, setOpenTurns] = createSignal<Record<string, boolean>>({});
  const [turnViews, setTurnViews] = createSignal<Record<string, TurnView>>({});
  const [sectionLoading, setSectionLoading] = createSignal<Record<string, boolean>>({});
  const [expandedItems, setExpandedItems] = createSignal<Record<string, boolean>>({});
  const logWindows = new Map<string, HTMLDivElement>();
  const initializedLogWindows = new Set<string>();
  const [liveConnection, setLiveConnection] = createSignal<'idle' | 'connecting' | 'live' | 'reconnecting'>('idle');
  const [newActivity, setNewActivity] = createSignal<Record<string, number>>({});
  const [deletingTurnId, setDeletingTurnId] = createSignal<string | null>(null);
  const [clearingTurns, setClearingTurns] = createSignal(false);
  const [clock, setClock] = createSignal(Date.now());
  let liveObserver: RepositoryTurnObserver | undefined;
  let liveObserverKey = '';
  let liveObserverGeneration = 0;
  let conversationIdentity = '';
  let conversationListIdentity = '';
  let conversationListGeneration = 0;
  const [conversations, setConversations] = createSignal<OpenRepositoryOutputConversation[]>([]);
  const [conversationCursor, setConversationCursor] = createSignal<string>();
  const [conversationsLoading, setConversationsLoading] = createSignal(false);
  const [conversationError, setConversationError] = createSignal('');

  const repository = () => state.historyRepository;
  const turns = () => props.store.repositoryTurns();
  const totalTurns = () => repository()?.conversation?.turn_count ?? turns().length;
  const pageTurns = createMemo(() => turns().slice(page() * 10, page() * 10 + 10));
  const rangeStart = () => totalTurns() === 0 ? 0 : page() * 10 + 1;
  const rangeEnd = () => Math.min((page() + 1) * 10, totalTurns());
  const canNewer = () => page() > 0;
  const canOlder = () => rangeEnd() < totalTurns() || Boolean(repository()?.history.has_more);

  async function loadConversations(append = false) {
    const runner = state.selectedRunner;
    const project = repository()?.project;
    if (!runner || !project) return;
    const generation = ++conversationListGeneration;
    setConversationsLoading(true);
    setConversationError('');
    try {
      const result = await readRepositoryConversations(runner, project, append ? conversationCursor() : undefined);
      if (generation !== conversationListGeneration || state.selectedRunner !== runner || repository()?.project !== project) return;
      setConversations(previous => append ? [...previous, ...result.conversations] : result.conversations);
      setConversationCursor(result.next_cursor);
    } catch (error) {
      if (generation === conversationListGeneration) setConversationError(error instanceof Error ? error.message : 'Conversation list unavailable.');
    } finally {
      if (generation === conversationListGeneration) setConversationsLoading(false);
    }
  }

  createEffect(() => {
    const key = `${state.selectedRunner ?? ''}\u0000${repository()?.project ?? ''}`;
    if (key === conversationListIdentity) return;
    conversationListIdentity = key;
    conversationListGeneration++;
    setConversations([]);
    setConversationCursor(undefined);
    void loadConversations();
  });

  createEffect(() => {
    const opened = repository();
    const identity = opened?.conversation?.conversation_id ?? '';
    if (!opened || !identity || identity === conversationIdentity) return;
    conversationIdentity = identity;
    setPage(0);
    setOpenTurns({});
    setExpandedItems({});
    setNewActivity({});
    initializedLogWindows.clear();
  });

  const clockTimer = typeof window !== 'undefined'
    ? window.setInterval(() => setClock(Date.now()), 1000)
    : undefined;

  onCleanup(() => {
    if (clockTimer !== undefined) window.clearInterval(clockTimer);
    liveObserverGeneration += 1;
    liveObserverKey = '';
    liveObserver?.close();
    liveObserver = undefined;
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

  createEffect(() => {
    const opened = repository();
    const runner = state.selectedRunner;
    const conversationId = opened?.conversation?.conversation_id ?? '';
    const turnId = opened?.turn_id ?? '';
    const expanded = Boolean(turnId && openTurns()[turnId] && turnViews()[turnId] === 'logs');
    const key = runner && opened && conversationId && turnId && expanded
      ? `${runner}\u0000${opened.project}\u0000${conversationId}\u0000${turnId}`
      : '';

    if (key === liveObserverKey) return;

    liveObserverKey = key;
    const generation = ++liveObserverGeneration;
    liveObserver?.close();
    liveObserver = undefined;
    setLiveConnection('idle');

    if (!key || !runner || !opened || !conversationId || !turnId) return;

    let refreshing = false;
    let pending = false;
    setLiveConnection('connecting');

    const current = (): boolean => generation === liveObserverGeneration && liveObserverKey === key;

    const refresh = async (): Promise<void> => {
      if (!current()) return;
      if (refreshing) {
        pending = true;
        return;
      }
      refreshing = true;
      try {
        do {
          pending = false;
          const element = logWindows.get(turnId);
          const follow = !element || !element.isConnected || nearTop(element);
          const count = await props.store.refreshRepositoryTurn(turnId);
          if (!current() || count <= 0) continue;
          requestAnimationFrame(() => {
            if (!current()) return;
            if (follow) {
              scrollToLatest(turnId);
            } else {
              setNewActivity(currentCounts => ({
                ...currentCounts,
                [turnId]: (currentCounts[turnId] ?? 0) + count,
              }));
            }
          });
        } while (pending && current());
      } finally {
        refreshing = false;
      }
    };

    const observer = observeRepositoryTurn(
      runner,
      opened.project,
      conversationId,
      turnId,
      {
        onOpen: () => {
          if (current()) setLiveConnection('live');
        },
        onChanged: () => void refresh(),
        onReconnecting: () => {
          if (current()) setLiveConnection('reconnecting');
        },
        onError: () => {
          if (current()) setLiveConnection('reconnecting');
        },
      },
    );
    liveObserver = observer;
  });

  function registerLogWindow(turnId: string, element: HTMLDivElement): void {
    logWindows.set(turnId, element);
    if (initializedLogWindows.has(turnId)) return;
    initializedLogWindows.add(turnId);
    requestAnimationFrame(() => {
      element.scrollTop = 0;
    });
  }

  type TurnView = 'prompt' | 'logs' | 'artifacts' | 'final_state';
  async function selectTurnView(turnId: string, view: TurnView): Promise<void> {
    const key = `${turnId}:${view}`;
    setTurnViews(current => ({ ...current, [turnId]: view }));
    if (sectionLoading()[key]) return;
    const turn = props.store.repositoryTurns().find(value => value.turn_id === turnId);
    const loaded = view === 'prompt' ? turn?.user_prompt !== undefined
      : view === 'logs' ? turn?.log_items !== undefined
      : view === 'artifacts' ? turn?.artifacts !== undefined
      : turn?.metadata?.final_state != null;
    if (loaded) return;
    setSectionLoading(current => ({ ...current, [key]: true }));
    try { await props.store.loadRepositoryTurn(turnId, view); }
    finally { setSectionLoading(current => ({ ...current, [key]: false })); }
  }

  async function toggleTurn(turn: OpenRepositoryOutputHistoryTurnsItem): Promise<void> {
    const turnId = turn.turn_id;
    if (openTurns()[turnId]) {
      clearNewActivity(turnId);
      setOpenTurns(current => ({ ...current, [turnId]: false }));
      return;
    }
    await selectTurnView(turnId, turnViews()[turnId] ?? 'prompt');
    clearNewActivity(turnId);
    setOpenTurns(current => ({ ...current, [turnId]: true }));
    requestAnimationFrame(() => requestAnimationFrame(() => {
      const window = logWindows.get(turnId);
      if (window) window.scrollTop = 0;
    }));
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
    return turn.user_prompt ?? metaString(turn.metadata, 'prompt_preview') ?? turn.title ?? 'Prompt unavailable';
  }

  async function deleteTurn(turnId: string): Promise<void> {
    if (turnId === repository()?.turn_id || deletingTurnId() || clearingTurns()) return;
    if (!window.confirm('Delete this Turn and all of its logs and artifacts? This cannot be undone.')) return;
    setDeletingTurnId(turnId);
    try {
      await props.store.deleteRepositoryHistoryTurn(turnId);
      setOpenTurns(current => {
        const next = { ...current };
        delete next[turnId];
        return next;
      });
      setNewActivity(current => {
        const next = { ...current };
        delete next[turnId];
        return next;
      });
      if (pageTurns().length === 0 && page() > 0) setPage(value => Math.max(0, value - 1));
    } finally {
      setDeletingTurnId(null);
    }
  }

  async function clearTurns(): Promise<void> {
    const opened = repository();
    if (!opened || clearingTurns() || deletingTurnId()) return;
    const hasLiveTurn = Boolean(opened.turn_id);
    const message = hasLiveTurn
      ? 'Delete every stored Turn for this repository except the current live Turn? All deleted logs and artifacts will be removed permanently.'
      : 'Delete every stored Turn for this repository? All logs and artifacts will be removed permanently.';
    if (!window.confirm(message)) return;
    setClearingTurns(true);
    try {
      await props.store.clearRepositoryHistoryTurns();
      setPage(0);
      setExpandedItems({});
      setNewActivity({});
      setOpenTurns({});
    } finally {
      setClearingTurns(false);
    }
  }

  function pager() {
    return (
      <div class="pager">
        <button type="button" disabled={!canNewer()} onClick={newerPage}>← Newer</button>
        <span class="range">{rangeStart()}–{rangeEnd()} of {totalTurns()} {repository()?.project ?? 'repository'} turns</span>
        <button type="button" disabled={!canOlder()} onClick={() => void olderPage()}>Older →</button>
      </div>
    );
  }

  return (
    <section class="console-oracle" aria-labelledby="console-heading">
      <Show when={repository()} fallback={<div class="oracle"><b>CONSOLE</b> Open a repository to inspect its Conversation history.</div>}>
        {opened => (
          <>
            <div class="bar">
              <div>
                <h2 id="console-heading">Console</h2>
                <span class="sub">{opened().project} TurnBundle history · newest first</span>
              </div>
              <div class="console-actions">
                <label>
                  Conversation{' '}
                  <select aria-label="Repository conversation" value={opened().conversation?.conversation_id ?? ''}
                    disabled={state.historyLoading || conversationsLoading()}
                    onChange={event => void props.store.refreshRepositoryHistory(state.workspacePath ?? '', event.currentTarget.value)}>
                    <Show when={!conversations().some(item => item.conversation_id === opened().conversation?.conversation_id)}>
                      <option value={opened().conversation?.conversation_id ?? ''}>Current conversation</option>
                    </Show>
                    <For each={conversations()}>{item => <option value={item.conversation_id}>
                      {item.conversation_id.slice(0, 8)} · {item.turn_count} turns · {exactDateTime(item.updated_at)}
                    </option>}</For>
                  </select>
                </label>
                <button type="button" disabled={conversationsLoading()} onClick={() => void loadConversations()}>Refresh conversations</button>
                <Show when={conversationCursor()}><button type="button" disabled={conversationsLoading()} onClick={() => void loadConversations(true)}>More conversations</button></Show>
                <Show when={conversationError()}><span role="alert">{conversationError()}</span></Show>
                <button
                  class="danger-action"
                  type="button"
                  disabled={state.historyLoading || clearingTurns() || totalTurns() === 0}
                  onClick={() => void clearTurns()}
                >
                  {clearingTurns() ? 'Clearing…' : 'Clear turns'}
                </button>
                {pager()}
              </div>
            </div>

            <section class="turns" aria-label="Repository Conversation turns">
              <For each={pageTurns()}>
                {(turn, localIndex) => {
                  const active = () => turn.turn_id === opened().turn_id;
                  const open = () => Boolean(openTurns()[turn.turn_id]);
                  const logs = () => [...(turn.log_items ?? [])].sort((left, right) => right.ordinal - left.ordinal);
                  const artifacts = () => [...(turn.artifacts ?? [])].sort((left, right) => left.ordinal - right.ordinal);
                  const position = () => page() * 10 + localIndex() + 1;
                  const elapsed = () => elapsedLabel(turn.started_at, clock());
                  const liveLabel = () => {
                    if (!open()) return 'LIVE';
                    if (liveConnection() === 'connecting') return 'CONNECTING';
                    if (liveConnection() === 'reconnecting') return 'RECONNECTING';
                    return 'LIVE';
                  };
                  return (
                    <article
                      class="turn"
                      classList={{ active: active(), open: open() }}
                      data-repo={opened().project}
                    >
                      <div class="turnhead" role="button" tabIndex={0} onClick={() => void toggleTurn(turn)} onKeyDown={event => {
                        if (event.key === 'Enter' || event.key === ' ') {
                          event.preventDefault();
                          void toggleTurn(turn);
                        }
                      }}>
                        <span class="chev">▶</span>
                        <div>
                          <div class="titleline">
                            <strong>{active() ? 'CURRENT TURN' : `TURN ${position()}`}</strong>
                            <Show
                              when={active()}
                              fallback={<span class="pill">{turn.status}</span>}
                            >
                              <span
                                class="pill livepill"
                                data-connection={open() ? liveConnection() : 'paused'}
                                title={open() ? 'Live log receiver active for this expanded Turn.' : 'Turn is live; expand it to receive live logs.'}
                              >
                                <span class="live-spinner" aria-hidden="true" />
                                <span>{liveLabel()} · {elapsed()}</span>
                              </span>
                            </Show>
                          </div>
                          <div class="excerpt">{promptPreview(turn)}</div>
                        </div>
                        <div class="turntime">
                          {exactDateTime(turn.started_at)}
                          <small>{turnLogCount(turn)} log items · {turnArtifactCount(turn)} artifacts</small>
                        </div>
                      </div>

                      <div class="bodyhost">
                        <Show when={open()}>
                          <div class="body">
                            <nav aria-label="Turn evidence">
                              <For each={['prompt', 'logs', 'artifacts', 'final_state'] as TurnView[]}>
                                {view => <button type="button" aria-pressed={(turnViews()[turn.turn_id] ?? 'prompt') === view} onClick={() => void selectTurnView(turn.turn_id, view)}>{view.replace('_', ' ')}</button>}
                              </For>
                            </nav>
                            <Show when={sectionLoading()[`${turn.turn_id}:${turnViews()[turn.turn_id] ?? 'prompt'}`]}><p role="status">Loading requested evidence…</p></Show>
                            <Show when={(turnViews()[turn.turn_id] ?? 'prompt') === 'prompt'}>
                            <section class="prompt">
                              <div class="label">User prompt</div>
                              <div class="prompttext" classList={{ rtl: isRtl(turn.user_prompt ?? '') }}>
                                {turn.user_prompt ?? ''}
                              </div>
                              <div class="foot">
                                <span>repository {opened().project}</span>
                                <span>{turn.turn_id}</span>
                                <span>exact host prompt bytes</span>
                              </div>
                            </section>

                            </Show>
                            <Show when={turnViews()[turn.turn_id] === 'logs'}>
                            <section class="logsection">
                              <div class="loghead">
                                <div><strong>Execution log</strong> <span>{logs().length} loaded of {turnLogCount(turn)}</span></div>
                                <span>newest first · older below</span>
                              </div>
                              <div
                                class="logwindow"
                                ref={element => registerLogWindow(turn.turn_id, element)}
                                onScroll={() => handleLogScroll(turn.turn_id)}
                              >
                                <div class="latestbar">
                                  <button
                                    class="showlatest"
                                    classList={{ 'showlatest--new': (newActivity()[turn.turn_id] ?? 0) > 0 }}
                                    type="button"
                                    onClick={() => scrollToLatest(turn.turn_id)}
                                  >
                                    ↑ Show latest{(newActivity()[turn.turn_id] ?? 0) > 0 ? ` · ${newActivity()[turn.turn_id]} new` : ''}
                                  </button>
                                  <Show when={active()}>
                                    <div class="latest-live" aria-live="polite">
                                      <span class="live-dot" aria-hidden="true" />
                                      <span>{liveLabel()} · {elapsed()}</span>
                                    </div>
                                  </Show>
                                </div>
                                <div class="terminal">
                                  <For each={logs()}>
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
                                        ['turn_id', turn.turn_id],
                                        ['item_id', item.item_id],
                                        ['detail', item.detail_available ? (detail() ? 'loaded · read_log_item()' : 'lazy · read_log_item()') : 'inline'],
                                      ];
                                      return (
                                        <div class="entry" classList={{ expanded: expanded() }}>
                                          <div class="line">
                                            <span class="bullet">•</span>
                                            <span class={`verb ${verb()}`}>{verb()}</span>
                                            <span class="cmd">{command()}</span>
                                            <span class="time">{exactTime(item.occurred_at)}</span>
                                          </div>
                                          <Show when={output()}>
                                            <div class="out">{output()}</div>
                                          </Show>
                                          <Show when={item.detail_available}>
                                            <Show when={!expanded()}>
                                              <div class="truncate">… detail available · lazy</div>
                                            </Show>
                                            <button class="show" type="button" onClick={() => void toggleDetail(item)}>
                                              {state.historyDetailLoading.includes(item.item_id) ? 'Loading detail…' : expanded() ? '− Show less' : '+ Show more'}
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
                                    when={turn.log_has_more}
                                    fallback={<span class="begin">beginning of Turn log</span>}
                                  >
                                    <button type="button" disabled={state.historyLoading} onClick={() => void loadOlderLogs(turn.turn_id)}>
                                      ↓ Load 20 older · lazy
                                    </button>
                                  </Show>
                                </div>
                              </div>
                            </section>

                            </Show>
                            <Show when={turnViews()[turn.turn_id] === 'artifacts'}>
                            <section class="artifacts">
                              <div class="label">Artifacts · {turnArtifactCount(turn)}</div>
                              <div class="artifactlist">
                                <Show when={artifacts().length > 0} fallback={<span class="sub">No artifacts produced in this turn.</span>}>
                                  <For each={artifacts()}>
                                    {artifact => (
                                      <div class="artifact">
                                        <div>
                                          <strong>{artifact.label}</strong>
                                          <code>{artifact.uri}</code>
                                        </div>
                                        <span class="state">{artifact.stale ? 'stale' : 'ready'}</span>
                                      </div>
                                    )}
                                  </For>
                                </Show>
                              </div>
                            </section>

                              <Show when={turn.artifact_has_more}><button type="button" disabled={state.historyLoading} onClick={() => void props.store.loadOlderRepositoryTurnArtifacts(turn.turn_id)}>Load older artifacts</button></Show>
                            </Show>
                            <Show when={turnViews()[turn.turn_id] === 'final_state'}>
                              <pre>{JSON.stringify(turn.metadata?.final_state ?? null, null, 2)}</pre>
                            </Show>
                            <div class="turnfoot">
                              <span>Prompt → Log → Metadata (collapsed) → Artifacts</span>
                              <div class="turnfoot-actions">
                                <span>repo: {opened().project}</span>
                                <Show when={!active()}>
                                  <button
                                    class="danger-link"
                                    type="button"
                                    disabled={state.historyLoading || deletingTurnId() === turn.turn_id || clearingTurns()}
                                    onClick={() => void deleteTurn(turn.turn_id)}
                                  >
                                    {deletingTurnId() === turn.turn_id ? 'Deleting…' : 'Delete turn'}
                                  </button>
                                </Show>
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

            <div class="bottom">{pager()}</div>
          </>
        )}
      </Show>
    </section>
  );
}
