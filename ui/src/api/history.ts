import { desktopAvailable, observeDesktopActivity } from '../app/desktop';
import { managedPath } from '../app/environment';
import type {
  OpenRepositoryOutputConversation,
  OpenRepositoryOutputHandoff,
  OpenRepositoryOutputHistoryTurnsItem,
  ReadLogItemOutput,
} from '../types/contract';

export interface OwnerRepositoryHistorySnapshot {
  kind: 'repository_history';
  project: string;
  repository: string;
  conversation: OpenRepositoryOutputConversation | null;
  turn_id: string | null;
  handoff: OpenRepositoryOutputHandoff | null;
  history: {
    turns: OpenRepositoryOutputHistoryTurnsItem[];
    has_more: boolean;
    next_cursor?: string;
  };
}

export type RepositoryHistorySelector = string | { repository: string };

function historyParams(selector: RepositoryHistorySelector): URLSearchParams {
  return typeof selector === 'string'
    ? new URLSearchParams({ project: selector })
    : new URLSearchParams({ repository: selector.repository });
}

export interface OwnerRepositoryHistoryOptions {
  branch?: string;
  view?: 'conversations' | 'details' | 'prompt' | 'logs' | 'artifacts' | 'final_state';
  scope?: 'conversation' | 'repository';
  conversationId?: string;
  cursor?: string;
  turnId?: string;
  logCursor?: string;
  logLimit?: number;
  artifactCursor?: string;
  artifactLimit?: number;
  tool?: string;
  kind?: string;
  status?: string;
  limit?: number;
}

async function responseJson<T>(response: Response, fallback: string): Promise<T> {
  let body: T & { error?: string; message?: string };
  try {
    body = await response.json() as T & { error?: string; message?: string };
  } catch {
    throw new Error(`${fallback} (HTTP ${response.status}).`);
  }
  if (!response.ok) {
    throw new Error(body.message ?? body.error ?? fallback);
  }
  return body;
}

export async function readRepositoryHistory(
  runner: string,
  selector: RepositoryHistorySelector,
  options: OwnerRepositoryHistoryOptions = {},
): Promise<OwnerRepositoryHistorySnapshot> {
  const params = historyParams(selector);
  const values: Array<[string, string | number | undefined]> = [
    ['view', options.view],
    ['scope', options.scope],
    ['branch', options.branch],
    ['conversation_id', options.conversationId],
    ['cursor', options.cursor],
    ['turn_id', options.turnId],
    ['log_cursor', options.logCursor],
    ['log_limit', options.logLimit],
    ['artifact_cursor', options.artifactCursor],
    ['artifact_limit', options.artifactLimit],
    ['tool', options.tool],
    ['kind', options.kind],
    ['status', options.status],
    ['limit', options.limit],
  ];
  for (const [key, value] of values) {
    if (value !== undefined && value !== '') params.set(key, String(value));
  }
  const response = await fetch(`${managedPath(runner)}/history?${params}`, {
    credentials: 'same-origin',
    cache: 'no-store',
  });
  return responseJson<OwnerRepositoryHistorySnapshot>(response, 'Repository history is unavailable.');
}

export async function readRepositoryConversations(
  runner: string, project: string, cursor?: string,
): Promise<{ conversations: OpenRepositoryOutputConversation[]; has_more: boolean; next_cursor?: string }> {
  const params = new URLSearchParams({ project, view: 'conversations' });
  if (cursor) params.set('cursor', cursor);
  const response = await fetch(`${managedPath(runner)}/history?${params}`, {
    credentials: 'same-origin', cache: 'no-store',
  });
  return responseJson(response, 'Repository conversations are unavailable.');
}

export async function readRepositoryLogItem(
  runner: string,
  selector: RepositoryHistorySelector,
  itemId: string,
): Promise<ReadLogItemOutput> {
  const params = historyParams(selector);
  params.set('item_id', itemId);
  const response = await fetch(`${managedPath(runner)}/history/log?${params}`, {
    credentials: 'same-origin',
    cache: 'no-store',
  });
  return responseJson<ReadLogItemOutput>(response, 'Repository log detail is unavailable.');
}

export interface RepositoryHistoryMutation {
  kind: 'repository_history_mutation';
  action: 'delete_turn' | 'delete_all' | 'reset_handoff';
  project: string;
  conversation_id: string | null;
  deleted: number;
  protected_conversation_id: string | null;
  protected_turn_id: string | null;
}

export interface RepositoryHistoryCloseTurnMutation {
  kind: 'repository_history_mutation';
  action: 'close_turn';
  project: string;
  conversation_id: string;
  turn_id: string;
  status: string;
  closed: boolean;
  already_closed?: boolean;
}

export async function closeRepositoryTurn(
  runner: string,
  selector: RepositoryHistorySelector,
  conversationId: string,
  turnId: string,
): Promise<RepositoryHistoryCloseTurnMutation> {
  const params = historyParams(selector);
  params.set('conversation_id', conversationId);
  params.set('action', 'close_turn');
  params.set('turn_id', turnId);
  const response = await fetch(`${managedPath(runner)}/history?${params}`, {
    method: 'PUT',
    credentials: 'same-origin',
    cache: 'no-store',
  });
  return responseJson<RepositoryHistoryCloseTurnMutation>(response, 'Repository Turn could not be closed.');
}

