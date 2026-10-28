// Edge-owned MCP responses and deterministic error construction.
//
// The canonical 2026-07-28 Edge answers `server/discover`, `tools/list`, and `events/list`
// without a Runner hop. Event subscribe/unsubscribe route to the selected Runner because
// subscription/retry state is Runner-persisted. Edge MUST validate mirrored routing headers
// against the parsed body for every response it constructs locally.
// against the parsed body (CONTRACT.json.mcpTransport.bodyProcessorValidation).
// Canonical body parsing for any other method exists only to validate the envelope while
// constructing a frozen deterministic response
// (CONTRACT.json.mcpTransport.edgeFailureBodyParsing). It never selects a Runner
// and never creates a fallback route or a retry.

import {
  HEADER_MCP_METHOD,
  HEADER_MCP_NAME,
  HEADER_MCP_PARAM_SESSION_REF,
  HEADER_MCP_PROTOCOL_VERSION,
  MCP_REVISION,
  EDGE_PUBLIC_TOOLS,
  REQUEST_META_KEYS,
  RESULT_TYPE_COMPLETE,
  SERVER_DISCOVER_RESULT,
  SERVER_INFO,
  SERVER_INFO_META_KEY,
  TRANSPORT_ERRORS,
} from './contract';
import type { JsonObject, ToolErrorCode, TransportErrorName } from './contract';

export const DISCOVER_METHOD = 'server/discover';
export const TOOLS_LIST_METHOD = 'tools/list';
export const TOOLS_CALL_METHOD = 'tools/call';

// Keep immediately stale until an owner-approved stale window or explicit
// cache invalidation/version partition makes a positive freshness promise safe.
const TOOLS_LIST_TTL_MS = 0;

export interface McpRequestBody {
  jsonrpc?: unknown;
  id?: unknown;
  method?: unknown;
  params?: { name?: unknown; arguments?: unknown; _meta?: unknown } | unknown;
  _meta?: unknown;
}

export interface RunnerDiscoverProbeParse {
  supportedVersions: string[] | null;
  cause: string | null;
}

export type EnvelopeError = TransportErrorName | 'ParseError' | 'InvalidRequest' | 'InvalidParams';

export function transportError(name: EnvelopeError, id?: unknown, requested?: string | null): Response {
  const error = name === 'ParseError' ? { http: 400, jsonRpcCode: -32700 }
    : name === 'InvalidRequest' ? { http: 400, jsonRpcCode: -32600 }
    : name === 'InvalidParams' ? { http: 400, jsonRpcCode: -32602 }
    : TRANSPORT_ERRORS[name];
  const responseId = typeof id === 'string' || (typeof id === 'number' && Number.isInteger(id))
    ? { id } : {};
  return Response.json(
    { jsonrpc: '2.0', ...responseId, error: {
      code: error.jsonRpcCode, message: name,
      ...(name === 'UnsupportedProtocolVersion'
        ? { data: { supported: [MCP_REVISION], requested: requested ?? '' } } : {}),
    } },
    { status: error.http },
  );
}

export function toolErrorResponse(
  code: ToolErrorCode,
  message: string,
  id: unknown = null,
  details?: JsonObject,
): Response {
  return Response.json({
    jsonrpc: '2.0',
    id: id ?? null,
    result: {
      resultType: RESULT_TYPE_COMPLETE,
      isError: true,
      structuredContent: details === undefined ? { code, message } : { code, message, details },
      content: [{ type: 'text', text: message }],
      _meta: { [SERVER_INFO_META_KEY]: SERVER_INFO },
    },
  });
}

export function structuredToolResponse(id: unknown, structuredContent: object): Response {
  return Response.json({
    jsonrpc: '2.0',
    id: id ?? null,
    result: {
      resultType: RESULT_TYPE_COMPLETE,
      isError: false,
      structuredContent,
      content: [],
      _meta: { [SERVER_INFO_META_KEY]: SERVER_INFO },
    },
  });
}

export function discoverResponse(id: unknown): Response {
  return Response.json({ jsonrpc: '2.0', id: id ?? null, result: SERVER_DISCOVER_RESULT });
}

export function toolsListResponse(id: unknown): Response {
  return Response.json({
    jsonrpc: '2.0',
    id: id ?? null,
    result: {
      resultType: RESULT_TYPE_COMPLETE,
      tools: EDGE_PUBLIC_TOOLS,
      ttlMs: TOOLS_LIST_TTL_MS,
      cacheScope: 'private',
      _meta: { [SERVER_INFO_META_KEY]: SERVER_INFO },
    },
  });
}


