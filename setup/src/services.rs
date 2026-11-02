//! Instance-scoped local services. One release can install multiple independent local
//! instances without sharing mutable state, executable bytes, listener sockets or service names.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;
use std::time::Duration;

use anyhow::{Context, Result, bail};
use serde_json::{Value, json};

use crate::embedded;
use crate::install::Paths;
use crate::plan::Plan;
use crate::prereq::{Environment, Platform, Prerequisites};
use crate::terminal;

pub const RUNNER_SERVICE_TEMPLATE: &str = "repository-runner@.service";
pub const TUNNEL_SERVICE_TEMPLATE: &str = "repository-tunnel@.service";
const RUNNER_SERVICE_BASE: &str = "repository-runner";
const TUNNEL_SERVICE_BASE: &str = "repository-tunnel";
const SYSTEM_PATH: &str = "/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin";
const TUNNEL_CREDENTIAL_FLAG: &str = "--token-file";
const BROWSER_SERVER: &str = "chrome-devtools";

pub fn runner_service(instance: &str) -> String {
    format!("{RUNNER_SERVICE_BASE}@{instance}.service")
}

pub fn tunnel_service(instance: &str) -> String {
    format!("{TUNNEL_SERVICE_BASE}@{instance}.service")
}

pub fn termux_runner_service(instance: &str) -> String {
    format!("{RUNNER_SERVICE_BASE}-{instance}")
}

pub fn termux_tunnel_service(instance: &str) -> String {
    format!("{TUNNEL_SERVICE_BASE}-{instance}")
}

#[cfg_attr(windows, allow(unused_variables))]
fn write_executable(path: &Path, bytes: &[u8], mode: u32) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("cannot create {}", parent.display()))?;
    }
    let temporary = path.with_extension("new");
    std::fs::write(&temporary, bytes)
        .with_context(|| format!("cannot write {}", temporary.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&temporary, std::fs::Permissions::from_mode(mode))?;
    }
    std::fs::rename(&temporary, path)
        .with_context(|| format!("cannot replace {}", path.display()))?;
    Ok(())
}

fn copy_executable(source: &Path, destination: &Path) -> Result<()> {
    let bytes =
        std::fs::read(source).with_context(|| format!("cannot read {}", source.display()))?;
    write_executable(destination, &bytes, 0o755)
}

fn run(program: &str, arguments: &[&str], what: &str) -> Result<()> {
    let status = Command::new(program)
        .args(arguments)
        .status()
        .with_context(|| format!("{what}: cannot execute {program}"))?;
    if !status.success() {
        bail!("{what}: {program} exited with {status}");
    }
    Ok(())
}

/// Setup may have escalated once on Linux, so instance-owned state is handed back to the
/// invoking owner before the owner-run services start.
fn restore_ownership(environment: &Environment, paths: &Paths) -> Result<()> {
    if environment.platform != Platform::LinuxSystemd || !environment.root {
        return Ok(());
    }
    run(
        "chown",
        &[
            "-R",
            &format!("{}:", environment.owner),
            &paths.config_dir.to_string_lossy(),
        ],
        "instance ownership",
    )
}

fn linux_units(
    environment: &Environment,
    prerequisites: &Prerequisites,
    network_namespace: Option<&str>,
    network_namespace_unit: Option<&str>,
) -> Result<(String, String)> {
    let instance_root = environment
        .home
        .join(".config")
        .join("repository-runtime")
        .join("instances")
        .join("%i");
    let runner_binary = instance_root.join("repository-runner");
    let cloudflared = instance_root.join("cloudflared");
    let credential_file = instance_root.join("tunnel.token");
    let runner_path = format!(
        "{}/tools/bin:{}/tools/node/node_modules/.bin:{}/.cargo/bin:{}:{}:{SYSTEM_PATH}",
        instance_root.display(),
        instance_root.display(),
        environment.home.display(),
        prerequisites.node_bin.display(),
        prerequisites.git_bin.display()
    );
    let (network_unit_lines, runner_exec, tunnel_exec) = match (
        network_namespace,
        network_namespace_unit,
    ) {
        (None, None) => (
            "After=network-online.target\n".to_string(),
            format!(
                "{runner_binary} serve --config-dir {instance_root}",
                runner_binary = runner_binary.display(),
                instance_root = instance_root.display()
            ),
            format!(
                "{cloudflared} tunnel --no-autoupdate --metrics 127.0.0.1:0 run {TUNNEL_CREDENTIAL_FLAG} {credential_file}",
                cloudflared = cloudflared.display(),
                credential_file = credential_file.display(),
            ),
        ),
        (Some(namespace), Some(unit)) => (
            format!("Requires={unit}\nAfter=network-online.target {unit}\n"),
            format!(
                "/usr/bin/ip netns exec {namespace} {runner_binary} serve --config-dir {instance_root}",
                runner_binary = runner_binary.display(),
                instance_root = instance_root.display()
            ),
            format!(
                "/usr/bin/ip netns exec {namespace} {cloudflared} tunnel --no-autoupdate --metrics 127.0.0.1:0 run {TUNNEL_CREDENTIAL_FLAG} {credential_file}",
                cloudflared = cloudflared.display(),
                credential_file = credential_file.display(),
            ),
        ),
        _ => bail!("network namespace and its lifecycle unit must be configured together"),
    };
    let runner = format!(
        "[Unit]\n\
         Description=Remote Repository Runtime Runner %i\n\
         {network_unit_lines}\
         Wants=network-online.target\n\
         StartLimitIntervalSec=0\n\
         \n\
         [Service]\n\
         Type=notify\n\
         User={owner}\n\
         WorkingDirectory={home}\n\
         Environment=HOME={home}\n\
         EnvironmentFile=-{instance_root}/connection.env\n\
         Environment=PATH={runner_path}\n\
         Environment=GIT_TERMINAL_PROMPT=0\n\
         Environment=GIT_CONFIG_COUNT=1\n\
         Environment=GIT_CONFIG_KEY_0=credential.https://github.com.helper\n\
         Environment=\"GIT_CONFIG_VALUE_0=!{runner_binary} git-credential --config-dir {instance_root}\"\n\
         ExecStart={runner_exec}\n\
         KillMode=process\n\
         Restart=always\n\
         RestartSec=5s\n\
         \n\
         [Install]\n\
         WantedBy=multi-user.target\n",
        owner = environment.owner,
        home = environment.home.display(),
        runner_binary = runner_binary.display(),
        instance_root = instance_root.display(),
        runner_exec = runner_exec,
        network_unit_lines = network_unit_lines,
    );
    let tunnel = format!(
        "[Unit]\n\
         Description=Remote Repository Runtime Tunnel %i\n\
         Requires={RUNNER_SERVICE_BASE}@%i.service\n\
         After=network-online.target {RUNNER_SERVICE_BASE}@%i.service\n\
         Wants=network-online.target\n\
         StartLimitIntervalSec=0\n\
         \n\
         [Service]\n\
         Type=notify\n\
         User={owner}\n\
         WorkingDirectory={home}\n\
         Environment=HOME={home}\n\
         EnvironmentFile=-{instance_root}/connection.env\n\
         Environment=PATH={SYSTEM_PATH}\n\
         ExecStart={tunnel_exec}\n\
         Restart=always\n\
         RestartSec=5s\n\
         \n\
         [Install]\n\
         WantedBy=multi-user.target\n",
        owner = environment.owner,
        home = environment.home.display(),
        instance_root = instance_root.display(),
        tunnel_exec = tunnel_exec,
    );
    Ok((runner, tunnel))
}

