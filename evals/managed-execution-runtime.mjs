#!/usr/bin/env node
// Isolated Windows/x64 MCP acceptance. No installed instance state or credentials are copied.
// node evals/managed-execution-runtime.mjs --runner <exe> --component-catalog <json>
//   --octofs <exe> [--keep-evidence]
// Tasks wire authority: https://modelcontextprotocol.github.io/ext-tasks/specification/2026-07-28/tasks.html
import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { createHash, randomUUID } from 'node:crypto';
import { once } from 'node:events';
import * as fs from 'node:fs/promises';
import net from 'node:net';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const options = new Map();
for (let i = 2; i < process.argv.length; i++) {
  const key = process.argv[i];
  assert(key.startsWith('--'), `Unexpected argument: ${key}`);
  assert(!options.has(key), `Duplicate argument: ${key}`);
  options.set(key, key === '--keep-evidence' ? true : process.argv[++i]);
}
for (const key of options.keys()) {
  assert(['--runner', '--component-catalog', '--octofs', '--keep-evidence'].includes(key), `Unknown option ${key}`);
}
for (const key of ['--runner', '--component-catalog', '--octofs']) {
  assert.equal(typeof options.get(key), 'string', `Required option ${key}`);
}
assert.equal(process.platform, 'win32', 'This fixture exercises the Windows native shell boundary');
assert.equal(process.arch, 'x64', 'This fixture is authorized for x64 only');
const source = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const runnerSource = await fs.realpath(options.get('--runner'));
const catalogPath = await fs.realpath(options.get('--component-catalog'));
const octofsExe = await fs.realpath(options.get('--octofs'));
const revision = '2026-07-28';
const release = JSON.parse(await fs.readFile(path.join(source, 'CONTRACT.json'), 'utf8')).constants.serverVersion;
const fixture = await fs.mkdtemp(path.join(os.tmpdir(), 'developer-managed-execution-'));
// Snapshot the exact test artifact so compiler output can be replaced independently.
const runnerExe = path.join(fixture, 'repository-runner.exe');
await fs.copyFile(runnerSource, runnerExe);
const repository = path.join(fixture, 'repository');
const secondRepository = path.join(fixture, 'second-repository');
const config = path.join(fixture, 'instance');
const slug = `acceptance-${randomUUID().replaceAll('-', '')}`;
const transcript = [];
const checks = [];
const gates = new Set();
const subscriptions = new Set();
const knownTasks = new Set();
let runner;
let runnerLog;
let endpoint;
let requestId = 0;
let lease;
let successful = false;
const meta = {
  'io.modelcontextprotocol/protocolVersion': revision,
  'io.modelcontextprotocol/clientCapabilities': { extensions: { 'io.modelcontextprotocol/tasks': {} } },
};

function deferred() {
  let resolve, reject;
  const promise = new Promise((yes, no) => { resolve = yes; reject = no; });
  promise.catch(() => {});
  return { promise, resolve, reject };
}

async function command(executable, args, cwd = fixture) {
  const child = spawn(executable, args, { cwd, windowsHide: true, stdio: ['ignore', 'pipe', 'pipe'] });
  let output = '';
  child.stdout.on('data', bytes => { output += bytes; });
  child.stderr.on('data', bytes => { output += bytes; });
  const [code] = await once(child, 'exit');
  assert.equal(code, 0, `${path.basename(executable)} failed: ${output}`);
}

async function jsonFile(file, value) {
  await fs.writeFile(file, `${JSON.stringify(value, null, 2)}\n`);
}

async function ephemeralPort() {
  const server = net.createServer();
  server.listen(0, '127.0.0.1');
  await once(server, 'listening');
  const port = server.address().port;
  await new Promise((resolve, reject) => server.close(error => error ? reject(error) : resolve()));
  return port;
}

