//! One lazily started, sandboxed browser for the Linux Runner's persistent profile.
//! Chrome uses one private, explicit loopback DevTools port that is never published through ingress.
use anyhow::{Context, Result, bail};
use std::{
    fs,
    net::{Ipv4Addr, TcpListener},
    path::{Path, PathBuf},
    process::Stdio,
    sync::OnceLock,
};
use tokio::{
    process::{Child, Command},
    sync::Mutex,
};

pub(crate) const VIEWPORT_WIDTH: u32 = 390;
pub(crate) const VIEWPORT_HEIGHT: u32 = 844;
pub(crate) const VIEWPORT_DEVICE_SCALE_FACTOR: u32 = 1;

struct Browser {
    profile: PathBuf,
    endpoint: String,
    child: Option<Child>,
}
const BROWSER_UNIT: &str = "developer-browser.service";
const INSTALLED_INSTANCE: &str = "/var/lib/developer/instance";
static BROWSER: OnceLock<Mutex<Option<Browser>>> = OnceLock::new();
fn state() -> &'static Mutex<Option<Browser>> {
    BROWSER.get_or_init(|| Mutex::new(None))
}

pub(crate) async fn endpoint() -> Result<String> {
    let mut state = state().lock().await;
    let browser = state
        .as_mut()
        .context("BROWSER_NOT_STARTED: use the Developer browser provider")?;
    if let Some(child) = &mut browser.child && child.try_wait()?.is_some() {
        bail!("BROWSER_EXITED: retry the Developer browser provider; inspect browser/chrome.log")
    }
    Ok(browser.endpoint.clone())
}

// The root bridge already exists for the updater. Use it to put the same Chrome
// process in its own systemd cgroup, outside the Runner's stop/restart boundary.
async fn start_managed(config: &Path, args: &[String]) -> Result<()> {
    fn quote(value: &str) -> String {
        format!("'{}'", value.replace('\'', "'\"'\"'"))
    }
    let keys = config.join("root-ssh");
    let mut command = format!(
        "systemd-run --quiet --collect --unit={BROWSER_UNIT} --uid=developer --gid=developer --property=Type=exec --property=UMask=0077 --property=PrivateTmp=yes -- /usr/bin/google-chrome-stable"
    );
    for arg in args {
        command.push(' ');
        command.push_str(&quote(arg));
    }
    let output = Command::new("/usr/bin/ssh")
        .args(["-F", "/dev/null", "-o", "BatchMode=yes", "-o", "IdentitiesOnly=yes",
            "-o", "StrictHostKeyChecking=yes", "-o", "GlobalKnownHostsFile=/dev/null"])
        .arg(format!("-oUserKnownHostsFile={}", keys.join("known_hosts").display()))
        .arg("-i").arg(keys.join("id_ed25519"))
        .args(["root@127.0.0.1", &command])
        .kill_on_drop(true).output().await?;
    if !output.status.success() {
        bail!("BROWSER_START_FAILED: Developer root bridge could not start {BROWSER_UNIT}: {}",
            String::from_utf8_lossy(&output.stderr).trim());
    }
    Ok(())
}

async fn managed_endpoint(profile: &Path) -> Result<Option<String>> {
    let output = Command::new("systemctl")
        .args(["show", "--property=MainPID", "--value", BROWSER_UNIT])
        .output().await?;
    if !output.status.success() {
        bail!("BROWSER_STATUS_FAILED: cannot inspect {BROWSER_UNIT}");
    }
    let pid: u32 = String::from_utf8(output.stdout)?.trim().parse()?;
    if pid == 0 { return Ok(None); }
    let cmdline = fs::read(format!("/proc/{pid}/cmdline"))?;
    let args: Vec<_> = std::str::from_utf8(&cmdline)?.split('\0').collect();
    let expected_profile = format!("--user-data-dir={}", profile.display());
    if !args.contains(&expected_profile.as_str()) || !args.contains(&"--remote-debugging-address=127.0.0.1") {
        bail!("BROWSER_INSTANCE_MISMATCH: managed Chrome has a different profile or listener");
    }
    let port: u16 = args.iter().find_map(|arg| arg.strip_prefix("--remote-debugging-port="))
        .context("managed Chrome has no DevTools port")?.parse()?;
    if port == 0 { bail!("managed Chrome has an invalid DevTools port"); }
    Ok(Some(format!("http://127.0.0.1:{port}")))
}

pub(crate) async fn existing_endpoint(config: &Path) -> Result<String> {
    if config != Path::new(INSTALLED_INSTANCE) { return endpoint().await; }
    let profile = crate::resource_resolver::Resolver::new(config).browser_profile()?.path;
    managed_endpoint(&profile).await?.context("BROWSER_NOT_STARTED: use the Developer browser provider")
}

fn available_loopback_port() -> Result<u16> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
    let port = listener.local_addr()?.port();
    if port == 0 {
        bail!("BROWSER_CDP_INVALID: operating system returned port zero")
    }
    Ok(port)
}

pub(crate) fn viewport_metrics() -> serde_json::Value {
    serde_json::json!({
        "width": VIEWPORT_WIDTH,
        "height": VIEWPORT_HEIGHT,
        "deviceScaleFactor": VIEWPORT_DEVICE_SCALE_FACTOR,
        "mobile": false,
        "screenWidth": VIEWPORT_WIDTH,
        "screenHeight": VIEWPORT_HEIGHT,
        "positionX": 0,
        "positionY": 0,
        "dontSetVisibleSize": false
    })
}

