import { createServer } from 'node:http';
import { randomBytes, timingSafeEqual } from 'node:crypto';
import { readFile } from 'node:fs/promises';
import { dirname } from 'node:path';
import { Readable } from 'node:stream';
import { pipeline } from 'node:stream/promises';
import { fileURLToPath } from 'node:url';
import { chromium } from 'playwright';
import {
  BrowserProjection,
  PlaywrightSourceBrowser,
} from '@floegence/floebrowser';
import { WebSocket, WebSocketServer } from 'ws';

const internalToken = process.env.DEVELOPER_BROWSER_PROJECTION_TOKEN ?? '';
const cdpEndpoint = process.env.DEVELOPER_BROWSER_CDP_ENDPOINT ?? '';
if (!internalToken || !cdpEndpoint) {
  throw new Error('Browser projection runtime configuration missing');
}

const root = dirname(fileURLToPath(import.meta.url));
const browser = await chromium.connectOverCDP(cdpEndpoint);
const sourceBrowser = new PlaywrightSourceBrowser({
  nativeDownloads: true,
  // Projection admission is Runner-owned. A popup/new target must first become
  // Developer-owned before it can receive its own canonical projection URL.
  onPopup: async () => {},
});
const projections = new Map();
const sockets = new WebSocketServer({
  noServer: true,
  maxPayload: 1024 * 1024,
  perMessageDeflate: false,
});

const securityHeaders = {
  'Cache-Control': 'no-store',
  'Content-Security-Policy':
    "default-src 'none'; script-src 'self'; style-src 'self' 'unsafe-inline' blob:; img-src 'self' data: blob:; font-src 'self' data: blob:; connect-src 'self'; media-src blob:; frame-src 'self'; object-src 'none'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'",
  'Cross-Origin-Resource-Policy': 'same-origin',
  'Referrer-Policy': 'no-referrer',
  'X-Content-Type-Options': 'nosniff',
  'X-Frame-Options': 'DENY',
};

function secureEqual(left, right) {
  const a = Buffer.from(left);
  const b = Buffer.from(right);
  return a.length === b.length && timingSafeEqual(a, b);
}

function header(request, name) {
  const value = request.headers[name];
  return Array.isArray(value) ? value[0] : value;
}

function requestContext(request) {
  const token = header(request, 'x-developer-projection-token') ?? '';
  const target = header(request, 'x-developer-browser-target') ?? '';
  const publicId = header(request, 'x-developer-browser-id') ?? '';
  const publicOrigin = header(request, 'x-developer-browser-origin') ?? '';
  if (
    !secureEqual(token, internalToken) ||
    !/^[a-f0-9]{32}$/.test(publicId) ||
    !/^[A-Za-z0-9_-]{1,128}$/.test(target) ||
    !/^https:\/\/[A-Za-z0-9.-]+(?::\d+)?$/.test(publicOrigin)
  ) {
    return undefined;
  }
  const url = new URL(request.url ?? '/', publicOrigin);
  const prefix = `/browser/${publicId}/`;
  if (!url.pathname.startsWith(prefix)) return undefined;
  return {
    target,
    publicId,
    publicOrigin,
    url,
    path: url.pathname.slice(prefix.length),
  };
}

function respond(response, status, body, type = 'text/plain; charset=utf-8') {
  response.writeHead(status, {
    ...securityHeaders,
    'Content-Type': type,
  });
  response.end(body);
}

async function findPage(target) {
  for (const context of browser.contexts()) {
    for (const page of context.pages()) {
      const session = await context.newCDPSession(page).catch(() => undefined);
      if (!session) continue;
      try {
        const result = await session.send('Target.getTargetInfo');
        if (result.targetInfo?.targetId === target) return page;
      } finally {
        await session.detach().catch(() => {});
      }
    }
  }
  return undefined;
}

async function ignoreFailure(action) {
  try {
    await action();
  } catch {}
}

async function closeViewer(entry, viewer) {
  if (!viewer || viewer.closed) return;
  viewer.closed = true;
  if (entry.active === viewer) {
    entry.active = undefined;
    entry.admission.viewerAuthorized = false;
  }
  viewer.mediaSocket?.close(1000, 'Projection viewer closed');
  if (viewer.controller) await ignoreFailure(() => viewer.controller.close());
  if (viewer.observation) await ignoreFailure(() => viewer.observation.close());
}

async function closeProjection(target) {
  const entry = projections.get(target);
  if (!entry) return;
  entry.admission.closing = true;
  entry.admission.viewerAuthorized = false;
  projections.delete(target);
  await closeViewer(entry, entry.active);
  await ignoreFailure(() => entry.projection.close());
}

