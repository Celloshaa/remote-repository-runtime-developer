#!/usr/bin/env python3
import atexit
import hashlib
import json
import os
import queue
import subprocess
import threading
import time
from collections import deque
from pathlib import Path
from typing import Any

from mcp.server.fastmcp import FastMCP

CODEX = os.environ.get('CODEX_BIN', '/var/lib/developer/.local/bin/codex')
HOME = os.environ.get('CODEX_HOME_PARENT', '/var/lib/developer')
BASE = Path('/var/lib/developer/instance/codex-mcp-adapter')
STDERR_LOG = BASE / 'app-server.stderr.log'

TOKEN_SLOTS = Path(HOME) / '.codex' / 'token-slots'
AUTH_FILE = Path(HOME) / '.codex' / 'auth.json'

def _token_hash(value: str) -> str:
    return hashlib.sha256(value.strip().encode('utf-8')).hexdigest()

def _slot_state() -> dict[str, Any]:
    active_file = TOKEN_SLOTS / 'active'
    active = active_file.read_text().strip() if active_file.exists() else None
    auth_mode = None
    auth_hash = None
    if AUTH_FILE.exists():
        try:
            data = json.loads(AUTH_FILE.read_text())
            auth_mode = data.get('auth_mode')
            tok = data.get('personal_access_token')
            if isinstance(tok, str) and tok.strip():
                auth_hash = _token_hash(tok)
        except Exception:
            pass
    matches = {}
    for slot in ('1','2'):
        f = TOKEN_SLOTS / slot
        if f.exists():
            tok = f.read_text().strip()
            matches[slot] = bool(auth_hash and tok and _token_hash(tok) == auth_hash)
        else:
            matches[slot] = False
    effective = active if active in ('1','2') and matches.get(active) else next((k for k,v in matches.items() if v), None)
    return {
        'active_token_slot': effective,
        'active_marker': active,
        'auth_mode': auth_mode,
        'auth_matches_slot_1': matches['1'],
        'auth_matches_slot_2': matches['2'],
        'slot_1_available': (TOKEN_SLOTS / '1').exists(),
        'slot_2_available': (TOKEN_SLOTS / '2').exists(),
    }

def _use_token(slot: str) -> dict[str, Any]:
    if slot not in ('1','2'):
        raise ValueError('slot must be 1 or 2')
    TOKEN_SLOTS.mkdir(parents=True, exist_ok=True)
    token_file = TOKEN_SLOTS / slot
    if not token_file.is_file():
        raise FileNotFoundError(f'Codex token slot {slot} is unavailable')
    token = token_file.read_text().strip()
    if not token:
        raise RuntimeError(f'Codex token slot {slot} is empty')
    old_auth = AUTH_FILE.read_bytes() if AUTH_FILE.exists() else None
    tmp = AUTH_FILE.with_name('auth.json.codex-mcp.tmp')
    auth = {'auth_mode':'personalAccessToken','OPENAI_API_KEY':None,'personal_access_token':token}
    tmp.write_text(json.dumps(auth,separators=(',',':')), encoding='utf-8')
    os.chmod(tmp, 0o600)
    os.replace(tmp, AUTH_FILE)
    try:
        check = subprocess.run([CODEX, 'login', 'status'], cwd='/', env={**os.environ,'HOME':HOME}, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, timeout=20)
        if check.returncode != 0:
            if old_auth is None:
                AUTH_FILE.unlink(missing_ok=True)
            else:
                AUTH_FILE.write_bytes(old_auth)
                os.chmod(AUTH_FILE, 0o600)
            raise RuntimeError(f'Codex rejected token slot {slot}')
        active_tmp = TOKEN_SLOTS / '.active.tmp'
        active_tmp.write_text(slot+'\n', encoding='utf-8')
        os.chmod(active_tmp, 0o600)
        os.replace(active_tmp, TOKEN_SLOTS / 'active')
        # Keep one warm app-server per credential slot. Switching never restarts an
        # existing Codex process; it only changes the active route. Both bridges share
        # the same CODEX_HOME, config, sessions and repository state.
        selected = bridge(slot)
        state = _slot_state()
        state['switched'] = True
        state['app_server_pid'] = selected.proc.pid if selected.proc else None
        state['warm_app_server_pids'] = {k: (b.proc.pid if b.proc and b.proc.poll() is None else None) for k,b in _bridges.items()}
        return state
    finally:
        try: tmp.unlink()
        except FileNotFoundError: pass
        token = ''

