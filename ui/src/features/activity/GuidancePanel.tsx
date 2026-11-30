import {createEffect, createMemo, createSignal, For, onCleanup, Show, untrack} from 'solid-js';
import {repositoryGuidance, type GuidanceMessage, type GuidanceThread} from '../../api/history';
import type {AppStore} from '../../app/store';
import type {OpenRepositoryOutputHistoryTurnsItem} from '../../types/contract';
import './guidance-preview.css';

export function GuidanceConversation(props: {store: AppStore; turn: OpenRepositoryOutputHistoryTurnsItem; active: boolean; compose?: boolean}) {
  const [thread, setThread] = createSignal<GuidanceMessage[]>([]);
  const [text, setText] = createSignal('');
  const [close, setClose] = createSignal(false);
  const [sending, setSending] = createSignal(false);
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
  onCleanup(() => { generation++; });
  createEffect(() => {
    const id = requestIdentity();
    props.store.state.liveRevision;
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
  async function clear() {
    const id = requestIdentity();
    if (!id || !window.confirm('Clear Guidance for this Turn? Logs and outputs will be kept.')) return;
    setError(null);
    try { await repositoryGuidance(...id, 'clear'); generation++; setThread([]); props.store.repositoryChanged(); }
    catch (cause) { setError(cause instanceof Error ? cause.message : 'Guidance could not be cleared.'); }
  }
  return <section class="guidance-conversation" aria-label="Live Guidance">
    <Show when={props.compose && props.active}><h3>Live Guidance</h3></Show>
    <div class="guidance-thread" role="log" aria-label="Guidance messages">
      <Show when={!thread().length && !props.compose}><p class="guidance-empty">No messages for this Turn.</p></Show>
      <For each={thread()}>{message => <>
        <div class="guidance-message guidance-owner"><strong>You</strong><p>{message.owner_text}</p><Show when={message.close_after_response}><small>Close this turn after responding</small></Show></div>
        <Show when={message.answer_text !== null} fallback={<small class="guidance-pending">Waiting for model</small>}>
          <div class="guidance-message guidance-model"><strong>Model</strong><p>{message.answer_text}</p></div>
        </Show>
      </>}</For>
    </div>
    <Show when={error()}>{message => <p role="alert">{message()}</p>}</Show>
    <Show when={props.compose && props.active}>
      <form class="guidance-composer" onSubmit={event => {event.preventDefault(); void send();}}>
        <textarea aria-label="Write guidance to the model" placeholder="Write guidance to the model…" rows={3} value={text()} readOnly={sending()} onInput={event => setText(event.currentTarget.value)} onKeyDown={event => {
          if (event.key === 'Enter' && (event.ctrlKey || event.metaKey)) {event.preventDefault(); void send();}
        }} />
        <fieldset disabled={sending()}><legend>After responding</legend>
          <label><input type="radio" name={`disposition-${props.turn.turn_id}`} checked={!close()} onChange={() => setClose(false)} /> Respond and continue normally</label>
          <label><input type="radio" name={`disposition-${props.turn.turn_id}`} checked={close()} onChange={() => setClose(true)} /> Close this turn after responding</label>
        </fieldset>
        <button class="output-action output-primary" type="submit" disabled={sending() || !text().trim()}>{sending() ? 'Sending…' : 'Send'}</button>
      </form>
    </Show>
    <Show when={!props.compose && thread().length > 0}><button class="output-action output-remove" type="button" disabled={sending() || (props.active && thread().some(item => item.answer_text === null))} onClick={() => void clear()}>Clear Guidance</button></Show>
  </section>;
}

export function GuidancePanel(props: {store: AppStore}) {
  const [selected, setSelected] = createSignal('');
  const turns = () => props.store.state.historyRepository?.history.turns ?? [];
  const selectedTurn = () => turns().find(turn => turn.turn_id === selected()) ?? turns()[0];

  return <section class="guidance-panel">
    <header class="guidance-history-header">
      <h2>Guidance</h2>
      <Show when={selectedTurn()}>
        <select aria-label="Turn" onChange={event => setSelected(event.currentTarget.value)}>
          <For each={turns()}>{turn =>
            <option value={turn.turn_id} selected={selectedTurn()?.turn_id === turn.turn_id}>{turn.title || 'Repository Turn'} · {new Date(turn.started_at * 1000).toLocaleString()}</option>
          }</For>
        </select>
      </Show>
    </header>
    <Show keyed when={selectedTurn()?.turn_id} fallback={<p class="guidance-empty">No Turn Guidance yet.</p>}>
      {turnId => <GuidanceConversation store={props.store} turn={turns().find(turn => turn.turn_id === turnId)!} active={selectedTurn()?.status === 'active'} />}
    </Show>
    <Show when={props.store.state.historyRepository?.history.has_more}>
      <button class="output-action" type="button" disabled={props.store.state.historyLoading} onClick={() => void props.store.loadOlderRepositoryHistory()}>Older Turns</button>
    </Show>
  </section>;
}