fn install_linux(
    environment: &Environment,
    prerequisites: &Prerequisites,
    paths: &Paths,
    instance: &str,
    network_namespace: Option<&str>,
    network_namespace_unit: Option<&str>,
) -> Result<PathBuf> {
    write_executable(&paths.runner_binary, embedded::RUNNER, 0o755)?;
    copy_executable(&prerequisites.cloudflared, &paths.cloudflared_binary)?;
    // The installed command is this same native operator executable, not a
    // machine-specific shell wrapper or another process supervisor.
    copy_executable(
        &std::env::current_exe()?,
        Path::new("/usr/local/bin/developer"),
    )?;
    restore_ownership(environment, paths)?;

    let (runner_unit, tunnel_unit) = linux_units(
        environment,
        prerequisites,
        network_namespace,
        network_namespace_unit,
    )?;
    let units = Path::new("/etc/systemd/system");
    std::fs::write(units.join(RUNNER_SERVICE_TEMPLATE), runner_unit)
        .context("cannot write the Runner service template")?;
    std::fs::write(units.join(TUNNEL_SERVICE_TEMPLATE), tunnel_unit)
        .context("cannot write the Tunnel service template")?;

    run("systemctl", &["daemon-reload"], "systemd reload")?;
    let runner = runner_service(instance);
    let tunnel = tunnel_service(instance);
    run(
        "systemctl",
        &["enable", "--now", &runner],
        "Runner service start",
    )?;
    run(
        "systemctl",
        &["enable", "--now", &tunnel],
        "Tunnel service start",
    )?;
    Ok(paths.runner_binary.clone())
}

fn runit(environment: &Environment, path: &str, exec: &str) -> String {
    format!(
        "#!{shell}\n\
         exec 2>&1\n\
         export HOME={home}\n\
         export PATH={path}\n\
         exec {exec}\n",
        shell = environment.prefix.join("bin").join("sh").display(),
        home = environment.home.display(),
    )
}

fn install_termux(
    environment: &Environment,
    prerequisites: &Prerequisites,
    paths: &Paths,
    instance: &str,
) -> Result<PathBuf> {
    write_executable(&paths.runner_binary, embedded::RUNNER, 0o755)?;
    copy_executable(&prerequisites.cloudflared, &paths.cloudflared_binary)?;

    let services = environment.prefix.join("var").join("service");
    let runner_name = termux_runner_service(instance);
    let tunnel_name = termux_tunnel_service(instance);
    let runner_path = format!("{}:/system/bin", environment.prefix.join("bin").display());
    write_executable(
        &services.join(&runner_name).join("run"),
        runit(
            environment,
            &runner_path,
            &format!(
                "{} serve --config-dir {}",
                paths.runner_binary.display(),
                paths.config_dir.display()
            ),
        )
        .as_bytes(),
        0o755,
    )?;
    write_executable(
        &services.join(&tunnel_name).join("run"),
        runit(
            environment,
            &runner_path,
            &format!(
                "{} tunnel --no-autoupdate run {} {}",
                paths.cloudflared_binary.display(),
                TUNNEL_CREDENTIAL_FLAG,
                paths.tunnel_token.display()
            ),
        )
        .as_bytes(),
        0o755,
    )?;
    for service in [&runner_name, &tunnel_name] {
        std::fs::remove_file(services.join(service).join("down")).ok();
    }

    let service_directory = services.to_string_lossy().to_string();
    let log_directory = environment
        .prefix
        .join("var")
        .join("log")
        .to_string_lossy()
        .to_string();
    let up = |service: &str, what: &str| -> Result<()> {
        let supervise_ok = services.join(service).join("supervise").join("ok");
        while !supervise_ok.exists() {
            thread::sleep(Duration::from_millis(50));
        }
        let status = Command::new("sv")
            .args(["up", service])
            .env("SVDIR", &service_directory)
            .env("LOGDIR", &log_directory)
            .status()
            .with_context(|| format!("{what}: cannot execute sv"))?;
        if !status.success() {
            bail!("{what}: sv up {service} exited with {status}");
        }
        Ok(())
    };
    up(&runner_name, "Runner service start")?;
    up(&tunnel_name, "Tunnel service start")?;
    Ok(paths.runner_binary.clone())
}