class CodexBridge:
    def __init__(self) -> None:
        self.proc = None
        self.stderr_fp = None
        self.write_lock = threading.Lock()
        self.state_lock = threading.Lock()
        self.next_id = 100
        self.pending: dict[int, queue.Queue] = {}
        self.events = deque(maxlen=2000)
        self.server_requests: dict[str, dict[str, Any]] = {}
        self.reader = None
        self.started_at = None
        self.start()

    def start(self) -> None:
        self.stop()
        BASE.mkdir(parents=True, exist_ok=True)
        self.stderr_fp = open(STDERR_LOG, 'a', buffering=1)
        env = os.environ.copy()
        env['HOME'] = HOME
        self.proc = subprocess.Popen(
            [CODEX, 'app-server', '--listen', 'stdio://'],
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=self.stderr_fp,
            text=True,
            bufsize=1,
            env=env,
        )
        self.started_at = time.time()
        self.reader = threading.Thread(target=self._read_loop, daemon=True)
        self.reader.start()
        init = self.request('initialize', {
            'clientInfo': {
                'name': 'developer-codex-mcp-adapter',
                'title': 'Developer Codex MCP Adapter',
                'version': '1.0.0',
            },
            'capabilities': {
                'experimentalApi': True,
                'requiredHumanApproval': True,
            },
        }, timeout=15)
        self.notify('initialized', {})
        self.events.append({'kind': 'adapter/initialized', 'result': init, 'ts': time.time()})

    def stop(self) -> None:
        p = self.proc
        self.proc = None
        if p is not None:
            try:
                if p.poll() is None:
                    p.terminate()
                    try:
                        p.wait(timeout=2)
                    except subprocess.TimeoutExpired:
                        p.kill()
                        p.wait(timeout=2)
            except Exception:
                pass
        if self.stderr_fp is not None:
            try:
                self.stderr_fp.close()
            except Exception:
                pass
            self.stderr_fp = None

    def _read_loop(self) -> None:
        p = self.proc
        if p is None or p.stdout is None:
            return
        for line in p.stdout:
            line = line.strip()
            if not line:
                continue
            try:
                msg = json.loads(line)
            except Exception:
                self.events.append({'kind': 'adapter/non_json', 'line': line[:4000], 'ts': time.time()})
                continue
            msg_id = msg.get('id')
            if msg_id is not None and ('result' in msg or 'error' in msg):
                with self.state_lock:
                    q = self.pending.get(int(msg_id)) if isinstance(msg_id, int) else self.pending.get(msg_id)
                if q is not None:
                    q.put(msg)
                else:
                    self.events.append({'kind': 'adapter/orphan_response', 'message': msg, 'ts': time.time()})
                continue
            if msg_id is not None and 'method' in msg:
                with self.state_lock:
                    self.server_requests[str(msg_id)] = msg
                self.events.append({'kind': 'server_request', 'message': msg, 'ts': time.time()})
                continue
            self.events.append({'kind': 'notification', 'message': msg, 'ts': time.time()})

    def _send(self, obj: dict[str, Any]) -> None:
        p = self.proc
        if p is None or p.poll() is not None or p.stdin is None:
            raise RuntimeError('Codex app-server is not running')
        data = json.dumps(obj, separators=(',', ':'), ensure_ascii=False) + '\n'
        with self.write_lock:
            p.stdin.write(data)
            p.stdin.flush()

    def request(self, method: str, params: Any = None, timeout: float = 30) -> Any:
        with self.state_lock:
            rid = self.next_id
            self.next_id += 1
            q: queue.Queue = queue.Queue(maxsize=1)
            self.pending[rid] = q
        try:
            obj = {'jsonrpc': '2.0', 'id': rid, 'method': method}
            if params is not None:
                obj['params'] = params
            self._send(obj)
            try:
                msg = q.get(timeout=timeout)
            except queue.Empty:
                raise TimeoutError(f'Codex app-server request timed out: {method}')
            if 'error' in msg:
                raise RuntimeError(json.dumps(msg['error'], ensure_ascii=False))
            return msg.get('result')
        finally:
            with self.state_lock:
                self.pending.pop(rid, None)

    def notify(self, method: str, params: Any = None) -> None:
        obj = {'jsonrpc': '2.0', 'method': method}
        if params is not None:
            obj['params'] = params
        self._send(obj)

    def respond(self, request_id: str, result: Any = None, error: Any = None) -> dict[str, Any]:
        with self.state_lock:
            req = self.server_requests.pop(str(request_id), None)
        if req is None:
            raise KeyError(f'No pending Codex server request with id {request_id}')
        raw_id = req.get('id')
        obj = {'jsonrpc': '2.0', 'id': raw_id}
        if error is not None:
            obj['error'] = error
        else:
            obj['result'] = result
        self._send(obj)
        return {'responded': True, 'request': req}

_bridges: dict[str, CodexBridge] = {}
_bridge_lock = threading.Lock()