async function projectionFor(target, publicId) {
  const existing = projections.get(target);
  if (existing) {
    if (existing.publicId !== publicId)
      throw new Error('Projection identity mismatch');
    if (existing.page.isClosed()) {
      await closeProjection(target);
    } else {
      return existing;
    }
  }

  const page = await findPage(target);
  if (!page || page.isClosed()) throw new Error('Source target unavailable');

  const source = await sourceBrowser.adopt(page, publicId);
  const admission = { viewerAuthorized: false, closing: false };
  const projection = await BrowserProjection.attach(source, {
    authorize: async () => admission.viewerAuthorized && !admission.closing,
    resourceURL: (id) =>
      `/browser/${publicId}/assets/${encodeURIComponent(id)}`,
  });
  const entry = {
    target,
    publicId,
    page,
    source,
    projection,
    admission,
    active: undefined,
  };
  projections.set(target, entry);
  page.once('close', () => {
    void closeProjection(target);
  });
  page.once('crash', () => {
    void closeProjection(target);
  });
  return entry;
}

function html() {
  return `<!doctype html>
<html>
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1,viewport-fit=cover">
<link rel="stylesheet" href="./viewer.css">
<style>
html,body,#projection{margin:0;width:100%;height:100%;overflow:hidden}
body{background:Canvas}
#projection{position:fixed;inset:0}
</style>
</head>
<body>
<div id="projection"></div>
<script type="module" src="./viewer.js"></script>
</body>
</html>`;
}

