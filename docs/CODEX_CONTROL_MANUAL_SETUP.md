# Canonical Codex Control Setup for Developer

This document is the authoritative manual procedure for reproducing the verified Codex setup used by Developer on Linux.

It intentionally does **not** make Codex part of the Developer release binary/package. After a fresh Developer install or a machine rebuild, apply this runbook.

## 1. Desired end state

The finished machine must satisfy all of these invariants:

- Codex CLI is installed for the Developer service user.
- One shared Codex home exists at `/var/lib/developer/.codex`.
- Global settings live only in:
  - `/var/lib/developer/.codex/config.toml`
  - `/var/lib/developer/.codex/AGENTS.md`
- Native Codex Goals are disabled globally.
- Both PAT slots use the same Codex home, configuration, repositories, history and session files.
- Token slot 1 maps to:
  - email: `arshamdadvand@gmail.com`
  - workspace: `TheWale`
- Token slot 2 maps to:
  - email: `croton.sha@gmail.com`
  - workspace: `Vitreum`
- Token switching must **not** restart an already-running Codex app-server.
- The adapter keeps one warm app-server per token slot and routes control calls to the active slot.
- When switching slots, an existing thread is resumed by the same thread ID in the newly active warm app-server; no duplicate thread is created.
- Developer and Codex use the same repository-local Shrimp planner:
  - `<repo>/.developer/planner`
- Codex reuses Developer-managed GitNexus, Shrimp, LSP, Octofs, Terminal, GitHub MCP and Chrome DevTools. Do not install duplicate copies.
- Browser automation should prefer the persistent Developer Browser.
- The `codex-control` Skill is Runner-global, not project-local.
- The Developer GitHub repository containing this bundle must remain private because the two PAT backups are intentionally committed in plaintext at the owner's request.

## 2. Security / repository visibility

Repository:

`Celloshaa/remote-repository-runtime-developer`

The repository was verified private before the PAT backup was committed.

The PAT backup files are:

- `ops/codex/private/token-slots/1`
- `ops/codex/private/token-slots/2`

Do not print, paste, log, or expose these files in model-visible output.

If this repository is ever made public, transferred to an untrusted owner, or its history is disclosed, immediately revoke/rotate both Codex PATs.

Current expected fingerprints, for integrity checks only:

- slot 1 SHA-256: `765acb631fd881ea28c2f396109d9eed57872514bff3ad8ad337fb0b3fd85ce5`
- slot 2 SHA-256: `44c917a11805b1a9550ae7d9f5f8585f6d07b8be7479ea783e927e4615067d2a`

## 3. Files in this bundle

- `ops/codex/config.toml`
  - canonical global Codex config.
- `ops/codex/AGENTS.md`
  - canonical global Codex operating policy.
- `ops/codex/adapter/server.py`
  - verified MCP adapter implementing Codex app-server control and dual warm PAT routing.
- `ops/codex/requirements.txt`
  - Python dependency for the adapter.
- `ops/codex/runtime-server.json`
  - merge fragment for Developer runtime config.
- `ops/codex/github-mcp-wrapper.sh`
  - reuses Developer's existing GitHub owner credential.
- `ops/codex/shrimp-repo-wrapper.sh`
  - forces Shrimp DATA_DIR to the absolute current repository planner.
- `ops/codex/private/token-slots/1`
- `ops/codex/private/token-slots/2`
  - PAT backups.
- `skills/codex-control/SKILL.md`
- `skills/codex-control/agents/openai.yaml`
  - Runner-global Skill instructions.

## 4. Known-good Codex baseline

Verified version:

`codex-cli 0.172.0`

Verified standalone binary SHA-256 on the reference machine:

`ad83b94c093f0cdd8176a6bc8005a461bdf23a759863e157d40f562b8a9d664d`

The adapter is built against the `codex app-server` JSON-RPC surface exposed by this version.

A newer Codex version may be used only after the acceptance checks in this document still pass. Do not assume a newer app-server protocol is fully compatible.

## 5. Install Codex CLI

Run as the Developer service user or with HOME explicitly set:

```sh
export HOME=/var/lib/developer
curl -fsSL https://chatgpt.com/codex/install.sh | sh
/var/lib/developer/.local/bin/codex --version
/var/lib/developer/.local/bin/codex app-server --help >/dev/null
```