pub fn stop_instance(environment: &Environment, instance: &str) -> Result<()> {
    match environment.platform {
        Platform::LinuxSystemd => {
            let tunnel = tunnel_service(instance);
            let runner = runner_service(instance);
            let _ = run("systemctl", &["stop", &tunnel], "instance Tunnel stop");
            let _ = run("systemctl", &["stop", &runner], "instance Runner stop");
            Ok(())
        }
        Platform::Termux => {
            let services = environment.prefix.join("var").join("service");
            for service in [
                termux_tunnel_service(instance),
                termux_runner_service(instance),
            ] {
                let status = Command::new("sv")
                    .args(["down", &service])
                    .env("SVDIR", &services)
                    .status()
                    .with_context(|| format!("cannot stop {service}"))?;
                if !status.success() {
                    bail!("sv down {service} exited with {status}");
                }
            }
            Ok(())
        }
    }
}

fn file_equals(path: &Path, expected: &[u8]) -> bool {
    fs::read(path).is_ok_and(|actual| actual == expected)
}

fn write_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    let parent = path
        .parent()
        .context("runtime materialization target has no parent")?;
    fs::create_dir_all(parent)?;
    let temporary = parent.join(format!(
        ".{}.{}.tmp",
        path.file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("runtime"),
        std::process::id()
    ));
    fs::write(&temporary, bytes)
        .with_context(|| format!("cannot write {}", temporary.display()))?;
    fs::rename(&temporary, path).with_context(|| format!("cannot replace {}", path.display()))
}

fn install_node_engineering_tools(prerequisites: &Prerequisites, paths: &Paths) -> Result<()> {
    let root = paths.config_dir.join("tools/node");
    let package = root.join("package.json");
    let lock = root.join("package-lock.json");
    let compatibility_patch = root.join("patch-shrimp-zod4.mjs");
    let shrimp_index = root.join("node_modules/mcp-shrimp-task-manager/dist/index.js");
    let gitnexus = root.join("node_modules/.bin/gitnexus");
    let shrimp = root.join("node_modules/.bin/mcp-shrimp-task-manager");
    let pyright = root.join("node_modules/.bin/pyright-langserver");
    let chrome_devtools = root.join("node_modules/.bin/chrome-devtools-mcp");
    let shrimp_uses_zod4_schema = fs::read_to_string(&shrimp_index)
        .is_ok_and(|source| source.contains("import { toJSONSchema } from \"zod\";"));
    let ready = file_equals(&package, embedded::TOOLING_PACKAGE_JSON.as_bytes())
        && file_equals(&lock, embedded::TOOLING_PACKAGE_LOCK_JSON.as_bytes())
        && file_equals(
            &compatibility_patch,
            embedded::TOOLING_PATCH_SHRIMP_ZOD4.as_bytes(),
        )
        && shrimp_uses_zod4_schema
        && gitnexus.is_file()
        && shrimp.is_file()
        && pyright.is_file()
        && chrome_devtools.is_file();
    if ready {
        return Ok(());
    }

    fs::create_dir_all(&root)?;
    write_atomic(&package, embedded::TOOLING_PACKAGE_JSON.as_bytes())?;
    write_atomic(&lock, embedded::TOOLING_PACKAGE_LOCK_JSON.as_bytes())?;
    write_atomic(
        &compatibility_patch,
        embedded::TOOLING_PATCH_SHRIMP_ZOD4.as_bytes(),
    )?;
    let npm = prerequisites.node_bin.join("npm");
    let path = format!("{}:{SYSTEM_PATH}", prerequisites.node_bin.display());
    let status = Command::new(&npm)
        .args(["ci", "--omit=dev", "--no-audit", "--no-fund"])
        .current_dir(&root)
        .env("PATH", &path)
        .status()
        .with_context(|| format!("cannot execute packaged npm {}", npm.display()))?;
    if !status.success() {
        bail!("packaged engineering npm dependencies failed to install");
    }
    let node = prerequisites.node_bin.join("node");
    let patch_status = Command::new(&node)
        .arg(&compatibility_patch)
        .current_dir(&root)
        .env("PATH", &path)
        .status()
        .with_context(|| format!("cannot execute packaged Node {}", node.display()))?;
    if !patch_status.success() {
        bail!("packaged Shrimp/Zod compatibility patch failed");
    }
    if !gitnexus.is_file()
        || !shrimp.is_file()
        || !pyright.is_file()
        || !chrome_devtools.is_file()
        || !fs::read_to_string(&shrimp_index)
            .is_ok_and(|source| source.contains("import { toJSONSchema } from \"zod\";"))
    {
        bail!("packaged engineering npm dependencies installed without required MCP binaries");
    }
    Ok(())
}