def _active_slot() -> str:
    state = _slot_state()
    slot = state.get('active_token_slot') or state.get('active_marker')
    return slot if slot in ('1','2') else '1'

def bridge(slot: str | None = None) -> CodexBridge:
    selected = slot or _active_slot()
    if selected not in ('1','2'):
        raise ValueError('slot must be 1 or 2')
    with _bridge_lock:
        b = _bridges.get(selected)
        if b is None:
            b = CodexBridge()
            _bridges[selected] = b
        elif b.proc is None or b.proc.poll() is not None:
            b.start()
        return b

def shutdown() -> None:
    for b in list(_bridges.values()):
        b.stop()
    _bridges.clear()
atexit.register(shutdown)

mcp = FastMCP(
    'codex-control',
    instructions=(
        'External control plane for the installed Codex CLI via codex app-server. '
        'Codex keeps its own internal model. Use these tools to list/read/start/resume threads, '
        'send prompts/turns, inspect/change configuration, inspect models/account, read events, '
        'and answer app-server approval/server requests. codex_rpc exposes any current or future '
        'app-server JSON-RPC method not covered by a convenience tool.'
    ),
)

@mcp.tool()
def codex_status() -> dict[str, Any]:
    """Return Codex CLI version, app-server process state, account state, and adapter uptime."""
    b = bridge()
    ver = subprocess.run([CODEX, '--version'], text=True, capture_output=True, timeout=5).stdout.strip()
    account = b.request('account/read', {}, timeout=10)
    return {
        'version': ver,
        'pid': b.proc.pid if b.proc else None,
        'running': bool(b.proc and b.proc.poll() is None),
        'uptime_seconds': int(time.time() - b.started_at) if b.started_at else None,
        'account': account,
        'codex_home': str(Path(HOME) / '.codex'),
        **_slot_state(),
    }

@mcp.tool()
def use_token_1() -> dict[str, Any]:
    """Switch Codex to access-token slot 1 without restarting app-server or changing session storage."""
    return _use_token('1')

@mcp.tool()
def use_token_2() -> dict[str, Any]:
    """Switch Codex to access-token slot 2 without restarting app-server or changing session storage."""
    return _use_token('2')

@mcp.tool()
def codex_token_status() -> dict[str, Any]:
    """Return which access-token slot is active and whether auth.json matches each slot. Never returns token values."""
    b=bridge()
    return {**_slot_state(), 'app_server_pid': b.proc.pid if b.proc else None, 'app_server_running': bool(b.proc and b.proc.poll() is None)}

@mcp.tool()
def codex_rpc(method: str, params: dict[str, Any] | None = None, timeout_seconds: int = 30) -> Any:
    """Call any Codex app-server JSON-RPC method. This is the forward-compatible full-control escape hatch."""
    return bridge().request(method, params if params is not None else {}, timeout=max(1, min(timeout_seconds, 300)))

@mcp.tool()
def codex_threads_list(limit: int = 50, cursor: str | None = None, archived: bool = False,
                       search_term: str | None = None, current_account_only: bool = False) -> Any:
    """List Codex sessions/threads with optional pagination, archive and title search filters."""
    params: dict[str, Any] = {'limit': limit, 'archived': archived, 'currentAccountOnly': current_account_only}
    if cursor is not None: params['cursor'] = cursor
    if search_term is not None: params['searchTerm'] = search_term
    return bridge().request('thread/list', params)

@mcp.tool()
def codex_thread_read(thread_id: str, include_turns: bool = False) -> Any:
    """Read one Codex thread/session. Set include_turns for hydrated history when needed."""
    return bridge().request('thread/read', {'threadId': thread_id, 'includeTurns': include_turns})

@mcp.tool()
def codex_thread_start(cwd: str | None = None, model: str | None = None,
                       approval_policy: str | None = None, sandbox: str | None = None,
                       ephemeral: bool = False, developer_instructions: str | None = None) -> Any:
    """Create a new Codex thread/session without sending a prompt yet."""
    params: dict[str, Any] = {'ephemeral': ephemeral}
    if cwd is not None: params['cwd'] = cwd
    if model is not None: params['model'] = model
    if approval_policy is not None: params['approvalPolicy'] = approval_policy
    if sandbox is not None: params['sandbox'] = sandbox
    if developer_instructions is not None: params['developerInstructions'] = developer_instructions
    return bridge().request('thread/start', params)

@mcp.tool()
def codex_thread_resume(thread_id: str, cwd: str | None = None, model: str | None = None,
                        approval_policy: str | None = None, exclude_turns: bool = False) -> Any:
    """Resume/rejoin an existing Codex thread/session."""
    params: dict[str, Any] = {'threadId': thread_id, 'excludeTurns': exclude_turns}
    if cwd is not None: params['cwd'] = cwd
    if model is not None: params['model'] = model
    if approval_policy is not None: params['approvalPolicy'] = approval_policy
    return bridge().request('thread/resume', params)

