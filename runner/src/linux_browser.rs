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
    use futures_util::{SinkExt, StreamExt};

    async fn cdp(
        socket: &mut tokio_tungstenite::WebSocketStream<
            tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>,
        >,
        id: u64,
        method: &str,
        params: serde_json::Value,
    ) -> serde_json::Value {
        socket
            .send(tokio_tungstenite::tungstenite::Message::Text(
                serde_json::json!({"id":id,"method":method,"params":params})
                    .to_string()
                    .into(),
            ))
            .await
            .unwrap();
        while let Some(message) = socket.next().await {
            let message = message.unwrap();
            if !message.is_text() {
                continue;
            }
            let value: serde_json::Value =
                serde_json::from_str(message.to_text().unwrap()).unwrap();
            if value["id"] == id {
                assert!(
                    value.get("error").is_none(),
                    "synthetic browser fixture command failed"
                );
                return value["result"].clone();
            }
        }
        panic!("browser closed before synthetic fixture response")
    }

    async fn socket(
        endpoint: &str,
    ) -> tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>
    {
        let version: serde_json::Value = reqwest::Client::builder()
            .no_proxy()
            .build()
            .unwrap()
            .get(format!("{endpoint}/json/version"))
            .send()
            .await
            .unwrap()
            .error_for_status()
            .unwrap()
            .json()
            .await
            .unwrap();
        tokio_tungstenite::connect_async(version["webSocketDebuggerUrl"].as_str().unwrap())
            .await
            .unwrap()
            .0
    }

    #[tokio::test]
    async fn managed_browser_reuses_one_process_and_retains_profile_after_restart() {
        let root = std::env::temp_dir().join(format!("developer-browser-{}", uuid::Uuid::new_v4()));
        let runtime = crate::core::runtime_config::RuntimeConfig::default();
        runtime.save(&root).unwrap();
        let mut settings = crate::execution_target::InstanceSettings::default();
        settings.network.mode = crate::network::NetworkMode::Direct;
        settings.save(&root).unwrap();
        // The same configured provider deadline bounds this integration fixture.
        tokio::time::timeout(std::time::Duration::from_secs(runtime.task_policy.child_call_timeout_secs), async {
            let first = ensure(&root).await.unwrap();
            let first_pid = state().lock().await.as_ref().unwrap().child.id();
            assert_eq!(ensure(&root).await.unwrap(), first);
            assert_eq!(state().lock().await.as_ref().unwrap().child.id(), first_pid);
            let mut first_socket = socket(&first).await;
            let expires = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() + 86400;
            cdp(&mut first_socket, 1, "Storage.setCookies", serde_json::json!({"cookies":[{"name":"developer_profile_fixture","value":"retained","domain":"localhost","path":"/","expires":expires}]})).await;
            first_socket.send(tokio_tungstenite::tungstenite::Message::Text("{\"id\":2,\"method\":\"Browser.close\"}".into())).await.unwrap();
            state().lock().await.as_mut().unwrap().child.wait().await.unwrap();
            let second = ensure(&root).await.unwrap();
            assert_ne!(state().lock().await.as_ref().unwrap().child.id(), first_pid);
            let mut second_socket = socket(&second).await;
            let cookies = cdp(&mut second_socket, 3, "Storage.getCookies", serde_json::json!({})).await;
            assert!(cookies["cookies"].as_array().unwrap().iter().any(|cookie| cookie["name"] == "developer_profile_fixture" && cookie["value"] == "retained"));
            second_socket.send(tokio_tungstenite::tungstenite::Message::Text("{\"id\":4,\"method\":\"Browser.close\"}".into())).await.unwrap();
            let mut browser = state().lock().await.take().unwrap();
            browser.child.wait().await.unwrap();
        }).await.expect("managed browser fixture exceeded provider startup policy");
        fs::remove_dir_all(root).unwrap();
    }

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
