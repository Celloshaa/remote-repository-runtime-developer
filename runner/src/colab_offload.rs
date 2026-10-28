//! Deterministic heavy-compute offload to one disposable Google Colab CPU session.
//! This module owns provider CLI/session/materialization only. Per-Runner policy and routing stay outside it; routing stays in `core::execute`.

use std::env;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Stdio;

use anyhow::{Context, Result, bail};
use rmcp::model::CallToolResult;
use serde_json::Value;
use sha2::{Digest, Sha256};
use tokio::io::AsyncWriteExt;
use tokio::process::Command;
use tokio_util::sync::CancellationToken;

use crate::contract::{
    GITNEXUS_ACCEPTANCE_RELEASE, JsonObject, MCP_REVISION, NODE_BUILD_VERSION, RELEASE_VERSION,
    RUST_BUILD_VERSION,
};

const SESSION_NAME: &str = "repository-runtime-developer";
const CLI_RELATIVE: &str = ".runtime/developer-colab-cli/bin/colab";
const AUTH_HOME_RELATIVE: &str = "remote-compute-mcp/.runtime/colab-secret";
const REMOTE_ROOT: &str = "/content/repository-runtime-offload";
const RESULT_PREFIX: &str = "REPOSITORY_RUNTIME_RESULT=";
const GITNEXUS_RESULT_PREFIX: &str = "REPOSITORY_RUNTIME_GITNEXUS_RESULT=";
const GITNEXUS_TOOLING_READY: &str = "GITNEXUS_TOOLING_READY=1";
const GITNEXUS_INDEX_READY: &str = "GITNEXUS_INDEX_READY=1";
const RUST_TOOLING_READY: &str = "RUST_TOOLING_READY=1";

struct Provider {
    cli: PathBuf,
    auth_home: PathBuf,
}

struct Workspace {
    id: String,
    base_commit: String,
    pack: PathBuf,
    delta: PathBuf,
    temporary_dir: PathBuf,
}

impl Drop for Workspace {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.temporary_dir);
    }
}

pub async fn execute(
    repository: PathBuf,
    tool: &str,
    arguments: &JsonObject,
    cancellation: &CancellationToken,
) -> Result<CallToolResult> {
    let gitnexus_name = tool.strip_prefix("gitnexus__");
    let command = if gitnexus_name.is_some() {
        None
    } else {
        let leaf = tool.rsplit("__").next().unwrap_or(tool);
        if !matches!(leaf, "shell" | "bash" | "exec" | "run") {
            bail!("unsupported Colab offload tool {tool:?}");
        }
        Some(
            arguments
                .get("command")
                .and_then(Value::as_str)
                .context("offloaded shell command is missing")?,
        )
    };
    if let Some(command) = command
        && requires_clean_release_source(command)
    {
        require_clean_source(&repository).await?;
    }

    let timeout_secs = arguments.get("timeout_secs").and_then(Value::as_u64);
    let provider = Provider::discover()?;
    let workspace = Workspace::prepare(&repository).await?;
    provider.ensure_session(cancellation).await?;
    provider
        .execute_materialized(
            &workspace,
            gitnexus_name,
            command,
            arguments,
            timeout_secs,
            cancellation,
        )
        .await
}

impl Provider {
    fn discover() -> Result<Self> {
        let home = PathBuf::from(env::var("HOME").context("HOME is unavailable")?);
        let cli = home.join(CLI_RELATIVE);
        if !cli.is_file() {
            bail!("pinned Colab CLI is unavailable at {}", cli.display());
        }
        let auth_home = home.join(AUTH_HOME_RELATIVE);
        let token = auth_home.join(".config/colab-cli/token.json");
        if !token.is_file() {
            bail!("Colab auth token is unavailable at {}", token.display());
        }
        Ok(Self { cli, auth_home })
    }

    async fn ensure_session(&self, cancellation: &CancellationToken) -> Result<()> {
        let status = self
            .run_cli(["status", "-s", SESSION_NAME], cancellation)
            .await?;
        if !session_status_is_missing(&status) {
            if status.status.success() {
                return Ok(());
            }
            bail!(
                "Colab session status failed: {}",
                provider_output(&status.stderr, &status.stdout)
            );
        }

        let created = self
            .run_cli(["new", "-s", SESSION_NAME], cancellation)
            .await?;
        if !created.status.success() {
            bail!(
                "Colab CPU session creation failed: {}",
                provider_output(&created.stderr, &created.stdout)
            );
        }
        let ready = self
            .run_cli(["status", "-s", SESSION_NAME], cancellation)
            .await?;
        if !ready.status.success() || session_status_is_missing(&ready) {
            bail!(
                "Colab CPU session did not become ready: {}",
                provider_output(&ready.stderr, &ready.stdout)
            );
        }
        Ok(())
    }