async function startRunner() {
  const port = await ephemeralPort();
  await jsonFile(path.join(config, 'install.json'), { slug, lease_owner: 'acceptance', listen: `127.0.0.1:${port}` });
  endpoint = `http://127.0.0.1:${port}/r/${slug}`;
  const ready = deferred();
  const child = spawn(runnerExe, ['serve', '--config-dir', config], {
    cwd: fixture, windowsHide: true, stdio: ['ignore', 'pipe', 'pipe'],
  });
  runner = child;
  let stdout = '';
  child.stdout.on('data', bytes => {
    runnerLog.write(bytes);
    stdout += bytes;
    if (stdout.includes(`Runner listening on http://127.0.0.1:${port}`)) ready.resolve();
  });
  child.stderr.on('data', bytes => { runnerLog.write(bytes); });
  child.once('error', ready.reject);
  child.once('exit', (code, signal) => ready.reject(new Error(`Runner exited before readiness: ${code}/${signal}`)));
  await ready.promise;
  transcript.push({ event: 'runner-ready', pid: child.pid, endpoint });
}

async function stopRunner() {
  if (!runner || runner.exitCode !== null || runner.signalCode !== null) return;
  const child = runner;
  const exited = once(child, 'exit');
  child.kill();
  await exited;
  transcript.push({ event: 'runner-stopped', pid: child.pid });
}

function headers(method, params) {
  const value = {
    'Content-Type': 'application/json', Accept: 'application/json, text/event-stream',
    'MCP-Protocol-Version': revision, 'Mcp-Method': method,
  };
  if (method === 'tools/call') value['Mcp-Name'] = params.name;
  if (method.startsWith('tasks/')) value['Mcp-Name'] = params.taskId;
  if (params.arguments?.lease) value['Mcp-Param-Lease'] = params.arguments.lease;
  return value;
}

async function* messages(response) {
  if (!response.ok) throw new Error(`MCP HTTP ${response.status}: ${await response.text()}`);
  if (!(response.headers.get('content-type') ?? '').includes('text/event-stream')) {
    yield await response.json();
    return;
  }
  const decoder = new TextDecoder();
  let pending = '';
  for await (const bytes of response.body) {
    pending += decoder.decode(bytes, { stream: true }).replaceAll('\r\n', '\n');
    let end;
    while ((end = pending.indexOf('\n\n')) !== -1) {
      const frame = pending.slice(0, end);
      pending = pending.slice(end + 2);
      const data = frame.split('\n').filter(line => line.startsWith('data:')).map(line => line.slice(5).trimStart()).join('\n');
      if (data) yield JSON.parse(data);
    }
  }
}

async function rpc(method, params = {}) {
  const body = { jsonrpc: '2.0', id: ++requestId, method, params: { ...params, _meta: meta } };
  transcript.push({ direction: 'request', body });
  const response = await fetch(endpoint, { method: 'POST', headers: headers(method, params), body: JSON.stringify(body) });
  for await (const message of messages(response)) {
    transcript.push({ direction: 'response', body: message });
    if (message.id === body.id) {
      assert(!message.error, JSON.stringify(message.error));
      return message.result;
    }
  }
  throw new Error(`No response for ${method}`);
}

async function listen(taskIds) {
  const controller = new AbortController();
  const acknowledged = deferred();
  const terminals = new Map(taskIds.map(id => [id, deferred()]));
  const body = { jsonrpc: '2.0', id: ++requestId, method: 'subscriptions/listen', params: { notifications: { taskIds }, _meta: meta } };
  const subscription = { controller, terminal: id => terminals.get(id).promise };
  subscriptions.add(subscription);
  subscription.finished = (async () => {
    try {
      const response = await fetch(endpoint, { method: 'POST', headers: headers(body.method, body.params), body: JSON.stringify(body), signal: controller.signal });
      for await (const message of messages(response)) {
        transcript.push({ direction: 'subscription', body: message });
        if (message.error) throw new Error(JSON.stringify(message.error));
        if (message.method === 'notifications/subscriptions/acknowledged') {
          assert.deepEqual([...message.params.notifications.taskIds].sort(), [...taskIds].sort());
          acknowledged.resolve();
        }
        if (message.method === 'notifications/tasks' && ['completed', 'cancelled', 'failed'].includes(message.params.status)) {
          terminals.get(message.params.taskId)?.resolve(message.params);
        }
      }
      acknowledged.reject(new Error('Subscription ended without acknowledgement'));
      for (const terminal of terminals.values()) terminal.reject(new Error('Subscription ended before terminal state'));
    } catch (error) {
      if (!controller.signal.aborted) {
        acknowledged.reject(error);
        for (const terminal of terminals.values()) terminal.reject(error);
      }
    }
  })();
  await acknowledged.promise;
  return subscription;
}

