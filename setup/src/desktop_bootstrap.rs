//! Windows Desktop bootstrap: materialize one explicit instance and the startup resource registry.
//!
//! This is provisioning code, not runtime discovery. The installer supplies exact absolute roots.
//! Developer.exe and the internal Runner subsequently read only the persisted config/startup authority.

use std::collections::BTreeMap;
use std::fs;
use std::net::{Ipv4Addr, SocketAddr, TcpListener};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

const STARTUP_SCHEMA: u32 = 1;
const STATE_VERSION: u32 = 2;
const STARTUP_FILE: &str = "startup.json";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct RelocationRoots {
    pub(crate) jobs: Option<PathBuf>,
    pub(crate) temp: Option<PathBuf>,
    pub(crate) workspaces: Option<PathBuf>,
    pub(crate) browser_profile: Option<PathBuf>,
    pub(crate) webview_profile: Option<PathBuf>,
}
#[derive(Debug, Deserialize)]
struct Channel {
    preferred_port: u16,
}

#[derive(Debug, Serialize)]
struct StartupRegistry {
    schema: u32,
    release: String,
    resources: BTreeMap<String, StartupResource>,
}

#[derive(Debug, Serialize)]
struct StartupResource {
    management: &'static str,
    kind: &'static str,
    path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    version: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    sha256: Option<String>,
}

fn require_absolute(path: &Path, label: &str) -> Result<PathBuf> {
    if !path.is_absolute() {
        bail!("{label} must be an absolute path");
    }
    Ok(path.to_path_buf())
}

fn file_resource(path: PathBuf, release: &str) -> Result<StartupResource> {
    if !path.is_file() {
        bail!("Developer startup resource is missing: {}", path.display());
    }
    let bytes = fs::read(&path).with_context(|| format!("cannot read {}", path.display()))?;
    Ok(StartupResource {
        management: "developer",
        kind: "file",
        path: path.to_string_lossy().into_owned(),
        version: Some(release.to_string()),
        sha256: Some(crate::embedded::hex(Sha256::digest(&bytes).as_slice())),
    })
}

fn directory_resource(path: PathBuf, release: Option<&str>) -> Result<StartupResource> {
    if !path.is_dir() {
        bail!("Developer startup directory is missing: {}", path.display());
    }
    Ok(StartupResource {
        management: "developer",
        kind: "directory",
        path: path.to_string_lossy().into_owned(),
        version: release.map(str::to_owned),
        sha256: None,
    })
}

fn state_directory_resource(path: PathBuf) -> Result<StartupResource> {
    fs::create_dir_all(&path).with_context(|| format!("cannot create {}", path.display()))?;
    Ok(StartupResource {
        management: "developer",
        kind: "state-directory",
        path: path.to_string_lossy().into_owned(),
        version: None,
        sha256: None,
    })
}

fn choose_listener(preferred: u16) -> Result<String> {
    if preferred == 0 {
        bail!("Developer release channel listener port is invalid");
    }
    if TcpListener::bind(SocketAddr::from((Ipv4Addr::LOCALHOST, preferred))).is_ok() {
        return Ok(format!("127.0.0.1:{preferred}"));
    }
    let listener = TcpListener::bind(SocketAddr::from((Ipv4Addr::LOCALHOST, 0)))
        .context("cannot allocate a loopback listener for the local Developer instance")?;
    let port = listener.local_addr()?.port();
    Ok(format!("127.0.0.1:{port}"))
}

fn valid_loopback_listener(value: &str) -> bool {
    value.parse::<SocketAddr>().is_ok_and(
        |address| matches!(address, SocketAddr::V4(v4) if *v4.ip() == Ipv4Addr::LOCALHOST && v4.port() != 0),
    )
}

fn current_lease_owner() -> Result<String> {
    let value = std::env::var("USERNAME")
        .or_else(|_| std::env::var("USER"))
        .context("Windows user identity is unavailable for Developer lease ownership")?;
    let value = value.trim();
    if !crate::plan::valid_lease_owner(value) {
        bail!(
            "Windows user name cannot be used as the exact Developer Machine/Runner identity: supported names are 1-64 ASCII characters, must start/end alphanumeric, and may contain only letters, digits, '.', '_' or '-'; Developer will not normalize, alias, hash or suffix the OS username"
        );
    }
    Ok(value.to_string())
}