    async fn execute_materialized(
        &self,
        workspace: &Workspace,
        gitnexus_name: Option<&str>,
        command: Option<&str>,
        arguments: &JsonObject,
        timeout_secs: Option<u64>,
        cancellation: &CancellationToken,
    ) -> Result<CallToolResult> {
        self.materialize_workspace(workspace, cancellation).await?;
        if let Some(name) = gitnexus_name {
            self.ensure_gitnexus_tooling(cancellation).await?;
            self.ensure_gitnexus_index(workspace, cancellation).await?;
            return self
                .execute_gitnexus(workspace, name, arguments, cancellation)
                .await;
        }
        let command = command.context("offloaded shell command is missing")?;
        if requires_rust_tooling(command) {
            self.ensure_rust_tooling(cancellation).await?;
        }
        self.execute_shell(&workspace.id, command, timeout_secs, cancellation)
            .await
    }

    async fn ensure_rust_tooling(&self, cancellation: &CancellationToken) -> Result<()> {
        let script = r#"import hashlib, os, pathlib, shutil, subprocess, urllib.request
root = pathlib.Path(__REMOTE_ROOT__)
tooling = root / "tooling"
tooling.mkdir(parents=True, exist_ok=True)
rust_version = __RUST_VERSION__
cargo_home = tooling / "cargo"
rustup_home = tooling / "rustup"
marker = tooling / "rust-ready"
expected = rust_version + "\n"
rustc = cargo_home / "bin/rustc"
cargo = cargo_home / "bin/cargo"
env = os.environ.copy()
env["CARGO_HOME"] = str(cargo_home)
env["RUSTUP_HOME"] = str(rustup_home)
env["PATH"] = str(cargo_home / "bin") + os.pathsep + env.get("PATH", "")
ready = marker.is_file() and marker.read_text() == expected and rustc.is_file() and cargo.is_file()
if ready:
    try:
        ready = rust_version in subprocess.check_output([str(rustc), "--version"], env=env, text=True).strip()
        ready = ready and subprocess.check_output([str(cargo), "--version"], env=env, text=True).strip().startswith("cargo ")
    except Exception:
        ready = False
if not ready:
    shutil.rmtree(cargo_home, ignore_errors=True)
    shutil.rmtree(rustup_home, ignore_errors=True)
    host = "x86_64-unknown-linux-gnu"
    base = "https://static.rust-lang.org/rustup/dist/" + host
    binary_url = base + "/rustup-init"
    checksum_url = binary_url + ".sha256"
    expected_sha = urllib.request.urlopen(checksum_url).read().decode().split()[0]
    rustup_init = tooling / "rustup-init"
    digest = hashlib.sha256()
    with urllib.request.urlopen(binary_url) as response, rustup_init.open("wb") as output:
        while True:
            chunk = response.read(1024 * 1024)
            if not chunk:
                break
            output.write(chunk)
            digest.update(chunk)
    if digest.hexdigest() != expected_sha:
        raise RuntimeError("rustup-init SHA-256 mismatch")
    rustup_init.chmod(0o755)
    subprocess.run(
        [
            str(rustup_init),
            "-y",
            "--profile",
            "minimal",
            "--default-toolchain",
            rust_version,
            "--no-modify-path",
        ],
        env=env,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.STDOUT,
        check=True,
    )
    rustup_init.unlink(missing_ok=True)
    if rust_version not in subprocess.check_output([str(rustc), "--version"], env=env, text=True).strip():
        raise RuntimeError("Rust version mismatch after bootstrap")
    if not subprocess.check_output([str(cargo), "--version"], env=env, text=True).strip().startswith("cargo "):
        raise RuntimeError("Cargo unavailable after Rust bootstrap")
    marker.write_text(expected)
print(__READY_MARKER__)
"#
        .replace("__REMOTE_ROOT__", &serde_json::to_string(REMOTE_ROOT)?)
        .replace(
            "__RUST_VERSION__",
            &serde_json::to_string(RUST_BUILD_VERSION)?,
        )
        .replace(
            "__READY_MARKER__",
            &serde_json::to_string(RUST_TOOLING_READY)?,
        );
        let output = self.exec_python(&script, cancellation).await?;
        if !output.lines().any(|line| line.trim() == RUST_TOOLING_READY) {
            bail!("Colab Rust tooling bootstrap did not confirm readiness");
        }
        Ok(())
    }

