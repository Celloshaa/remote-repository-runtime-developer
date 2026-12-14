import {createEffect, createMemo, createSignal, For, onCleanup, Show, untrack} from 'solid-js';
import {repositoryGuidance, type GuidanceMessage, type GuidanceThread, type RepositoryHistorySelector} from '../../api/history';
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
  const [error, setError] = createSignal<string | null>(null);
  let generation = 0;
  let pendingMessage: {text:string; close:boolean; id:string} | undefined;
  const identity = createMemo(() => {
    const runner = props.store.state.selectedRunner;
    const selector = props.store.currentRepositoryHistorySelector();
    return runner && selector ? JSON.stringify([runner, selector, props.turn.conversation_id, props.turn.turn_id]) : null;
  });
  const requestIdentity = () => {
    const key = identity();
    return key ? JSON.parse(key) as [string, RepositoryHistorySelector, string, string] : null;
  };
  const lastOwnerOrdinal = createMemo(() => Math.max(-1, ...thread().filter(message => message.direction === 'owner_to_model').map(message => message.ordinal)));
  const needsOwnerInput = createMemo(() => props.active ? thread().filter(message => message.direction === 'model_to_owner' && message.answer_text === null && message.ordinal > lastOwnerOrdinal()).length : 0);
  const messages = createMemo(() => thread().flatMap(message => {
    const model = message.direction === 'model_to_owner';
    const entries = [{id:message.guidance_id, model, text:message.owner_text, at:message.created_at, order:message.ordinal*2}];
    if (message.answer_text !== null) entries.push({id:`${message.guidance_id}:answer`, model:!model, text:message.answer_text, at:message.answered_at ?? message.created_at, order:message.ordinal*2+1});
    return entries;
  }).sort((a,b) => a.at-b.at || a.order-b.order));
  // Refreshes replace message snapshots; render by stable guidance_id so a focused reply textarea is not remounted.
  const guidanceMessageIds = () => messages().map(message => message.id);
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
    if (!pendingMessage || pendingMessage.text !== sentText || pendingMessage.close !== sentClose) pendingMessage = {text:sentText, close:sentClose, id:crypto.randomUUID()};
    const messageId = pendingMessage.id;
    setSending(true); setError(null);
    try {
      const value = await repositoryGuidance(...id, 'send', {owner_text:sentText, close_after_response:sentClose, message_id:messageId}) as {message:GuidanceMessage};
      if (identity() !== JSON.stringify(id)) return;
      generation++;
      // Keep independently submitted messages ordered; a concurrent live refresh may already contain it.
      setThread(items => [...items.filter(item => item.guidance_id !== value.message.guidance_id), value.message].sort((a,b) => a.ordinal-b.ordinal));
      setText(''); setClose(false); pendingMessage = undefined;
      props.store.repositoryChanged();
    } catch (cause) { setError(cause instanceof Error ? cause.message : 'Guidance could not be sent.'); }
    finally { setSending(false); }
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
        const message = createMemo<ReturnType<typeof messages>[number]>(previous => messages().find(item => item.id === guidanceId) ?? previous, messages()[localIndex()]!);
        return <div class={`guidance-message ${message().model ? 'guidance-model' : 'guidance-owner'}`}>
          <strong>{message().model ? 'Model' : 'You'}</strong>
          <p dir="auto">{message().text}</p>{messageTime(message().at)}
        </div>;
      }}</For>
    </div>
    <Show when={error()}>{message => <p role="alert">{message()}</p>}</Show>
    <Show when={props.active}>
      <Show when={needsOwnerInput() > 0}><small class="guidance-pending">Waiting for your reply · this Turn stays open</small></Show>
      <Show when={!needsOwnerInput() && thread().some(message => message.direction === 'owner_to_model' && message.answer_text === null)}><small class="guidance-pending">Waiting for model</small></Show>
      <form class="guidance-composer" onSubmit={event => {event.preventDefault(); void send();}}>
        <textarea aria-label="Write guidance to the model" dir="auto" ref={element => {
          const params = new URLSearchParams(location.hash.split('?')[1] ?? '');
          if (params.get('turn') === props.turn.turn_id && params.get('section') === 'conversation') queueMicrotask(() => {
            if (element.isConnected) {element.scrollIntoView({block:'nearest'}); element.focus({preventScroll:true});}
          });
        }} placeholder="Message the model…" rows={3} value={text()} readOnly={sending()} onInput={event => setText(event.currentTarget.value)} onKeyDown={event => {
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