function metaOf(body: McpRequestBody): JsonObject | null {
  const params = body.params as { _meta?: unknown } | undefined;
  const meta = (params && typeof params === 'object' ? params._meta : undefined);
  return isObject(meta) ? meta : null;
}

/** Decode the standard UTF-8 Base64 header sentinel, rejecting malformed values. */
export function decodedHeader(value: string | null): string | null {
  if (value === null) return null;
  if (!value.startsWith('=?base64?') || !value.endsWith('?=')) return value;
  const encoded = value.slice(9, -2);
  if (!/^(?:[A-Za-z0-9+/]{4})*(?:[A-Za-z0-9+/]{2}==|[A-Za-z0-9+/]{3}=)?$/.test(encoded)) return null;
  try {
    return new TextDecoder('utf-8', { fatal: true, ignoreBOM: true }).decode(
      Uint8Array.from(atob(encoded), (character) => character.charCodeAt(0)),
    );
  } catch { return null; }
}

export function malformedBodyError(text: string): EnvelopeError {
  try { JSON.parse(text); return 'InvalidRequest'; }
  catch { return 'ParseError'; }
}

/**
 * Validates a parsed body against the mirrored routing headers of its request.
 * Returns the transport error name to emit, or `null` when the request is sound.
 */
export function validateEnvelope(body: McpRequestBody, request: Request): EnvelopeError | null {
  if (body.jsonrpc !== '2.0' || typeof body.method !== 'string'
    || !(typeof body.id === 'string' || (typeof body.id === 'number' && Number.isInteger(body.id)))
    || (body.params !== undefined && !isObject(body.params))) return 'InvalidRequest';
  if (body.method !== request.headers.get(HEADER_MCP_METHOD)) return 'HeaderMismatch';

  if (body.method === TOOLS_CALL_METHOD) {
    const params = body.params;
    const name = params && typeof params === 'object' ? (params as { name?: unknown }).name : undefined;
    if (typeof name !== 'string') return 'InvalidParams';
    if (name !== decodedHeader(request.headers.get(HEADER_MCP_NAME))) return 'HeaderMismatch';
    const args = (params as { arguments?: unknown }).arguments;
    if (args !== undefined && !isObject(args)) return 'InvalidParams';
    if (['find_capabilities', 'call_session_tool', 'set_execution_environment', 'end_session'].includes(name ?? '')) {
      const lease = isObject(args) ? args.session_ref : undefined;
      const header = decodedHeader(request.headers.get(HEADER_MCP_PARAM_SESSION_REF));
      if (typeof lease === 'string' ? lease !== header
        : request.headers.has(HEADER_MCP_PARAM_SESSION_REF)) return 'HeaderMismatch';
    }
  }

  const meta = metaOf(body);
  if (!meta) return 'MissingRequiredClientCapability';
  const [protocolVersionKey, clientCapabilitiesKey] = REQUEST_META_KEYS;
  const protocolVersion = meta[protocolVersionKey];
  if (protocolVersion !== request.headers.get(HEADER_MCP_PROTOCOL_VERSION)) return 'HeaderMismatch';
  if (protocolVersion !== MCP_REVISION) return 'UnsupportedProtocolVersion';
  const capabilities = meta[clientCapabilitiesKey];
  if (typeof capabilities !== 'object' || capabilities === null || Array.isArray(capabilities)) {
    return 'MissingRequiredClientCapability';
  }
  return null;
}

/** Parses a JSON body text, returning `null` when it is not a JSON object. */
export function parseBody(text: string): McpRequestBody | null {
  try {
    const parsed = JSON.parse(text) as unknown;
    if (typeof parsed !== 'object' || parsed === null || Array.isArray(parsed)) return null;
    return parsed as McpRequestBody;
  } catch {
    return null;
  }
}

function isObject(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}

/** Decodes the MCP 2026-07-28 server/discover response used by Runner diagnostics. */
export function parseRunnerDiscoverProbe(text: string): RunnerDiscoverProbeParse {
  let decoded: unknown;
  try {
    decoded = JSON.parse(text) as unknown;
  } catch {
    return { supportedVersions: null, cause: 'Runner returned non-JSON server/discover payload' };
  }

  const payload = isObject(decoded) ? decoded : null;
  const result = payload && isObject(payload.result) ? payload.result : null;
  const supportedVersions = result?.supportedVersions;
  if (!Array.isArray(supportedVersions) || !supportedVersions.every((value) => typeof value === 'string')) {
    return { supportedVersions: null, cause: 'Runner server/discover result is unavailable' };
  }
  return { supportedVersions, cause: null };
}
