import { createEffect, createMemo, createSignal, For, Show } from 'solid-js';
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
  const [expandedItems, setExpandedItems] = createSignal<Record<string, boolean>>({});
  const logWindows = new Map<string, HTMLDivElement>();
  const initializedLogWindows = new Set<string>();
  let conversationIdentity = '';

  const repository = () => state.historyRepository;
  const turns = () => props.store.repositoryTurns();
  const totalTurns = () => repository()?.conversation?.turn_count ?? turns().length;
  const pageTurns = createMemo(() => turns().slice(page() * 10, page() * 10 + 10));
  const rangeStart = () => totalTurns() === 0 ? 0 : page() * 10 + 1;
  const rangeEnd = () => Math.min((page() + 1) * 10, totalTurns());
  const canNewer = () => page() > 0;
  const canOlder = () => rangeEnd() < totalTurns() || Boolean(repository()?.history.has_more);

  createEffect(() => {
    const opened = repository();
    const identity = opened?.conversation?.conversation_id ?? '';
    if (!opened || !identity || identity === conversationIdentity) return;
    conversationIdentity = identity;
    setPage(0);
    setOpenTurns(opened.turn_id ? { [opened.turn_id]: true } : {});
    setExpandedItems({});
    initializedLogWindows.clear();
  });

  function registerLogWindow(turnId: string, element: HTMLDivElement): void {
    logWindows.set(turnId, element);
    if (initializedLogWindows.has(turnId)) return;
    initializedLogWindows.add(turnId);
    requestAnimationFrame(() => {
      element.scrollTop = element.scrollHeight;
    });
  }

  async function toggleTurn(turn: OpenRepositoryOutputHistoryTurnsItem): Promise<void> {
    const turnId = turn.turn_id;
    if (openTurns()[turnId]) {
      setOpenTurns(current => ({ ...current, [turnId]: false }));
      return;
    }
    if (!turn.hydrated) {
      await props.store.loadRepositoryTurn(turnId);
      const hydrated = props.store.repositoryTurns().find(candidate => candidate.turn_id === turnId);
      if (!hydrated?.hydrated) return;
    }
    setOpenTurns(current => ({ ...current, [turnId]: true }));
    requestAnimationFrame(() => requestAnimationFrame(() => {
      const window = logWindows.get(turnId);
      if (window) window.scrollTop = window.scrollHeight;
    }));
  }

  async function loadOlderLogs(turnId: string): Promise<void> {
    const window = logWindows.get(turnId);
    if (!window) return;
    const oldHeight = window.scrollHeight;
    await props.store.loadOlderRepositoryTurnLogs(turnId);
    requestAnimationFrame(() => requestAnimationFrame(() => {
      window.scrollTop = Math.max(1, window.scrollHeight - oldHeight);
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
            <div class="oracle">
              <b>CONSOLE VISUAL ORACLE v4 · STRICT REPOSITORY SCOPE.</b>{' '}
              Every displayed TurnBundle belongs to <b>{opened().project} only</b>. Switching repository invalidates the previous repository's turns, cursors and detail cache before rendering the new repository.
              {' '}Ordering: <b>newest Turn above → older Turns below</b>; outer pagination = <b>10 TurnBundles</b>. Inactive Turns are collapsed and their body is not rendered until opened.
              {' '}Inside an opened Turn: <b>oldest command above → newest below</b>; initial window = <b>20 newest log items</b>; scrolling upward reveals a <b>Load 20 older</b> bar. Prompt is RTL when Persian; terminal remains LTR monospace. Metadata is hidden by default. Artifacts are always last.
            </div>

            <div class="bar">
              <div>
                <h2 id="console-heading">Console</h2>
                <span class="sub">{opened().project} TurnBundle history · newest first</span>
              </div>
              {pager()}
            </div>

            <section class="turns" aria-label="Repository Conversation turns">
              <For each={pageTurns()}>
                {(turn, localIndex) => {
                  const active = () => turn.turn_id === opened().turn_id;
                  const open = () => Boolean(openTurns()[turn.turn_id]);
                  const logs = () => [...(turn.log_items ?? [])].sort((left, right) => left.ordinal - right.ordinal);
                  const artifacts = () => [...(turn.artifacts ?? [])].sort((left, right) => left.ordinal - right.ordinal);
                  const position = () => page() * 10 + localIndex() + 1;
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
                            <span class="pill">{active() ? 'LIVE' : 'DONE'}</span>
                          </div>
                          <div class="excerpt">{promptPreview(turn)}</div>
                        </div>
                        <div class="turntime">
                          {exactDateTime(turn.started_at)}
                          <small>{turnLogCount(turn)} log items · {turnArtifactCount(turn)} artifacts</small>
                        </div>
                      </div>

                      <div class="bodyhost">
                        <Show when={open() && turn.hydrated}>
                          <div class="body">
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

                            <section class="logsection">
                              <div class="loghead">
                                <div><strong>Execution log</strong> <span>{logs().length} loaded of {turnLogCount(turn)}</span></div>
                                <span>oldest ↑ · newest ↓</span>
                              </div>
                              <div class="logwindow" ref={element => registerLogWindow(turn.turn_id, element)}>
                                <div class="loadolder">
                                  <Show
                                    when={turn.log_has_more}
                                    fallback={<span class="begin">beginning of Turn log</span>}
                                  >
                                    <button type="button" disabled={state.historyLoading} onClick={() => void loadOlderLogs(turn.turn_id)}>
                                      ↑ Load 20 older · lazy
                                    </button>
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
                                            <div class="truncate">… full redacted detail available · not loaded</div>
                                            <button class="show" type="button" onClick={() => void toggleDetail(item)}>
                                              {expanded() ? '− Show less' : '+ Show more'}
                                            </button>
                                            <div class="full">{detailText(detail())}</div>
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
                              </div>
                            </section>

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

                            <div class="turnfoot">
                              <span>Prompt → Log → Metadata (collapsed) → Artifacts</span>
                              <span>repo: {opened().project}</span>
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