If the installed version is not the known-good version, complete the full acceptance section before considering the setup valid.

Do not run device-code login. Normal authentication is the two PAT-slot workflow.

## 6. Install the adapter runtime

Set:

```sh
REPO=/var/lib/developer/repositories/remote-repository-runtime-developer
BASE=/var/lib/developer/instance/codex-mcp-adapter
HOME=/var/lib/developer
```

Ensure Python venv support exists. On Debian, install `python3.11-venv` only if venv/ensurepip is missing.

Create the isolated adapter environment:

```sh
mkdir -p "$BASE"
python3 -m venv "$BASE/venv"
"$BASE/venv/bin/python" -m pip install --disable-pip-version-check --no-input   -r "$REPO/ops/codex/requirements.txt"
```

Copy the canonical payload:

```sh
install -m 700 "$REPO/ops/codex/adapter/server.py" "$BASE/server.py"
install -m 700 "$REPO/ops/codex/github-mcp-wrapper.sh" "$BASE/github-mcp-wrapper.sh"
install -m 700 "$REPO/ops/codex/shrimp-repo-wrapper.sh" "$BASE/shrimp-repo-wrapper.sh"
```

Do not manually launch Chrome and do not create a second browser profile.

## 7. Restore global Codex configuration

```sh
CODEX_HOME=/var/lib/developer/.codex
mkdir -p "$CODEX_HOME"
install -m 600 "$REPO/ops/codex/config.toml" "$CODEX_HOME/config.toml"
install -m 600 "$REPO/ops/codex/AGENTS.md" "$CODEX_HOME/AGENTS.md"
```

The config uses stable `/opt/developer/current/...` paths so it follows the active Developer release instead of one release SHA.

There must be no repo-specific `[projects."..."]` block in the canonical global template.

## 8. Restore PAT slots

Create the slot directory:

```sh
CODEX_HOME=/var/lib/developer/.codex
mkdir -p "$CODEX_HOME/token-slots"
install -m 600 "$REPO/ops/codex/private/token-slots/1" "$CODEX_HOME/token-slots/1"
install -m 600 "$REPO/ops/codex/private/token-slots/2" "$CODEX_HOME/token-slots/2"
printf '1\n' > "$CODEX_HOME/token-slots/active"
chmod 600 "$CODEX_HOME/token-slots/active"
```

Verify fingerprints without printing values:

```sh
sha256sum "$CODEX_HOME/token-slots/1" "$CODEX_HOME/token-slots/2"
```

The hashes must match section 2.

Initialize `auth.json` from the active slot without printing the token:

```sh
python3 - <<'PY'
import json, os
from pathlib import Path

home = Path('/var/lib/developer/.codex')
slot = (home / 'token-slots' / 'active').read_text().strip()
if slot not in {'1', '2'}:
    raise SystemExit('invalid active Codex token slot')

token = (home / 'token-slots' / slot).read_text().strip()
if not token:
    raise SystemExit('active Codex token is empty')

tmp = home / 'auth.json.setup.tmp'
dst = home / 'auth.json'
tmp.write_text(json.dumps({
    'auth_mode': 'personalAccessToken',
    'OPENAI_API_KEY': None,
    'personal_access_token': token,
}, separators=(',', ':')))
os.chmod(tmp, 0o600)
os.replace(tmp, dst)
PY
```

Validate:

```sh
HOME=/var/lib/developer /var/lib/developer/.local/bin/codex login status
```

Expected authentication mode: personal access token.

## 9. Merge Developer runtime config

Do **not** replace `/var/lib/developer/instance/runtime.json`.

Merge only the `servers` entries from:

`ops/codex/runtime-server.json`

The fragment defines:

- `codex`
  - owner lifecycle
  - host execution binding
  - adapter venv Python + server.py
- `shrimp`
  - owner lifecycle
  - repository execution binding
  - repo-aware Shrimp wrapper

Example safe merge:

