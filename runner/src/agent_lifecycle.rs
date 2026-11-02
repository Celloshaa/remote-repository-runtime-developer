//! Native Windows Agent lifecycle control.
//!
//! The Windows Agent remains the repository runtime owner. This module adds only the host
//! lifecycle boundary around it: current-user startup, authenticated local IPC, an
//! Agent-owned native cloudflared child, explicit Tunnel reconnect, Agent restart, and an
//! optional Service Control Manager host. Repository leases and durable managed-execution
//! state remain owned by their existing modules.

#[cfg(any(windows, test))]
use std::path::Path;
#[cfg(windows)]
use std::path::PathBuf;

#[cfg(windows)]
use anyhow::Context;
#[cfg(any(windows, test))]
use anyhow::{Result, bail};
#[cfg(any(windows, test))]
use serde::{Deserialize, Serialize};

#[cfg(windows)]
const CONTROL_TOKEN_FILE: &str = "agent-control.dpapi";
#[cfg(windows)]
const CONTROL_FRAME_LIMIT: usize = 16 * 1024;

#[cfg(any(windows, test))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum ControlAction {
    Status,
    ReconnectTunnel,
    RestartAgent,
    NetworkStatus,
    NetworkApply,
    NetworkTest,
    ConnectionHealth,
    CloudflareProfiles,
    CloudflareProfileActivate,
    RemoteAccessApply,
}

#[cfg(any(windows, test))]
impl ControlAction {
    #[cfg(windows)]
    fn name(self) -> &'static str {
        match self {
            Self::Status => "status",
            Self::ReconnectTunnel => "reconnect_tunnel",
            Self::RestartAgent => "restart_agent",
            Self::NetworkStatus => "network_status",
            Self::NetworkApply => "network_apply",
            Self::NetworkTest => "network_test",
            Self::ConnectionHealth => "connection_health",
            Self::CloudflareProfiles => "cloudflare_profiles",
            Self::CloudflareProfileActivate => "cloudflare_profile_activate",
            Self::RemoteAccessApply => "remote_access_apply",
        }
    }
}

#[cfg(windows)]
#[derive(Debug, Serialize, Deserialize)]
struct ControlRequest {
    token: String,
    action: ControlAction,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    network: Option<crate::network::NetworkMutation>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    remote: Option<crate::remote_access::RemoteAccessMutation>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    profile_id: Option<String>,
}

#[cfg(windows)]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum TunnelState {
    Running,
    Stopped,
    Failed,
    NotConfigured,
}

#[cfg(windows)]
#[derive(Debug, Clone, Serialize, Deserialize)]
struct TunnelSnapshot {
    state: TunnelState,
    #[serde(skip_serializing_if = "Option::is_none")]
    pid: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    message: Option<String>,
}

#[cfg(windows)]
#[derive(Debug, Clone, Serialize, Deserialize)]
struct AgentSnapshot {
    state: String,
    pid: u32,
    release_version: String,
    lease_count: usize,
    running_jobs: usize,
    startup_at_sign_in: bool,
    service_mode: bool,
    tunnel: TunnelSnapshot,
}

#[cfg(windows)]
#[derive(Debug, Default, Serialize, Deserialize)]
struct ControlResponse {
    ok: bool,
    action: String,
    message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    status: Option<AgentSnapshot>,
    #[serde(skip_serializing_if = "Option::is_none")]
    network: Option<crate::network::NetworkSnapshot>,
    #[serde(skip_serializing_if = "Option::is_none")]
    network_test: Option<crate::network::NetworkTestResult>,
    #[serde(skip_serializing_if = "Option::is_none")]
    connection_health: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    cloudflare_profiles: Option<crate::remote_access::CloudflareProfilesSnapshot>,
}

#[cfg(any(windows, test))]
fn windows_quote_argument(value: &str) -> Result<String> {
    if value.contains(['\r', '\n', '\0']) {
        bail!("Windows startup argument contains an invalid control character");
    }
    let mut result = String::from("\"");
    let mut backslashes = 0usize;
    for character in value.chars() {
        match character {
            '\\' => backslashes += 1,
            '"' => {
                result.extend(std::iter::repeat_n('\\', backslashes * 2 + 1));
                result.push('"');
                backslashes = 0;
            }
            _ => {
                result.extend(std::iter::repeat_n('\\', backslashes));
                backslashes = 0;
                result.push(character);
            }
        }
    }
    result.extend(std::iter::repeat_n('\\', backslashes * 2));
    result.push('"');
    Ok(result)
}

#[cfg(any(windows, test))]
fn startup_command(executable: &Path, config_dir: &Path) -> Result<String> {
    Ok(format!(
        "{} serve --config-dir {}",
        windows_quote_argument(&executable.to_string_lossy())?,
        windows_quote_argument(&config_dir.to_string_lossy())?
    ))
}

#[cfg(any(windows, test))]
fn token_matches(expected: &str, actual: &str) -> bool {
    if expected.len() != actual.len() {
        return false;
    }
    expected
        .as_bytes()
        .iter()
        .zip(actual.as_bytes())
        .fold(0u8, |different, (left, right)| different | (left ^ right))
        == 0
}

#[cfg(windows)]
mod windows {
    use super::*;