fn merge_unique_strings(existing: Option<&Value>, required: &[&str]) -> Value {
    let mut values = existing
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_string)
        .collect::<Vec<_>>();
    for required in required {
        if !values.iter().any(|value| value == required) {
            values.push((*required).to_string());
        }
    }
    Value::Array(values.into_iter().map(Value::String).collect())
}

fn remove_string(existing: Option<&Value>, removed: &str) -> Value {
    Value::Array(
        existing
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .filter(|value| *value != removed)
            .map(|value| Value::String(value.to_string()))
            .collect(),
    )
}

fn remove_obsolete_rust_analyzer(tools_bin: &Path) -> Result<()> {
    let stale_rust_analyzer = tools_bin.join("rust-analyzer");
    match fs::remove_file(&stale_rust_analyzer) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error)
            .with_context(|| format!("cannot remove obsolete {}", stale_rust_analyzer.display())),
    }
}

fn mcpls_server_config(rust_analyzer: &Path, pyright_langserver: &Path) -> Result<Vec<u8>> {
    let rust_command = serde_json::to_string(&rust_analyzer.to_string_lossy())?;
    let python_command = serde_json::to_string(&pyright_langserver.to_string_lossy())?;
    Ok(format!(
        "[workspace]\nroots = []\n\n[[lsp_servers]]\nlanguage_id = \"rust\"\ncommand = {rust_command}\nargs = []\nfile_patterns = [\"**/*.rs\"]\n\n[[lsp_servers]]\nlanguage_id = \"python\"\ncommand = {python_command}\nargs = [\"--stdio\"]\nfile_patterns = [\"**/*.py\", \"**/*.pyi\"]\n"
    )
    .into_bytes())
}

fn browser_chrome() -> Option<&'static str> {
    ["/usr/bin/google-chrome", "/usr/bin/google-chrome-stable"]
        .into_iter()
        .find(|candidate| Path::new(candidate).is_file())
}

fn wsl_default_user() -> Option<String> {
    let contents = fs::read_to_string("/etc/wsl.conf").ok()?;
    let mut in_user_section = false;
    for raw in contents.lines() {
        let line = raw.trim();
        if line.starts_with('[') && line.ends_with(']') {
            in_user_section = line.eq_ignore_ascii_case("[user]");
            continue;
        }
        if !in_user_section || line.starts_with('#') {
            continue;
        }
        if let Some((key, value)) = line.split_once('=')
            && key.trim().eq_ignore_ascii_case("default")
        {
            let user = value.trim();
            if !user.is_empty() {
                return Some(user.to_string());
            }
        }
    }
    None
}

fn account_home(user: &str) -> Option<PathBuf> {
    let output = Command::new("getent")
        .args(["passwd", user])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8(output.stdout).ok()?;
    let home = text.trim().split(':').nth(5)?.trim();
    (!home.is_empty()).then(|| PathBuf::from(home))
}

fn browser_owner(environment: &Environment) -> Option<(String, PathBuf)> {
    let user = if environment.owner == "root" {
        wsl_default_user()?
    } else {
        environment.owner.clone()
    };
    if user == "root" {
        return None;
    }
    let home = if user == environment.owner {
        environment.home.clone()
    } else {
        account_home(&user)?
    };
    Some((user, home))
}

fn browser_profile(environment: &Environment, instance: &str) -> Option<PathBuf> {
    let (_, home) = browser_owner(environment)?;
    Some(
        home.join(".local/share/repository-runtime/browser")
            .join(instance)
            .join("chrome-profile"),
    )
}

fn browser_launcher(
    chrome: &str,
    profile: &Path,
    browser_user: &str,
    browser_home: &Path,
) -> String {
    format!(
        r#"#!/bin/sh
set -eu
profile="{}"
browser_user="{}"
browser_home="{}"
chrome="{}"

run_chrome() {{
    if [ "$(id -un)" = "$browser_user" ]; then
        exec /usr/bin/env HOME="$browser_home" USER="$browser_user" LOGNAME="$browser_user" DISPLAY="${{DISPLAY:-:0}}" WAYLAND_DISPLAY="${{WAYLAND_DISPLAY:-wayland-0}}" XDG_RUNTIME_DIR="${{XDG_RUNTIME_DIR:-/mnt/wslg/runtime-dir}}" PULSE_SERVER="${{PULSE_SERVER:-unix:/mnt/wslg/PulseServer}}" "$chrome" "$@"
    fi
    exec /usr/bin/setpriv --reuid="$browser_user" --regid="$browser_user" --init-groups /usr/bin/env HOME="$browser_home" USER="$browser_user" LOGNAME="$browser_user" DISPLAY="${{DISPLAY:-:0}}" WAYLAND_DISPLAY="${{WAYLAND_DISPLAY:-wayland-0}}" XDG_RUNTIME_DIR="${{XDG_RUNTIME_DIR:-/mnt/wslg/runtime-dir}}" PULSE_SERVER="${{PULSE_SERVER:-unix:/mnt/wslg/PulseServer}}" "$chrome" "$@"
}}

profile_pid() {{
    lock="$profile/SingletonLock"
    [ -L "$lock" ] || return 1
    target="$(readlink "$lock" 2>/dev/null || true)"
    pid="${{target##*-}}"
    case "$pid" in
        ""|*[!0-9]*) return 1 ;;
    esac
    kill -0 "$pid" 2>/dev/null || return 1
    [ -r "/proc/$pid/cmdline" ] || return 1
    tr '\0' '\n' <"/proc/$pid/cmdline" | grep -Fqx -- "--user-data-dir=$profile" || return 1
    printf '%s\n' "$pid"
}}

if [ "${{1:-}}" = "--manual-login" ]; then
    shift
    if pid="$(profile_pid)"; then
        printf 'Developer Browser profile is already in use by PID %s. Close the Developer Browser before manual sign-in.\n' "$pid" >&2
        exit 2
    fi
    rm -f "$profile/DevToolsActivePort"
    run_chrome --no-first-run --user-data-dir="$profile" "$@"
fi

for arg in "$@"; do
    case "$arg" in
        --user-data-dir|--user-data-dir=*|--remote-debugging-*)
            printf 'Developer Browser owns its profile and debugging endpoint; refusing override %s.\n' "$arg" >&2
            exit 2
            ;;
    esac
