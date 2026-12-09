"""Hosted interoperability check through Developer's native HTTP MCP surface."""

import hashlib
import io
import json
import os
from pathlib import Path
import socket
import subprocess
import sys
import tarfile
import tempfile
import time
import tomllib
import urllib.request
import uuid


def pinned_executable(url, digest, member, destination):
    with urllib.request.urlopen(url) as response:
        payload = response.read()
    assert hashlib.sha256(payload).hexdigest() == digest, f"Unexpected {member} download"
    with tarfile.open(fileobj=io.BytesIO(payload), mode="r:gz") as archive:
        entry = next(item for item in archive.getmembers() if item.isfile()
                     and Path(item.name).name == member)
        with archive.extractfile(entry) as executable:
            destination.write_bytes(executable.read())
    destination.chmod(0o700)


def run():
    token = os.environ.pop("DEVELOPER_INSPECTOR_TOKEN")
    binary = Path(sys.argv[1]).resolve()
    pins = tomllib.loads(Path("release.toml").read_text())
    repo_owner, repo_name = os.environ["GITHUB_REPOSITORY"].split("/")
    with tempfile.TemporaryDirectory(prefix="developer-inspector-") as directory:
        root = Path(directory)
        octofs = root / "octofs"
        github = root / "github-mcp-server"
        octofs_version = pins["upstream"]["octofs_release"]
        octofs_target = pins["linux"]["octofs_target"]
        github_version = pins["upstream"]["github_mcp_server_release"]
        pinned_executable(
            f"https://github.com/Muvon/octofs/releases/download/{octofs_version}/octofs-{octofs_version}-{octofs_target}.tar.gz",
            pins["linux"]["octofs_sha256"], "octofs", octofs)
        pinned_executable(
            f"https://github.com/github/github-mcp-server/releases/download/v{github_version}/github-mcp-server_Linux_x86_64.tar.gz",
            pins["linux"]["github_mcp_server_sha256"], "github-mcp-server", github)
        with socket.socket() as sock:
            sock.bind(("127.0.0.1", 0))
            listen = f"127.0.0.1:{sock.getsockname()[1]}"
        base = f"http://{listen}"
        state = root / "state"
        subprocess.run([binary, "init", "--config-dir", state, "--slug", "fixture", "--listen", listen,
                        "--public-origin", "https://developer.example.test"], check=True)
        credentials = state / "credentials"
        credentials.mkdir(mode=0o700)
        secret = credentials / "github.owner"
        secret.touch(mode=0o600)
        secret.write_text(token)
        (state / "vault.json").write_text(json.dumps([{
            "id": "github.owner", "provider": "github", "label": "Hosted test GitHub",
            "source_path": str(secret),
        }]))
        runtime_file = state / "runtime.json"
        config = json.loads(runtime_file.read_text())
        config["task_policy"]["child_call_timeout_secs"] = 2
        config["servers"] = {
            "octofs": {"command": str(octofs), "args": ["mcp"], "lifecycle": "owner",
                       "execution_binding": "host", "tools": ["view", "text_editor", "batch_edit", "extract_lines"]},
            "github": {"command": str(github), "args": ["stdio", "--toolsets=repos"], "lifecycle": "owner",
                       "execution_binding": "host", "env_credentials": {"GITHUB_PERSONAL_ACCESS_TOKEN": "github.owner"}},
        }
        hanging = root / "hanging-provider.py"
        hanging.write_text("import sys, time\nfor request in sys.stdin: time.sleep(60)\n")
        config["servers"]["hang"] = {"command": sys.executable, "args": [str(hanging)],
                                     "lifecycle": "owner", "execution_binding": "host"}
        runtime_file.write_text(json.dumps(config))

        def inspect(method, tool=None, arguments=None, expect_error=False):
            args = ["npx", "--yes", "@modelcontextprotocol/inspector@2.17.0", "--cli", base + "/r/fixture",
                    "--transport", "http", "--protocol-era", "modern", "--method", method]
            if tool:
                args.extend(["--tool-name", tool, "--tool-args-json", json.dumps(arguments)])
            out = subprocess.run(args, text=True, capture_output=True, timeout=90)
            if token in out.stdout or token in out.stderr:
                raise RuntimeError("Credential leaked in the Inspector response")
            try:
                result = json.loads(out.stdout)
            except ValueError as exc:
                diagnostic = out.stderr.strip()[-1000:]
                raise RuntimeError(
                    f"Inspector {method}/{tool} returned no JSON (exit {out.returncode}): {diagnostic}"
                ) from exc
            if expect_error:
                assert result.get("isError"), f"Expected tool failure from {tool}"
            else:
                assert out.returncode == 0 and not result.get("isError"), f"Inspector {method}/{tool} failed"
            return result

        with (root / "runner.log").open("w+") as log:
            server = subprocess.Popen([binary, "serve", "--config-dir", state], stdout=log, stderr=log)
            try:
                until = time.monotonic() + 10
                while True:
                    try:
                        # MCP initialize below proves application readiness. Do
                        # not hash the debug executable through /version here.
                        with socket.create_connection(("127.0.0.1", int(listen.rsplit(":", 1)[1])), timeout=1):
                            pass
                        break
                    except OSError:
                        if time.monotonic() >= until or server.poll() is not None:
                            log.flush()
                            log.seek(0)
                            diagnostic = log.read().replace(token, "[REDACTED]")[-2000:]
                            raise RuntimeError(
                                f"Hosted Inspector Runner did not start (exit={server.poll()}): {diagnostic}"
                            )
                        time.sleep(0.1)
                initialized = inspect("initialize")
                assert initialized["protocolVersion"] and initialized["serverInfo"]
                names = {tool["name"] for tool in inspect("tools/list")["tools"]}
                assert {"open_ephemeral_workspace", "invoke", "finalize_turn"} <= names
                assert "get_preview" not in names and not any(name.startswith("github__") for name in names)
                session = inspect("tools/call", "open_ephemeral_workspace", {
                    "user_prompt": "Verify Developer's native GitHub MCP interoperability.",
                    "interaction_id": str(uuid.uuid4()),
                })["structuredContent"]
                lease = {key: session[key] for key in ("lease", "turn_id", "work_session")}

                def invoke(tool, arguments, previous=None, expect_error=False):
                    request = {**lease, "tool": tool, "arguments": arguments,
                               "handoff_delta": {}, "next_action": "Verify native MCP result"}
                    if previous is not None:
                        request["review_of"] = previous["_meta"]["developer/postToolReview"]["correlation"]["linked_event_id"]
                        request["review"] = {"finding": "", "decision": "", "milestone": "",
                                             "verification": "Checked protocol result.", "blocker": "", "continuation": "",
                                             "handoff_update": "unchanged", "turn_finalization": "continue",
                                             "runner_memory": "none"}
                    return inspect("tools/call", "invoke", request, expect_error)

                preview = invoke("discover_tools", {"name": "get_preview"})
                assert preview["structuredContent"]["descriptor"]["name"] == "get_preview"
                schema = invoke("discover_tools", {"name": "github__get_file_contents"}, preview)
                assert schema["structuredContent"]["descriptor"]["inputSchema"]["type"] == "object"
                github_result = invoke("github__get_file_contents",
                                       {"owner": repo_owner, "repo": repo_name, "path": "release.toml"}, schema)
                assert github_result.get("content")
                # A child still booting through initialize must fail locally. Use a second
                # permitted provider name in this isolated fixture to preserve the real GitHub child.
                error_result = invoke("discover_tools", {"provider": "hang"}, github_result, expect_error=True)
                assert error_result["structuredContent"]["details"]["phase"] == "initialize"
                assert error_result["structuredContent"]["details"]["state"] == "startup_timeout"
                after = invoke("discover_tools", {"name": "octofs__view"}, error_result)
                assert after["structuredContent"]["descriptor"]["name"] == "octofs__view"
                print("Inspector verified MCP initialize, catalog, lazy schemas, Vault GitHub and startup isolation")
            finally:
                server.terminate()
                server.wait(timeout=10)
                log.seek(0)
                if token in log.read():
                    raise RuntimeError("Credential leaked in the Runner log")


if __name__ == "__main__":
    run()