async function disconnect(subscription) {
  subscription.controller.abort();
  await subscription.finished;
  subscriptions.delete(subscription);
}

function structured(result) {
  assert(result && !result.isError, JSON.stringify(result));
  return result.structuredContent ?? JSON.parse(result.content.find(item => item.type === 'text').text);
}

async function openRepository(selectedRepository = repository) {
  lease = structured(await rpc('tools/call', { name: 'open_repository', arguments: { repository: selectedRepository } })).lease;
  assert.equal(typeof lease, 'string');
}

function invoke(args) {
  return rpc('tools/call', { name: 'invoke', arguments: { lease, tool: 'manage_execution', arguments: args } });
}

async function run(args) {
  const task = await invoke({ action: 'run', ...args });
  assert.equal(typeof task.taskId, 'string', JSON.stringify(task));
  assert.equal(task.status, 'working');
  knownTasks.add(task.taskId);
  return task.taskId;
}

// A TCP read holds only this fixture command. Socket events provide deterministic
// readiness/release without polling, invented deadlines, or production scheduling.
async function gate() {
  const connected = deferred();
  const sockets = new Set();
  const server = net.createServer(socket => {
    sockets.add(socket);
    socket.on('error', () => {});
    socket.once('close', () => sockets.delete(socket));
    connected.resolve(socket);
  });
  server.listen(0, '127.0.0.1');
  await once(server, 'listening');
  const port = server.address().port;
  const value = {
    connected: connected.promise,
    script: `$c = New-Object Net.Sockets.TcpClient('127.0.0.1', ${port}); $null = $c.GetStream().ReadByte(); $c.Dispose();`,
    release: async () => (await connected.promise).end('x'),
    close: async () => {
      for (const socket of sockets) socket.destroy();
      await new Promise(resolve => server.close(resolve));
      gates.delete(value);
    },
  };
  gates.add(value);
  return value;
}

function resultOf(task) {
  assert.equal(task.status, 'completed', JSON.stringify(task));
  assert(task.result, JSON.stringify(task));
  return task.result;
}

async function observedRun(commandText, args = {}) {
  const taskId = await run({ command: commandText, ...args });
  const subscription = await listen([taskId]);
  const terminal = await subscription.terminal(taskId);
  await disconnect(subscription);
  return { taskId, terminal };
}

