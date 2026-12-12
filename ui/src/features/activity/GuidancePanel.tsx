import {createEffect, createMemo, createSignal, For, onCleanup, Show, untrack} from 'solid-js';
import {repositoryGuidance, type GuidanceMessage, type GuidanceThread} from '../../api/history';
import type {AppStore} from '../../app/store';
import type {OpenRepositoryOutputHistoryTurnsItem} from '../../types/contract';
import './guidance-preview.css';

export function relativeAge(at: number, now: number): string {
  const minutes = Math.max(0, Math.floor((now - at) / 60_000));
  if (minutes === 0) return 'just now';
  if (minutes < 60) return `${minutes} min ago`;
  const hours = Math.floor(minutes / 60);
  if (hours < 24) return `${hours} hr ago`;
  const days = Math.floor(hours / 24);
  return `${days} ${days === 1 ? 'day' : 'days'} ago`;
}

export function GuidanceConversation(props: {store: AppStore; turn: OpenRepositoryOutputHistoryTurnsItem; active: boolean; now: number; onNeedsOwnerInput?: (count: number) => void}) {
  const [thread, setThread] = createSignal<GuidanceMessage[]>([]);
  const [text, setText] = createSignal('');
  const [close, setClose] = createSignal(false);
  const [sending, setSending] = createSignal(false);
  const [replies, setReplies] = createSignal<Record<string, string>>({});
  const [replying, setReplying] = createSignal<string | null>(null);
  const [error, setError] = createSignal<string | null>(null);
  let generation = 0;
  const identity = createMemo(() => {
    const runner = props.store.state.selectedRunner;
    const project = props.store.state.historyRepository?.project;
    return runner && project ? JSON.stringify([runner, project, props.turn.conversation_id, props.turn.turn_id]) : null;
  });
  const requestIdentity = () => {
    const key = identity();
    return key ? JSON.parse(key) as [string, string, string, string] : null;
  };
  const needsOwnerInput = createMemo(() => props.active ? thread().filter(message => message.direction === 'model_to_owner' && message.answer_text === null).length : 0);
  // Refreshes replace message snapshots; render by stable guidance_id so a focused reply textarea is not remounted.
  const guidanceMessageIds = () => thread().map(message => message.guidance_id);
  const messageTime = (at: number | null | undefined) => at == null ? null : <time class="guidance-time" dateTime={new Date(at).toISOString()} title={new Date(at).toISOString()}>{relativeAge(at, props.now)}</time>;
  createEffect(() => props.onNeedsOwnerInput?.(needsOwnerInput()));
  onCleanup(() => {
    generation++;
    props.onNeedsOwnerInput?.(0);
  });
  createEffect(() => {
    const id = requestIdentity();
    props.store.state.liveRevision;
    // Fetch the final reply even when closing the Turn ends its live observation.
    props.active;
    const current = ++generation;
    if (!id) { setThread([]); return; }
    void repositoryGuidance(...id).then(value => {
      if (current === generation) setThread((value as GuidanceThread).thread);
    }).catch(cause => { if (current === generation) setError(String(cause.message ?? cause)); });
  });
  async function send() {
    const id = untrack(requestIdentity);
    if (!id || sending() || !text().trim()) return;
    const sentText = text();
    const sentClose = close();
    setSending(true); setError(null);
    try {
      const value = await repositoryGuidance(...id, 'send', {owner_text:sentText, close_after_response:sentClose}) as {message:GuidanceMessage};
      if (identity() !== JSON.stringify(id)) return;
      generation++;
      // Keep independently submitted messages ordered; a concurrent live refresh may already contain it.
      setThread(items => [...items.filter(item => item.guidance_id !== value.message.guidance_id), value.message].sort((a,b) => a.ordinal-b.ordinal));
      setText(''); setClose(false);
      props.store.repositoryChanged();
    } catch (cause) { setError(cause instanceof Error ? cause.message : 'Guidance could not be sent.'); }
    finally { setSending(false); }
  }
  async function reply(message: GuidanceMessage) {
    const id = untrack(requestIdentity);
    const response = replies()[message.guidance_id]?.trim() ?? '';
    if (!id || replying() || !response || message.direction !== 'model_to_owner' || message.answer_text !== null) return;
    setReplying(message.guidance_id); setError(null);
    try {
      const value = await repositoryGuidance(...id, 'send', {owner_text:response, close_after_response:false, reply_to:message.guidance_id}) as {message:GuidanceMessage};
      if (identity() !== JSON.stringify(id)) return;
      generation++;
      setThread(items => [...items.filter(item => item.guidance_id !== value.message.guidance_id), value.message].sort((a,b) => a.ordinal-b.ordinal));
      setReplies(values => {
        const next = {...values};
        delete next[message.guidance_id];
        return next;
      });
      props.store.repositoryChanged();
    } catch (cause) { setError(cause instanceof Error ? cause.message : 'Guidance reply could not be sent.'); }
    finally { setReplying(null); }
  }
  async function clear() {
    const id = requestIdentity();
    if (!id || !window.confirm('Clear Guidance for this Turn? Logs and outputs will be kept.')) return;
    setError(null);
    try { await repositoryGuidance(...id, 'clear'); generation++; setThread([]); props.store.repositoryChanged(); }
    catch (cause) { setError(cause instanceof Error ? cause.message : 'Guidance could not be cleared.'); }
  }
  return <section class="guidance-conversation" aria-label="Live Guidance">
    <h3>Live Guidance</h3>
    <div class="guidance-thread" role="log" aria-label="Guidance messages">
      <Show when={!thread().length && !props.active}><p class="guidance-empty">No messages for this Turn.</p></Show>
      <For each={guidanceMessageIds()}>{(guidanceId, localIndex) => {
        const message = createMemo<GuidanceMessage>(
          previous => thread().find(item => item.guidance_id === guidanceId) ?? previous,
          thread()[localIndex()]!,
        );
        return <Show
          when={message().direction === 'owner_to_model'}
          fallback={<>
            <div class="guidance-message guidance-model guidance-request"><strong>Model</strong><p dir="auto">{message().owner_text}</p>{messageTime(message().created_at)}</div>
            <Show when={message().answer_text !== null} fallback={<Show when={props.active} fallback={<small class="guidance-pending">Turn ended without an owner reply</small>}>
              <small class="guidance-pending">Waiting for your reply · this Turn stays open</small>
              <form class="guidance-reply" onSubmit={event => {event.preventDefault(); void reply(message());}}>
                <textarea
                  aria-label="Reply to model request"
                  dir="auto"
                  ref={element => {
                    const params = new URLSearchParams(location.hash.split('?')[1] ?? '');
                    if (params.get('turn') === props.turn.turn_id && params.get('section') === 'conversation'
                      && thread().find(item => item.direction === 'model_to_owner' && item.answer_text === null)?.guidance_id === guidanceId) {
                      queueMicrotask(() => {
                        if (!element.isConnected) return;
                        element.scrollIntoView({block: 'center'});
                        element.focus({preventScroll: true});
                      });
                    }
                  }}
                  placeholder="Reply to the model…"
                  rows={2}
                  value={replies()[guidanceId] ?? ''}
                  readOnly={replying() === guidanceId}
                  onInput={event => setReplies(values => ({...values, [guidanceId]: event.currentTarget.value}))}
                />
                <button class="output-action output-primary" type="submit" disabled={Boolean(replying()) || !(replies()[guidanceId] ?? '').trim()}>
                  {replying() === guidanceId ? 'Sending…' : 'Reply'}
                </button>
              </form>
            </Show>}>
              <div class="guidance-message guidance-owner"><strong>You</strong><p dir="auto">{message().answer_text}</p>{messageTime(message().answered_at)}</div>
            </Show>
          </>}
        >
          <div class="guidance-message guidance-owner"><strong>You</strong><p dir="auto">{message().owner_text}</p>{messageTime(message().created_at)}<Show when={message().close_after_response}><small>Ask the model to close this Turn after responding</small></Show></div>
          <Show when={message().answer_text !== null} fallback={<small class="guidance-pending">{props.active ? 'Waiting for model' : message().delivered_event_id ? 'Turn ended without a model reply' : 'Not delivered before this Turn ended'}</small>}>
            <div class="guidance-message guidance-model"><strong>Model</strong><p dir="auto">{message().answer_text}</p>{messageTime(message().answered_at)}</div>
          </Show>
        </Show>;
      }}</For>
    </div>
    <Show when={error()}>{message => <p role="alert">{message()}</p>}</Show>
    <Show when={props.active}>
      <form class="guidance-composer" onSubmit={event => {event.preventDefault(); void send();}}>
        <textarea aria-label="Write guidance to the model" dir="auto" placeholder="Write guidance to the model…" rows={3} value={text()} readOnly={sending()} onInput={event => setText(event.currentTarget.value)} onKeyDown={event => {
          if (event.key === 'Enter' && (event.ctrlKey || event.metaKey)) {event.preventDefault(); void send();}
        }} />
        <fieldset disabled={sending()}><legend>After responding</legend>
          <label><input type="radio" name={`disposition-${props.turn.turn_id}`} checked={!close()} onChange={() => setClose(false)} /> Respond and continue normally</label>
          <label><input type="radio" name={`disposition-${props.turn.turn_id}`} checked={close()} onChange={() => setClose(true)} /> Ask the model to close this Turn after responding</label>
        </fieldset>
        <button class="output-action output-primary" type="submit" disabled={sending() || !text().trim()}>{sending() ? 'Sending…' : 'Send'}</button>
      </form>
    </Show>
    <Show when={!props.active && thread().length > 0}><button class="output-action output-remove" type="button" disabled={sending()} onClick={() => void clear()}>Clear Guidance</button></Show>
  </section>;
}