done

if pid="$(profile_pid)" && [ ! -s "$profile/DevToolsActivePort" ]; then
    printf 'Developer Browser is open without automation (PID %s). Close manual sign-in before using browser tools.\n' "$pid" >&2
    exit 2
fi
if ! profile_pid >/dev/null 2>&1; then
    rm -f "$profile/DevToolsActivePort"
fi
run_chrome --no-first-run --user-data-dir="$profile" --remote-debugging-address=127.0.0.1 --remote-debugging-port=0 "$@"
"#,
        profile.display(),
        browser_user,
        browser_home.display(),
        chrome
    )
}

fn browser_mcp_launcher(
    chrome_devtools_mcp: &Path,
    browser_launcher: &Path,
    profile: &Path,
) -> String {
    format!(
        r#"#!/bin/sh
set -eu
profile="{}"
mcp="{}"
browser_launcher="{}"

profile_pid() {{
    lock="$profile/SingletonLock"
    [ -L "$lock" ] || return 1
    target="$(readlink "$lock" 2>/dev/null || true)"
    pid="${{target##*-}}"
    case "$pid" in
        ""|*[!0-9]*) return 1 ;;
    esac
    kill -0 "$pid" 2>/dev/null || return 1
    [ -r "/proc/$pid/cmdline" ] || return 1
    tr '\0' '\n' <"/proc/$pid/cmdline" | grep -Fqx -- "--user-data-dir=$profile" || return 1
    printf '%s\n' "$pid"
}}

endpoint_file_ready() {{
    [ -r "$profile/DevToolsActivePort" ] || return 1
    port="$(sed -n '1p' "$profile/DevToolsActivePort" 2>/dev/null || true)"
    path="$(sed -n '2p' "$profile/DevToolsActivePort" 2>/dev/null || true)"
    case "$port" in
        ""|*[!0-9]*) return 1 ;;
    esac
    [ "$port" -ge 1 ] 2>/dev/null && [ "$port" -le 65535 ] 2>/dev/null || return 1
    case "$path" in
        /devtools/browser/*) ;;
        *) return 1 ;;
    esac
}}

if pid="$(profile_pid)"; then
    if ! endpoint_file_ready; then
        printf 'Developer Browser profile is already open without an automation endpoint (PID %s). Close manual sign-in mode before using browser tools.\n' "$pid" >&2
        exit 2
    fi
    exec "$mcp" --auto-connect --user-data-dir "$profile" "$@"
fi

# No live process owns the dedicated profile. Any endpoint file is stale by
# construction. Start one persistent loopback-debuggable Chrome and let every
# lease attach to that same browser through the provider's auto-connect path.
rm -f "$profile/DevToolsActivePort"
"$browser_launcher" about:blank >/dev/null 2>&1 &

attempt=0
while [ "$attempt" -lt 100 ]; do
    if profile_pid >/dev/null 2>&1 && endpoint_file_ready; then
        exec "$mcp" --auto-connect --user-data-dir "$profile" "$@"
    fi
    attempt=$((attempt + 1))
    sleep 0.1
done

if pid="$(profile_pid)"; then
    printf 'Developer Browser started as PID %s but did not expose a usable automation endpoint. Close it and retry.\n' "$pid" >&2
else
    printf 'Developer Browser failed to start for profile %s.\n' "$profile" >&2
fi
exit 2
"#,
        profile.display(),
        chrome_devtools_mcp.display(),
        browser_launcher.display()
    )
}

fn reconcile_browser_launcher(
    environment: &Environment,
    instance: &str,
    chrome_devtools_mcp: &Path,
) -> Result<Option<PathBuf>> {
    let helper = PathBuf::from(format!("/usr/local/bin/developer-browser-{instance}"));
    let legacy_provider_chrome = PathBuf::from(format!(
        "/usr/local/bin/developer-browser-provider-{instance}"
    ));
    let mcp_helper = PathBuf::from(format!("/usr/local/bin/developer-browser-mcp-{instance}"));
    let desktop = PathBuf::from(format!(
        "/usr/share/applications/developer-browser-{instance}.desktop"
    ));
    let manual_desktop = PathBuf::from(format!(
        "/usr/share/applications/developer-browser-{instance}-manual-login.desktop"
    ));
    let profile = (environment.platform == Platform::LinuxSystemd
        && Path::new("/mnt/wslg").is_dir()
        && browser_chrome().is_some())
    .then(|| browser_profile(environment, instance))
    .flatten();

    let Some(profile) = profile else {
        fs::remove_file(&helper).ok();
        fs::remove_file(&legacy_provider_chrome).ok();
        fs::remove_file(&mcp_helper).ok();
        fs::remove_file(&desktop).ok();
        fs::remove_file(&manual_desktop).ok();
        return Ok(None);
    };

    let chrome = browser_chrome().expect("browser support checked");
    let (browser_user, browser_home) =
        browser_owner(environment).expect("browser profile requires desktop owner");
    let launcher = browser_launcher(chrome, &profile, &browser_user, &browser_home);
    write_executable(&helper, launcher.as_bytes(), 0o755)?;
    fs::remove_file(&legacy_provider_chrome).ok();
    let mcp_launcher = browser_mcp_launcher(chrome_devtools_mcp, &helper, &profile);
    write_executable(&mcp_helper, mcp_launcher.as_bytes(), 0o755)?;

    let entry = format!(
        r#"[Desktop Entry]
Type=Application
Name=Developer Browser ({instance})
Comment=Persistent browser for Developer automation and manual use
Exec={} %U
Terminal=false
Categories=Development;WebBrowser;
"#,
        helper.display()
    );
    write_atomic(&desktop, entry.as_bytes())?;

    let manual_entry = format!(
        r#"[Desktop Entry]
Type=Application
Name=Developer Browser ({instance}) - Manual Sign-In
Comment=Use the same persistent Developer Browser profile without remote debugging for user-assisted authentication
Exec={} --manual-login %U
Terminal=true
Categories=Development;WebBrowser;
"#,
        helper.display()
    );
    write_atomic(&manual_desktop, manual_entry.as_bytes())?;

    Ok(Some(profile))
}

fn materialize_engineering_runtime(
    environment: &Environment,
    prerequisites: &Prerequisites,
    paths: &Paths,
    instance: &str,
) -> Result<()> {
    if environment.platform != Platform::LinuxSystemd {
        return Ok(());
    }
    if embedded::MCPLS.is_empty() {
        bail!("Linux release payload carries no mcpls binary");
    }
    if embedded::OCTOFS.is_empty() || embedded::TERMINAL_BUNDLE.is_empty() {
        bail!("Linux release payload carries no Octofs/interactive-terminal runtime");
    }

    install_node_engineering_tools(prerequisites, paths)?;
    let node_bin = paths.config_dir.join("tools/node/node_modules/.bin");
    let chrome_devtools_mcp = node_bin.join("chrome-devtools-mcp");
    let browser_profile = reconcile_browser_launcher(environment, instance, &chrome_devtools_mcp)?;

    let pyright = node_bin.join("pyright");
    let pyright_langserver = node_bin.join("pyright-langserver");
    let status = Command::new(&pyright)
        .arg("--version")
        .status()
        .with_context(|| format!("cannot execute {}", pyright.display()))?;
    if !status.success() {
        bail!(
            "Developer Python LSP requires working packaged Pyright at {}",
            pyright.display()
        );
    }

    let tools_bin = paths.config_dir.join("tools/bin");
    fs::create_dir_all(&tools_bin)?;
    let mcpls = tools_bin.join("mcpls");
    write_executable(&mcpls, embedded::MCPLS, 0o755)?;
    let octofs = tools_bin.join("octofs");
    write_executable(&octofs, embedded::OCTOFS, 0o755)?;

    let terminal_root = paths.config_dir.join("tools/terminal");
    if terminal_root.exists() {
        fs::remove_dir_all(&terminal_root)
            .with_context(|| format!("cannot replace {}", terminal_root.display()))?;
    }
    fs::create_dir_all(&terminal_root)?;
    let terminal_archive = paths.config_dir.join("tools/terminal.tar.gz");
    write_atomic(&terminal_archive, embedded::TERMINAL_BUNDLE)?;
    let status = Command::new("tar")
        .args(["-xzf"])
        .arg(&terminal_archive)
        .arg("-C")
        .arg(&terminal_root)
        .status()
        .context("cannot extract packaged interactive-terminal runtime")?;
    if !status.success() {
        bail!("cannot extract packaged interactive-terminal runtime");
    }
    fs::remove_file(&terminal_archive)?;
    let terminal_node = terminal_root.join("developer-node");
    let terminal_entry = terminal_root.join("dist/index.js");
    let terminal_pty = terminal_root.join("node_modules/node-pty/build/Release/pty.node");
    if !terminal_node.is_file() || !terminal_entry.is_file() || !terminal_pty.is_file() {
        bail!("packaged interactive-terminal runtime is incomplete");
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&terminal_node, fs::Permissions::from_mode(0o755))?;
    }

    // Older installations may contain a copied rustup component binary here. Such a copy
    // cannot resolve the toolchain-private librustc_driver and shadows the owner's working
    // rustup proxy because tools/bin appears on the Runner PATH. The current runtime does not
    // own a rust-analyzer binary, so converge the instance by removing that obsolete copy.
    remove_obsolete_rust_analyzer(&tools_bin)?;

    let rust_analyzer = environment.home.join(".cargo/bin/rust-analyzer");
    let status = Command::new(&rust_analyzer)
        .arg("--version")
        .status()
        .with_context(|| format!("cannot execute {}", rust_analyzer.display()))?;
    if !status.success() {
        bail!(
            "Developer Rust LSP requires a working rustup rust-analyzer proxy at {}",
            rust_analyzer.display()
        );
    }

    for skill in embedded::SKILL_FILES {
        let relative = skill.path.trim_start_matches('/');
        if relative.is_empty()
            || relative
                .split('/')
                .any(|part| part.is_empty() || part == "." || part == "..")
        {
            bail!("packaged skill path {:?} is invalid", skill.path);
        }
        write_atomic(&paths.config_dir.join("skills").join(relative), skill.bytes)?;
    }

    let mcpls_config = paths.config_dir.join("tools/mcpls.toml");
    let mcpls_bytes = mcpls_server_config(&rust_analyzer, &pyright_langserver)?;
    write_atomic(&mcpls_config, &mcpls_bytes)?;

    let runtime_path = paths.config_dir.join("runtime.json");
    let existing = match fs::read(&runtime_path) {
        Ok(bytes) => serde_json::from_slice::<Value>(&bytes)
            .with_context(|| format!("{} is invalid", runtime_path.display()))?,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => json!({}),
        Err(error) => return Err(error.into()),
    };
    let mut servers = existing
        .get("servers")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    // Keep the configured provider artifact identity. Replacing an owner's valid
    // CLI with a different installation makes a healthy GitNexus index stale.
    // The packaged default is still installed/updated in place for normal instances.
    servers.entry("gitnexus".to_string()).or_insert_with(|| {
        json!({
            "command": node_bin.join("gitnexus"),
            "args": ["mcp"],
            "env": {}
        })
    });
    if let Some(gitnexus) = servers.get_mut("gitnexus").and_then(Value::as_object_mut) {
        gitnexus.insert("lifecycle".into(), Value::String("release".into()));
        gitnexus.insert(
            "execution_binding".into(),
            Value::String("repository".into()),
        );
    }
    servers.insert(
        "shrimp".into(),
        json!({
            "lifecycle": "release",
            "execution_binding": "repository",
            "command": node_bin.join("mcp-shrimp-task-manager"),
            "args": [],
            "env": {
                "DATA_DIR": ".developer/planner",
                "TEMPLATES_USE": "en"
            },
            "tools": [
                "list_tasks",
                "get_task_detail",
                "split_tasks",
                "update_task",
                "execute_task",
                "verify_task",
                "delete_task"
            ]
        }),
    );
    servers.insert(
        "lsp".into(),
        json!({
            "lifecycle": "release",
            "execution_binding": "repository",
            "command": mcpls,
            "args": ["--config", mcpls_config],
            "env": {}
        }),
    );
    servers.insert(
        "octofs".into(),
        json!({
            "lifecycle": "release",
            "execution_binding": "host",
            "command": octofs,
            "args": ["mcp"],
            "env": {},
            "tools": ["view", "text_editor", "batch_edit", "extract_lines"]
        }),
    );
    servers.insert(
        "terminal".into(),
        json!({
            "lifecycle": "release",
            "execution_binding": "repository",
            "command": terminal_node,
            "args": [terminal_entry],
            "env": {
                "MCP_DISABLED_TOOLS": "shell_execute,process_get_execution,shell_set_default_workdir,list_execution_outputs,read_execution_output,delete_execution_outputs,get_cleanup_suggestions,perform_auto_cleanup,command_history_query"
            },
            "tools": ["terminal_operate", "terminal_list", "terminal_get_info", "terminal_close"]
        }),
    );
    if browser_profile.is_some() {
        servers.insert(
            BROWSER_SERVER.into(),
            json!({
                "lifecycle": "release",
                "execution_binding": "host",
                "command": format!("/usr/local/bin/developer-browser-mcp-{instance}"),
                "args": [],
                "env": {}
            }),
        );
    } else {
        servers.remove(BROWSER_SERVER);
    }

    let mut default_servers = merge_unique_strings(
        existing.get("default_servers"),
        &["gitnexus", "shrimp", "lsp", "octofs", "terminal"],
    );
    let mut default_skills =
        merge_unique_strings(existing.get("default_skills"), &["engineering-workflow"]);
    let mut projects = existing
        .get("projects")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    if browser_profile.is_none() {
        default_servers = remove_string(Some(&default_servers), BROWSER_SERVER);
        default_skills = remove_string(Some(&default_skills), BROWSER_SERVER);
        for project in projects.values_mut().filter_map(Value::as_object_mut) {
            let project_servers = remove_string(project.get("servers"), BROWSER_SERVER);
            let project_skills = remove_string(project.get("skills"), BROWSER_SERVER);
            project.insert("servers".into(), project_servers);
            project.insert("skills".into(), project_skills);
        }
    }

    let runtime = json!({
        "servers": servers,
        "default_servers": default_servers,
        "default_skills": default_skills,
        "projects": projects,
    });
    let mut bytes = serde_json::to_vec_pretty(&runtime)?;
    bytes.push(b'\n');
    write_atomic(&runtime_path, &bytes)
}

pub fn install(
    environment: &Environment,
    prerequisites: &Prerequisites,
    paths: &Paths,
    plan: &Plan,
    tunnel_token: &str,
) -> Result<PathBuf> {
    paths
        .write_secret(&paths.tunnel_token, tunnel_token)
        .context("cannot store the Tunnel credential")?;
    materialize_engineering_runtime(environment, prerequisites, paths, &plan.instance)
        .context("cannot materialize the Developer engineering runtime")?;
    terminal::line(&format!(
        "Installing Runner/Tunnel services for instance {}.",
        plan.instance
    ));
    let runner = match environment.platform {
        Platform::LinuxSystemd => install_linux(
            environment,
            prerequisites,
            paths,
            &plan.instance,
            plan.network_namespace.as_deref(),
            plan.network_namespace_unit.as_deref(),
        ),
        Platform::Termux => {
            if plan.network_namespace.is_some() || plan.network_namespace_unit.is_some() {
                bail!("network namespaces are a Linux/systemd-only host constraint");
            }
            install_termux(environment, prerequisites, paths, &plan.instance)
        }
    }?;
    Ok(runner)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linux_units_preserve_network_namespace_for_runner_and_tunnel() {
        let environment = Environment {
            platform: Platform::LinuxSystemd,
            architecture: "x86_64",
            owner: "root".into(),
            home: PathBuf::from("/root"),
            prefix: PathBuf::new(),
            root: true,
        };
        let prerequisites = Prerequisites {
            node_bin: PathBuf::from("/usr/bin"),
            git_bin: PathBuf::from("/usr/bin"),
            cloudflared: PathBuf::from("/usr/local/bin/cloudflared"),
        };
        let (runner, tunnel) = linux_units(
            &environment,
            &prerequisites,
            Some("isolatednet"),
            Some("runtime-netns.service"),
        )
        .unwrap();
        assert!(runner.contains("Requires=runtime-netns.service"));
        assert!(runner.contains("Type=notify"));
        assert!(tunnel.contains("Type=notify"));
        assert!(runner.contains("ExecStart=/usr/bin/ip netns exec isolatednet "));
        assert!(tunnel.contains("ExecStart=/usr/bin/ip netns exec isolatednet "));
        assert!(!tunnel.contains("TUNNEL_TRANSPORT_PROTOCOL"));
        assert!(runner.contains("KillMode=process"));
        assert!(runner.contains("Restart=always"));
        assert!(tunnel.contains("Restart=always"));
        assert!(runner.contains("GIT_TERMINAL_PROMPT=0"));
        assert!(runner.contains("GIT_CONFIG_KEY_0=credential.https://github.com.helper"));
        assert!(runner.contains(" git-credential --config-dir "));
    }

    #[test]
    fn obsolete_instance_rust_analyzer_is_removed() {
        let root = std::env::temp_dir().join(format!(
            "repository-runtime-stale-rust-analyzer-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let stale = root.join("rust-analyzer");
        std::fs::write(&stale, b"legacy").unwrap();
        remove_obsolete_rust_analyzer(&root).unwrap();
        assert!(!stale.exists());
        remove_obsolete_rust_analyzer(&root).unwrap();
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn mcpls_config_uses_rustup_and_packaged_pyright() {
        let bytes = mcpls_server_config(
            Path::new("/home/dev/.cargo/bin/rust-analyzer"),
            Path::new("/home/dev/.config/repository-runtime/instances/developer/tools/node/node_modules/.bin/pyright-langserver"),
        )
        .unwrap();
        let text = String::from_utf8(bytes).unwrap();
        assert!(text.contains("command = \"/home/dev/.cargo/bin/rust-analyzer\""));
        assert!(text.contains("language_id = \"rust\""));
        assert!(text.contains("language_id = \"python\""));
        assert!(text.contains("pyright-langserver"));
        assert!(text.contains("args = [\"--stdio\"]"));
        assert!(text.contains("**/*.pyi"));
    }

    #[test]
    fn browser_launchers_preserve_profile_and_choose_attach_or_start() {
        let profile =
            Path::new("/home/dev/.local/share/repository-runtime/browser/developer/chrome-profile");
        let script = browser_launcher(
            "/usr/bin/google-chrome",
            profile,
            "dev",
            Path::new("/home/dev"),
        );
        assert!(script.contains(r#"if [ "${1:-}" = "--manual-login" ]"#));
        assert!(script.contains("Developer Browser profile is already in use"));
        assert!(script.contains("/usr/bin/setpriv --reuid=\"$browser_user\""));
        assert!(script.contains("--remote-debugging-port=0"));
        assert!(script.contains("refusing override"));
        assert!(script.contains("/proc/$pid/cmdline"));

        let lifecycle = browser_mcp_launcher(
            Path::new("/tools/chrome-devtools-mcp"),
            Path::new("/usr/local/bin/developer-browser-developer"),
            profile,
        );
        assert!(lifecycle.contains("--auto-connect --user-data-dir"));
        assert!(lifecycle.contains("\"$browser_launcher\" about:blank"));
        assert!(lifecycle.contains("rm -f \"$profile/DevToolsActivePort\""));
        assert!(lifecycle.contains("/proc/$pid/cmdline"));
        assert!(lifecycle.contains("/devtools/browser/*"));
        assert!(lifecycle.contains("sleep 0.1"));
        assert!(!lifecycle.contains("--executable-path"));
        assert!(!lifecycle.contains("--remote-debugging-pipe"));
        assert!(!lifecycle.contains("kill -9"));
        assert!(!lifecycle.contains("9222"));
    }

    #[test]
    fn service_instances_are_disjoint() {
        assert_eq!(runner_service("alpha"), "repository-runner@alpha.service");
        assert_eq!(tunnel_service("beta"), "repository-tunnel@beta.service");
    }
}