    async fn ensure_gitnexus_tooling(&self, cancellation: &CancellationToken) -> Result<()> {
        let mut script = r#"import hashlib, os, pathlib, shutil, subprocess, tarfile, urllib.request
root = pathlib.Path(__REMOTE_ROOT__)
tooling = root / "tooling"
tooling.mkdir(parents=True, exist_ok=True)
node_version = __NODE_VERSION__
gitnexus_version = __GITNEXUS_VERSION__
node_root = tooling / "node"
gitnexus_root = tooling / "gitnexus"
gitnexus_home = root / "gitnexus-home"
gitnexus_home.mkdir(parents=True, exist_ok=True)
marker = tooling / "gitnexus-ready"
expected = node_version + "\n" + gitnexus_version + "\n"
gitnexus = gitnexus_root / "node_modules/.bin/gitnexus"
env = os.environ.copy()
env["HOME"] = str(gitnexus_home)
env["PATH"] = str(node_root / "bin") + os.pathsep + env.get("PATH", "")
ready = marker.is_file() and marker.read_text() == expected and gitnexus.is_file()
if ready:
    try:
        ready = subprocess.check_output([str(node_root / "bin/node"), "--version"], env=env, text=True).strip() == "v" + node_version
        ready = ready and subprocess.check_output([str(gitnexus), "--version"], env=env, text=True).strip() == gitnexus_version
    except Exception:
        ready = False
if not ready:
    shutil.rmtree(node_root, ignore_errors=True)
    shutil.rmtree(gitnexus_root, ignore_errors=True)
    node_name = "node-v" + node_version + "-linux-x64.tar.gz"
    node_base = "https://nodejs.org/dist/v" + node_version
    shasums = urllib.request.urlopen(node_base + "/SHASUMS256.txt").read().decode()
    expected_sha = next((line.split()[0] for line in shasums.splitlines() if line.split()[-1] == node_name), None)
    if expected_sha is None:
        raise RuntimeError("pinned Node archive is absent from official checksums")
    archive = root / "node.tar.gz"
    digest = hashlib.sha256()
    with urllib.request.urlopen(node_base + "/" + node_name) as response, archive.open("wb") as output:
        while True:
            chunk = response.read(1024 * 1024)
            if not chunk:
                break
            output.write(chunk)
            digest.update(chunk)
    if digest.hexdigest() != expected_sha:
        raise RuntimeError("pinned Node archive SHA-256 mismatch")
    extracted = tooling / ("node-v" + node_version + "-linux-x64")
    shutil.rmtree(extracted, ignore_errors=True)
    with tarfile.open(archive, "r:gz") as tar:
        tar.extractall(tooling)
    archive.unlink(missing_ok=True)
    extracted.rename(node_root)
    env["PATH"] = str(node_root / "bin") + os.pathsep + os.environ.get("PATH", "")
    env["npm_config_cache"] = str(root / "npm-cache")
    subprocess.run(
        [
            str(node_root / "bin/npm"),
            "install",
            "--prefix",
            str(gitnexus_root),
            "--no-audit",
            "--no-fund",
            "--omit=dev",
            "gitnexus@" + gitnexus_version,
        ],
        env=env,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.STDOUT,
        check=True,
    )
    shutil.rmtree(root / "npm-cache", ignore_errors=True)
    if subprocess.check_output([str(gitnexus), "--version"], env=env, text=True).strip() != gitnexus_version:
        raise RuntimeError("GitNexus version mismatch after exact install")
    doctor = subprocess.check_output([str(gitnexus), "doctor"], env=env, text=True, stderr=subprocess.STDOUT)
    for required in (
        "Graph store:      available",
        "Full-text search: available",
        "VECTOR index:     available",
        "Semantic mode:    vector-index",
        "local embeddings supported",
    ):
        if required not in doctor:
            raise RuntimeError("GitNexus doctor missing required capability: " + required)
    marker.write_text(expected)
print(__READY_MARKER__)
"#
        .replace("__REMOTE_ROOT__", &serde_json::to_string(REMOTE_ROOT)?)
        .replace(
            "__NODE_VERSION__",
            &serde_json::to_string(NODE_BUILD_VERSION)?,
        )
        .replace(
            "__GITNEXUS_VERSION__",
            &serde_json::to_string(GITNEXUS_ACCEPTANCE_RELEASE)?,
        )
        .replace(
            "__READY_MARKER__",
            &serde_json::to_string(GITNEXUS_TOOLING_READY)?,
        );
        let output = self.exec_python(&script, cancellation).await?;
        if !output
            .lines()
            .any(|line| line.trim() == GITNEXUS_TOOLING_READY)
        {
            bail!("Colab GitNexus tooling bootstrap did not confirm readiness");
        }
        script.clear();
        Ok(())
    }

