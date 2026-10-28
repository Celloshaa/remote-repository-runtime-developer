// The only place the UI performs MCP HTTP (ARCHITECTURE.md §13: "UI HTTP is
// confined to api/").
//
// Every POST carries the mirrored routing headers required by
// CONTRACT.json.mcpTransport.requiredHeaders and the required request `_meta`.
// Tool execution is one-shot: Repository Runtime has one non-configurable full-access
// execution invariant and no approval/elicitation retry channel.

import {
  HEADER_ACCEPT,
  HEADER_CONTENT_TYPE,
  HEADER_MCP_METHOD,
  HEADER_MCP_NAME,
  HEADER_MCP_PARAM_SESSION_REF,
  HEADER_MCP_PROTOCOL_VERSION,
  MCP_REVISION,
  REQUEST_META_KEYS,
} from '../types/contract';
import type { JsonObject } from '../types/contract';

const TOOLS_CALL = 'tools/call';
const ACCEPT_MEDIA = 'application/json, text/event-stream';
const CLIENT_CAPABILITIES = {} as const;

export interface ContentBlock {
  type: string;
  text?: string;
  [key: string]: unknown;
}

export interface ToolFailure {
  code: string;
  message: string;
  structured: unknown;
  content: ContentBlock[];
}

export type ToolOutcome<T> =
  | { kind: 'ok'; structured: T | undefined; content: ContentBlock[] }
  | ({ kind: 'error' } & ToolFailure)
  | { kind: 'transport'; status: number; code: number; message: string };

interface JsonRpcResponse {
  result?: {
    isError?: boolean;
    structuredContent?: unknown;
    content?: ContentBlock[];
  };
  error?: { code: number; message: string };
}

function messageOf(content: ContentBlock[] | undefined, fallback: string): string {
  const text = content?.find((block) => block.type === 'text')?.text;
  return typeof text === 'string' && text !== '' ? text : fallback;
}

export async function callTool<T>(
  path: string,
  name: string,
  args: JsonObject,
  options: { sessionRef?: string; signal?: AbortSignal } = {},
): Promise<ToolOutcome<T>> {
  const [protocolVersionKey, clientCapabilitiesKey] = REQUEST_META_KEYS;
  const headers: Record<string, string> = {
    [HEADER_MCP_PROTOCOL_VERSION]: MCP_REVISION,
    [HEADER_MCP_METHOD]: TOOLS_CALL,
    [HEADER_MCP_NAME]: name,
    [HEADER_CONTENT_TYPE]: 'application/json',
    [HEADER_ACCEPT]: ACCEPT_MEDIA,
  };
  if (options.sessionRef !== undefined) headers[HEADER_MCP_PARAM_SESSION_REF] = options.sessionRef;

  const params: JsonObject = {
    name,
    arguments: args,
    _meta: { [protocolVersionKey]: MCP_REVISION, [clientCapabilitiesKey]: CLIENT_CAPABILITIES },
  };

  const response = await fetch(path, {
    method: 'POST',
    signal: options.signal,
    headers,
    body: JSON.stringify({ jsonrpc: '2.0', id: crypto.randomUUID(), method: TOOLS_CALL, params }),
  });

  let payload: JsonRpcResponse;
  try {
    payload = (await response.json()) as JsonRpcResponse;
  } catch {
    return { kind: 'transport', status: response.status, code: 0, message: `HTTP ${response.status}` };
  }

  if (payload.error) {
    return {
      kind: 'transport',
      status: response.status,
      code: payload.error.code,
      message: payload.error.message,
    };
  }

  const result = payload.result;
  if (!result) return { kind: 'transport', status: response.status, code: 0, message: 'malformed response' };

  if (result.isError) {
    const structured = result.structuredContent as { code?: string; message?: string } | undefined;
    return {
      kind: 'error',
      code: structured?.code ?? 'ToolError',
      message: structured?.message ?? messageOf(result.content, 'tool error'),
      structured: result.structuredContent,
      content: result.content ?? [],
    };
  }

  return { kind: 'ok', structured: result.structuredContent as T | undefined, content: result.content ?? [] };
}