async function handleHttp(request, response) {
  const context = requestContext(request);
  if (!context) {
    respond(response, 403, 'Forbidden');
    request.resume();
    return;
  }

  const entry = await projectionFor(context.target, context.publicId);
  const path = context.path;

  if (request.method === 'POST' && path.startsWith('upload/')) {
    const [token, chooser, extra] = path.slice(7).split('/');
    const viewer = entry.active;
    const metadata = header(request, 'x-floe-file');
    if (
      !viewer?.controller ||
      token !== viewer.uploadToken ||
      !chooser ||
      extra ||
      request.headers.origin !== context.publicOrigin ||
      typeof metadata !== 'string' ||
      metadata.length > 8192
    ) {
      respond(response, 403, 'File transfer unavailable');
      request.resume();
      return;
    }
    const abort = new AbortController();
    const canceled = () => {
      if (!response.writableFinished) abort.abort();
    };
    response.on('close', canceled);
    try {
      const file = JSON.parse(decodeURIComponent(metadata));
      if (request.headers['content-length'] !== String(file.size))
        throw new Error('Upload length mismatch');
      const id = await viewer.controller.upload(
        chooser,
        file,
        request,
        abort.signal,
      );
      respond(response, 200, JSON.stringify({ id }), 'application/json');
    } catch {
      if (!response.destroyed)
        respond(response, 400, 'File transfer rejected');
      request.resume();
    } finally {
      response.off('close', canceled);
    }
    return;
  }

  if (request.method === 'GET' && path.startsWith('download/')) {
    const [token, tab, id, extra] = path.slice(9).split('/');
    const viewer = entry.active;
    if (
      !viewer?.observation ||
      token !== viewer.uploadToken ||
      tab !== context.publicId ||
      !id ||
      extra
    ) {
      respond(response, 403, 'Download unavailable');
      return;
    }
    const abort = new AbortController();
    const canceled = () => {
      if (!response.writableFinished) abort.abort();
    };
    response.on('close', canceled);
    try {
      const file = await viewer.observation.download(id, abort.signal);
      const filename = encodeURIComponent(file.filename).replace(
        /['()*]/g,
        (character) =>
          `%${character.charCodeAt(0).toString(16).toUpperCase()}`,
      );
      response.writeHead(200, {
        ...securityHeaders,
        'Content-Type': 'application/octet-stream',
        'Content-Disposition': `attachment; filename="download"; filename*=UTF-8''${filename}`,
        ...(file.size === undefined
          ? {}
          : { 'Content-Length': String(file.size) }),
      });
      await pipeline(Readable.from(file.body), response, {
        signal: abort.signal,
      });
    } catch {
      if (!response.headersSent && !response.destroyed)
        respond(response, 404, 'Download unavailable');
      else response.destroy();
    } finally {
      response.off('close', canceled);
    }
    return;
  }

  if (request.method !== 'GET') {
    respond(response, 405, 'Method not allowed');
    request.resume();
    return;
  }

  if (path.startsWith('assets/')) {
    const id = decodeURIComponent(path.slice(7));
    if (!id || id.includes('/')) {
      respond(response, 404, 'Source resource unavailable');
      return;
    }
    const resource = await entry.projection.resources.read(id);
    if (!resource) {
      respond(response, 404, 'Source resource unavailable');
      return;
    }
    respond(response, 200, resource.body, resource.type);
    return;
  }

  if (path === '') {
    respond(response, 200, html(), 'text/html; charset=utf-8');
    return;
  }
  if (path === 'viewer.js') {
    respond(
      response,
      200,
      await readFile(new URL('./viewer.js', import.meta.url)),
      'text/javascript; charset=utf-8',
    );
    return;
  }
  if (path === 'viewer.css') {
    respond(
      response,
      200,
      await readFile(new URL('./viewer.css', import.meta.url)),
      'text/css; charset=utf-8',
    );
    return;
  }

  respond(response, 404, 'Not found');
}

const server = createServer((request, response) => {
  void handleHttp(request, response).catch(() => {
    if (!response.headersSent) respond(response, 404, 'Projection unavailable');
    else response.end();
  });
});

server.on('upgrade', (request, socket, head) => {
  void (async () => {
    const context = requestContext(request);
    if (!context) {
      socket.end('HTTP/1.1 403 Forbidden\r\nConnection: close\r\n\r\n');
      return;
    }
    if (request.headers.origin !== context.publicOrigin) {
      socket.end('HTTP/1.1 403 Forbidden\r\nConnection: close\r\n\r\n');
      return;
    }
    const entry = await projectionFor(context.target, context.publicId);
    const mediaToken = context.url.searchParams.get('token');
    const isStream =
      context.path === 'stream' &&
      [...context.url.searchParams.keys()].every((key) => key === 'takeover');
    const isMedia =
      context.path === 'media' &&
      mediaToken !== null &&
      [...context.url.searchParams.keys()].every((key) => key === 'token');

    if (!isStream && !isMedia) {
      socket.end('HTTP/1.1 404 Not Found\r\nConnection: close\r\n\r\n');
      return;
    }

    if (isMedia) {
      const viewer = entry.active;
      if (
        !viewer ||
        viewer.mediaToken !== mediaToken ||
        viewer.mediaSocket ||
        viewer.ws.readyState !== WebSocket.OPEN
      ) {
        socket.end('HTTP/1.1 403 Forbidden\r\nConnection: close\r\n\r\n');
        return;
      }
    }

    sockets.handleUpgrade(request, socket, head, (ws) => {
      sockets.emit('connection', ws, request);
    });
  })().catch(() => {
    socket.end('HTTP/1.1 404 Not Found\r\nConnection: close\r\n\r\n');
  });
});

sockets.on('connection', (ws, request) => {
  void (async () => {
    const context = requestContext(request);
    if (!context) {
      ws.close(1008, 'Forbidden');
      return;
    }
    const entry = await projectionFor(context.target, context.publicId);

    if (context.path === 'media') {
      const token = context.url.searchParams.get('token');
      const viewer = entry.active;
      if (!viewer || viewer.mediaToken !== token || viewer.mediaSocket) {
        ws.close(1008, 'Media unavailable');
        return;
      }
      viewer.mediaSocket = ws;
      ws.on('close', () => {
        if (viewer.mediaSocket === ws) viewer.mediaSocket = undefined;
      });
      return;
    }

    await closeViewer(entry, entry.active);
    const viewer = {
      ws,
      mediaToken: randomBytes(32).toString('base64url'),
      uploadToken: randomBytes(32).toString('base64url'),
      observation: undefined,
      controller: undefined,
      mediaSocket: undefined,
      closed: false,
    };
    entry.active = viewer;
    entry.admission.viewerAuthorized = true;

    ws.send(
      JSON.stringify({
        type: 'carrier',
        mediaToken: viewer.mediaToken,
        uploadToken: viewer.uploadToken,
      }),
    );

    const send = (message) => {
      if (ws.readyState === WebSocket.OPEN) ws.send(JSON.stringify(message));
    };
    try {
      viewer.observation = await entry.projection.observe(send, { media: false });
      viewer.controller = await entry.projection.acquireControl(
        viewer.observation,
        () =>
          entry.active === viewer &&
          entry.admission.viewerAuthorized &&
          !entry.admission.closing &&
          ws.readyState === WebSocket.OPEN,
      );
    } catch (error) {
      await closeViewer(entry, viewer);
      throw error;
    }

    ws.on('message', (data, binary) => {
      if (binary || entry.active !== viewer || !viewer.controller) {
        ws.close(1003, 'Invalid projection message');
        return;
      }
      try {
        const value = JSON.parse(String(data));
        const result = viewer.controller.receive(value);
        if (result && typeof result.catch === 'function') {
          void result.catch(() => ws.close(1008, 'Projection command rejected'));
        }
      } catch {
        ws.close(1007, 'Invalid projection message');
      }
    });
    ws.on('close', () => {
      void closeViewer(entry, viewer);
    });
  })().catch(() => {
    ws.close(1011, 'Projection unavailable');
  });
});

async function shutdown() {
  server.close();
  for (const target of [...projections.keys()]) {
    await closeProjection(target);
  }
  await ignoreFailure(() => sourceBrowser.close());
}

browser.on('disconnected', () => {
  void shutdown().finally(() => process.exit(0));
});
for (const signal of ['SIGTERM', 'SIGINT']) {
  process.on(signal, () => {
    void shutdown().finally(() => process.exit(0));
  });
}

server.listen(0, '127.0.0.1', () => {
  const address = server.address();
  if (!address || typeof address === 'string') {
    throw new Error('Browser projection listener unavailable');
  }
  process.stdout.write(JSON.stringify({ port: address.port }) + '\n');
});