fn read_or_create_install(config_dir: &Path, channel: &Channel) -> Result<()> {
    let machine_name = current_lease_owner()?;
    let path = config_dir.join("install.json");
    let mut root = if path.is_file() {
        serde_json::from_slice::<Value>(
            &fs::read(&path).with_context(|| format!("cannot read {}", path.display()))?,
        )
        .with_context(|| format!("{} is not valid installation metadata", path.display()))?
    } else {
        json!({
            "state_version": STATE_VERSION,
            "instance": machine_name.clone(),
            "slug": machine_name.clone(),
            "lease_owner": machine_name.clone(),
            "listen": choose_listener(channel.preferred_port)?,
            "release": crate::embedded::RELEASE,
        })
    };

    let object = root
        .as_object_mut()
        .context("Developer installation metadata must be a JSON object")?;
    object.insert("instance".to_string(), Value::String(machine_name.clone()));
    object.insert("slug".to_string(), Value::String(machine_name.clone()));
    object.insert("lease_owner".to_string(), Value::String(machine_name));
    let listen = object
        .get("listen")
        .and_then(Value::as_str)
        .context("Developer installation metadata is missing listen")?;
    if !valid_loopback_listener(listen) {
        bail!("Developer installation metadata contains an invalid loopback listener");
    }
    object.insert(
        "release".to_string(),
        Value::String(crate::embedded::RELEASE.to_string()),
    );
    object
        .entry("state_version".to_string())
        .or_insert(Value::from(STATE_VERSION));

    let mut text = serde_json::to_string_pretty(&root)?;
    text.push('\n');
    fs::write(&path, text).with_context(|| format!("cannot write {}", path.display()))
}

fn state_root(configured: Option<&PathBuf>, default: PathBuf, label: &str) -> Result<PathBuf> {
    match configured {
        Some(path) => require_absolute(path, label),
        None => Ok(default),
    }
}

fn persist_media_root(config_dir: &Path, media_root: Option<&Path>) -> Result<()> {
    let Some(media_root) = media_root else {
        return Ok(());
    };
    let media_root = require_absolute(media_root, "Developer artifact media root")?;
    if !media_root.is_dir() {
        bail!(
            "Developer artifact media root is unavailable: {}",
            media_root.display()
        );
    }
    let artifacts = config_dir.join("artifacts");
    fs::create_dir_all(&artifacts)?;
    let path = artifacts.join("media-root.json");
    let mut text = serde_json::to_string_pretty(&json!({
        "schema": 1,
        "root": media_root,
        "provenance": "installer-selected"
    }))?;
    text.push('\n');
    fs::write(&path, text).with_context(|| format!("cannot write {}", path.display()))
}

fn resource_map(
    config_dir: &Path,
    install_root: &Path,
    relocation: &RelocationRoots,
) -> Result<BTreeMap<String, StartupResource>> {
    let release = crate::embedded::RELEASE;
    let mut resources = BTreeMap::new();
    for (id, relative) in [
        ("core.desktop", "Developer.exe"),
        ("core.runner", "repository-runner.exe"),
        ("core.setup", "repository-setup.exe"),
        ("core.channel", "channel.json"),
        ("core.component-catalog", "component-catalog.json"),
        (
            "desktop.webview2-bootstrapper",
            "MicrosoftEdgeWebview2Setup.exe",
        ),
    ] {
        resources.insert(
            id.to_string(),
            file_resource(install_root.join(relative), release)?,
        );
    }
    let managed_chrome = install_root.join("browser").join("chrome.exe");
    if managed_chrome.is_file() {
        resources.insert(
            "browser.chrome".to_string(),
            file_resource(managed_chrome, release)?,
        );
    }
    resources.insert(
        "desktop.static".to_string(),
        directory_resource(install_root.join("wwwroot"), Some(release))?,
    );
    for alias in [
        "architecture-governance",
        "rust-engineering",
        "chrome-devtools",
    ] {
        resources.insert(
            format!("skill.{alias}"),
            directory_resource(install_root.join("skills").join(alias), Some(release))?,
        );
    }
    for (id, path) in [
        (
            "state.jobs",
            state_root(
                relocation.jobs.as_ref(),
                config_dir.join("jobs"),
                "Developer jobs root",
            )?,
        ),
        (
            "state.temp",
            state_root(
                relocation.temp.as_ref(),
                config_dir.join("temp"),
                "Developer temp root",
            )?,
        ),
        (
            "state.workspaces",
            state_root(
                relocation.workspaces.as_ref(),
                config_dir.join("workspaces"),
                "Developer workspaces root",
            )?,
        ),
        (
            "browser.profile",
            state_root(
                relocation.browser_profile.as_ref(),
                config_dir.join("browser").join("chrome-profile"),
                "Developer automation browser profile root",
            )?,
        ),
        (
            "desktop.webview-profile",
            state_root(
                relocation.webview_profile.as_ref(),
                config_dir.join("desktop").join("webview2"),
                "Developer WebView2 profile root",
            )?,
        ),
    ] {
        resources.insert(id.to_string(), state_directory_resource(path)?);
    }
    Ok(resources)
}

