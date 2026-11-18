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

export interface OwnerRepositoryHistoryOptions {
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
  project: string,
  options: OwnerRepositoryHistoryOptions = {},
): Promise<OwnerRepositoryHistorySnapshot> {
  const params = new URLSearchParams({ project });
  const values: Array<[string, string | number | undefined]> = [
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

export async function readRepositoryLogItem(
  runner: string,
  project: string,
  itemId: string,
): Promise<ReadLogItemOutput> {
  const params = new URLSearchParams({ project, item_id: itemId });
  const response = await fetch(`${managedPath(runner)}/history/log?${params}`, {
    credentials: 'same-origin',
    cache: 'no-store',
  });
  return responseJson<ReadLogItemOutput>(response, 'Repository log detail is unavailable.');
}