pub(crate) async fn ensure(config: &Path) -> Result<String> {
    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
    let profile = crate::resource_resolver::Resolver::new(config)
        .browser_profile()?
        .path;
    let mut current = state().lock().await;
    let managed = config == Path::new(INSTALLED_INSTANCE);
    if managed && let Some(endpoint) = managed_endpoint(&profile).await? {
        *current = Some(Browser { profile, endpoint: endpoint.clone(), child: None });
        return Ok(endpoint);
    }
    if let Some(browser) = current.as_mut() {
        if browser.profile != profile {
            bail!("BROWSER_INSTANCE_MISMATCH: refusing a second profile")
        }
        if let Some(child) = &mut browser.child && child.try_wait()?.is_none() {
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
    let port = available_loopback_port()?;
    let endpoint = format!("http://127.0.0.1:{port}");
    let mut args = [
            "--ozone-platform=headless",
            "--remote-debugging-address=127.0.0.1",
            "--no-first-run",
            "--no-default-browser-check",
        ].map(str::to_owned).to_vec();
    args.push(format!("--remote-debugging-port={port}"));
    args.push(format!("--user-data-dir={}", profile.display()));
    let settings = crate::execution_target::InstanceSettings::load(config)?;
    if settings.network.mode == crate::network::NetworkMode::Manual {
        let proxy = crate::network::browser_proxy_policy(config)?;
        args.push(format!("--proxy-server={}", proxy.server));
        args.push(format!("--proxy-bypass-list={}", proxy.bypass));
    } else {
        args.push("--no-proxy-server".into());
    }
    let mut child = if managed {
        start_managed(config, &args).await?;
        None
    } else { Some(Command::new("/usr/bin/google-chrome-stable").args(&args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(log)
        .kill_on_drop(true)
        .spawn()
        .context(
            "BROWSER_START_FAILED: install the Google Chrome Stable Linux system dependency",
        )?) };
    let timeout = crate::core::runtime_config::RuntimeConfig::load(config)?
        .task_policy
        .child_call_timeout_secs;
    let client = reqwest::Client::builder().no_proxy().build()?;
    let ready = tokio::time::timeout(std::time::Duration::from_secs(timeout), async {
        loop {
            if let Ok(response) = client.get(format!("{endpoint}/json/version")).send().await
                && let Ok(response) = response.error_for_status()
                && let Ok(value) = response.json::<serde_json::Value>().await
                && let Some(websocket) = value["webSocketDebuggerUrl"].as_str()
            {
                let socket = reqwest::Url::parse(websocket)?;
                let origin = reqwest::Url::parse(&endpoint)?;
                if socket.scheme() != "ws"
                    || socket.host_str() != Some("127.0.0.1")
                    || socket.port() != origin.port()
                    || !socket.path().starts_with("/devtools/browser/")
                {
                    bail!("BROWSER_CDP_INVALID: unexpected browser WebSocket authority")
                }
                return Ok::<_, anyhow::Error>(endpoint.clone());
            }
            if let Some(child) = &mut child && let Some(status) = child.try_wait()? {
                bail!("BROWSER_START_FAILED: Chrome exited ({status:?}); inspect browser/chrome.log");
            }
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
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
            let first_pid = state().lock().await.as_ref().unwrap().child.as_ref().unwrap().id();
            assert_eq!(ensure(&root).await.unwrap(), first);
            assert_eq!(state().lock().await.as_ref().unwrap().child.as_ref().unwrap().id(), first_pid);
            let mut first_socket = socket(&first).await;
            let expires = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() + 86400;
            cdp(&mut first_socket, 1, "Storage.setCookies", serde_json::json!({"cookies":[{"name":"developer_profile_fixture","value":"retained","domain":"localhost","path":"/","expires":expires}]})).await;
            first_socket.send(tokio_tungstenite::tungstenite::Message::Text("{\"id\":2,\"method\":\"Browser.close\"}".into())).await.unwrap();
            state().lock().await.as_mut().unwrap().child.as_mut().unwrap().wait().await.unwrap();
            let second = ensure(&root).await.unwrap();
            assert_ne!(state().lock().await.as_ref().unwrap().child.as_ref().unwrap().id(), first_pid);
            let mut second_socket = socket(&second).await;
            let cookies = cdp(&mut second_socket, 3, "Storage.getCookies", serde_json::json!({})).await;
            assert!(cookies["cookies"].as_array().unwrap().iter().any(|cookie| cookie["name"] == "developer_profile_fixture" && cookie["value"] == "retained"));
            second_socket.send(tokio_tungstenite::tungstenite::Message::Text("{\"id\":4,\"method\":\"Browser.close\"}".into())).await.unwrap();
            let mut browser = state().lock().await.take().unwrap();
            browser.child.as_mut().unwrap().wait().await.unwrap();
        }).await.expect("managed browser fixture exceeded provider startup policy");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn browser_uses_a_nonzero_loopback_port_and_canonical_viewport() {
        assert_ne!(available_loopback_port().unwrap(), 0);
        assert_eq!(VIEWPORT_WIDTH, 390);
        assert_eq!(VIEWPORT_HEIGHT, 844);
        assert_eq!(VIEWPORT_DEVICE_SCALE_FACTOR, 1);
    }
}