export async function deleteRepositoryTurn(
  runner: string,
  project: string,
  conversationId: string,
  turnId: string,
): Promise<RepositoryHistoryMutation> {
  const params = new URLSearchParams({
    project,
    conversation_id: conversationId,
    action: 'delete_turn',
    turn_id: turnId,
    confirm: 'DELETE_TURN',
  });
  const response = await fetch(`${managedPath(runner)}/history?${params}`, {
    method: 'DELETE',
    credentials: 'same-origin',
    cache: 'no-store',
  });
  return responseJson<RepositoryHistoryMutation>(response, 'Repository Turn could not be deleted.');
}

export async function deleteRepositoryTurns(
  runner: string,
  project: string,
): Promise<RepositoryHistoryMutation> {
  const params = new URLSearchParams({
    project,
    action: 'delete_all',
    confirm: 'DELETE',
  });
  const response = await fetch(`${managedPath(runner)}/history?${params}`, {
    method: 'DELETE',
    credentials: 'same-origin',
    cache: 'no-store',
  });
  return responseJson<RepositoryHistoryMutation>(response, 'Repository Turns could not be cleared.');
}

export async function resetRepositoryHandoff(
  runner: string,
  project: string,
): Promise<RepositoryHistoryMutation & { handoff: OpenRepositoryOutputHandoff | null }> {
  const params = new URLSearchParams({
    project,
    action: 'reset_handoff',
    confirm: 'RESET_HANDOFF',
  });
  const response = await fetch(`${managedPath(runner)}/history?${params}`, {
    method: 'DELETE',
    credentials: 'same-origin',
    cache: 'no-store',
  });
  return responseJson<RepositoryHistoryMutation & { handoff: OpenRepositoryOutputHandoff | null }>(response, 'Repository Handoff could not be reset.');
}

export interface RepositoryTurnObserverCallbacks {
  onOpen(): void;
  onChanged(): void;
  onClosed(): void;
  onReconnecting(): void;
  onError(error: Error): void;
}

export interface RepositoryTurnObserver {
  close(): void;
}

export function observeRepositoryTurn(
  runner: string,
  selector: RepositoryHistorySelector,
  conversationId: string,
  turnId: string,
  callbacks: RepositoryTurnObserverCallbacks,
): RepositoryTurnObserver {
  if (desktopAvailable() && typeof selector === 'string') {
    return observeDesktopActivity(
      runner,
      selector,
      conversationId,
      '0',
      {
        onOpen: callbacks.onOpen,
        onChanged: () => callbacks.onChanged(),
        onReconnecting: callbacks.onReconnecting,
        onError: callbacks.onError,
      },
      turnId,
    );
  }

  const params = historyParams(selector);
  params.set('conversation_id', conversationId);
  params.set('turn_id', turnId);
  const source = new EventSource(`${managedPath(runner)}/history/observe?${params}`, {
    withCredentials: true,
  });
  let closed = false;
  source.onopen = () => callbacks.onOpen();
  source.onerror = () => {
    if (!closed) callbacks.onReconnecting();
  };
  source.addEventListener('activity.changed', () => callbacks.onChanged());
  source.addEventListener('activity.closed', () => {
    if (closed) return;
    closed = true;
    source.close();
    callbacks.onClosed();
  });
  return {
    close() {
      if (closed) return;
      closed = true;
      source.close();
    },
  };
}

export interface GuidanceMessage {
  guidance_id: string;
  ordinal: number;
  direction: 'owner_to_model' | 'model_to_owner';
  owner_text: string;
  close_after_response: boolean;
  delivered_event_id?: string | null;
  answer_text: string | null;
  answered_at?: number | null;
  created_at: number;
}

export interface GuidanceThread { thread: GuidanceMessage[]; active: boolean }

export async function repositoryGuidance(runner: string, selector: RepositoryHistorySelector, conversationId: string, turnId: string, operation: 'read' | 'send' | 'clear' = 'read', message?: {owner_text: string; close_after_response: boolean; message_id?: string}): Promise<GuidanceThread | {message: GuidanceMessage} | {deleted: number}> {
  const params = historyParams(selector);
  params.set('conversation_id', conversationId);
  params.set('turn_id', turnId);
  params.set('action', operation === 'clear' ? 'clear_guidance' : 'guidance');
  const response = await fetch(`${managedPath(runner)}/history?${params}`, {
    method: operation === 'send' ? 'POST' : operation === 'clear' ? 'DELETE' : 'GET',
    credentials: 'same-origin', cache: 'no-store',
    ...(message ? {headers: {'Content-Type':'application/json'}, body: JSON.stringify(message)} : {}),
  });
  return responseJson(response, 'Live Guidance is unavailable.');
}