pub(crate) fn run(
    config_dir: &Path,
    install_root: &Path,
    media_root: Option<&Path>,
    relocation: &RelocationRoots,
) -> Result<()> {
    let config_dir = require_absolute(config_dir, "Developer config directory")?;
    let install_root = require_absolute(install_root, "Developer install root")?;
    if !install_root.is_dir() {
        bail!(
            "Developer install root is unavailable: {}",
            install_root.display()
        );
    }

    let channel_path = install_root.join("channel.json");
    let channel: Channel = serde_json::from_slice(
        &fs::read(&channel_path)
            .with_context(|| format!("cannot read {}", channel_path.display()))?,
    )
    .with_context(|| format!("{} is invalid", channel_path.display()))?;
    if channel.preferred_port == 0 {
        bail!("Developer release channel bootstrap listener is invalid");
    }

    fs::create_dir_all(&config_dir)
        .with_context(|| format!("cannot create {}", config_dir.display()))?;
    read_or_create_install(&config_dir, &channel)?;
    persist_media_root(&config_dir, media_root)?;

    let registry = StartupRegistry {
        schema: STARTUP_SCHEMA,
        release: crate::embedded::RELEASE.to_string(),
        resources: resource_map(&config_dir, &install_root, relocation)?,
    };
    let path = config_dir.join(STARTUP_FILE);
    let mut text = serde_json::to_string_pretty(&registry)?;
    text.push('\n');
    fs::write(&path, text).with_context(|| format!("cannot write {}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> (PathBuf, PathBuf) {
        let root = std::env::temp_dir().join(format!(
            "developer-desktop-bootstrap-{}",
            uuid::Uuid::new_v4()
        ));
        let install = root.join("install");
        let config = root.join("state").join("instance");
        fs::create_dir_all(install.join("wwwroot")).unwrap();
        for alias in [
            "architecture-governance",
            "rust-engineering",
            "chrome-devtools",
        ] {
            fs::create_dir_all(install.join("skills").join(alias)).unwrap();
        }
        for file in [
            "Developer.exe",
            "repository-runner.exe",
            "repository-setup.exe",
            "component-catalog.json",
            "MicrosoftEdgeWebview2Setup.exe",
        ] {
            fs::write(install.join(file), file.as_bytes()).unwrap();
        }
        fs::write(
            install.join("channel.json"),
            br#"{"state_root":"ignored-at-runtime","preferred_port":59999,"display_name":"Developer Test"}"#,
        )
        .unwrap();
        (install, config)
    }

    #[test]
    fn bootstrap_persists_absolute_resource_authority_and_instance_state() {
        let (install, config) = fixture();
        run(&config, &install, None, &RelocationRoots::default()).unwrap();

        let startup: Value =
            serde_json::from_slice(&fs::read(config.join("startup.json")).unwrap()).unwrap();
        assert_eq!(startup["schema"], 1);
        assert_eq!(startup["release"], crate::embedded::RELEASE);
        assert_eq!(
            startup["resources"]["core.runner"]["path"],
            install
                .join("repository-runner.exe")
                .to_string_lossy()
                .as_ref()
        );
        assert_eq!(
            startup["resources"]["browser.profile"]["path"],
            config
                .join("browser")
                .join("chrome-profile")
                .to_string_lossy()
                .as_ref()
        );
        assert_eq!(
            startup["resources"]["desktop.webview-profile"]["path"],
            config
                .join("desktop")
                .join("webview2")
                .to_string_lossy()
                .as_ref()
        );
        assert!(
            startup["resources"]["core.runner"]["sha256"]
                .as_str()
                .is_some_and(|value| value.len() == 64)
        );

        let install_json: Value =
            serde_json::from_slice(&fs::read(config.join("install.json")).unwrap()).unwrap();
        let machine_name = current_lease_owner().unwrap();
        assert_eq!(install_json["instance"], machine_name);
        assert_eq!(install_json["slug"], machine_name);
        assert_eq!(install_json["lease_owner"], machine_name);
        assert!(valid_loopback_listener(
            install_json["listen"].as_str().unwrap()
        ));
        assert_eq!(install_json["release"], crate::embedded::RELEASE);

        fs::remove_dir_all(install.parent().unwrap()).unwrap();
    }
    #[test]
    fn bootstrap_registers_optional_install_relative_managed_browser() {
        let (install, config) = fixture();
        let chrome = install.join("browser").join("chrome.exe");
        fs::create_dir_all(chrome.parent().unwrap()).unwrap();
        fs::write(&chrome, b"managed chrome fixture").unwrap();

        run(&config, &install, None, &RelocationRoots::default()).unwrap();
        let startup: Value =
            serde_json::from_slice(&fs::read(config.join("startup.json")).unwrap()).unwrap();
        assert_eq!(
            startup["resources"]["browser.chrome"]["path"],
            chrome.to_string_lossy().as_ref()
        );
        assert_eq!(
            startup["resources"]["browser.chrome"]["management"],
            "developer"
        );
        assert_eq!(startup["resources"]["browser.chrome"]["kind"], "file");

        fs::remove_dir_all(install.parent().unwrap()).unwrap();
    }

    #[test]
    fn bootstrap_persists_selected_artifact_media_root() {
        let (install, config) = fixture();
        let media = install.parent().unwrap().join("media");
        fs::create_dir_all(&media).unwrap();

        run(&config, &install, Some(&media), &RelocationRoots::default()).unwrap();

        let value: Value = serde_json::from_slice(
            &fs::read(config.join("artifacts").join("media-root.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(value["schema"], 1);
        assert_eq!(value["root"], media.to_string_lossy().as_ref());
        fs::remove_dir_all(install.parent().unwrap()).unwrap();
    }

    #[test]
    fn bootstrap_migrates_legacy_alias_identity_to_exact_os_username() {
        let (install, config) = fixture();
        fs::create_dir_all(&config).unwrap();
        fs::write(
            config.join("install.json"),
            br#"{"state_version":2,"instance":"custom","slug":"custom-runner","listen":"127.0.0.1:48888","account_id":"keep","release":"old"}"#,
        )
        .unwrap();

        run(&config, &install, None, &RelocationRoots::default()).unwrap();

        let value: Value =
            serde_json::from_slice(&fs::read(config.join("install.json")).unwrap()).unwrap();
        let machine_name = current_lease_owner().unwrap();
        assert_eq!(value["instance"], machine_name);
        assert_eq!(value["slug"], machine_name);
        assert_eq!(value["lease_owner"], machine_name);
        assert_eq!(value["account_id"], "keep");
        assert_eq!(value["release"], crate::embedded::RELEASE);

        fs::remove_dir_all(install.parent().unwrap()).unwrap();
    }

    #[test]
    fn bootstrap_records_independently_relocated_state_resources() {
        let (install, config) = fixture();
        let root = install.parent().unwrap();
        let jobs = root.join("relocated-jobs");
        let temp = root.join("relocated-temp");
        let workspaces = root.join("relocated-workspaces");
        let browser = root.join("relocated-browser-profile");
        let webview = root.join("relocated-webview-profile");
        run(
            &config,
            &install,
            None,
            &RelocationRoots {
                jobs: Some(jobs.clone()),
                temp: Some(temp.clone()),
                workspaces: Some(workspaces.clone()),
                browser_profile: Some(browser.clone()),
                webview_profile: Some(webview.clone()),
            },
        )
        .unwrap();
        let startup: Value =
            serde_json::from_slice(&fs::read(config.join("startup.json")).unwrap()).unwrap();
        for (id, expected) in [
            ("state.jobs", jobs),
            ("state.temp", temp),
            ("state.workspaces", workspaces),
            ("browser.profile", browser),
            ("desktop.webview-profile", webview),
        ] {
            assert_eq!(
                startup["resources"][id]["path"],
                expected.to_string_lossy().as_ref()
            );
            assert_eq!(startup["resources"][id]["kind"], "state-directory");
            assert!(expected.is_dir());
        }
        fs::remove_dir_all(root).unwrap();
    }
}