    async fn ensure_gitnexus_index(
        &self,
        workspace: &Workspace,
        cancellation: &CancellationToken,
    ) -> Result<()> {
        let remote_workspace = format!("{REMOTE_ROOT}/workspaces/{}", workspace.id);
        let mut script = r#"import os, pathlib, subprocess
root = pathlib.Path(__REMOTE_ROOT__)
workspace = pathlib.Path(__WORKSPACE__)
workspace_id = __WORKSPACE_ID__
node_root = root / "tooling/node"
gitnexus = root / "tooling/gitnexus/node_modules/.bin/gitnexus"
gitnexus_home = root / "gitnexus-home" / workspace_id
gitnexus_home.mkdir(parents=True, exist_ok=True)
registry = gitnexus_home / ".gitnexus/registry.json"
marker = workspace / ".gitnexus/repository-runtime-workspace-id"
env = os.environ.copy()
env["HOME"] = str(gitnexus_home)
env["PATH"] = str(gitnexus.parent) + os.pathsep + str(node_root / "bin") + os.pathsep + env.get("PATH", "")
if (
    not marker.is_file()
    or marker.read_text().strip() != workspace_id
    or not registry.is_file()
):
    log = root / ("gitnexus-analyze-" + workspace_id + ".log")
    with log.open("ab", buffering=0) as output:
        subprocess.run(
            [
                str(gitnexus),
                "analyze",
                ".",
                "--force",
                "--index-only",
                "--embeddings",
                "--pdg",
                "--embedding-device",
                "cpu",
            ],
            cwd=workspace,
            env=env,
            stdout=output,
            stderr=subprocess.STDOUT,
            check=True,
        )
    marker.parent.mkdir(parents=True, exist_ok=True)
    marker.write_text(workspace_id + "\n")
print(__READY_MARKER__)
"#
        .replace("__REMOTE_ROOT__", &serde_json::to_string(REMOTE_ROOT)?)
        .replace(
            "__WORKSPACE__",
            &serde_json::to_string(&remote_workspace)?,
        )
        .replace("__WORKSPACE_ID__", &serde_json::to_string(&workspace.id)?)
        .replace(
            "__READY_MARKER__",
            &serde_json::to_string(GITNEXUS_INDEX_READY)?,
        );
        let output = self.exec_python(&script, cancellation).await?;
        if !output
            .lines()
            .any(|line| line.trim() == GITNEXUS_INDEX_READY)
        {
            bail!("Colab GitNexus index did not confirm exact workspace identity");
        }
        script.clear();
        Ok(())
    }