    use std::ffi::{OsStr, c_void};
    use std::fs;
    use std::io::{self, Read as _};
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::process::CommandExt;
    use std::process::{Command as StdCommand, Stdio};
    use std::ptr;
    use std::sync::atomic::{AtomicPtr, Ordering};
    use std::sync::{Arc, Mutex, OnceLock};

    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::windows::named_pipe::{ClientOptions, NamedPipeServer, ServerOptions};
    use tokio_util::sync::CancellationToken;
    use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS, WIN32_ERROR};
    use windows_sys::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, KEY_SET_VALUE, REG_OPTION_NON_VOLATILE, REG_SZ, RRF_RT_REG_SZ,
        RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegGetValueW, RegOpenKeyExW, RegSetValueExW,
    };
    use windows_sys::Win32::System::Services::{
        RegisterServiceCtrlHandlerExW, SERVICE_ACCEPT_SHUTDOWN, SERVICE_ACCEPT_STOP,
        SERVICE_CONTROL_SHUTDOWN, SERVICE_CONTROL_STOP, SERVICE_RUNNING, SERVICE_START_PENDING,
        SERVICE_STATUS, SERVICE_STATUS_HANDLE, SERVICE_STOP_PENDING, SERVICE_STOPPED,
        SERVICE_TABLE_ENTRYW, SERVICE_WIN32_OWN_PROCESS, SetServiceStatus,
        StartServiceCtrlDispatcherW,
    };
    use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;

    use crate::contract::RELEASE_VERSION;
    use crate::server::Runner;

    const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
    const STARTUP_PREFIX: &str = "Developer.Agent.";
    const PIPE_PREFIX: &str = r"\\.\pipe\OpenAI.Developer.Agent.";
    const WINDOWS_CONTROL: &str = "windows-control";
    const WINDOWS_STARTUP: &str = "windows-startup";
    const WINDOWS_SERVICE: &str = "windows-service";
    const WINDOWS_NETWORK: &str = "windows-network";
    const RESTART_HELPER: &str = "__windows-agent-restart";
    const CONFIG_DIR: &str = "--config-dir";
    const WAIT_PID: &str = "--wait-pid";

    struct RegistryKey(HKEY);

    impl Drop for RegistryKey {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    RegCloseKey(self.0);
                }
            }
        }
    }

    fn wide(value: &OsStr) -> Vec<u16> {
        value.encode_wide().chain(std::iter::once(0)).collect()
    }

    fn registry_error(code: WIN32_ERROR, context: &'static str) -> anyhow::Error {
        anyhow::anyhow!("{context}: Windows error {code}")
    }

    fn startup_value_name(slug: &str) -> String {
        format!("{STARTUP_PREFIX}{slug}")
    }

    fn create_run_key(access: u32) -> Result<RegistryKey> {
        let subkey = wide(OsStr::new(RUN_KEY));
        let mut key = ptr::null_mut();
        let code = unsafe {
            RegCreateKeyExW(
                HKEY_CURRENT_USER,
                subkey.as_ptr(),
                0,
                ptr::null(),
                REG_OPTION_NON_VOLATILE,
                access,
                ptr::null(),
                &mut key,
                ptr::null_mut(),
            )
        };
        if code != ERROR_SUCCESS {
            return Err(registry_error(
                code,
                "cannot create current-user startup registry key",
            ));
        }
        Ok(RegistryKey(key))
    }

    fn open_run_key(access: u32) -> Result<Option<RegistryKey>> {
        let subkey = wide(OsStr::new(RUN_KEY));
        let mut key = ptr::null_mut();
        let code =
            unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, access, &mut key) };
        if code == ERROR_FILE_NOT_FOUND {
            return Ok(None);
        }
        if code != ERROR_SUCCESS {
            return Err(registry_error(
                code,
                "cannot open current-user startup registry key",
            ));
        }
        Ok(Some(RegistryKey(key)))
    }

    fn read_startup_value(value_name: &str) -> Result<Option<String>> {
        let subkey = wide(OsStr::new(RUN_KEY));
        let name = wide(OsStr::new(value_name));
        let mut bytes = 0u32;
        let code = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                subkey.as_ptr(),
                name.as_ptr(),
                RRF_RT_REG_SZ,
                ptr::null_mut(),
                ptr::null_mut(),
                &mut bytes,
            )
        };
        if code == ERROR_FILE_NOT_FOUND {
            return Ok(None);
        }
        if code != ERROR_SUCCESS {
            return Err(registry_error(code, "cannot inspect current-user startup"));
        }
        if bytes < 2 {
            return Ok(Some(String::new()));
        }
        let mut data = vec![0u8; bytes as usize];
        let code = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                subkey.as_ptr(),
                name.as_ptr(),
                RRF_RT_REG_SZ,
                ptr::null_mut(),
                data.as_mut_ptr().cast(),
                &mut bytes,
            )
        };
        if code != ERROR_SUCCESS {
            return Err(registry_error(code, "cannot read current-user startup"));
        }
        data.truncate(bytes as usize);
        let units = data
            .chunks_exact(2)
            .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
            .take_while(|unit| *unit != 0)
            .collect::<Vec<_>>();
        String::from_utf16(&units)
            .map(Some)
            .context("current-user startup command is not valid UTF-16")
    }

    fn expected_startup(config_dir: &Path) -> Result<(String, String)> {
        let install = crate::observability::install(config_dir)?;
        if !crate::lease::is_slug(&install.slug) {
            bail!("install.json contains an invalid Runner slug");
        }
        let executable = std::env::current_exe().context("cannot locate Developer Agent")?;
        let command = startup_command(&executable, config_dir)?;
        // Microsoft documents the Run value command line as limited to 260 characters.
        if command.encode_utf16().count() > 260 {
            bail!("Developer Agent startup command exceeds the Windows Run-key command limit");
        }
        Ok((startup_value_name(&install.slug), command))
    }

    fn startup_registered(config_dir: &Path) -> Result<bool> {
        let (name, expected) = expected_startup(config_dir)?;
        Ok(read_startup_value(&name)?.as_deref() == Some(expected.as_str()))
    }

    fn install_startup(config_dir: &Path) -> Result<()> {
        let (name, command) = expected_startup(config_dir)?;
        let key = create_run_key(KEY_SET_VALUE)?;
        let name = wide(OsStr::new(&name));
        let value = wide(OsStr::new(&command));
        let bytes = (value.len() * std::mem::size_of::<u16>()) as u32;
        let code = unsafe {
            RegSetValueExW(
                key.0,
                name.as_ptr(),
                0,
                REG_SZ,
                value.as_ptr().cast(),
                bytes,
            )
        };
        if code != ERROR_SUCCESS {
            return Err(registry_error(
                code,
                "cannot register Developer Agent at sign-in",
            ));
        }
        Ok(())
    }

    fn remove_startup(config_dir: &Path) -> Result<()> {
        let install = crate::observability::install(config_dir)?;
        let name = wide(OsStr::new(&startup_value_name(&install.slug)));
        let Some(key) = open_run_key(KEY_SET_VALUE)? else {
            return Ok(());
        };
        let code = unsafe { RegDeleteValueW(key.0, name.as_ptr()) };
        if code != ERROR_SUCCESS && code != ERROR_FILE_NOT_FOUND {
            return Err(registry_error(
                code,
                "cannot remove Developer Agent startup",
            ));
        }
        Ok(())
    }

    fn control_token_path(config_dir: &Path) -> PathBuf {
        config_dir.join(CONTROL_TOKEN_FILE)
    }

    fn load_or_create_control_token(config_dir: &Path) -> Result<String> {
        let path = control_token_path(config_dir);
        match fs::read(&path) {
            Ok(protected) => {
                let plaintext = crate::platform::unprotect_secret(&protected)
                    .context("cannot decrypt Developer Agent control token")?;
                let token = String::from_utf8(plaintext)
                    .context("Developer Agent control token is not valid UTF-8")?;
                if token.len() < 32 {
                    bail!("Developer Agent control token is invalid");
                }
                return Ok(token);
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => {
                return Err(error).with_context(|| format!("cannot read {}", path.display()));
            }
        }

        fs::create_dir_all(config_dir)?;
        let token = format!(
            "{}{}",
            uuid::Uuid::new_v4().simple(),
            uuid::Uuid::new_v4().simple()
        );
        let protected = crate::platform::protect_secret(token.as_bytes())
            .context("cannot protect Developer Agent control token")?;
        let temporary = config_dir.join(format!(
            ".{CONTROL_TOKEN_FILE}.{}.tmp",
            uuid::Uuid::new_v4().simple()
        ));
        fs::write(&temporary, protected)
            .with_context(|| format!("cannot write {}", temporary.display()))?;
        crate::platform::replace_file(&temporary, &path)
            .with_context(|| format!("cannot install {}", path.display()))?;
        Ok(token)
    }

    fn pipe_name(slug: &str) -> Result<String> {
        if !crate::lease::is_slug(slug) {
            bail!("invalid Runner slug for Developer Agent IPC");
        }
        Ok(format!("{PIPE_PREFIX}{slug}"))
    }

    struct TunnelManager {
        config_dir: PathBuf,
        child: Option<crate::platform::OwnedChild>,
        last_error: Option<String>,
    }

    impl TunnelManager {
        fn new(config_dir: PathBuf) -> Self {
            Self {
                config_dir,
                child: None,
                last_error: None,
            }
        }

        fn binary(&self) -> Option<PathBuf> {
            crate::resource_resolver::Resolver::new(&self.config_dir)
                .component(
                    "component.remote-access.cloudflared",
                    "remote-access",
                    None,
                    "cloudflared",
                )
                .map(|resource| resource.path)
        }

        fn protected_token_file(&self) -> PathBuf {
            self.config_dir
                .join(crate::remote_access::TUNNEL_SECRET_FILE)
        }

        fn legacy_token_file(&self) -> PathBuf {
            self.config_dir.join("tunnel.token")
        }

        fn configured(&self) -> bool {
            self.binary().is_some()
                && (self.protected_token_file().is_file() || self.legacy_token_file().is_file())
        }

        fn protected_token(&self) -> Result<Option<String>> {
            let path = self.protected_token_file();
            if !path.is_file() {
                return Ok(None);
            }
            let protected =
                fs::read(&path).with_context(|| format!("cannot read {}", path.display()))?;
            let token = String::from_utf8(crate::platform::unprotect_secret(&protected)?)
                .context("Cloudflare Tunnel credential is not valid UTF-8")?
                .trim()
                .to_string();
            if token.is_empty() {
                bail!("Cloudflare Tunnel credential is empty");
            }
            Ok(Some(token))
        }

        fn refresh(&mut self) {
            let Some(child) = self.child.as_mut() else {
                return;
            };
            match child.try_wait() {
                Ok(Some(status)) => {
                    self.last_error = Some(format!("cloudflared exited with {status}"));
                    self.child = None;
                }
                Ok(None) => {}
                Err(error) => {
                    self.last_error = Some(format!("cannot inspect cloudflared: {error}"));
                    self.child = None;
                }
            }
        }

        fn start(&mut self) -> Result<()> {
            self.refresh();
            if self.child.is_some() {
                return Ok(());
            }
            if !self.configured() {
                bail!("native cloudflared is not configured for this Developer instance");
            }
            let binary = self
                .binary()
                .context("Developer-managed cloudflared component is unavailable")?;
            let proxy = crate::network::tunnel_edge_proxy(&self.config_dir)?;
            let mut command = StdCommand::new(&binary);
            command.args(["tunnel", "--no-autoupdate", "--metrics", "127.0.0.1:0"]);
            // Manual mode is explicit owner intent for both Developer HTTP and the
            // Agent-owned Tunnel. The packaged cloudflared carries Developer's pinned
            // edge-dialer patch; stock cloudflared proxy behavior is not assumed here.
            // Force HTTP/2 because the explicit edge proxy carries TCP CONNECT/SOCKS5,
            // while Direct/System modes retain cloudflared's normal protocol selection.
            if proxy.is_some() {
                command.args(["--protocol", "http2"]);
            }
            command.arg("run");
            if let Some(proxy) = proxy {
                command.env("TUNNEL_EDGE_PROXY", proxy);
            }
            if let Some(token) = self.protected_token()? {
                // Cloudflare officially supports TUNNEL_TOKEN. Keep the credential out of
                // process arguments and protect it with DPAPI at rest.
                command.env("TUNNEL_TOKEN", token);
            } else {
                // Compatibility only for existing pre-Phase-12 Preview installations. A
                // successful remote-access commit removes this plaintext-at-rest file.
                command.arg("--token-file").arg(self.legacy_token_file());
            }
            command
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null());
            match crate::platform::spawn_owned_child(&mut command) {
                Ok(child) => {
                    self.child = Some(child);
                    self.last_error = None;
                    Ok(())
                }
                Err(error) => {
                    self.last_error = Some(format!("{error:#}"));
                    Err(error).context("cannot start native cloudflared")
                }
            }
        }

        fn reconnect(&mut self) -> Result<()> {
            self.refresh();
            if let Some(child) = self.child.as_mut() {
                child
                    .terminate_tree()
                    .context("cannot stop existing cloudflared process tree")?;
                child
                    .wait()
                    .context("cannot wait for cloudflared to stop")?;
                self.child = None;
            }
            self.start()
        }

        fn snapshot(&mut self) -> TunnelSnapshot {
            self.refresh();
            if !self.configured() {
                return TunnelSnapshot {
                    state: TunnelState::NotConfigured,
                    pid: None,
                    message: Some(
                        "Native cloudflared is not installed/configured for this instance.".into(),
                    ),
                };
            }
            if let Some(child) = self.child.as_ref() {
                return TunnelSnapshot {
                    state: TunnelState::Running,
                    pid: Some(child.id()),
                    message: None,
                };
            }
            if let Some(message) = &self.last_error {
                return TunnelSnapshot {
                    state: TunnelState::Failed,
                    pid: None,
                    message: Some(message.clone()),
                };
            }
            TunnelSnapshot {
                state: TunnelState::Stopped,
                pid: None,
                message: Some("Native cloudflared is stopped.".into()),
            }
        }
    }

    pub(crate) struct Host {
        control_task: tokio::task::JoinHandle<()>,
        _tunnel: Arc<Mutex<TunnelManager>>,
    }

    impl Drop for Host {
        fn drop(&mut self) {
            self.control_task.abort();
        }
    }

    impl Host {
        pub(crate) fn start(
            runner: Arc<Runner>,
            shutdown: CancellationToken,
            service_mode: bool,
        ) -> Result<Self> {
            let pipe = pipe_name(&runner.slug)?;
            // Claim the per-instance singleton before touching mutable lifecycle material or
            // starting any Agent-owned child. A concurrent loser cannot rotate the control token
            // or briefly launch a duplicate cloudflared process.
            let first_server = create_pipe_server(&pipe, true)
                .context("cannot create Developer Agent local control pipe")?;
            let token = load_or_create_control_token(&runner.config_dir)?;
            let tunnel = Arc::new(Mutex::new(TunnelManager::new(runner.config_dir.clone())));
            {
                let mut manager = tunnel
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                if let Err(error) = manager.start() {
                    // Local Desktop/IPC must remain usable while Edge/Tunnel is unavailable.
                    eprintln!("native cloudflared is not ready: {error:#}");
                }
            }

            let task_tunnel = Arc::clone(&tunnel);
            let control_task = tokio::spawn(async move {
                if let Err(error) = control_loop(
                    first_server,
                    pipe,
                    token,
                    runner,
                    task_tunnel,
                    shutdown,
                    service_mode,
                )
                .await
                {
                    eprintln!("Developer Agent local control failed: {error:#}");
                }
            });
            Ok(Self {
                control_task,
                _tunnel: tunnel,
            })
        }
    }

    fn create_pipe_server(pipe: &str, first: bool) -> io::Result<NamedPipeServer> {
        let mut options = ServerOptions::new();
        options
            .first_pipe_instance(first)
            .reject_remote_clients(true);
        options.create(pipe)
    }

    async fn control_loop(
        mut server: NamedPipeServer,
        pipe: String,
        token: String,
        runner: Arc<Runner>,
        tunnel: Arc<Mutex<TunnelManager>>,
        shutdown: CancellationToken,
        service_mode: bool,
    ) -> Result<()> {
        loop {
            tokio::select! {
                _ = shutdown.cancelled() => return Ok(()),
                connected = server.connect() => connected.context("cannot accept local control connection")?,
            }

            let connected = server;
            server = create_pipe_server(&pipe, false)
                .context("cannot create next Developer Agent local control pipe")?;
            let expected_token = token.clone();
            let request_runner = Arc::clone(&runner);
            let request_tunnel = Arc::clone(&tunnel);
            let request_shutdown = shutdown.clone();
            tokio::spawn(async move {
                if let Err(error) = handle_control_connection(
                    connected,
                    expected_token,
                    request_runner,
                    request_tunnel,
                    request_shutdown,
                    service_mode,
                )
                .await
                {
                    eprintln!("Developer Agent local control request failed: {error:#}");
                }
            });
        }
    }

    async fn read_frame<T>(stream: &mut T) -> Result<Vec<u8>>
    where
        T: AsyncReadExt + Unpin,
    {
        let mut header = [0u8; 4];
        stream
            .read_exact(&mut header)
            .await
            .context("cannot read local control frame length")?;
        let length = u32::from_le_bytes(header) as usize;
        if length == 0 || length > CONTROL_FRAME_LIMIT {
            bail!("Developer Agent local control frame is outside the allowed size");
        }
        let mut body = vec![0u8; length];
        stream
            .read_exact(&mut body)
            .await
            .context("cannot read local control frame")?;
        Ok(body)
    }

    async fn write_frame<T>(stream: &mut T, body: &[u8]) -> Result<()>
    where
        T: AsyncWriteExt + Unpin,
    {
        if body.is_empty() || body.len() > CONTROL_FRAME_LIMIT {
            bail!("Developer Agent local control response is outside the allowed size");
        }
        stream
            .write_all(&(body.len() as u32).to_le_bytes())
            .await
            .context("cannot write local control frame length")?;
        stream
            .write_all(body)
            .await
            .context("cannot write local control frame")?;
        stream
            .flush()
            .await
            .context("cannot flush local control response")
    }

    fn snapshot(
        runner: &Runner,
        tunnel: &Arc<Mutex<TunnelManager>>,
        service_mode: bool,
    ) -> AgentSnapshot {
        let tunnel = tunnel
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .snapshot();
        let running_jobs =
            crate::core::runtime_config::RuntimeConfig::load_or_default(&runner.config_dir)
                .ok()
                .map(|config| {
                    config
                        .projects
                        .values()
                        .filter_map(|project| std::fs::canonicalize(&project.repository).ok())
                        .filter_map(|repository| {
                            crate::host_job::statuses(&runner.config_dir, &repository).ok()
                        })
                        .flatten()
                        .filter(|status| matches!(status, crate::host_job::Status::Running { .. }))
                        .count()
                })
                .unwrap_or(0);
        AgentSnapshot {
            state: "ready".into(),
            pid: std::process::id(),
            release_version: RELEASE_VERSION.into(),
            lease_count: runner.leases.len(),
            running_jobs,
            startup_at_sign_in: startup_registered(&runner.config_dir).unwrap_or(false),
            service_mode,
            tunnel,
        }
    }

    async fn apply_remote_access(
        runner: &Arc<Runner>,
        tunnel: &Arc<Mutex<TunnelManager>>,
        service_mode: bool,
        action: ControlAction,
        remote: crate::remote_access::RemoteAccessMutation,
    ) -> Result<ControlResponse> {
        let previous_origin = crate::observability::install(&runner.config_dir)
            .ok()
            .and_then(|install| install.public_origin);
        let config_dir = runner.config_dir.clone();
        let slug = runner.slug.clone();
        let listen = runner.listen().to_string();
        let prepared = tokio::task::spawn_blocking(move || {
            crate::remote_access::prepare(&config_dir, &remote, &slug, &listen)
        })
        .await
        .context("remote-access commit worker failed")?;
        match prepared {
            Err(error) => Ok(ControlResponse {
                ok: false,
                action: action.name().into(),
                message: format!("Remote access was not changed: {error:#}"),
                status: Some(snapshot(runner, tunnel, service_mode)),
                ..Default::default()
            }),
            Ok(prepared) => {
                let activate = runner.set_public_origin(Some(prepared.public_origin().to_string()));
                let reconnect = if activate.is_ok() {
                    let reconnect_tunnel = Arc::clone(tunnel);
                    tokio::task::spawn_blocking(move || {
                        let mut manager = reconnect_tunnel
                            .lock()
                            .unwrap_or_else(|poisoned| poisoned.into_inner());
                        manager.reconnect()
                    })
                    .await
                    .context("remote-access Tunnel worker failed")?
                } else {
                    activate
                };
                match reconnect {
                    Ok(()) => {
                        prepared.commit();
                        Ok(ControlResponse {
                            ok: true,
                            action: action.name().into(),
                            message: "Remote access moved to the selected Cloudflare profile without restarting the Agent or repository leases. Previous provider resources were left untouched for rollback/cleanup review.".into(),
                            status: Some(snapshot(runner, tunnel, service_mode)),
                            cloudflare_profiles: Some(crate::remote_access::profiles(&runner.config_dir)?),
                            ..Default::default()
                        })
                    }
                    Err(error) => {
                        let rollback = prepared.rollback();
                        let _ = runner.set_public_origin(previous_origin);
                        let rollback_tunnel = Arc::clone(tunnel);
                        let _ = tokio::task::spawn_blocking(move || {
                            let mut manager = rollback_tunnel
                                .lock()
                                .unwrap_or_else(|poisoned| poisoned.into_inner());
                            manager.reconnect()
                        })
                        .await;
                        let message = match rollback {
                            Ok(()) => format!(
                                "Remote access could not be activated and the previous local configuration was restored: {error:#}"
                            ),
                            Err(rollback_error) => format!(
                                "Remote access activation failed and automatic local rollback also failed; restart Developer before making further remote-access changes. Activation: {error:#}; rollback: {rollback_error:#}"
                            ),
                        };
                        Ok(ControlResponse {
                            ok: false,
                            action: action.name().into(),
                            message,
                            status: Some(snapshot(runner, tunnel, service_mode)),
                            ..Default::default()
                        })
                    }
                }
            }
        }
    }

    async fn handle_control_connection(
        mut stream: NamedPipeServer,
        expected_token: String,
        runner: Arc<Runner>,
        tunnel: Arc<Mutex<TunnelManager>>,
        shutdown: CancellationToken,
        service_mode: bool,
    ) -> Result<()> {
        let body = read_frame(&mut stream).await?;
        let request: ControlRequest =
            serde_json::from_slice(&body).context("invalid Developer Agent control request")?;
        let mut restart_after_response = false;

        let response = if !token_matches(&expected_token, &request.token) {
            ControlResponse {
                ok: false,
                action: request.action.name().into(),
                message: "Developer Agent control authentication failed.".into(),
                ..Default::default()
            }
        } else {
            match request.action {
                ControlAction::Status => ControlResponse {
                    ok: true,
                    action: request.action.name().into(),
                    message: "Developer Agent is ready.".into(),
                    status: Some(snapshot(&runner, &tunnel, service_mode)),
                    ..Default::default()
                },
                ControlAction::ReconnectTunnel => {
                    let reconnect_tunnel = Arc::clone(&tunnel);
                    let reconnect = tokio::task::spawn_blocking(move || {
                        let mut manager = reconnect_tunnel
                            .lock()
                            .unwrap_or_else(|poisoned| poisoned.into_inner());
                        manager.reconnect()
                    })
                    .await
                    .context("Tunnel reconnect worker failed")?;
                    match reconnect {
                        Ok(()) => ControlResponse {
                            ok: true,
                            action: request.action.name().into(),
                            message: "Tunnel reconnected without changing repository leases.".into(),
                            status: Some(snapshot(&runner, &tunnel, service_mode)),
                            ..Default::default()
                        },
                        Err(error) => ControlResponse {
                            ok: false,
                            action: request.action.name().into(),
                            message: format!("Tunnel reconnect failed: {error:#}"),
                            status: Some(snapshot(&runner, &tunnel, service_mode)),
                            ..Default::default()
                        },
                    }
                }
                ControlAction::RestartAgent if service_mode => ControlResponse {
                    ok: false,
                    action: request.action.name().into(),
                    message: "This Agent is hosted by Windows Service Control Manager; restart it through SCM so service ownership remains authoritative.".into(),
                    status: Some(snapshot(&runner, &tunnel, service_mode)),
                    ..Default::default()
                },
                ControlAction::RestartAgent => match spawn_restart_helper(&runner.config_dir) {
                    Ok(()) => {
                        restart_after_response = true;
                        ControlResponse {
                            ok: true,
                            action: request.action.name().into(),
                            message: "Agent restart requested. Live repository leases will close; durable managed jobs keep running on their captured targets.".into(),
                            status: Some(snapshot(&runner, &tunnel, service_mode)),
                            ..Default::default()
                        }
                    }
                    Err(error) => ControlResponse {
                        ok: false,
                        action: request.action.name().into(),
                        message: format!("Agent restart could not be prepared: {error:#}"),
                        status: Some(snapshot(&runner, &tunnel, service_mode)),
                        ..Default::default()
                    },
                },
                ControlAction::NetworkStatus => match crate::network::snapshot(&runner.config_dir) {
                    Ok(network) => ControlResponse {
                        ok: true,
                        action: request.action.name().into(),
                        message: "Network settings loaded from this PC.".into(),
                        network: Some(network),
                        ..Default::default()
                    },
                    Err(error) => ControlResponse {
                        ok: false,
                        action: request.action.name().into(),
                        message: format!("Network settings could not be read: {error:#}"),
                        ..Default::default()
                    },
                },
                ControlAction::NetworkApply => {
                    let result = request
                        .network
                        .context("network_apply requires a network settings payload")
                        .and_then(|mutation| crate::network::apply_local(&runner.config_dir, mutation));
                    match result {
                        Ok(network) => ControlResponse {
                            ok: true,
                            action: request.action.name().into(),
                            message: "Application HTTP proxy settings updated. Tunnel transport and running repository leases were not restarted.".into(),
                            network: Some(network),
                            ..Default::default()
                        },
                        Err(error) => ControlResponse {
                            ok: false,
                            action: request.action.name().into(),
                            message: format!("Network settings were not changed: {error:#}"),
                            ..Default::default()
                        },
                    }
                }
                ControlAction::NetworkTest => ControlResponse {
                    ok: true,
                    action: request.action.name().into(),
                    message: "Network diagnostics completed without changing settings.".into(),
                    network_test: Some(crate::network::test(&runner.config_dir).await),
                    ..Default::default()
                },
                ControlAction::ConnectionHealth => {
                    match crate::observability::owner_connection_health(
                        &runner.config_dir,
                        &runner.slug,
                    )
                    .await
                    {
                        Ok(connection_health) => ControlResponse {
                            ok: true,
                            action: request.action.name().into(),
                            message: "Connection health loaded from the shared Developer Edge projection.".into(),
                            connection_health: Some(connection_health),
                            ..Default::default()
                        },
                        Err(error) => ControlResponse {
                            ok: false,
                            action: request.action.name().into(),
                            message: format!("Connection health is unavailable: {error:#}"),
                            ..Default::default()
                        },
                    }
                }
                ControlAction::CloudflareProfiles => match crate::remote_access::profiles(&runner.config_dir) {
                    Ok(profiles) => ControlResponse {
                        ok: true,
                        action: request.action.name().into(),
                        message: "Cloudflare profiles loaded from this Windows account.".into(),
                        cloudflare_profiles: Some(profiles),
                        ..Default::default()
                    },
                    Err(error) => ControlResponse {
                        ok: false,
                        action: request.action.name().into(),
                        message: format!("Cloudflare profiles are unavailable: {error:#}"),
                        ..Default::default()
                    },
                },
                ControlAction::CloudflareProfileActivate => {
                    let Some(profile_id) = request.profile_id.as_deref() else {
                        return Err(anyhow::anyhow!(
                            "cloudflare_profile_activate requires profile_id"
                        ));
                    };
                    match crate::remote_access::mutation_for_profile(&runner.config_dir, profile_id) {
                        Ok(remote) => {
                            apply_remote_access(
                                &runner,
                                &tunnel,
                                service_mode,
                                request.action,
                                remote,
                            )
                            .await?
                        }
                        Err(error) => ControlResponse {
                            ok: false,
                            action: request.action.name().into(),
                            message: format!("Cloudflare profile was not activated: {error:#}"),
                            ..Default::default()
                        },
                    }
                }
                ControlAction::RemoteAccessApply => {
                    let Some(remote) = request.remote else {
                        return Err(anyhow::anyhow!(
                            "remote_access_apply requires a provisioned remote-access payload"
                        ));
                    };
                    apply_remote_access(
                        &runner,
                        &tunnel,
                        service_mode,
                        request.action,
                        remote,
                    )
                    .await?
                }
            }
        };

        let encoded = serde_json::to_vec(&response)?;
        let write_result = write_frame(&mut stream, &encoded).await;
        if restart_after_response {
            // The replacement helper is already waiting for this PID. Even if the requesting
            // Desktop disconnects before reading the acknowledgement, complete the requested
            // restart instead of leaving that helper orphaned behind a still-running Agent.
            shutdown.cancel();
        }
        write_result
    }

    fn spawn_restart_helper(config_dir: &Path) -> Result<()> {
        let executable = std::env::current_exe().context("cannot locate Developer Agent")?;
        let mut command = StdCommand::new(executable);
        command
            .arg(RESTART_HELPER)
            .arg(CONFIG_DIR)
            .arg(config_dir)
            .arg(WAIT_PID)
            .arg(std::process::id().to_string())
            .creation_flags(CREATE_NO_WINDOW)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        command
            .spawn()
            .context("cannot start Developer Agent restart helper")?;
        Ok(())
    }

    fn run_restart_helper(arguments: &[String]) -> Result<()> {
        if arguments.len() != 4 || arguments[0] != CONFIG_DIR || arguments[2] != WAIT_PID {
            bail!("invalid Developer Agent restart-helper arguments");
        }
        let config_dir = PathBuf::from(&arguments[1]);
        let pid = arguments[3]
            .parse::<u32>()
            .context("restart-helper PID is invalid")?;
        crate::platform::wait_process_exit(pid)?;
        let executable = std::env::current_exe().context("cannot locate Developer Agent")?;
        let mut command = StdCommand::new(executable);
        command
            .arg("serve")
            .arg(CONFIG_DIR)
            .arg(config_dir)
            .creation_flags(CREATE_NO_WINDOW)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        command
            .spawn()
            .context("cannot start replacement Developer Agent")?;
        Ok(())
    }

    async fn control_request(
        config_dir: &Path,
        action: ControlAction,
        network: Option<crate::network::NetworkMutation>,
        remote: Option<crate::remote_access::RemoteAccessMutation>,
    ) -> Result<ControlResponse> {
        let install = crate::observability::install(config_dir)?;
        let pipe = pipe_name(&install.slug)?;
        let protected = fs::read(control_token_path(config_dir))
            .context("Developer Agent control token is unavailable; start the Agent first")?;
        let token = String::from_utf8(crate::platform::unprotect_secret(&protected)?)
            .context("Developer Agent control token is invalid")?;
        let request = serde_json::to_vec(&ControlRequest {
            token,
            action,
            network,
            remote,
            profile_id: None,
        })?;
        let mut client = ClientOptions::new()
            .open(&pipe)
            .with_context(|| format!("cannot connect to Developer Agent pipe {pipe}"))?;
        write_frame(&mut client, &request).await?;
        let response = read_frame(&mut client).await?;
        serde_json::from_slice(&response).context("invalid Developer Agent control response")
    }

    pub(crate) async fn apply_owner_credentials(
        config_dir: &Path,
        remote: crate::remote_access::RemoteAccessMutation,
    ) -> Result<()> {
        let response = control_request(
            config_dir,
            ControlAction::RemoteAccessApply,
            None,
            Some(remote),
        )
        .await?;
        if !response.ok {
            bail!("Remote credential update failed; previous identity was retained");
        }
        Ok(())
    }

    fn run_control_cli(config_dir: PathBuf, action: &str) -> Result<()> {
        let action = match action {
            "status" => ControlAction::Status,
            "reconnect-tunnel" => ControlAction::ReconnectTunnel,
            "restart-agent" => ControlAction::RestartAgent,
            _ => bail!("windows-control action must be status, reconnect-tunnel, or restart-agent"),
        };
        let runtime = tokio::runtime::Runtime::new()?;
        let response = runtime.block_on(control_request(&config_dir, action, None, None))?;
        println!("{}", serde_json::to_string_pretty(&response)?);
        if !response.ok {
            bail!("{}", response.message);
        }
        Ok(())
    }

    fn run_network_cli(config_dir: PathBuf, action: &str) -> Result<()> {
        let (action, network) = match action {
            "show" => (ControlAction::NetworkStatus, None),
            "test" => (ControlAction::NetworkTest, None),
            "apply" => {
                let mut input = String::new();
                io::stdin()
                    .read_to_string(&mut input)
                    .context("cannot read network settings from stdin")?;
                let mutation: crate::network::NetworkMutation =
                    serde_json::from_str(&input).context("invalid network settings JSON")?;
                (ControlAction::NetworkApply, Some(mutation))
            }
            _ => bail!("windows-network action must be show, test, or apply"),
        };
        let runtime = tokio::runtime::Runtime::new()?;
        let response = runtime.block_on(control_request(&config_dir, action, network, None))?;
        println!("{}", serde_json::to_string_pretty(&response)?);
        if !response.ok {
            bail!("{}", response.message);
        }
        Ok(())
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct PackageChannel {
        state_root: String,
        #[serde(default)]
        slug: Option<String>,
        #[serde(default)]
        preferred_port: Option<u16>,
        #[serde(default)]
        display_name: Option<String>,
    }

    fn valid_state_root(value: &str) -> bool {
        !value.is_empty()
            && value.len() <= 80
            && value != "."
            && value != ".."
            && value.bytes().all(|byte| {
                byte.is_ascii_alphanumeric() || matches!(byte, b' ' | b'-' | b'_' | b'.')
            })
            && !value.contains(['/', '\\'])
    }

    pub(crate) fn run_package_startup() -> Result<()> {
        let executable = std::env::current_exe()
            .context("cannot locate packaged Developer Agent startup executable")?;
        let package_root = executable
            .parent()
            .context("packaged Developer Agent startup executable has no parent directory")?;
        let channel_path = package_root.join("channel.json");
        let channel: PackageChannel = serde_json::from_slice(
            &fs::read(&channel_path)
                .with_context(|| format!("cannot read {}", channel_path.display()))?,
        )
        .with_context(|| format!("{} is invalid", channel_path.display()))?;
        if !valid_state_root(&channel.state_root) {
            bail!("packaged Developer release channel state root is invalid");
        }
        if channel
            .slug
            .as_deref()
            .is_some_and(|slug| !crate::lease::is_slug(slug))
        {
            bail!("packaged Developer release channel slug is invalid");
        }
        if channel.preferred_port == Some(0) {
            bail!("packaged Developer release channel listener port is invalid");
        }
        if channel
            .display_name
            .as_deref()
            .is_some_and(|name| name.trim().is_empty() || name.len() > 80)
        {
            bail!("packaged Developer release channel display name is invalid");
        }

        let local_app_data = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .context("LOCALAPPDATA is not available for packaged Developer Agent startup")?;
        let config_dir = local_app_data.join(channel.state_root).join("instance");
        if !config_dir.join("install.json").is_file() {
            // The Desktop owns first-run local instance creation. Startup before first launch is
            // therefore a valid no-op rather than a failed installation.
            return Ok(());
        }

        let runner = package_root.join("repository-runner.exe");
        if !runner.is_file() {
            bail!("packaged Developer Agent runtime is missing repository-runner.exe");
        }
        let mut command = StdCommand::new(runner);
        command
            .arg("serve")
            .arg(CONFIG_DIR)
            .arg(config_dir)
            .creation_flags(CREATE_NO_WINDOW)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        command
            .spawn()
            .context("cannot start packaged Developer Agent")?;
        Ok(())
    }

    fn parse_config_action<'a>(
        arguments: &'a [String],
        usage: &'static str,
    ) -> Result<(PathBuf, &'a str)> {
        if arguments.len() != 3 || arguments[0] != CONFIG_DIR {
            bail!(usage);
        }
        Ok((PathBuf::from(&arguments[1]), arguments[2].as_str()))
    }

    pub(crate) fn is_cli(arguments: &[String]) -> bool {
        arguments.first().is_some_and(|command| {
            matches!(
                command.as_str(),
                WINDOWS_CONTROL
                    | WINDOWS_STARTUP
                    | WINDOWS_SERVICE
                    | WINDOWS_NETWORK
                    | RESTART_HELPER
            )
        })
    }

    pub(crate) fn run_cli(mut arguments: Vec<String>) -> Result<()> {
        let command = arguments.remove(0);
        match command.as_str() {
            WINDOWS_CONTROL => {
                let (config_dir, action) = parse_config_action(
                    &arguments,
                    "usage: repository-runner windows-control --config-dir <dir> <status|reconnect-tunnel|restart-agent>",
                )?;
                run_control_cli(config_dir, action)
            }
            WINDOWS_NETWORK => {
                let (config_dir, action) = parse_config_action(
                    &arguments,
                    "usage: repository-runner windows-network --config-dir <dir> <show|test|apply>",
                )?;
                run_network_cli(config_dir, action)
            }
            WINDOWS_STARTUP => {
                let (config_dir, action) = parse_config_action(
                    &arguments,
                    "usage: repository-runner windows-startup --config-dir <dir> <install|remove|status>",
                )?;
                match action {
                    "install" => {
                        install_startup(&config_dir)?;
                        println!("registered");
                    }
                    "remove" => {
                        remove_startup(&config_dir)?;
                        println!("removed");
                    }
                    "status" => {
                        println!(
                            "{}",
                            if startup_registered(&config_dir)? {
                                "registered"
                            } else {
                                "not-registered"
                            }
                        );
                    }
                    _ => bail!("windows-startup action must be install, remove, or status"),
                }
                Ok(())
            }
            WINDOWS_SERVICE => {
                if arguments.len() != 2 || arguments[0] != CONFIG_DIR {
                    bail!("usage: repository-runner windows-service --config-dir <dir>");
                }
                rustls::crypto::aws_lc_rs::default_provider()
                    .install_default()
                    .map_err(|_| anyhow::anyhow!("Rustls crypto provider is already installed"))?;
                run_service(PathBuf::from(&arguments[1]))
            }
            RESTART_HELPER => run_restart_helper(&arguments),
            _ => unreachable!("is_cli filtered Windows lifecycle command"),
        }
    }

    struct ServiceContext {
        config_dir: PathBuf,
        service_name: String,
    }

    static SERVICE_CONTEXT: OnceLock<ServiceContext> = OnceLock::new();
    static SERVICE_SHUTDOWN: OnceLock<CancellationToken> = OnceLock::new();
    static SERVICE_STATUS_HANDLE_VALUE: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());

    fn service_name(config_dir: &Path) -> Result<String> {
        let install = crate::observability::install(config_dir)?;
        if !crate::lease::is_slug(&install.slug) {
            bail!("install.json contains an invalid Runner slug");
        }
        Ok(format!("DeveloperAgent-{}", install.slug))
    }

    fn report_service_status(state: u32, controls: u32, exit_code: u32) {
        let handle = SERVICE_STATUS_HANDLE_VALUE.load(Ordering::Acquire) as SERVICE_STATUS_HANDLE;
        if handle.is_null() {
            return;
        }
        let status = SERVICE_STATUS {
            dwServiceType: SERVICE_WIN32_OWN_PROCESS,
            dwCurrentState: state,
            dwControlsAccepted: controls,
            dwWin32ExitCode: exit_code,
            dwServiceSpecificExitCode: 0,
            dwCheckPoint: 0,
            dwWaitHint: 0,
        };
        unsafe {
            SetServiceStatus(handle, &status);
        }
    }

    unsafe extern "system" fn service_control(
        control: u32,
        _event_type: u32,
        _event_data: *mut c_void,
        _context: *mut c_void,
    ) -> u32 {
        if matches!(control, SERVICE_CONTROL_STOP | SERVICE_CONTROL_SHUTDOWN) {
            report_service_status(SERVICE_STOP_PENDING, 0, 0);
            if let Some(shutdown) = SERVICE_SHUTDOWN.get() {
                shutdown.cancel();
            }
        }
        0
    }

    unsafe extern "system" fn service_main(
        _argument_count: u32,
        _arguments: *mut windows_sys::core::PWSTR,
    ) {
        let Some(context) = SERVICE_CONTEXT.get() else {
            return;
        };
        let service_name = wide(OsStr::new(&context.service_name));
        let handle = unsafe {
            RegisterServiceCtrlHandlerExW(service_name.as_ptr(), Some(service_control), ptr::null())
        };
        if handle.is_null() {
            return;
        }
        SERVICE_STATUS_HANDLE_VALUE.store(handle.cast(), Ordering::Release);
        report_service_status(SERVICE_START_PENDING, 0, 0);

        let shutdown = CancellationToken::new();
        if SERVICE_SHUTDOWN.set(shutdown.clone()).is_err() {
            report_service_status(SERVICE_STOPPED, 0, 1);
            return;
        }
        let runtime = match tokio::runtime::Runtime::new() {
            Ok(runtime) => runtime,
            Err(error) => {
                eprintln!("Windows service runtime failed: {error}");
                report_service_status(SERVICE_STOPPED, 0, 1);
                return;
            }
        };

        report_service_status(
            SERVICE_RUNNING,
            SERVICE_ACCEPT_STOP | SERVICE_ACCEPT_SHUTDOWN,
            0,
        );
        let result = runtime.block_on(crate::server::serve_with_shutdown(
            context.config_dir.clone(),
            shutdown,
            true,
        ));
        match result {
            Ok(()) => report_service_status(SERVICE_STOPPED, 0, 0),
            Err(error) => {
                eprintln!("Developer Agent Windows service failed: {error:#}");
                report_service_status(SERVICE_STOPPED, 0, 1);
            }
        }
    }

    fn run_service(config_dir: PathBuf) -> Result<()> {
        let service_name = service_name(&config_dir)?;
        SERVICE_CONTEXT
            .set(ServiceContext {
                config_dir,
                service_name: service_name.clone(),
            })
            .map_err(|_| anyhow::anyhow!("Windows service context was already initialized"))?;

        let mut name = wide(OsStr::new(&service_name));
        let mut table = [
            SERVICE_TABLE_ENTRYW {
                lpServiceName: name.as_mut_ptr(),
                lpServiceProc: Some(service_main),
            },
            SERVICE_TABLE_ENTRYW::default(),
        ];
        if unsafe { StartServiceCtrlDispatcherW(table.as_mut_ptr()) } == 0 {
            return Err(io::Error::last_os_error()).context(
                "cannot connect Developer Agent to Windows Service Control Manager; this entrypoint must be launched by SCM",
            );
        }
        Ok(())
    }
}

