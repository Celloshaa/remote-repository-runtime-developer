import {createEffect, createMemo, onCleanup, untrack} from 'solid-js';
import {observeRepositoryTurn, type RepositoryHistorySelector} from '../../api/history';
import type {AppStore} from '../../app/store';

/** Console, Guidance and Preview share the existing Turn observation transport. */
export function RepositoryObservation(props: {store: AppStore}) {
  const identity = createMemo(() => {
    const state = props.store.state;
    const history = state.historyRepository;
    const turns = history?.history.turns ?? [];
    const turn = turns.find(item => item.turn_id === state.historyTurn && item.status === 'active')
      ?? turns.find(item => item.status === 'active');
    const selector = props.store.currentRepositoryHistorySelector();
    return state.selectedRunner && selector && turn
      ? JSON.stringify([state.selectedRunner, selector, turn.conversation_id, turn.turn_id]) : '';
  });
  createEffect(() => {
    const key = identity();
    props.store.setRepositoryLiveConnection('idle');
    if (!key) return;
    const [runner, selector, conversation, turn] = JSON.parse(key) as [string, RepositoryHistorySelector, string, string];
    let closed = false;
    let refreshing = false;
    let pending = false;
    const refresh = async () => {
      if (closed) return;
      pending = true;
      if (refreshing) return;
      refreshing = true;
      try {
        do {
          pending = false;
          await props.store.refreshRepositoryHistory();
          if (closed) return;
          const current = props.store.state.historyRepository?.history.turns.find(item => item.turn_id === turn);
          if (current?.log_items !== undefined) await props.store.refreshRepositoryTurn(turn);
          if (!closed) props.store.repositoryChanged();
        } while (pending && !closed);
      } finally { refreshing = false; }
    };
    props.store.setRepositoryLiveConnection('connecting');
    const observer = untrack(() => observeRepositoryTurn(runner, selector, conversation, turn, {
      onOpen: () => { if (!closed) props.store.setRepositoryLiveConnection('live'); void refresh(); },
      onChanged: () => void refresh(),
      onClosed: () => { if (!closed) { props.store.setRepositoryLiveConnection('idle'); void refresh(); } },
      onReconnecting: () => { if (!closed) props.store.setRepositoryLiveConnection('reconnecting'); },
      onError: () => { if (!closed) props.store.setRepositoryLiveConnection('reconnecting'); },
    }));
    onCleanup(() => { closed = true; observer.close(); });
  });
  return null;
}