    async fn execute_gitnexus(
        &self,
        workspace: &Workspace,
        tool: &str,
        arguments: &JsonObject,
        cancellation: &CancellationToken,
    ) -> Result<CallToolResult> {
        let remote_workspace = format!("{REMOTE_ROOT}/workspaces/{}", workspace.id);
        let arguments_json = serde_json::to_string(arguments)?;
        let mut script = r#"import json, os, pathlib, subprocess
root = pathlib.Path(__REMOTE_ROOT__)
workspace = pathlib.Path(__WORKSPACE__)
workspace_id = __WORKSPACE_ID__
gitnexus = root / "tooling/gitnexus/node_modules/.bin/gitnexus"
node_root = root / "tooling/node"
gitnexus_home = root / "gitnexus-home" / workspace_id
gitnexus_home.mkdir(parents=True, exist_ok=True)
tool = __TOOL__
arguments = json.loads(__ARGUMENTS_JSON__)
protocol_version = __PROTOCOL_VERSION__
env = os.environ.copy()
env["HOME"] = str(gitnexus_home)
env["PATH"] = str(gitnexus.parent) + os.pathsep + str(node_root / "bin") + os.pathsep + env.get("PATH", "")
proc = subprocess.Popen(
    [str(gitnexus), "mcp"],
    cwd=workspace,
    env=env,
    stdin=subprocess.PIPE,
    stdout=subprocess.PIPE,
    stderr=subprocess.DEVNULL,
    text=True,
    bufsize=1,
)
def send(message):
    proc.stdin.write(json.dumps(message, separators=(",", ":")) + "\n")
    proc.stdin.flush()
def receive():
    line = proc.stdout.readline()
    if not line:
        raise RuntimeError("GitNexus MCP stdout closed")
    return json.loads(line)
try:
    send({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": {
            "protocolVersion": protocol_version,
            "capabilities": {},
            "clientInfo": {"name": "repository-runtime", "version": __CLIENT_VERSION__},
        },
    })
    initialized = receive()
    if "result" not in initialized:
        raise RuntimeError("GitNexus MCP initialize failed")
    send({"jsonrpc": "2.0", "method": "notifications/initialized", "params": {}})
    send({
        "jsonrpc": "2.0",
        "id": 2,
        "method": "tools/call",
        "params": {"name": tool, "arguments": arguments},
    })
    called = receive()
    if "result" not in called:
        raise RuntimeError("GitNexus MCP tools/call failed")
    print(__RESULT_PREFIX__ + json.dumps(called["result"], separators=(",", ":")))
finally:
    if proc.poll() is None:
        proc.kill()
        proc.wait()
"#
        .replace("__REMOTE_ROOT__", &serde_json::to_string(REMOTE_ROOT)?)
        .replace(
            "__WORKSPACE__",
            &serde_json::to_string(&remote_workspace)?,
        )
        .replace("__WORKSPACE_ID__", &serde_json::to_string(&workspace.id)?)
        .replace("__TOOL__", &serde_json::to_string(tool)?)
        .replace(
            "__ARGUMENTS_JSON__",
            &serde_json::to_string(&arguments_json)?,
        )
        .replace(
            "__PROTOCOL_VERSION__",
            &serde_json::to_string(MCP_REVISION)?,
        )
        .replace(
            "__CLIENT_VERSION__",
            &serde_json::to_string(RELEASE_VERSION)?,
        )
        .replace(
            "__RESULT_PREFIX__",
            &serde_json::to_string(GITNEXUS_RESULT_PREFIX)?,
        );
        let output = self.exec_python(&script, cancellation).await?;
        script.clear();
        parse_gitnexus_result(&output)
    }

    async fn materialize_workspace(
        &self,
        workspace: &Workspace,
        cancellation: &CancellationToken,
    ) -> Result<()> {
        let remote_pack = format!("/content/repository-runtime-{}.pack", workspace.id);
        let remote_delta = format!("/content/repository-runtime-{}.patch", workspace.id);
        self.upload(&workspace.pack, &remote_pack, cancellation)
            .await?;
        self.upload(&workspace.delta, &remote_delta, cancellation)
            .await?;

        let script = format!(
            r#"import pathlib, shutil, subprocess
root = pathlib.Path({root:?}) / "workspaces" / {workspace_id:?}
marker = root / ".git" / "repository-runtime-workspace"
pack = pathlib.Path({pack:?})
delta = pathlib.Path({delta:?})
if not marker.is_file() or marker.read_text().strip() != {workspace_id:?}:
    shutil.rmtree(root, ignore_errors=True)
    root.mkdir(parents=True)
    subprocess.run(["git", "init", "-q", str(root)], check=True)
    with pack.open("rb") as source:
        subprocess.run(["git", "-C", str(root), "index-pack", "--stdin"], stdin=source, check=True, stdout=subprocess.DEVNULL)
    subprocess.run(["git", "-C", str(root), "update-ref", "refs/heads/offload", {base:?}], check=True)
    subprocess.run(["git", "-C", str(root), "symbolic-ref", "HEAD", "refs/heads/offload"], check=True)
    subprocess.run(["git", "-C", str(root), "reset", "--hard", {base:?}], check=True, stdout=subprocess.DEVNULL)
    if delta.stat().st_size:
        subprocess.run(["git", "-C", str(root), "apply", "--binary", "--whitespace=nowarn", str(delta)], check=True)
    marker.write_text({workspace_id:?} + "\n")
pack.unlink(missing_ok=True)
delta.unlink(missing_ok=True)
print("WORKSPACE_READY=" + {workspace_id:?})
"#,
            root = REMOTE_ROOT,
            workspace_id = workspace.id,
            pack = remote_pack,
            delta = remote_delta,
            base = workspace.base_commit,
        );
        let output = self.exec_python(&script, cancellation).await?;
        if !output.contains(&format!("WORKSPACE_READY={}", workspace.id)) {
            bail!("Colab workspace materialization did not confirm exact workspace identity");
        }
        Ok(())
    }

    async fn execute_shell(
        &self,
        workspace_id: &str,
        command: &str,
        timeout_secs: Option<u64>,
        cancellation: &CancellationToken,
    ) -> Result<CallToolResult> {
        let workspace = format!("{REMOTE_ROOT}/workspaces/{workspace_id}");
        let timeout = timeout_secs
            .map(|seconds| seconds.to_string())
            .unwrap_or_else(|| "None".to_string());
        let script = format!(
            r#"import json, os, pathlib, signal, subprocess
workspace = pathlib.Path({workspace:?})
command = {command:?}
timeout = {timeout}
root = pathlib.Path({remote_root:?})
cargo_home = root / "tooling/cargo"
rustup_home = root / "tooling/rustup"
env = os.environ.copy()
if (cargo_home / "bin").is_dir():
    env["CARGO_HOME"] = str(cargo_home)
    env["RUSTUP_HOME"] = str(rustup_home)
    env["PATH"] = str(cargo_home / "bin") + os.pathsep + env.get("PATH", "")
proc = subprocess.Popen(command, cwd=workspace, shell=True, executable="/bin/bash", env=env, stdout=subprocess.PIPE, stderr=subprocess.PIPE, start_new_session=True)
timed_out = False
try:
    if timeout is None:
        stdout, stderr = proc.communicate()
    else:
        stdout, stderr = proc.communicate(timeout=timeout)
    exit_code = proc.returncode
except subprocess.TimeoutExpired:
    timed_out = True
    os.killpg(proc.pid, signal.SIGKILL)
    stdout, stderr = proc.communicate()
    exit_code = None
result = {{
    "stdout": stdout.decode("utf-8", errors="replace"),
    "stderr": stderr.decode("utf-8", errors="replace"),
    "exit_code": exit_code,
    "timed_out": timed_out,
}}
print({prefix:?} + json.dumps(result, separators=(",", ":")))
"#,
            workspace = workspace,
            command = command,
            timeout = timeout,
            remote_root = REMOTE_ROOT,
            prefix = RESULT_PREFIX,
        );
        let output = self.exec_python(&script, cancellation).await?;
        let encoded = output
            .lines()
            .find_map(|line| line.strip_prefix(RESULT_PREFIX))
            .context("Colab shell result marker is missing")?;
        let structured: Value =
            serde_json::from_str(encoded).context("Colab shell result is invalid JSON")?;
        let failed = structured
            .get("timed_out")
            .and_then(Value::as_bool)
            .unwrap_or(false)
            || structured
                .get("exit_code")
                .and_then(Value::as_i64)
                .is_some_and(|code| code != 0);
        Ok(if failed {
            CallToolResult::structured_error(structured)
        } else {
            CallToolResult::structured(structured)
        })
    }

    async fn upload(
        &self,
        local: &Path,
        remote: &str,
        cancellation: &CancellationToken,
    ) -> Result<()> {
        let local = local
            .to_str()
            .context("Colab upload source path is not UTF-8")?;
        let output = self
            .run_cli(["upload", "-s", SESSION_NAME, local, remote], cancellation)
            .await?;
        if !output.status.success() {
            bail!(
                "Colab upload failed: {}",
                provider_output(&output.stderr, &output.stdout)
            );
        }
        Ok(())
    }

    async fn exec_python(&self, script: &str, cancellation: &CancellationToken) -> Result<String> {
        let output = self
            .run_cli_with_input(
                ["repl", "-s", SESSION_NAME],
                script.as_bytes(),
                cancellation,
            )
            .await?;
        if !output.status.success() {
            bail!(
                "Colab Python execution failed: {}",
                provider_output(&output.stderr, &output.stdout)
            );
        }
        String::from_utf8(output.stdout).context("Colab CLI output is not UTF-8")
    }

    async fn run_cli_with_input<I, S>(
        &self,
        arguments: I,
        input: &[u8],
        cancellation: &CancellationToken,
    ) -> Result<std::process::Output>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<std::ffi::OsStr>,
    {
        let mut command = Command::new(&self.cli);
        command
            .args(arguments)
            .env("HOME", &self.auth_home)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        let mut child = command
            .spawn()
            .with_context(|| format!("cannot execute pinned Colab CLI {}", self.cli.display()))?;
        let mut stdin = child
            .stdin
            .take()
            .context("Colab CLI stdin is unavailable")?;
        tokio::select! {
            result = stdin.write_all(input) => result.context("cannot write Colab REPL input")?,
            _ = cancellation.cancelled() => bail!("Colab execution cancelled"),
        }
        drop(stdin);
        tokio::select! {
            output = child.wait_with_output() => output.context("failed to collect Colab CLI output"),
            _ = cancellation.cancelled() => bail!("Colab execution cancelled"),
        }
    }

    async fn run_cli<I, S>(
        &self,
        arguments: I,
        cancellation: &CancellationToken,
    ) -> Result<std::process::Output>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<std::ffi::OsStr>,
    {
        let mut command = Command::new(&self.cli);
        command
            .args(arguments)
            .env("HOME", &self.auth_home)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        let child = command
            .spawn()
            .with_context(|| format!("cannot execute pinned Colab CLI {}", self.cli.display()))?;
        tokio::select! {
            output = child.wait_with_output() => output.context("failed to collect Colab CLI output"),
            _ = cancellation.cancelled() => bail!("Colab execution cancelled"),
        }
    }
}