#[cfg(windows)]
pub(crate) use windows::{Host, apply_owner_credentials, is_cli, run_cli, run_package_startup};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn control_actions_have_stable_wire_names() {
        for (action, expected) in [
            (ControlAction::Status, "\"status\""),
            (ControlAction::ReconnectTunnel, "\"reconnect_tunnel\""),
            (ControlAction::RestartAgent, "\"restart_agent\""),
            (ControlAction::NetworkStatus, "\"network_status\""),
            (ControlAction::NetworkApply, "\"network_apply\""),
            (ControlAction::NetworkTest, "\"network_test\""),
            (ControlAction::ConnectionHealth, "\"connection_health\""),
            (ControlAction::CloudflareProfiles, "\"cloudflare_profiles\""),
            (
                ControlAction::CloudflareProfileActivate,
                "\"cloudflare_profile_activate\"",
            ),
            (ControlAction::RemoteAccessApply, "\"remote_access_apply\""),
        ] {
            assert_eq!(serde_json::to_string(&action).unwrap(), expected);
        }
    }

    #[test]
    fn token_comparison_requires_exact_value_and_length() {
        assert!(token_matches("abc123", "abc123"));
        assert!(!token_matches("abc123", "abc124"));
        assert!(!token_matches("abc123", "abc1234"));
    }

    #[test]
    fn startup_command_quotes_windows_paths_without_shell_expansion() {
        let command = startup_command(
            Path::new(r"C:\Program Files\Developer\Developer.Agent.exe"),
            Path::new(r"C:\Users\A User\AppData\Local\Developer\instances\main"),
        )
        .unwrap();
        assert_eq!(
            command,
            r#""C:\Program Files\Developer\Developer.Agent.exe" serve --config-dir "C:\Users\A User\AppData\Local\Developer\instances\main""#
        );
        assert!(!command.contains("powershell"));
        assert!(!command.contains("cmd.exe"));
    }

    #[test]
    fn windows_argument_quoting_preserves_backslashes_and_quotes() {
        assert_eq!(
            windows_quote_argument("C:\\path with space\\").unwrap(),
            "\"C:\\path with space\\\\\""
        );
        assert_eq!(windows_quote_argument(r#"a"b"#).unwrap(), r#""a\"b""#);
    }
}