```sh
python3 - <<'PY'
import json, os, tempfile
from pathlib import Path

runtime = Path('/var/lib/developer/instance/runtime.json')
fragment = Path('/var/lib/developer/repositories/remote-repository-runtime-developer/ops/codex/runtime-server.json')

data = json.loads(runtime.read_text())
patch = json.loads(fragment.read_text())
data.setdefault('servers', {}).update(patch['servers'])

fd, tmp = tempfile.mkstemp(prefix='.runtime-codex-', suffix='.json', dir=str(runtime.parent))
os.close(fd)
Path(tmp).write_text(json.dumps(data, indent=2, sort_keys=True) + '\n')
os.chmod(tmp, 0o600)
os.replace(tmp, runtime)
PY
```

Normally do not restart the production Developer Runner. Open a fresh Developer repository lease/turn so the immutable capability catalog is rebuilt. If the provider still does not appear, diagnose supported runtime reload behavior before restarting production.

## 10. Why Shrimp is overridden

The release default historically used:

`DATA_DIR=.developer/planner`

The Shrimp package can resolve this relative path against its own package/runtime directory, causing the planner to land under `/opt/developer/releases/...` and fail with permission errors.

The canonical wrapper sets:

`DATA_DIR="$PWD/.developer/planner"`

Developer repository-bound MCP processes use the repository root as their current directory. Therefore the resolved planner becomes:

`<repo>/.developer/planner`

Codex uses the same wrapper. This is the single authoritative durable plan for both systems.

## 11. Install or update the Runner-global Skill

The Skill is global to the Runner and applies to new leases.

Source path:

`<repo>/skills/codex-control`

Install with Developer's `manage_skills` tool using exactly:

```json
{
  "action": "install",
  "name": "codex-control",
  "source_path": "/var/lib/developer/repositories/remote-repository-runtime-developer/skills/codex-control",
  "source_url": "https://github.com/Celloshaa/remote-repository-runtime-developer",
  "version": "1.1.0"
}
```

If it already exists, use the same fields with:

`"action": "update"`

Then open a fresh lease and verify `discover_tools(name="codex-control")` finds it.

Do not create project-local copies of this Skill.

## 12. Shared MCP inventory expected inside Codex

The canonical global config reuses Developer-managed binaries for:

- GitNexus
- Shrimp
- LSP
- Octofs
- Terminal
- GitHub MCP
- Chrome DevTools

Do not add the Developer `codex` MCP provider back into Codex itself; that would create a recursion loop.

Do not install Windows-only `node_repl` on Linux just to mirror the Windows desktop environment. There is no existing Developer-managed Linux copy, so installing another runtime would violate the no-duplication rule.

## 13. Browser behavior

Chrome DevTools is configured with:

- `--autoConnect`
- `--no-usage-statistics`

Intent:

- prefer an already-running local Developer Browser,
- do not intentionally create a second persistent Chrome profile,
- keep Google/browser login state in the Developer-owned persistent browser.

When Developer orchestrates browser work, Developer Browser remains the primary browser control surface.

## 14. Token switching semantics

The adapter has two warm bridges:

- slot 1 -> warm app-server for token 1
- slot 2 -> warm app-server for token 2

Both use the same `HOME=/var/lib/developer` and therefore the same:

- `~/.codex/config.toml`
- `~/.codex/AGENTS.md`
- session/history files
- repo files
- Shrimp plan
- MCP configuration

`use_token_1` / `use_token_2`:

1. atomically update `auth.json`,
2. validate with `codex login status`,
3. update the active marker,
4. route to the correct warm bridge,
5. do not stop/restart the other warm app-server.

Important: app-server identity/auth state is process-cached. A single long-lived app-server with only an `auth.json` swap is not sufficient. The dual warm bridge design is intentional.

When continuing an existing thread after switching tokens:

1. keep the exact thread ID,
2. switch token,
3. verify `codex_token_status`,
4. verify `codex_account_read`,
5. call `codex_thread_resume` with the SAME thread ID/cwd in the newly active bridge,
6. call `codex_prompt` on that thread.

Do not create a replacement thread.

## 15. Control operations models must understand

The `codex-control` Skill is the authority for detailed behavior.

Minimum expected control:

- What is Codex doing?
  - `codex_thread_read(..., include_turns=true)`
  - `codex_events`
- What did Codex write?
  - `codex_thread_read(..., include_turns=true)`
- Stop active work:
  - identify active turn ID
  - `codex_turn_interrupt`
  - verify stopped
- Prompt/continue:
  - `codex_thread_resume` when necessary
  - `codex_prompt`
