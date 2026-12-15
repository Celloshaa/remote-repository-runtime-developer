//! One lazily started, sandboxed browser for the Linux Runner's persistent profile.
//! Chrome uses one private, explicit loopback DevTools port that is never published through ingress.
use anyhow::{Context, Result, bail};
use std::{
    fs,
    net::{Ipv4Addr, TcpListener},
    path::{Path, PathBuf},
    process::Stdio,
    sync::{Arc, OnceLock, Mutex as StdMutex},
    time::Instant,
};
use tokio::{
    process::{Child, Command},
    sync::Mutex,
};

struct Browser {
    config: PathBuf,
    profile: PathBuf,
    endpoint: String,
    child: Option<DisplayChild>,
    observer: super::linux_browser_targets::Observer,
    pages: Arc<StdMutex<super::linux_browser_targets::Pages>>,
}
// A local fixture/development owner must not leave Chrome orphaned when startup
// fails. Installed ownership is the transient systemd service cgroup.
struct DisplayChild(Child);
impl std::ops::Deref for DisplayChild {
    type Target = Child;
    fn deref(&self) -> &Child { &self.0 }
}
impl std::ops::DerefMut for DisplayChild {
    fn deref_mut(&mut self) -> &mut Child { &mut self.0 }
}
impl Drop for DisplayChild {
    fn drop(&mut self) {
        if let Some(pid) = self.0.id() {
            // SAFETY: this child was spawned as leader of its own process group.
            unsafe { libc::kill(-(pid as libc::pid_t), libc::SIGTERM); }
        }
    }
}

const BROWSER_UNIT: &str = "developer-browser.service";
const INSTALLED_INSTANCE: &str = "/var/lib/developer/instance";
static BROWSER: OnceLock<Mutex<Option<Browser>>> = OnceLock::new();

tokio::task_local! { pub(crate) static STARTUP: Startup; }

#[derive(Clone)]
pub(crate) struct Startup {
    started: Instant,
    state: Arc<StdMutex<StartupState>>,
}

#[derive(Default, Debug, serde::Serialize)]
struct StartupState {
    stage: &'static str,
    last_completed: Option<&'static str>,
    decision: Option<&'static str>,
    chrome_pid: Option<u32>,
    provider_pid: Option<u32>,
    recovered_crashpad_pid: Option<u32>,
    profile_lock: Option<&'static str>,
    endpoint_ready: bool,
    targets_enumerated: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct StartupFailure {
    pub(crate) message: String,
    pub(crate) diagnostic: serde_json::Value,
}

impl std::fmt::Display for StartupFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for StartupFailure {}

impl Startup {
    pub(crate) fn new() -> Self {
        Self {
            started: Instant::now(),
            state: Arc::new(StdMutex::new(StartupState {
                stage: "provider_request",
                ..StartupState::default()
            })),
        }
    }

    pub(crate) fn failure(&self, cause: &str) -> StartupFailure {
        let state = self.state.lock().expect("Browser startup state");
        let elapsed_ms = self.started.elapsed().as_millis() as u64;
        let mut diagnostic = serde_json::to_value(&*state).expect("Browser startup diagnostic");
        diagnostic["elapsed_ms"] = elapsed_ms.into();
        diagnostic["code"] = "BROWSER_INITIALIZATION_FAILED".into();
        let message = format!(
            "Browser initialization failed at {} after {elapsed_ms} ms: {cause}",
            state.stage
        );
        eprintln!("BROWSER_STARTUP outcome=failed diagnostic={diagnostic}");
        StartupFailure { message, diagnostic }
    }

    pub(crate) fn ready(&self) {
        self.update(|state| {
            state.last_completed = Some(state.stage);
            state.stage = "provider_ready";
        });
    }

    fn update(&self, update: impl FnOnce(&mut StartupState)) {
        let mut state = self.state.lock().expect("Browser startup state");
        update(&mut state);
        let elapsed_ms = self.started.elapsed().as_millis();
        eprintln!("BROWSER_STARTUP elapsed_ms={elapsed_ms} {state:?}");
    }
}

pub(crate) fn startup_stage(stage: &'static str) {
    startup_update(|state| {
        state.last_completed = Some(state.stage);
        state.stage = stage;
    });
}

fn startup_update(update: impl FnOnce(&mut StartupState)) {
    let _ = STARTUP.try_with(|trace| trace.update(update));
}

pub(crate) fn startup_endpoint_ready() {
    startup_update(|state| state.endpoint_ready = true);
}

pub(crate) fn startup_targets_enumerated() {
    startup_update(|state| state.targets_enumerated = true);
}

pub(crate) fn startup_provider_spawned(pid: Option<u32>) {
    startup_update(|state| state.provider_pid = pid);
}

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
    if profile_roots(&browser.profile)?.len() != 1 {
        bail!("BROWSER_INSTANCE_MISMATCH: expected one Chrome profile owner");
    }
    reconnect(browser).await?;
    Ok(browser.endpoint.clone())
}

