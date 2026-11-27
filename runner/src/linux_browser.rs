//! One lazily started, sandboxed browser for the Linux Runner's persistent profile.
//! The DevTools port is chosen by Chrome and never published through ingress.
use anyhow::{Context, Result, bail};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Stdio,
    sync::OnceLock,
};
use tokio::{
    process::{Child, Command},
    sync::Mutex,
};

struct Browser {
    profile: PathBuf,
    endpoint: String,
    child: Child,
}
static BROWSER: OnceLock<Mutex<Option<Browser>>> = OnceLock::new();
fn state() -> &'static Mutex<Option<Browser>> {
    BROWSER.get_or_init(|| Mutex::new(None))
}

pub(crate) async fn endpoint() -> Result<String> {
    let mut state = state().lock().await;
    let browser = state
        .as_mut()
        .context("BROWSER_NOT_STARTED: use the Developer browser provider")?;
    if browser.child.try_wait()?.is_some() {
        bail!("BROWSER_EXITED: retry the Developer browser provider; inspect browser/chrome.log")
    }
    Ok(browser.endpoint.clone())
}

fn port_file_endpoint(bytes: &str) -> Result<String> {
    let mut lines = bytes.lines();
    let port: u16 = lines
        .next()
        .context("Chrome has not published its port")?
        .parse()?;
    let websocket = lines
        .next()
        .context("Chrome has not published its browser socket")?;
    if port == 0
        || !websocket.starts_with("/devtools/browser/")
        || websocket.chars().any(char::is_control)
    {
        bail!("BROWSER_CDP_INVALID: invalid Chrome DevToolsActivePort")
    }
    Ok(format!("http://127.0.0.1:{port}"))
}

pub(crate) async fn ensure(config: &Path) -> Result<String> {
    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
    let profile = crate::resource_resolver::Resolver::new(config)
        .browser_profile()?
        .path;
    let mut current = state().lock().await;
    if let Some(browser) = current.as_mut() {
        if browser.profile != profile {
            bail!("BROWSER_INSTANCE_MISMATCH: refusing a second profile")
        }
        if browser.child.try_wait()?.is_none() {
            return Ok(browser.endpoint.clone());
        }
        *current = None;
    }
    fs::create_dir_all(&profile)?;
    fs::set_permissions(&profile, fs::Permissions::from_mode(0o700))?;
    let browser_root = profile.parent().context("browser profile has no parent")?;
    let log = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .mode(0o600)
        .open(browser_root.join("chrome.log"))?;
    let port_file = profile.join("DevToolsActivePort");
    match fs::remove_file(&port_file) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(e.into()),
    }
    // Register before launch so an early port-file notification cannot be lost.
    let events = crate::platform::DirectoryEvents::new(&profile)?;
    let mut command = Command::new("/usr/bin/google-chrome-stable");
    command
        .args([
            "--headless=new",
            "--remote-debugging-address=127.0.0.1",
            "--remote-debugging-port=0",
            "--no-first-run",
            "--no-default-browser-check",
        ])
        .arg(format!("--user-data-dir={}", profile.display()));
    let settings = crate::execution_target::InstanceSettings::load(config)?;
    if settings.network.mode == crate::network::NetworkMode::Manual {
        let proxy = crate::network::browser_proxy_policy(config)?;
        command
            .arg(format!("--proxy-server={}", proxy.server))
            .arg(format!("--proxy-bypass-list={}", proxy.bypass));
    } else {
        command.arg("--no-proxy-server");
    }
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(log)
        .kill_on_drop(true)
        .spawn()
        .context(
            "BROWSER_START_FAILED: install the Google Chrome Stable Linux system dependency",
        )?;
    let timeout = crate::core::runtime_config::RuntimeConfig::load(config)?
        .task_policy
        .child_call_timeout_secs;
    let ready = tokio::time::timeout(std::time::Duration::from_secs(timeout), async {
        loop {
            if let Ok(bytes) = fs::read_to_string(&port_file) {
                if let Ok(endpoint) = port_file_endpoint(&bytes) {
                    let value: serde_json::Value = reqwest::Client::builder().no_proxy().build()?
                        .get(format!("{endpoint}/json/version")).send().await?.error_for_status()?.json().await?;
                    let websocket = value["webSocketDebuggerUrl"].as_str().context("Chrome CDP has no browser socket")?;
                    let socket = reqwest::Url::parse(websocket)?;
                    let origin = reqwest::Url::parse(&endpoint)?;
                    if socket.scheme() != "ws" || socket.host_str() != Some("127.0.0.1")
                        || socket.port() != origin.port() || !socket.path().starts_with("/devtools/browser/") {
                        bail!("BROWSER_CDP_INVALID: unexpected browser WebSocket authority")
                    }
                    return Ok::<_, anyhow::Error>(endpoint);
                }
            }
            tokio::select! {
                exited = child.wait() => bail!("BROWSER_START_FAILED: Chrome exited ({:?}); inspect browser/chrome.log", exited?),
                changed = events.changed() => changed?,
            }
        }
    }).await.context("BROWSER_START_FAILED: no ready Chrome listener within the configured provider startup deadline; inspect browser/chrome.log")??;
    *current = Some(Browser {
        profile,
        endpoint: ready.clone(),
        child,
    });
    Ok(ready)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn devtools_endpoint_requires_a_browser_socket_and_nonzero_port() {
        assert_eq!(
            port_file_endpoint("32990\n/devtools/browser/nonce\n").unwrap(),
            "http://127.0.0.1:32990"
        );
        for value in [
            "0\n/devtools/browser/a",
            "32990\nhttp://external/",
            "32990",
            "not-a-port\n/devtools/browser/a",
        ] {
            assert!(port_file_endpoint(value).is_err(), "{value}");
        }
    }
}