@mcp.tool()
def codex_prompt(thread_id: str, prompt: str, model: str | None = None,
                 effort: str | None = None, cwd: str | None = None,
                 approval_policy: str | None = None) -> Any:
    """Send a text prompt to a Codex thread by starting a turn. Codex's own internal model executes it."""
    params: dict[str, Any] = {'threadId': thread_id, 'input': [{'type': 'text', 'text': prompt}]}
    if model is not None: params['model'] = model
    if effort is not None: params['effort'] = effort
    if cwd is not None: params['cwd'] = cwd
    if approval_policy is not None: params['approvalPolicy'] = approval_policy
    return bridge().request('turn/start', params, timeout=60)

@mcp.tool()
def codex_turn_interrupt(thread_id: str, turn_id: str) -> Any:
    """Interrupt an active Codex turn."""
    return bridge().request('turn/interrupt', {'threadId': thread_id, 'turnId': turn_id})

@mcp.tool()
def codex_models(limit: int = 100, cursor: str | None = None,
                 include_hidden: bool = False, model_provider: str | None = None) -> Any:
    """List models known to Codex."""
    params: dict[str, Any] = {'limit': limit, 'includeHidden': include_hidden}
    if cursor is not None: params['cursor'] = cursor
    if model_provider is not None: params['modelProvider'] = model_provider
    return bridge().request('model/list', params)

@mcp.tool()
def codex_config_read(cwd: str | None = None, include_layers: bool = True) -> Any:
    """Read Codex effective configuration, optionally resolved for a repository cwd."""
    params: dict[str, Any] = {'includeLayers': include_layers}
    if cwd is not None: params['cwd'] = cwd
    return bridge().request('config/read', params)

@mcp.tool()
def codex_config_write(key_path: str, value: Any, merge_strategy: str = 'upsert',
                       file_path: str | None = None, expected_version: str | None = None) -> Any:
    """Write one Codex config value. merge_strategy is `upsert` or `replace`."""
    params: dict[str, Any] = {'keyPath': key_path, 'value': value, 'mergeStrategy': merge_strategy}
    if file_path is not None: params['filePath'] = file_path
    if expected_version is not None: params['expectedVersion'] = expected_version
    return bridge().request('config/value/write', params)

@mcp.tool()
def codex_config_batch_write(edits: list[dict[str, Any]], reload_user_config: bool = True,
                             file_path: str | None = None, expected_version: str | None = None) -> Any:
    """Write multiple Codex config edits atomically using the app-server config API."""
    params: dict[str, Any] = {'edits': edits, 'reloadUserConfig': reload_user_config}
    if file_path is not None: params['filePath'] = file_path
    if expected_version is not None: params['expectedVersion'] = expected_version
    return bridge().request('config/batchWrite', params)

@mcp.tool()
def codex_account_read(refresh_token: bool = False) -> Any:
    """Read Codex account/login state."""
    return bridge().request('account/read', {'refreshToken': refresh_token})

@mcp.tool()
def codex_login_device_code() -> Any:
    """Start ChatGPT device-code login for this Codex installation; returns the authorization details to complete login."""
    return bridge().request('account/login/start', {'type': 'chatgptDeviceCode'}, timeout=30)

@mcp.tool()
def codex_account_logout() -> Any:
    """Log the installed Codex account out."""
    return bridge().request('account/logout', {})

@mcp.tool()
def codex_events(limit: int = 100, clear: bool = False) -> list[dict[str, Any]]:
    """Read recent Codex app-server notifications/events captured by the adapter."""
    b = bridge()
    limit = max(1, min(limit, 500))
    items = list(b.events)[-limit:]
    if clear:
        b.events.clear()
    return items

@mcp.tool()
def codex_pending_requests() -> list[dict[str, Any]]:
    """List pending app-server requests that require an external response, including approvals."""
    b = bridge()
    with b.state_lock:
        return [{'request_id': k, **v} for k, v in b.server_requests.items()]

@mcp.tool()
def codex_respond_request(request_id: str, result: Any = None, error: dict[str, Any] | None = None) -> Any:
    """Respond to a pending Codex app-server request/approval by request id."""
    return bridge().respond(request_id, result=result, error=error)

@mcp.tool()
def codex_restart_app_server() -> dict[str, Any]:
    """Restart only the adapter-owned Codex app-server child process and reinitialize it."""
    b = bridge()
    b.start()
    return {'restarted': True, 'pid': b.proc.pid if b.proc else None}

if __name__ == '__main__':
    mcp.run(transport='stdio')
