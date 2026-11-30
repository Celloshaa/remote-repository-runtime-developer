import {createEffect, createSignal, For, Show, untrack} from 'solid-js';
import {repositoryGuidance, type GuidanceMessage, type GuidanceThread} from '../../api/history';
import type {AppStore} from '../../app/store';
import type {OpenRepositoryOutputHistoryTurnsItem} from '../../types/contract';
import './guidance-preview.css';

export function GuidanceConversation(props: {store: AppStore; turn: OpenRepositoryOutputHistoryTurnsItem; active: boolean}) {
  const [thread, setThread] = createSignal<GuidanceMessage[]>([]);
  const [text, setText] = createSignal('');
  const [close, setClose] = createSignal(false);
  const [sending, setSending] = createSignal(false);
  const [error, setError] = createSignal<string | null>(null);
  let generation = 0;
  const identity = () => {
    const runner = props.store.state.selectedRunner;
    const project = props.store.state.historyRepository?.project;
    return runner && project ? [runner, project, props.turn.conversation_id, props.turn.turn_id] as const : null;
  };
  createEffect(() => {
    const id = identity();
    props.store.state.liveRevision;
    const current = ++generation;
    if (!id) { setThread([]); return; }
    void repositoryGuidance(...id).then(value => {
      if (current === generation) setThread((value as GuidanceThread).thread);
    }).catch(cause => { if (current === generation) setError(String(cause.message ?? cause)); });
  });
  async function send() {
    const id = untrack(identity);
    if (!id || sending() || !text().trim()) return;
    const sentText = text();
    const sentClose = close();
    setSending(true); setError(null);
    try {
      const value = await repositoryGuidance(...id, 'send', {owner_text:sentText, close_after_response:sentClose}) as {message:GuidanceMessage};
      if (identity()?.join('\0') !== id.join('\0')) return;
      // Keep independently submitted messages ordered; a concurrent live refresh may already contain it.
      setThread(items => [...items.filter(item => item.guidance_id !== value.message.guidance_id), value.message].sort((a,b) => a.ordinal-b.ordinal));
      setText(''); setClose(false);
      props.store.repositoryChanged();
    } catch (cause) { setError(cause instanceof Error ? cause.message : 'Guidance could not be sent.'); }
    finally { setSending(false); }
  }
  async function clear() {
    const id = identity();
    if (!id || !window.confirm('Clear Guidance for this Turn? Logs and outputs will be kept.')) return;
    setError(null);
    try { await repositoryGuidance(...id, 'clear'); setThread([]); props.store.repositoryChanged(); }
    catch (cause) { setError(cause instanceof Error ? cause.message : 'Guidance could not be cleared.'); }
  }
  return <section class="guidance-conversation" aria-label="Live Guidance">
    <Show when={props.active}><h3>Live Guidance</h3></Show>
    <div class="guidance-thread" aria-live="polite" aria-relevant="additions text">
      <For each={thread()}>{message => <>
        <div class="guidance-message guidance-owner"><strong>You</strong><p>{message.owner_text}</p><Show when={message.close_after_response}><small>Close this turn after responding</small></Show></div>
        <Show when={message.answer_text !== null} fallback={<small class="guidance-pending">Waiting for model</small>}>
          <div class="guidance-message guidance-model"><strong>Model</strong><p>{message.answer_text}</p></div>
        </Show>
      </>}</For>
    </div>
    <Show when={error()}>{message => <p role="alert">{message()}</p>}</Show>
    <Show when={props.active}>
      <form class="guidance-composer" onSubmit={event => {event.preventDefault(); void send();}}>
        <textarea aria-label="Write guidance to the model" placeholder="Write guidance to the model…" rows={3} value={text()} disabled={sending()} onInput={event => setText(event.currentTarget.value)} onKeyDown={event => {
          if (event.key === 'Enter' && (event.ctrlKey || event.metaKey)) {event.preventDefault(); void send();}
        }} />
        <fieldset disabled={sending()}><legend>After responding</legend>
          <label><input type="radio" name={`disposition-${props.turn.turn_id}`} checked={!close()} onChange={() => setClose(false)} /> Respond and continue normally</label>
          <label><input type="radio" name={`disposition-${props.turn.turn_id}`} checked={close()} onChange={() => setClose(true)} /> Close this turn after responding</label>
        </fieldset>
        <button type="submit" disabled={sending() || !text().trim()}>{sending() ? 'Sending…' : 'Send'}</button>
      </form>
    </Show>
    <Show when={thread().length > 0}><button class="output-remove" type="button" disabled={sending() || (props.active && thread().some(item => item.answer_text === null))} onClick={() => void clear()}>Clear Guidance</button></Show>
  </section>;
}

export function GuidancePanel(props: {store: AppStore}) {
  return <section class="guidance-panel"><h2>Live Guidance</h2><p>Conversation with the model, kept separately for each Turn.</p>
    <Show when={props.store.state.historyRepository?.history.turns.length} fallback={<p>No Turn Guidance yet.</p>}>
      <For each={props.store.state.historyRepository?.history.turns}>{turn => <article class="guidance-turn">
        <h3>{turn.title || 'Repository Turn'}</h3><p>{new Date(turn.started_at * 1000).toLocaleString()} · {turn.status === 'active' ? 'Active' : 'Completed'}</p>
        <GuidanceConversation store={props.store} turn={turn} active={turn.status === 'active'} />
      </article>}</For>
      <Show when={props.store.state.historyRepository?.history.has_more}><button type="button" disabled={props.store.state.historyLoading} onClick={() => void props.store.loadOlderRepositoryHistory()}>Older Turns</button></Show>
    </Show>
  </section>;
}