// The root bridge already exists for the updater. Put the one persistent-profile
// Chrome process in its own transient systemd cgroup so the Runner can reattach
// without inventing a second browser owner.
async fn start_managed(config: &Path, args: &[String]) -> Result<()> {
    fn quote(value: &str) -> String {
        format!("'{}'", value.replace('\'', "'\"'\"'"))
    }
    let keys = config.join("root-ssh");
    let mut command = format!(
        "systemd-run --quiet --collect --unit={BROWSER_UNIT} --uid=developer --gid=developer --property=Type=exec --property=UMask=0077 --property=PrivateTmp=yes -- /usr/bin/env"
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

async fn stop_managed(config: &Path) -> Result<()> {
    let keys = config.join("root-ssh");
    let output = Command::new("/usr/bin/ssh")
        .args(["-F", "/dev/null", "-o", "BatchMode=yes", "-o", "IdentitiesOnly=yes",
            "-o", "StrictHostKeyChecking=yes", "-o", "GlobalKnownHostsFile=/dev/null"])
        .arg(format!("-oUserKnownHostsFile={}", keys.join("known_hosts").display()))
        .arg("-i").arg(keys.join("id_ed25519"))
        .args(["root@127.0.0.1", &format!("systemctl stop {BROWSER_UNIT}")])
        .kill_on_drop(true).output().await?;
    if !output.status.success() {
        bail!("BROWSER_STOP_FAILED: Developer root bridge could not stop {BROWSER_UNIT}: {}",
            String::from_utf8_lossy(&output.stderr).trim());
    }
    Ok(())
}

async fn managed_endpoint(profile: &Path) -> Result<Option<(u32, String)>> {
    let output = Command::new("systemctl")
        .args(["show", "--property=MainPID", "--value", BROWSER_UNIT])
        .kill_on_drop(true)
        .output().await?;
    if !output.status.success() {
        bail!("BROWSER_STATUS_FAILED: cannot inspect {BROWSER_UNIT}");
    }
    let pid: u32 = String::from_utf8(output.stdout)?.trim().parse()?;
    if pid == 0 { return Ok(None); }
    // The transient unit now owns Chrome directly. Still inspect the sole profile
    // root so a stale or foreign process can never be mistaken for our browser.
    let roots = profile_roots(profile)?;
    if roots.len() != 1 { bail!("BROWSER_INSTANCE_MISMATCH: expected one Chrome profile owner"); }
    startup_update(|state| state.chrome_pid = Some(roots[0]));
    if fs::read(format!("/proc/{}/cgroup", roots[0]))? != fs::read(format!("/proc/{pid}/cgroup"))? {
        bail!("BROWSER_INSTANCE_MISMATCH: Chrome is outside its managed service");
    }
    let cmdline = fs::read(format!("/proc/{}/cmdline", roots[0]))?;
    let args: Vec<_> = std::str::from_utf8(&cmdline)?.split('\0').collect();
    let expected_profile = format!("--user-data-dir={}", profile.display());
    if !args.contains(&expected_profile.as_str()) || !args.contains(&"--remote-debugging-address=127.0.0.1") {
        bail!("BROWSER_INSTANCE_MISMATCH: managed Chrome has a different profile or listener");
    }
    if !args.contains(&"--ozone-platform=headless")
        || !args.contains(&"--ozone-override-screen-size=1440,900")
        || !args.contains(&"--window-size=1365,855")
        || args.iter().any(|arg| arg.starts_with("--headless"))
    {
        bail!("BROWSER_RESTART_REQUIRED: close the previous Browser runtime cleanly; Developer requires Ozone Headless with canonical screen geometry");
    }
    verify_native_networking(&args)?;
    let port: u16 = args.iter().find_map(|arg| arg.strip_prefix("--remote-debugging-port="))
        .context("managed Chrome has no DevTools port")?.parse()?;
    if port == 0 { bail!("managed Chrome has an invalid DevTools port"); }
    Ok(Some((roots[0], format!("http://127.0.0.1:{port}"))))
}

fn verify_native_networking(args: &[&str]) -> Result<()> {
    if args.iter().any(|arg| *arg == "--no-proxy-server" || arg.starts_with("--no-proxy-server=")) {
        bail!("BROWSER_RESTART_REQUIRED: close the managed Chrome cleanly to remove the obsolete --no-proxy-server launch flag, then retry");
    }
    Ok(())
}

pub(crate) fn is_not_started(error: &anyhow::Error) -> bool {
    error.chain().any(|cause| cause.to_string().starts_with("BROWSER_NOT_STARTED:"))
}

pub(crate) async fn existing_endpoint(config: &Path) -> Result<String> {
    if config != Path::new(INSTALLED_INSTANCE) { return endpoint().await; }
    let profile = crate::resource_resolver::Resolver::new(config).browser_profile()?.path;
    let (_, endpoint) = managed_endpoint(&profile).await?
        .context("BROWSER_NOT_STARTED: use the Developer browser provider")?;
    let mut current = state().lock().await;
    attach_managed(config, profile, endpoint, &mut current).await
}



// The managed Chrome service may survive a Runner restart while a Developer-owned
// page exists. Reconnect only its CDP observer; never launch a second profile owner.
async fn attach_managed(
    config: &Path, profile: PathBuf, endpoint: String, current: &mut Option<Browser>,
) -> Result<String> {
    if let Some(browser) = current.as_mut() {
        if browser.profile != profile {
            bail!("BROWSER_INSTANCE_MISMATCH: managed browser identity changed");
        }
        if browser.endpoint != endpoint {
            browser.observer = super::linux_browser_targets::Observer::start(config, &endpoint, browser.pages.clone()).await?;
            browser.endpoint = endpoint.clone();
        } else if browser.observer.check().is_ok() {
            if STARTUP.try_with(|_| ()).is_ok() {
                browser.observer.initialize_targets(&endpoint).await?;
            }
        } else {
            reconnect(browser).await?;
        }
        return Ok(endpoint);
    }
    let pages = Arc::new(StdMutex::new(super::linux_browser_targets::Pages::default()));
    let observer = super::linux_browser_targets::Observer::start(config, &endpoint, pages.clone()).await?;
    *current = Some(Browser { config: config.to_owned(), profile, endpoint: endpoint.clone(), child: None, observer, pages });
    Ok(endpoint)
}

async fn reconnect(browser: &mut Browser) -> Result<()> {
    if browser.observer.check().is_err() {
        browser.observer = super::linux_browser_targets::Observer::start(
            &browser.config, &browser.endpoint, browser.pages.clone(),
        ).await?;
    }
    Ok(())
}

pub(crate) async fn claim(target: &str, session: &str, turn_id: &str, repository: &Path, project: Option<&str>) -> Result<()> {
    let current = state().lock().await;
    let browser = current.as_ref().context("BROWSER_NOT_STARTED")?;
    browser.pages.lock().expect("Browser pages").claim(target, super::linux_browser_targets::PageOwner {
        session: session.to_owned(), turn_id: turn_id.to_owned(), repository: repository.to_path_buf(), project: project.map(str::to_owned),
    })
}

pub(crate) async fn owned_targets(session: &str) -> Result<std::collections::HashSet<String>> {
    let mut current = state().lock().await;
    let browser = current.as_mut().context("BROWSER_NOT_STARTED")?;
    reconnect(browser).await?;
    browser.observer.snapshot().await?;
    Ok(browser.pages.lock().expect("Browser pages").owned(session))
}

pub(crate) async fn owned_pages(config: &Path) -> Result<Vec<super::linux_browser_targets::OwnedPage>> {
    let endpoint = existing_endpoint(config).await?;
    let mut current = state().lock().await;
    let browser = current.as_mut().context("BROWSER_NOT_STARTED")?;
    if browser.endpoint != endpoint { bail!("BROWSER_INSTANCE_MISMATCH: managed browser identity changed"); }
    reconnect(browser).await?;
    browser.observer.snapshot().await?;
    Ok(browser.pages.lock().expect("Browser pages").inventory())
}

// A successful close means a fresh Chrome inventory no longer contains the ID.
fn confirm_target_closed(target: &str, targets: &[serde_json::Value]) -> Result<()> {
    if targets.iter().any(|info| info["targetId"].as_str() == Some(target)) {
        bail!("BROWSER_TAB_CLOSE_FAILED: Chrome target {target} is still present");
    }
    Ok(())
}

async fn close_target(browser: &mut Browser, target: &str) -> Result<()> {
    reconnect(browser).await?;
    let targets = browser.observer.snapshot().await?;
    if !targets.iter().any(|info| info["targetId"].as_str() == Some(target)) {
        return Ok(()); // Already closed, including by another cleanup operation.
    }
    if !browser.pages.lock().expect("Browser pages").is_owned(target) {
        bail!("PAGE_NOT_OWNED: Browser target is not owned by Developer");
    }
    let result = reqwest::Client::builder().no_proxy().build()?
        .get(format!("{}/json/close/{target}", browser.endpoint))
        .send().await?.error_for_status();
    // Even a concurrent close returning HTTP 404 is successful only if absent.
    let mut targets = browser.observer.snapshot().await?;
    if confirm_target_closed(target, &targets).is_err() {
        result?;
        targets = browser.observer.wait_closed(target).await?;
    }
    confirm_target_closed(target, &targets)?;
    // Target absence, not the HTTP acknowledgement, is authoritative.
    Ok(())
}

pub(crate) async fn close_owned_target(config: &Path, target: &str) -> Result<()> {
    let endpoint = existing_endpoint(config).await?;
    let mut current = state().lock().await;
    let browser = current.as_mut().context("BROWSER_NOT_STARTED")?;
    if browser.endpoint != endpoint { bail!("BROWSER_INSTANCE_MISMATCH: managed browser identity changed"); }
    close_target(browser, target).await
}

pub(crate) async fn close_turn_targets(config: &Path, repository: &Path, session: &str, turn_id: &str) -> Result<()> {
    let mut current = state().lock().await;
    let Some(browser) = current.as_mut().filter(|browser| browser.config == config) else { return Ok(()); };
    reconnect(browser).await?;
    browser.observer.snapshot().await?;
    let targets = browser.pages.lock().expect("Browser pages").owned_by_turn(repository, session, turn_id);
    let mut failures = Vec::new();
    for target in targets {
        if let Err(error) = close_target(browser, &target).await {
            failures.push(format!("{target}: {error:#}"));
        }
    }
    if !failures.is_empty() { bail!("BROWSER_TURN_CLEANUP_FAILED: {}", failures.join("; ")); }
    let idle = browser.pages.lock().expect("Browser pages").inventory().is_empty();
    if idle {
        let managed = config == Path::new(INSTALLED_INSTANCE);
        *current = None;
        drop(current);
        if managed { stop_managed(config).await?; }
    }
    Ok(())
}

/// Reconcile only recorded ownership against durable Turn state; never infer ownership.
pub(crate) fn reconcile_ended_targets<'a>(config: &'a Path, live_workspaces: Option<&'a std::collections::HashSet<std::path::PathBuf>>) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<()>> + Send + 'a>> {
    // Observer startup can schedule descendant cleanup. Give that recursive
    // async dependency an explicit Send boundary for the existing runtime.
    Box::pin(async move {
    // Rediscover the same managed Chrome after a Runner restart; never launch another root.
    let profile = crate::resource_resolver::Resolver::new(config).browser_profile()?.path;
    if profile_roots(&profile)?.is_empty() { return Ok(()); }
    if state().lock().await.is_none() { existing_endpoint(config).await?; }
    let mut current = state().lock().await;
    let Some(browser) = current.as_mut() else { return Ok(()); };
    reconnect(browser).await?;
    browser.observer.snapshot().await?;
    let pages = browser.pages.lock().expect("Browser pages").inventory();
    let mut failures = Vec::new();
    for page in pages {
        let history = crate::repository_history::RepositoryHistory::open(config, &page.owner.repository)?;
        let turn = history.turn(&page.owner.session, &page.owner.turn_id)?;
        // A stopped Runner has no live lease. Preserve only a genuine owner exchange;
        // other recorded disposable tabs no longer have an executing owner.
        let preserve = turn.is_some_and(|turn| turn.status == "active")
            && (live_workspaces.is_none_or(|roots| roots.contains(&page.owner.repository)) || history.has_pending_owner_input(&page.owner.turn_id)?);
        if !preserve {
            if let Err(error) = close_target(browser, &page.target).await {
                failures.push(format!("{}: {error:#}", page.target));
            }
        }
    }
    if !failures.is_empty() { bail!("{}", failures.join("; ")); }
    Ok(())
    })
}

fn profile_roots(profile: &Path) -> Result<Vec<u32>> {
    let expected = format!("--user-data-dir={}", profile.display());
    let mut roots = Vec::new();
    for entry in fs::read_dir("/proc")?.flatten() {
        let Ok(pid) = entry.file_name().to_string_lossy().parse::<u32>() else { continue };
        let Ok(bytes) = fs::read(entry.path().join("cmdline")) else { continue };
        let Ok(executable) = fs::read_link(entry.path().join("exe")) else { continue };
        if is_chrome_profile_root(&executable, &bytes, expected.as_bytes()) {
            roots.push(pid);
        }
    }
    Ok(roots)
}

fn is_chrome_profile_root(executable: &Path, cmdline: &[u8], expected_profile: &[u8]) -> bool {
    // Match the actual Chrome executable, not shells/env wrappers that may carry
    // the same profile argument while starting or supervising it.
    let args: Vec<_> = cmdline.split(|byte| *byte == 0).collect();
    executable.file_name().is_some_and(|name| name == "chrome")
        && args.contains(&expected_profile)
        && !args.iter().any(|arg| arg.starts_with(b"--type="))
}

fn waitpid_target(syscall: &str) -> Option<u32> {
    let mut fields = syscall.split_whitespace();
    if fields.next()?.parse::<libc::c_long>().ok()? != libc::SYS_wait4 {
        return None;
    }
    let pid = u32::from_str_radix(fields.next()?.strip_prefix("0x")?, 16).ok()?;
    // waitpid can also specify a process group. Only accept one positive PID.
    (pid > 0 && pid <= libc::pid_t::MAX as u32).then_some(pid)
}

fn zombie_tracer(status: &str, parent_pid: u32) -> Option<u32> {
    let field = |key| status.lines().find_map(|line| line.strip_prefix(key)).map(str::trim);
    if field("State:")?.split_whitespace().next()? != "Z"
        || field("PPid:")?.parse::<u32>().ok()? != parent_pid
    {
        return None;
    }
    field("TracerPid:")?.parse::<u32>().ok().filter(|pid| *pid != 0)
}

fn release_stalled_crashpad(chrome: u32) -> Result<()> {
    use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
    let proc_file = |pid: u32, name: &str| fs::read_to_string(format!("/proc/{pid}/{name}")).ok();
    let blocked = || proc_file(chrome, "wchan").is_some_and(|s| s.trim() == "skb_wait_for_more_packets");
    if !blocked() {
        return Ok(());
    }
    let Some(children) = proc_file(chrome, &format!("task/{chrome}/children")) else {
        return Ok(());
    };
    let chrome_group = proc_file(chrome, "cgroup").context("read managed Chrome process group")?;
    for zygote in children.split_whitespace().filter_map(|pid| pid.parse::<u32>().ok()) {
        if !proc_file(zygote, "cmdline").is_some_and(|args| args.split('\0').any(|arg| arg == "--type=zygote")) {
            continue;
        }
        let waited_on = || waitpid_target(&proc_file(zygote, "syscall")?);
        let Some(zombie) = waited_on() else { continue; };
        let tracer = || zombie_tracer(&proc_file(zombie, "status")?, zygote);
        let Some(crashpad) = tracer() else { continue; };
        // SAFETY: pidfd_open takes a PID and flags. Own the resulting descriptor
        // so the signal cannot be sent to a different process after PID reuse.
        let fd = unsafe { libc::syscall(libc::SYS_pidfd_open, crashpad, 0) };
        if fd < 0 {
            let error = std::io::Error::last_os_error();
            if error.raw_os_error() == Some(libc::ESRCH) { continue; }
            return Err(error).context("open pidfd for stalled managed Chrome Crashpad");
        }
        let fd = unsafe { OwnedFd::from_raw_fd(fd as i32) };
        let handler = fs::read_link(format!("/proc/{crashpad}/exe")).ok();
        if !handler.as_deref().and_then(Path::file_name).is_some_and(|name| name == "chrome_crashpad_handler")
            || proc_file(crashpad, "cgroup").as_deref() != Some(chrome_group.as_str())
            || !proc_file(crashpad, "wchan").is_some_and(|s| s.trim() == "do_epoll_wait")
            || waited_on() != Some(zombie)
            || tracer() != Some(crashpad)
            || !blocked()
        {
            continue;
        }
        // The zygote cannot reap this dead child until its idle tracer releases
        // it. Stop only that handler. Chrome and the persistent profile stay in place.
        startup_stage("stalled_crashpad_recovery");
        let result = unsafe {
            libc::syscall(libc::SYS_pidfd_send_signal, fd.as_raw_fd(), libc::SIGTERM, std::ptr::null::<libc::siginfo_t>(), 0)
        };
        if result < 0 {
            let error = std::io::Error::last_os_error();
            if error.raw_os_error() != Some(libc::ESRCH) {
                return Err(error).context("release stalled managed Chrome Crashpad");
            }
        } else {
            startup_update(|state| state.recovered_crashpad_pid = Some(crashpad));
        }
        return Ok(());
    }
    Ok(())
}

fn available_loopback_port() -> Result<u16> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
    let port = listener.local_addr()?.port();
    if port == 0 {
        bail!("BROWSER_CDP_INVALID: operating system returned port zero")
    }
    Ok(port)
}

pub(crate) async fn ensure(config: &Path) -> Result<String> {
    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
    startup_stage("profile_resolution");
    let profile = crate::resource_resolver::Resolver::new(config)
        .browser_profile()?
        .path;
    startup_stage("profile_ownership_check");
    let mut current = state().lock().await;
    let lock = match fs::read_link(profile.join("SingletonLock")) {
        Ok(_) => "present",
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => "absent",
        Err(_) => "unreadable",
    };
    startup_update(|state| state.profile_lock = Some(lock));
    let managed = config == Path::new(INSTALLED_INSTANCE);
    startup_stage("chrome_process_discovery");
    if managed && let Some((pid, endpoint)) = managed_endpoint(&profile).await? {
        startup_update(|state| state.decision = Some("attach"));
        release_stalled_crashpad(pid)?;
        return attach_managed(config, profile, endpoint, &mut current).await;
    }
    if let Some(browser) = current.as_mut() {
        if browser.profile != profile {
            bail!("BROWSER_INSTANCE_MISMATCH: refusing a second profile")
        }
        if let Some(child) = &mut browser.child && child.try_wait()?.is_none() {
            let roots = profile_roots(&profile)?;
            if roots.len() != 1 {
                bail!("BROWSER_INSTANCE_MISMATCH: expected one Chrome profile owner");
            }
            startup_update(|state| {
                state.decision = Some("attach");
                state.chrome_pid = Some(roots[0]);
            });
            if browser.observer.check().is_ok() {
                browser.observer.initialize_targets(&browser.endpoint).await?;
            } else {
                reconnect(browser).await?;
            }
            return Ok(browser.endpoint.clone());
        }
        *current = None;
    }
    if !profile_roots(&profile)?.is_empty() {
        bail!("BROWSER_INSTANCE_MISMATCH: an unmanaged Chrome already owns the persistent profile");
    }
    startup_update(|state| state.decision = Some("launch"));
    startup_stage("chrome_launch");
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
            "--ozone-override-screen-size=1440,900",
            "--window-size=1365,855",
            "--window-position=0,0",
            "--profile-directory=Default",
            "--remote-debugging-address=127.0.0.1",
            "--no-first-run",
            "--no-default-browser-check",
        ].map(str::to_owned).to_vec();
    args.push(format!("--remote-debugging-port={port}"));
    args.push(format!("--user-data-dir={}", profile.display()));
    args.insert(0, "/usr/bin/google-chrome-stable".into());
    let environment = super::linux_browser_targets::environment()?;
    let locale = environment.iter().find(|(key, _)| key == "LANGUAGE")
        .context("Browser locale environment absent")?.1.clone();
    args.push(format!("--lang={locale}"));
    for (key, value) in &environment {
        // Keep the real Chrome process environment consistent with every target.
        args.insert(0, format!("{key}={value}"));
    }
    // systemd and the local launcher both invoke env before Chrome.
    let mut child = if managed {
        start_managed(config, &args).await?;
        None
    } else { Some(DisplayChild(Command::new("/usr/bin/env").args(&args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(log)
        .kill_on_drop(true)
        .process_group(0)
        .spawn()
        .context(
            "BROWSER_START_FAILED: install Google Chrome Stable",
        )?)) };
    let timeout = crate::core::runtime_config::RuntimeConfig::load(config)?
        .task_policy
        .child_call_timeout_secs;
    let client = reqwest::Client::builder().no_proxy().build()?;
    startup_stage("cdp_endpoint_discovery");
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
    startup_endpoint_ready();
    let roots = profile_roots(&profile)?;
    if roots.len() != 1 {
        bail!("BROWSER_INSTANCE_MISMATCH: expected one Chrome root after startup");
    }
    startup_update(|state| state.chrome_pid = Some(roots[0]));
    let pages = Arc::new(StdMutex::new(super::linux_browser_targets::Pages::default()));
    let observer = super::linux_browser_targets::Observer::start(config, &ready, pages.clone()).await?;
    *current = Some(Browser {
        config: config.to_owned(),
        profile,
        endpoint: ready.clone(),
        child,
        observer,
        pages,
    });
    Ok(ready)
}

#[cfg(test)]
mod tests {
    use super::*;
    use futures_util::{SinkExt, StreamExt};

    #[test]
    fn linux_browser_close_requires_actual_target_absence() {
        let targets = [serde_json::json!({"targetId":"still-open","type":"page"})];
        assert!(confirm_target_closed("still-open", &targets).unwrap_err().to_string().contains("still present"));
        confirm_target_closed("already-closed", &targets).unwrap();
        confirm_target_closed("already-closed", &[]).unwrap();
    }

    #[test]
    fn linux_browser_rejects_an_existing_forced_direct_launch() {
        for flag in ["--no-proxy-server", "--no-proxy-server=false"] {
            let error = verify_native_networking(&["chrome", flag]).unwrap_err();
            assert!(error.to_string().contains("BROWSER_RESTART_REQUIRED"));
        }
        verify_native_networking(&["chrome"]).unwrap();
        verify_native_networking(&["chrome", "--proxy-server=socks5://127.0.0.1:3128"]).unwrap();
    }

    #[test]
    fn linux_browser_crashpad_recovery_requires_a_traced_zombie_and_exact_wait() {
        let syscall = format!("{} 0x15ad3 0x0 0x0 0x0", libc::SYS_wait4);
        assert_eq!(waitpid_target(&syscall), Some(88787));
        assert_eq!(waitpid_target("running"), None);
        assert_eq!(waitpid_target(&format!("{} 0xffffffff", libc::SYS_wait4)), None);
        let status = "State:\tZ (zombie)\nPPid:\t88759\nTracerPid:\t88751\n";
        assert_eq!(zombie_tracer(status, 88759), Some(88751));
        assert_eq!(zombie_tracer(status, 123), None);
        assert_eq!(zombie_tracer(&status.replace("Z (zombie)", "t (tracing stop)"), 88759), None);
        assert_eq!(zombie_tracer(&status.replace("88751", "0"), 88759), None);
    }

    #[tokio::test]
    async fn linux_browser_initialization_timeout_preserves_the_failed_stage() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let endpoint = format!("http://{}", listener.local_addr().unwrap());
        let server = tokio::spawn(async move {
            let (_stream, _) = listener.accept().await.unwrap();
            std::future::pending::<()>().await;
        });
        let root = std::env::temp_dir().join(format!("browser-startup-{}", uuid::Uuid::new_v4()));
        crate::core::runtime_config::RuntimeConfig::default().save(&root).unwrap();
        let trace = Startup::new();
        let result = tokio::time::timeout(std::time::Duration::from_secs(1), STARTUP.scope(trace.clone(), async {
            startup_stage("chrome_process_discovery");
            startup_update(|state| {
                state.decision = Some("attach");
                state.chrome_pid = Some(42);
            });
            super::super::linux_browser_targets::Observer::start(
                &root, &endpoint, Default::default(),
            ).await
        })).await;
        assert!(result.is_err());
        let diagnostic = trace.failure("startup deadline exceeded").diagnostic;
        assert_eq!(diagnostic["stage"], "cdp_endpoint_discovery");
        assert_eq!(diagnostic["last_completed"], "chrome_process_discovery");
        assert_eq!(diagnostic["decision"], "attach");
        assert_eq!(diagnostic["chrome_pid"], 42);
        assert_eq!(diagnostic["endpoint_ready"], false);
        assert_eq!(diagnostic["targets_enumerated"], false);
        assert!(diagnostic["provider_pid"].is_null());
        server.abort();
        fs::remove_dir_all(root).unwrap();
    }

    async fn cdp(
        socket: &mut tokio_tungstenite::WebSocketStream<
            tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>,
        >,
        id: u64,
        method: &str,
        params: serde_json::Value,
    ) -> serde_json::Value {
        eprintln!("BROWSER_FIXTURE_COMMAND begin id={id} method={method}");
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
                eprintln!("BROWSER_FIXTURE_COMMAND end id={id} method={method}");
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

    async fn fixture_server() -> (String, tokio::sync::mpsc::UnboundedReceiver<serde_json::Value>, tokio::task::JoinHandle<()>) {
        use http_body_util::{BodyExt, Full};
        use hyper::{Response, body::Bytes, service::service_fn};
        let listener = tokio::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
        let origin = format!("http://{}", listener.local_addr().unwrap());
        let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
        let server = tokio::spawn(async move {
            loop {
                let (socket, _) = listener.accept().await.unwrap();
                let tx = tx.clone();
                tokio::spawn(async move {
                    let service = service_fn(move |request: hyper::Request<hyper::body::Incoming>| {
                        let tx = tx.clone();
                        async move {
                            eprintln!("BROWSER_FIXTURE_HTTP path={}", request.uri().path());
                            let response = match request.uri().path() {
                                "/record" => {
                                    let body = request.into_body().collect().await.unwrap().to_bytes();
                                    tx.send(serde_json::from_slice(&body).unwrap()).unwrap();
                                    Response::new(Full::new(Bytes::from_static(b"recorded")))
                                }
                                "/redirect" => Response::builder().status(302).header("location", "/callback")
                                    .body(Full::new(Bytes::new())).unwrap(),
                                _ => Response::builder().header("content-type", "text/html; charset=utf-8")
                                    .body(Full::new(Bytes::from_static(include_bytes!("../tests/fixtures/browser-desktop.html")))).unwrap(),
                            };
                            Ok::<_, std::convert::Infallible>(response)
                        }
                    });
                    let _ = hyper::server::conn::http1::Builder::new()
                        .serve_connection(hyper_util::rt::TokioIo::new(socket), service).await;
                });
            }
        });
        (origin, rx, server)
    }

    async fn page_socket(endpoint: &str, url: &str) -> tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>> {
        let pages: serde_json::Value = reqwest::Client::builder().no_proxy().build().unwrap()
            .get(format!("{endpoint}/json/list")).send().await.unwrap().json().await.unwrap();
        let page = pages.as_array().unwrap().iter().find(|page| page["url"] == url).unwrap();
        tokio_tungstenite::connect_async(page["webSocketDebuggerUrl"].as_str().unwrap()).await.unwrap().0
    }

    fn compare_desktop(parent: &serde_json::Value, page: &serde_json::Value) {
        // This fixture expects top-level tabs/popups. Do not silently mistake a
        // descendant record for one, or relax popup validation based on a nearby
        // iframe attachment log from the independently running supervisor.
        assert_eq!(page["topLevel"], true, "unexpected descendant fixture record: {page}");
        super::super::linux_browser_targets::validate(page).unwrap_or_else(|error| {
            panic!("top-level fixture geometry failed: {error}; record={page}");
        });
        // Browser toolbars differ between tabs and popup windows. validate()
        // above requires sane actual bounds for each; decoration need not match.
        for key in ["screenWidth", "screenHeight", "availWidth", "availHeight",
            "devicePixelRatio", "userAgent", "userAgentData", "platform",
            "language", "languages", "locale", "timezone", "webdriver"] {
            assert_eq!(parent[key], page[key], "target environment differs: {key}");
        }
        assert_eq!(page["webdriver"], false);
        assert!(!page["userAgent"].as_str().unwrap_or_default().contains("HeadlessChrome"));
        assert_eq!(page["marker"], "retained");
        assert!(page["cookie"].as_str().unwrap().contains("developer_browser_acceptance=retained"));
    }

    #[tokio::test]
    async fn managed_browser_reuses_one_process_and_retains_profile_after_restart() {
        let root = std::env::temp_dir().join(format!("developer-browser-{}", uuid::Uuid::new_v4()));
        let mut runtime = crate::core::runtime_config::RuntimeConfig::default();
        fs::create_dir_all(&root).unwrap();
        runtime.projects.insert("fixture".into(), crate::core::runtime_config::ProjectConfig {
            repository:root.to_string_lossy().into_owned(), workspace_id:None, visible:true,
            instructions:String::new(), execution_target:None,
        });
        runtime.save(&root).unwrap();
        fs::write(root.join("install.json"), serde_json::to_vec(&serde_json::json!({
            "slug":"fixture", "lease_owner":"fixture", "listen":"127.0.0.1:57123",
            "public_origin":"https://example.test", "transport":"server"
        })).unwrap()).unwrap();
        let mut settings = crate::execution_target::InstanceSettings::default();
        settings.network.mode = crate::network::NetworkMode::Direct;
        settings.save(&root).unwrap();
        let history = crate::repository_history::RepositoryHistory::open(&root, &root).unwrap();
        history.ensure_conversation("fixture", 1, "fixture").unwrap();
        let (fixture_turn, _) = history.ensure_turn("fixture", Some("fixture"), Some(b"Browser acceptance"), 2, None).unwrap();
        let (origin, mut records, server) = fixture_server().await;
        // Keep the same deadline; identify the suspended stage instead of
        // reporting every missing event as an undifferentiated outer timeout.
        let stage = std::cell::Cell::new("initial Browser readiness");
        let outcome = tokio::time::timeout(std::time::Duration::from_secs(runtime.task_policy.child_call_timeout_secs), async {
            let first = ensure(&root).await.unwrap();
            let first_pid = state().lock().await.as_ref().unwrap().child.as_ref().unwrap().id();
            assert_eq!(ensure(&root).await.unwrap(), first);
            assert_eq!(state().lock().await.as_ref().unwrap().child.as_ref().unwrap().id(), first_pid);
            stage.set("parent target creation");
            let mut first_socket = socket(&first).await;
            let target = cdp(&mut first_socket, 10, "Target.createTarget", serde_json::json!({"url":format!("{origin}/parent")})).await;
            let parent_target = target["targetId"].as_str().unwrap();
            // The page fixture reports its first rendered frame. Explicitly
            // select the tab as a user would so background frame throttling
            // cannot prevent that callback.
            stage.set("parent target activation");
            cdp(&mut first_socket, 17, "Target.activateTarget", serde_json::json!({"targetId":parent_target})).await;
            claim(parent_target, "fixture", &fixture_turn.turn_id, &root, Some("fixture")).await.unwrap();
            stage.set("parent rendered document record");
            let parent = records.recv().await.unwrap();
            compare_desktop(&parent, &parent);
            assert_eq!(parent["phase"], "/parent");
            assert_eq!(parent["topLevel"], true, "unexpected descendant parent record: {parent}");
            super::super::linux_browser_targets::validate(&parent).unwrap_or_else(|error| {
                panic!("parent fixture geometry failed: {error}; record={parent}");
            });
            assert!(parent["userAgent"].as_str().unwrap().contains("Linux"));
            assert!(parent["platform"].as_str().unwrap().starts_with("Linux"));
            assert_eq!(parent["userAgentData"]["platform"], "Linux");
            assert_eq!(parent["userAgentData"]["mobile"], false);
            stage.set("new-tab target creation/record");
            cdp(&mut first_socket, 11, "Target.createTarget", serde_json::json!({"url":format!("{origin}/new-tab")})).await;
            let tab = records.recv().await.unwrap();
            assert_eq!(tab["phase"], "/new-tab");
            compare_desktop(&parent, &tab);
            stage.set("OAuth opener command");
            let mut parent_socket = page_socket(&first, &format!("{origin}/parent")).await;
            let opened = cdp(&mut parent_socket, 12, "Runtime.evaluate", serde_json::json!({"expression":"document.getElementById('oauth').click(); true", "userGesture":true, "returnByValue":true})).await;
            assert_eq!(opened["result"]["value"], true, "OAuth popup was blocked or opener evaluation failed: {opened}");
            stage.set("OAuth holding page record");
            let holding = records.recv().await.unwrap();
            assert_eq!(holding["phase"], "/holding");
            compare_desktop(&parent, &holding);
            stage.set("OAuth redirect/callback record");
            let callback = records.recv().await.unwrap();
            assert_eq!(callback["phase"], "/callback");
            compare_desktop(&parent, &callback);
            stage.set("nested popup opener command");
            let mut callback_socket = page_socket(&first, &format!("{origin}/callback")).await;
            let opened = cdp(&mut callback_socket, 13, "Runtime.evaluate", serde_json::json!({"expression":"Boolean(window.open('/nested-popup', '_blank'))", "userGesture":true, "returnByValue":true})).await;
            assert_eq!(opened["result"]["value"], true, "Nested popup was blocked or opener evaluation failed: {opened}");
            stage.set("nested popup record");
            let nested = records.recv().await.unwrap();
            assert_eq!(nested["phase"], "/nested-popup");
            compare_desktop(&parent, &nested);

            stage.set("descendant ownership/reconnect");
            let owned_before = owned_targets("fixture").await.unwrap();
            let listed = cdp(&mut first_socket, 16, "Target.getTargets", serde_json::json!({})).await;
            for phase in ["/parent", "/callback", "/nested-popup"] {
                let target = listed["targetInfos"].as_array().unwrap().iter()
                    .find(|target| target["url"] == format!("{origin}{phase}")).unwrap();
                assert!(owned_before.contains(target["targetId"].as_str().unwrap()), "unowned {phase}");
            }
            state().lock().await.as_ref().unwrap().observer.disconnect_for_test();
            assert_eq!(ensure(&root).await.unwrap(), first);
            assert_eq!(owned_targets("fixture").await.unwrap(), owned_before);
            assert_eq!(state().lock().await.as_ref().unwrap().child.as_ref().unwrap().id(), first_pid);
            stage.set("popup opener after observer reattachment");
            let opened = cdp(&mut callback_socket, 14, "Runtime.evaluate", serde_json::json!({"expression":"Boolean(window.open('/after-observer-restart', '_blank'))", "userGesture":true, "returnByValue":true})).await;
            assert_eq!(opened["result"]["value"], true, "Popup after observer reattachment was blocked or evaluation failed: {opened}");
            stage.set("popup record after observer reattachment");
            let reattached = records.recv().await.unwrap();
            assert_eq!(reattached["phase"], "/after-observer-restart");
            compare_desktop(&parent, &reattached);
            stage.set("Turn cleanup and confirmed manual close");
            let inventory = cdp(&mut first_socket, 17, "Target.getTargets", serde_json::json!({})).await;
            let tab_id = inventory["targetInfos"].as_array().unwrap().iter()
                .find(|target| target["url"] == format!("{origin}/new-tab")).unwrap()["targetId"].as_str().unwrap().to_owned();
            claim(&tab_id, "fixture", "previous-turn", &root, Some("fixture")).await.unwrap();
            let user = cdp(&mut first_socket, 18, "Target.createTarget", serde_json::json!({"url":"about:blank#user-owned"})).await;
            let user_id = user["targetId"].as_str().unwrap();
            close_turn_targets(&root, &root, "fixture", &fixture_turn.turn_id).await.unwrap();
            close_turn_targets(&root, &root, "fixture", &fixture_turn.turn_id).await.unwrap();
            let remaining = cdp(&mut first_socket, 19, "Target.getTargets", serde_json::json!({})).await;
            let ids: std::collections::HashSet<_> = remaining["targetInfos"].as_array().unwrap().iter()
                .filter_map(|target| target["targetId"].as_str()).collect();
            assert!(owned_before.iter().all(|target| !ids.contains(target.as_str())), "Turn leaked a Chrome target: {remaining}");
            assert!(ids.contains(tab_id.as_str()), "previous Turn's tab was closed");
            assert!(ids.contains(user_id), "user-owned tab was closed");
            assert_eq!(owned_targets("fixture").await.unwrap(), [tab_id.clone()].into(), "Turn cleanup left an owned popup behind");
            let previews = crate::preview::list(&root, None, &tokio_util::sync::CancellationToken::new()).await.unwrap();
            let tab_url = format!("{origin}/new-tab");
            let preview = previews["previews"].as_array().unwrap().iter()
                .find(|preview| preview["kind"] == "browser" && preview["local_url"] == tab_url).unwrap();
            let preview_id = preview["id"].as_str().unwrap().to_owned();
            crate::preview::close_browser_tab(&root, &preview_id, &tokio_util::sync::CancellationToken::new()).await.unwrap();
            let remaining = cdp(&mut first_socket, 20, "Target.getTargets", serde_json::json!({})).await;
            assert!(remaining["targetInfos"].as_array().unwrap().iter().all(|target| target["targetId"] != tab_id));
            let previews = crate::preview::list(&root, None, &tokio_util::sync::CancellationToken::new()).await.unwrap();
            assert!(previews["previews"].as_array().unwrap().iter().all(|preview| preview["id"] != preview_id && preview["local_url"] != tab_url));
            stage.set("cookie persistence write/first Chrome shutdown");
            let expires = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() + 86400;
            cdp(&mut first_socket, 1, "Storage.setCookies", serde_json::json!({"cookies":[{"name":"developer_profile_fixture","value":"retained","domain":"localhost","path":"/","expires":expires}]})).await;
            first_socket.send(tokio_tungstenite::tungstenite::Message::Text("{\"id\":2,\"method\":\"Browser.close\"}".into())).await.unwrap();
            state().lock().await.as_mut().unwrap().child.as_mut().unwrap().wait().await.unwrap();
            stage.set("full Chrome restart readiness");
            let second = ensure(&root).await.unwrap();
            assert_ne!(state().lock().await.as_ref().unwrap().child.as_ref().unwrap().id(), first_pid);
            stage.set("persistent profile record after Chrome restart");
            let mut second_socket = socket(&second).await;
            // A new target after a full Chrome restart reads the same origin's
            // localStorage/cookie without rewriting either marker.
            cdp(&mut second_socket, 15, "Target.createTarget", serde_json::json!({"url":format!("{origin}/restart")})).await;
            let restarted = records.recv().await.unwrap();
            assert_eq!(restarted["phase"], "/restart");
            compare_desktop(&parent, &restarted);
            stage.set("persistent cookie verification/final Chrome shutdown");
            let cookies = cdp(&mut second_socket, 3, "Storage.getCookies", serde_json::json!({})).await;
            assert!(cookies["cookies"].as_array().unwrap().iter().any(|cookie| cookie["name"] == "developer_profile_fixture" && cookie["value"] == "retained"));
            // Stopped Runner ownership: reclaim abandoned active pages, preserve genuine owner waits.
            let orphan = cdp(&mut second_socket, 40, "Target.createTarget", serde_json::json!({"url":"about:blank"})).await;
            let orphan = orphan["targetId"].as_str().unwrap();
            claim(orphan, "fixture", &fixture_turn.turn_id, &root, Some("fixture")).await.unwrap();
            let no_leases = std::collections::HashSet::new();
            reconcile_ended_targets(&root, Some(&no_leases)).await.unwrap();
            let targets = cdp(&mut second_socket, 41, "Target.getTargets", serde_json::json!({})).await;
            assert!(!targets["targetInfos"].as_array().unwrap().iter().any(|target| target["targetId"] == orphan));
            history.append_review_with_owner_input_requests("fixture", crate::repository_history::AutoLogItemWrite {
                item_id:"review:waiting",turn_id:&fixture_turn.turn_id,occurred_at:3,kind:"review",tool:None,
                summary:"Need owner input",status:Some("success"),request_preview:None,result_preview:None,detail:None,
            }, &["Confirm the fixture"]).unwrap();
            let waiting = cdp(&mut second_socket, 42, "Target.createTarget", serde_json::json!({"url":"about:blank"})).await;
            let waiting = waiting["targetId"].as_str().unwrap();
            claim(waiting, "fixture", &fixture_turn.turn_id, &root, Some("fixture")).await.unwrap();
            reconcile_ended_targets(&root, Some(&no_leases)).await.unwrap();
            let targets = cdp(&mut second_socket, 43, "Target.getTargets", serde_json::json!({})).await;
            assert!(targets["targetInfos"].as_array().unwrap().iter().any(|target| target["targetId"] == waiting));
            second_socket.send(tokio_tungstenite::tungstenite::Message::Text("{\"id\":4,\"method\":\"Browser.close\"}".into())).await.unwrap();
            let mut browser = state().lock().await.take().unwrap();
            browser.child.as_mut().unwrap().wait().await.unwrap();
        }).await;
        server.abort();
        if let Err(error) = outcome {
            let browser = state().lock().await.take();
            let health = browser.as_ref().map(|browser| browser.observer.check());
            // Dropping the local owner terminates its Chrome/Xvfb process group.
            // Preserve the fixture profile/log for failure diagnosis.
            drop(browser);
            if let Ok(log) = fs::read_to_string(root.join("browser/chrome.log")) {
                let lines: Vec<_> = log.lines().rev().take(12).collect();
                for line in lines.into_iter().rev() {
                    eprintln!("BROWSER_FIXTURE_CHROME {line}");
                }
            }
            panic!("managed browser fixture exceeded provider startup policy at stage={}: {error}; observer={health:?}", stage.get());
        }
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn browser_profile_root_excludes_display_wrappers_and_chrome_children() {
        let profile = b"--user-data-dir=/persistent/profile";
        let wrapper = b"/bin/sh\0/usr/bin/xvfb-run\0/usr/bin/env\0/usr/bin/google-chrome-stable\0--user-data-dir=/persistent/profile\0";
        assert!(!is_chrome_profile_root(
            Path::new("/usr/bin/dash"), wrapper, profile,
        ));
        assert!(!is_chrome_profile_root(
            Path::new("/usr/bin/env"), wrapper, profile,
        ));
        let browser = b"/usr/bin/google-chrome-stable\0--user-data-dir=/persistent/profile\0";
        assert!(is_chrome_profile_root(
            Path::new("/opt/google/chrome/chrome"), browser, profile,
        ));
        let renderer = b"/opt/google/chrome/chrome\0--user-data-dir=/persistent/profile\0--type=renderer\0";
        assert!(!is_chrome_profile_root(
            Path::new("/opt/google/chrome/chrome"), renderer, profile,
        ));
        assert!(!is_chrome_profile_root(
            Path::new("/opt/google/chrome/chrome"), browser, b"--user-data-dir=/another/profile",
        ));
    }

    #[test]
    fn browser_uses_a_nonzero_loopback_port() {
        assert_ne!(available_loopback_port().unwrap(), 0);

    }
}