try {
  for (const directory of [repository, secondRepository, config]) await fs.mkdir(directory);
  runnerLog = (await import('node:fs')).createWriteStream(path.join(fixture, 'runner.log'));
  await command('git', ['init', '--quiet', repository]);
  await command('git', ['init', '--quiet', secondRepository]);
  await fs.cp(path.join(source, 'skills'), path.join(config, 'skills'), { recursive: true });
  const channel = JSON.parse(await fs.readFile(path.join(path.dirname(catalogPath), 'channel.json'), 'utf8'));
  await jsonFile(path.join(config, 'channel.json'), {
    state_root: slug, slug, display_name: 'Managed execution acceptance',
    component_catalog_public_key: channel.component_catalog_public_key,
    component_catalog_uri: channel.component_catalog_uri,
  });
  const resources = {
    'core.runner': { management: 'system', kind: 'file', path: runnerExe },
    'core.channel': { management: 'system', kind: 'file', path: path.join(config, 'channel.json') },
    'core.component-catalog': { management: 'system', kind: 'file', path: catalogPath },
  };
  for (const skill of ['architecture-governance', 'rust-engineering', 'chrome-devtools']) {
    resources[`skill.${skill}`] = { management: 'system', kind: 'file', path: path.join(config, 'skills', skill, 'SKILL.md') };
  }
  await jsonFile(path.join(config, 'startup.json'), { schema: 1, release, resources });
  await jsonFile(path.join(config, 'runtime.json'), {
    servers: { octofs: { command: octofsExe, args: ['mcp'], lifecycle: 'unmanaged', execution_binding: 'host', tools: ['view', 'text_editor', 'batch_edit', 'extract_lines'] } },
    projects: { fixture: { repository, skills: [] }, second: { repository: secondRepository, skills: [] } }, default_skills: [],
  });
  await startRunner();
  const catalog = await rpc('tools/list');
  assert(catalog.tools.some(tool => tool.name === 'invoke'));
  await openRepository();

  const success = await observedRun("[Console]::Write('success-marker')");
  assert.notEqual(resultOf(success.terminal).isError, true);
  checks.push('successful command and terminal subscription');
  const failure = await observedRun("[Console]::Error.Write('failure-marker'); exit 7");
  const failedResult = resultOf(failure.terminal);
  assert.equal(failedResult.isError, true);
  assert.equal(failedResult.structuredContent.job.exit_code, 7);
  const failedFallback = await invoke({ action: 'stop', job_id: failure.taskId.split(':job:')[1] });
  assert.equal(failedFallback.isError, true, 'outer invoke must retain failed command isError');
  checks.push('nonzero exit and outer isError');

  const timeoutGate = await gate();
  const timedOut = await observedRun(timeoutGate.script, { timeout_secs: 1 });
  assert.equal(resultOf(timedOut.terminal).structuredContent.job.state, 'timed_out');
  assert.equal(resultOf(timedOut.terminal).isError, true);
  await timeoutGate.close();
  checks.push('explicit one-second timeout classification');

  const cancelGate = await gate();
  const cancelId = await run({ command: cancelGate.script });
  await cancelGate.connected;
  const cancellation = await listen([cancelId]);
  await rpc('tasks/cancel', { taskId: cancelId });
  assert.equal((await cancellation.terminal(cancelId)).status, 'cancelled');
  await disconnect(cancellation);
  await cancelGate.close();
  checks.push('task cancellation terminal delivery');

  const firstGate = await gate();
  const secondGate = await gate();
  const firstId = await run({ command: `${firstGate.script} [Console]::Write('concurrent-first')` });
  const secondId = await run({ command: `${secondGate.script} [Console]::Write('concurrent-second')` });
  assert.notEqual(firstId, secondId);
  await Promise.all([firstGate.connected, secondGate.connected]);
  const concurrent = await listen([firstId, secondId]);
  await secondGate.release();
  assert.notEqual(resultOf(await concurrent.terminal(secondId)).isError, true);
  assert.equal((await rpc('tasks/get', { taskId: firstId })).status, 'working');
  await firstGate.release();
  assert.notEqual(resultOf(await concurrent.terminal(firstId)).isError, true);
  await disconnect(concurrent);
  await firstGate.close();
  await secondGate.close();
  checks.push('independent concurrent jobs');

  const primaryLease = lease;
  const workspaceGateA = await gate();
  const workspaceGateB = await gate();
  const sharedKey = `two-workspaces-${randomUUID()}`;
  const workspaceTaskA = await run({ command: workspaceGateA.script, idempotency_key: sharedKey });
  await openRepository(secondRepository);
  const secondLease = lease;
  const workspaceTaskB = await run({ command: workspaceGateB.script, idempotency_key: sharedKey });
  assert.notEqual(workspaceTaskA, workspaceTaskB, 'same key in different workspaces must have distinct task identity');
  await Promise.all([workspaceGateA.connected, workspaceGateB.connected]);
  const isolated = await listen([workspaceTaskA, workspaceTaskB]);
  await rpc('tasks/cancel', { taskId: workspaceTaskA });
  assert.equal((await isolated.terminal(workspaceTaskA)).status, 'cancelled');
  assert.equal((await rpc('tasks/get', { taskId: workspaceTaskB })).status, 'working');
  await workspaceGateB.release();
  assert.notEqual(resultOf(await isolated.terminal(workspaceTaskB)).isError, true);
  await disconnect(isolated);
  await workspaceGateA.close();
  await workspaceGateB.close();
  await rpc('tools/call', { name: 'close_repository', arguments: { lease: secondLease } });
  lease = primaryLease;
  checks.push('same idempotency key across workspaces has distinct task IDs and isolated cancellation');

  const recoveryGate = await gate();
  const marker = path.join(repository, 'exactly-once.txt');
  const idempotencyKey = `acceptance-${randomUUID()}`;
  const recoveryCommand = `Add-Content -LiteralPath '${marker.replaceAll("'", "''")}' -Value 'once'; ${recoveryGate.script} [Console]::Write('restart-marker')`;
  const recoveryId = await run({ command: recoveryCommand, idempotency_key: idempotencyKey });
  await recoveryGate.connected;
  assert.equal((await invoke({ action: 'run', command: recoveryCommand, idempotency_key: idempotencyKey })).taskId, recoveryId);
  const conflict = await invoke({ action: 'run', command: `${recoveryCommand} # different`, idempotency_key: idempotencyKey });
  assert.equal(conflict.isError, true, 'same key and different command must conflict');
  const lost = await listen([recoveryId]);
  await disconnect(lost);
  await stopRunner();
  await startRunner();
  // Deliberately recover before opening any lease in the new Runner process.
  assert.equal((await rpc('tasks/get', { taskId: recoveryId })).status, 'working');
  const recovered = await listen([recoveryId]);
  await recoveryGate.release();
  const recoveredTerminal = await recovered.terminal(recoveryId);
  assert.notEqual(resultOf(recoveredTerminal).isError, true);
  await disconnect(recovered);
  assert.equal((await rpc('tasks/get', { taskId: recoveryId })).status, 'completed');
  await openRepository();
  const replay = await invoke({ action: 'run', command: recoveryCommand, idempotency_key: idempotencyKey });
  assert.notEqual(replay.isError, true);
  assert.equal(replay.structuredContent.job.job_id, recoveryId.split(':job:')[1]);
  assert.equal((await fs.readFile(marker, 'utf8')).trim(), 'once', 'restart/duplicate delivery must not rerun the command');
  await recoveryGate.close();
  checks.push('idempotent redelivery, conflict, disconnect/resubscribe and restart recovery without a lease');

  const ascii = '0123456789abcdef'.repeat(4097);
  const pagination = await observedRun("[Console]::Write(('0123456789abcdef' * 4097))");
  assert.notEqual(resultOf(pagination.terminal).isError, true);
  const jobId = pagination.taskId.split(':job:')[1];
  let offset = 0;
  let output = '';
  let pages = 0;
  while (true) {
    // Deliberately exercise the caller-selected 4096-byte output window.
    const chunk = structured(await invoke({ action: 'output', job_id: jobId, offset, max_bytes: 4096 }));
    assert.equal(chunk.offset, offset);
    output += chunk.output;
    pages++;
    if (chunk.done) break;
    assert(chunk.next_offset > offset, 'nonterminal output must advance continuation');
    offset = chunk.next_offset;
  }
  assert(pages > 1);
  assert.equal(output, ascii);
  checks.push('exact ASCII output pagination with continuation');
  await rpc('tools/call', { name: 'close_repository', arguments: { lease } });
  successful = true;
} catch (error) {
  console.error(`Acceptance failed; fixture retained: ${fixture}\n${error.stack}`);
  process.exitCode = 1;
} finally {
  for (const subscription of subscriptions) await disconnect(subscription);
  // Cancel only task IDs allocated by this fixture; do not act on another instance.
  if (runner && runner.exitCode === null && runner.signalCode === null) {
    for (const taskId of knownTasks) {
      try { await rpc('tasks/cancel', { taskId }); } catch {}
    }
  }
  for (const value of [...gates]) await value.close();
  await stopRunner();
  if (runnerLog) await new Promise(resolve => runnerLog.end(resolve));
  await jsonFile(path.join(fixture, 'protocol-transcript.json'), transcript);
  const summary = {
    passed: successful, checks, fixture, runner_sha256: createHash('sha256').update(await fs.readFile(runnerExe)).digest('hex'),
    task_ids: [...knownTasks],
  };
  await jsonFile(path.join(fixture, 'summary.json'), summary);
  console.log(JSON.stringify(summary, null, 2));
  if (successful && !options.has('--keep-evidence')) {
    const resolved = await fs.realpath(fixture);
    const temporaryRoot = await fs.realpath(os.tmpdir());
    assert.equal(path.dirname(resolved), temporaryRoot);
    assert(path.basename(resolved).startsWith('developer-managed-execution-'));
    await fs.rm(resolved, { recursive: true });
  }
}