impl Workspace {
    async fn prepare(repository: &Path) -> Result<Self> {
        let base_commit = git_text(repository, &["rev-parse", "HEAD"]).await?;
        let tree_objects = git_text(
            repository,
            &["rev-list", "--objects", "--no-object-names", "HEAD^{tree}"],
        )
        .await?;
        let mut object_ids = tree_objects.lines().map(str::to_string).collect::<Vec<_>>();
        object_ids.push(base_commit.clone());
        object_ids.sort();
        object_ids.dedup();

        let temporary_dir = env::temp_dir().join(format!(
            "repository-runtime-colab-workspace-{}",
            uuid::Uuid::new_v4()
        ));
        tokio::fs::create_dir_all(&temporary_dir)
            .await
            .with_context(|| format!("cannot create {}", temporary_dir.display()))?;
        let pack = temporary_dir.join("base.pack");
        let delta = temporary_dir.join("delta.patch");

        let mut pack_command = Command::new(crate::platform::git_program(None));
        pack_command
            .arg("-C")
            .arg(repository)
            .args(["pack-objects", "--stdout"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        let mut child = pack_command
            .spawn()
            .context("cannot start git pack-objects")?;
        let mut stdin = child
            .stdin
            .take()
            .context("git pack-objects stdin is absent")?;
        let ids = format!("{}\n", object_ids.join("\n"));
        tokio::spawn(async move {
            let _ = stdin.write_all(ids.as_bytes()).await;
        });
        let output = child
            .wait_with_output()
            .await
            .context("cannot collect git pack-objects output")?;
        if !output.status.success() {
            bail!(
                "git pack-objects failed: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            );
        }
        tokio::fs::write(&pack, &output.stdout).await?;

        let mut patch = git_bytes(
            repository,
            &[
                "diff",
                "--binary",
                "--full-index",
                "--no-ext-diff",
                "HEAD",
                "--",
            ],
            &[0],
        )
        .await?;
        let untracked = git_bytes(
            repository,
            &["ls-files", "--others", "--exclude-standard", "-z"],
            &[0],
        )
        .await?;
        let mut untracked_paths = untracked
            .split(|byte| *byte == 0)
            .filter(|path| !path.is_empty())
            .map(|path| String::from_utf8(path.to_vec()))
            .collect::<std::result::Result<Vec<_>, _>>()
            .context("untracked source path is not UTF-8")?;
        untracked_paths.retain(|path| !excluded_untracked_path(path));
        untracked_paths.sort();
        for path in untracked_paths {
            let output = git_output(
                repository,
                &["diff", "--binary", "--no-index", "--", "/dev/null", &path],
            )
            .await?;
            if !output.status.success() && output.status.code() != Some(1) {
                bail!(
                    "cannot encode untracked source {path:?}: {}",
                    String::from_utf8_lossy(&output.stderr).trim()
                );
            }
            patch.extend_from_slice(&output.stdout);
        }
        tokio::fs::write(&delta, &patch).await?;

        let mut digest = Sha256::new();
        digest.update(base_commit.as_bytes());
        digest.update([0]);
        digest.update(&patch);
        let digest = digest.finalize();
        let mut id = String::with_capacity(digest.len() * 2);
        for byte in digest {
            write!(&mut id, "{byte:02x}").expect("writing to String cannot fail");
        }
        Ok(Self {
            id,
            base_commit,
            pack,
            delta,
            temporary_dir,
        })
    }
}

async fn require_clean_source(repository: &Path) -> Result<()> {
    let status = git_text(
        repository,
        &["status", "--porcelain=v1", "--untracked-files=all"],
    )
    .await?;
    if !status.trim().is_empty() {
        bail!("release offload requires one clean committed source snapshot before Colab")
    }
    Ok(())
}

fn requires_rust_tooling(command: &str) -> bool {
    let mut words = command.split_whitespace();
    let mut word = words.next();
    while let Some(candidate) = word {
        let base = candidate.rsplit('/').next().unwrap_or(candidate);
        if base == "env" || (candidate.contains('=') && !candidate.starts_with('/')) {
            word = words.next();
            continue;
        }
        return matches!(base, "rustc" | "cargo" | "cross");
    }
    false
}

fn requires_clean_release_source(command: &str) -> bool {
    ["build", "package", "verify-release"].iter().any(|phase| {
        command.contains(&format!("cargo xtask {phase}"))
            || command.contains(&format!("cargo  xtask {phase}"))
    })
}

fn excluded_untracked_path(path: &str) -> bool {
    path.split('/').any(|component| {
        matches!(
            component,
            ".git" | ".cache" | ".gitnexus" | "target" | "node_modules"
        )
    })
}

async fn git_text(repository: &Path, arguments: &[&str]) -> Result<String> {
    let output = git_output(repository, arguments).await?;
    if !output.status.success() {
        bail!(
            "git {} failed: {}",
            arguments.join(" "),
            String::from_utf8_lossy(&output.stderr).trim()
        );
    }
    Ok(String::from_utf8(output.stdout)?.trim().to_string())
}

async fn git_bytes(repository: &Path, arguments: &[&str], accepted: &[i32]) -> Result<Vec<u8>> {
    let output = git_output(repository, arguments).await?;
    let code = output.status.code().unwrap_or(-1);
    if !output.status.success() && !accepted.contains(&code) {
        bail!(
            "git {} failed: {}",
            arguments.join(" "),
            String::from_utf8_lossy(&output.stderr).trim()
        );
    }
    Ok(output.stdout)
}

async fn git_output(repository: &Path, arguments: &[&str]) -> Result<std::process::Output> {
    Command::new(crate::platform::git_program(None))
        .arg("-C")
        .arg(repository)
        .args(arguments)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .await
        .context("cannot execute git")
}

fn session_status_is_missing(output: &std::process::Output) -> bool {
    let stdout = String::from_utf8_lossy(&output.stdout).to_ascii_lowercase();
    let stderr = String::from_utf8_lossy(&output.stderr).to_ascii_lowercase();
    stdout.contains("not found") || stderr.contains("not found")
}

fn parse_gitnexus_result(output: &str) -> Result<CallToolResult> {
    let encoded = output
        .lines()
        .find_map(|line| line.strip_prefix(GITNEXUS_RESULT_PREFIX))
        .context("Colab GitNexus result marker is missing")?;
    let value: Value =
        serde_json::from_str(encoded).context("Colab GitNexus MCP result is invalid JSON")?;
    serde_json::from_value(value).context("Colab GitNexus MCP result has invalid ToolResult shape")
}

fn provider_output(primary: &[u8], secondary: &[u8]) -> String {
    let primary = String::from_utf8_lossy(primary);
    let secondary = String::from_utf8_lossy(secondary);
    if primary.trim().is_empty() {
        secondary.trim().to_string()
    } else {
        primary.trim().to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rust_tooling_bootstrap_is_limited_to_rust_commands() {
        assert!(requires_rust_tooling("rustc --version"));
        assert!(requires_rust_tooling("/opt/cargo/bin/cargo check"));
        assert!(requires_rust_tooling("CARGO_BUILD_JOBS=1 cargo test"));
        assert!(requires_rust_tooling(
            "env RUSTFLAGS=-Dwarnings cross build"
        ));
        assert!(!requires_rust_tooling("gcc --version"));
        assert!(!requires_rust_tooling("npm run build"));
    }

    #[test]
    fn release_clean_gate_is_narrow() {
        assert!(requires_clean_release_source("cargo xtask package"));
        assert!(requires_clean_release_source("cargo xtask verify-release"));
        assert!(requires_clean_release_source("cargo xtask build"));
        assert!(!requires_clean_release_source("cargo xtask check"));
        assert!(!requires_clean_release_source("cargo build"));
    }

    #[test]
    fn disposable_paths_are_not_materialized_as_source() {
        assert!(excluded_untracked_path("target/debug/a"));
        assert!(excluded_untracked_path("web/node_modules/a"));
        assert!(excluded_untracked_path(".gitnexus/cache"));
        assert!(!excluded_untracked_path("runner/src/new.rs"));
    }

    #[test]
    fn gitnexus_mcp_result_preserves_tool_failure() {
        let output = format!(
            "{GITNEXUS_RESULT_PREFIX}{}",
            r#"{"content":[{"type":"text","text":"Error: boom"}],"isError":true}"#
        );
        let result = parse_gitnexus_result(&output).expect("valid GitNexus ToolResult must parse");
        assert_eq!(result.is_error, Some(true));
        assert_eq!(result.content.len(), 1);
    }
}