- Session management:
  - `codex_threads_list`
  - `codex_thread_read`
  - `codex_thread_start`
  - `codex_thread_resume`
- Settings/models:
  - `codex_config_read`
  - `codex_config_write`
  - `codex_config_batch_write`
  - `codex_models`
- Approvals:
  - `codex_pending_requests`
  - `codex_respond_request`
- Forward-compatible fallback:
  - `codex_rpc`

`codex_restart_app_server` is recovery-only. It is not a token-switch mechanism and not the normal way to stop a turn.

## 16. Acceptance test after every fresh setup

Use a fresh Developer lease.

### A. Provider and Skill

- `discover_tools(provider="codex")` shows the Codex provider and control tools.
- `discover_tools(name="codex-control")` finds the Skill.

### B. Global policy

Run:

```sh
HOME=/var/lib/developer /var/lib/developer/.local/bin/codex features list
HOME=/var/lib/developer /var/lib/developer/.local/bin/codex mcp list
```

Required:

- `goals` is false.
- shared MCPs are enabled.
- no duplicate GitNexus/LSP/Browser installation was created.

### C. Token 1

- call `use_token_1`
- call `codex_account_read`
- expected email: `arshamdadvand@gmail.com`

### D. Shared thread

Create one minimal thread in a test repository and use a low-effort prompt:

`Reply only: repo=<git repo name>; cwd=<current cwd>.`

Record the thread ID.

### E. Token 2

- call `use_token_2`
- expected email: `croton.sha@gmail.com`
- read the SAME thread ID
- resume the SAME thread ID
- send the same minimal prompt
- repo/cwd must be identical

### F. No-restart proof

After both slots have been used, `use_token_1` / `use_token_2` status should show two warm app-server PIDs. Switching must not kill the other warm PID.

### G. Settings equality

Call `codex_config_read` under both slots for the same cwd. Global settings and MCP configuration must be identical.

### H. Shared Shrimp

From one repository, invoke Shrimp through Developer and Codex. Both must use:

`<repo>/.developer/planner`

There must be no planner created under `/opt/developer/releases/.../.developer`.

## 17. Known verified acceptance result

Reference verification performed on the Developer repository:

- one shared thread ID was visible under both PAT accounts,
- token 1 prompt and token 2 prompt returned the same repository name and cwd,
- both turns remained in one shared thread history,
- two warm app-server processes coexisted,
- switching back to token 1 did not stop token 2's warm process,
- final default active slot was token 1.

## 18. Repair rules

If account identity after a token switch appears stale:

- verify the adapter is the dual warm bridge version from this repository,
- do not fall back to one app-server + auth.json swap.

If a thread can be read after switching but `turn/start` says the thread is not loaded:

- call `codex_thread_resume` with the same thread ID/cwd,
- then prompt it,
- do not create a new thread.

If Shrimp writes under the release directory:

- ensure both Developer and Codex are using `shrimp-repo-wrapper.sh`,
- ensure Developer's Shrimp runtime entry is owner-owned and repository-bound.

If GitHub MCP has zero tools:

- ensure `github-mcp-wrapper.sh` reads the existing Developer credential using `cat`,
- do not use shell `read` under `set -e` because a credential file without a trailing newline can make it exit non-zero.

If Chrome DevTools attempts to launch a separate persistent profile:

- restore the canonical `--autoConnect` configuration,
- use Developer Browser as the primary persistent browser.

## 19. What must never be changed casually

- Do not split Codex homes by token.
- Do not create separate global configs by token.
- Do not create separate session stores by token.
- Do not restart Codex merely to switch PATs.
- Do not maintain native Goals alongside the shared Shrimp plan.
- Do not duplicate Developer-managed GitNexus/LSP/Octofs/Terminal/GitHub/Browser runtimes.
- Do not expose PAT contents in logs or chat.
- Do not make this repository public while these PAT backups are valid.

## 20. Completion state

A machine is considered correctly restored only when:

- both expected accounts are reachable,
- both slots share one config and session store,
- the same thread can continue across token switches,
- control tools can inspect, prompt and interrupt Codex,
- Skill is discoverable in a fresh lease,
- global Goals are off,
- shared MCPs are available,
- Developer and Codex Shrimp plan state resolves to the same repo-local planner,
- Developer production access remains uninterrupted.
