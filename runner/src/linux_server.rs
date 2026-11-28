//! Linux operator entry points. Remote registration is deliberately separate from local init.
use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::Path;

use anyhow::{Context, Result, bail};
use serde_json::json;

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct BootstrapCredentials {
    github_token: String,
    workers_ai: crate::retrieval::Settings,
}

fn import_credentials(config: &Path) -> Result<()> {
    crate::observability::install(config)?;
    let mut input = Vec::new();
    let limit = crate::server::OWNER_CAPABILITY_BODY_LIMIT;
    std::io::stdin()
        .lock()
        .take(limit as u64 + 1)
        .read_to_end(&mut input)?;
    if input.len() > limit {
        bail!("Credential bootstrap exceeds the owner request size limit");
    }
    let credentials: BootstrapCredentials = serde_json::from_slice(&input)
        .map_err(|_| anyhow::anyhow!("Invalid credential bootstrap document"))?;
    credentials.workers_ai.validate()?;
    if matches!(credentials.workers_ai.state, crate::retrieval::State::Draft) {
        bail!("Credential bootstrap requires active Workers AI settings");
    }
    let github_token = credentials.github_token.trim();
    if github_token.is_empty() || github_token.chars().any(char::is_control) {
        bail!("Invalid GitHub token in credential bootstrap");
    }
    let github_id = crate::core::GITHUB_CREDENTIAL_ID;
    let github_exists = crate::vault::contains(config, github_id)?;
    if github_exists && crate::vault::read(config, github_id)? != github_token {
        bail!("Existing GitHub credential differs from the bootstrap");
    }
    let workers_exists = config.join("workers-ai.json").try_exists()?;
    if workers_exists
        && serde_json::to_value(crate::retrieval::load(config)?)?
            != serde_json::to_value(&credentials.workers_ai)?
    {
        bail!("Existing Workers AI settings differ from the bootstrap");
    }
    tokio::runtime::Runtime::new()?.block_on(async {
        if !github_exists {
            crate::core::set_github_credential(config, github_token)
                .await
                .map_err(|_| anyhow::anyhow!("GitHub credential validation or save failed"))?;
        }
        if !workers_exists {
            crate::retrieval::save(config, credentials.workers_ai)
                .await
                .map_err(|_| anyhow::anyhow!("Workers AI credential validation or save failed"))?;
        }
        Ok(())
    })
}

pub(crate) fn command(args: &[String]) -> Result<bool> {
    let Some(command) = args.first().map(String::as_str) else {
        return Ok(false);
    };
    if command == "version" {
        if args.len() != 1 {
            bail!("usage: developer version")
        }
        println!("{}", crate::contract::RELEASE_VERSION);
        return Ok(true);
    }
    if !matches!(
        command,
        "init" | "diagnose" | "configure-components" | "import-credentials"
    ) {
        return Ok(false);
    }
    if !(args.len() - 1).is_multiple_of(2) {
        bail!("expected explicit flag/value pairs")
    }
    let mut flags = BTreeMap::new();
    for pair in args[1..].chunks_exact(2) {
        if flags.insert(pair[0].as_str(), pair[1].as_str()).is_some() {
            bail!("duplicate flag {}", pair[0])
        }
    }
    let allowed: &[&str] = if command == "init" {
        &["--config-dir", "--slug", "--listen", "--public-origin"]
    } else if command == "configure-components" {
        &[
            "--config-dir",
            "--bundle",
            "--manifest-sha256",
            "--artifact-sha256",
        ]
    } else {
        &["--config-dir"]
    };
    if flags.keys().any(|key| !allowed.contains(key)) {
        bail!("unknown operator flag")
    }
    let config = Path::new(
        *flags
            .get("--config-dir")
            .context("--config-dir is required")?,
    );
    if !config.is_absolute() {
        bail!("--config-dir must be absolute")
    }
    if command == "import-credentials" {
        import_credentials(config)?;
        println!("{}", json!({"credentials_ready": true}));
        return Ok(true);
    }
    if command == "configure-components" {
        let bundle = Path::new(*flags.get("--bundle").context("--bundle is required")?);
        let manifest = *flags
            .get("--manifest-sha256")
            .context("--manifest-sha256 is required")?;
        let artifact = *flags
            .get("--artifact-sha256")
            .context("--artifact-sha256 is required")?;
        let providers = crate::linux_components::configure(config, bundle, manifest, artifact)?;
        println!("{}", json!({"configured":true,"providers":providers}));
        return Ok(true);
    }
    if command == "diagnose" {
        let install = crate::observability::install(config)?;
        let address: SocketAddr = install.listen.parse()?;
        if address.ip() != Ipv4Addr::LOCALHOST || address.port() == 0 {
            bail!("invalid loopback listener")
        }
        let runtime = tokio::runtime::Runtime::new()?;
        let healthy = runtime.block_on(async {
            reqwest::Client::builder()
                .no_proxy()
                .build()?
                .get(format!("http://{address}/version"))
                .send()
                .await?
                .error_for_status()?
                .json::<serde_json::Value>()
                .await
        })?;
        println!(
            "{}",
            json!({"slug":install.slug,"listen":install.listen,"local":healthy,"public_verified":false})
        );
        return Ok(true);
    }
    let slug = *flags.get("--slug").context("--slug is required")?;
    if !crate::lease::is_slug(slug) || !crate::lease::is_owner(slug) {
        bail!("invalid machine slug")
    }
    let listen = *flags.get("--listen").context("--listen is required")?;
    let address: SocketAddr = listen.parse()?;
    if address.ip() != Ipv4Addr::LOCALHOST || address.port() == 0 {
        bail!("listener must be 127.0.0.1:<port>")
    }
    let origin = *flags
        .get("--public-origin")
        .context("--public-origin is required")?;
    let url = reqwest::Url::parse(origin)?;
    if url.scheme() != "https" || url.origin().ascii_serialization() != origin {
        bail!("public origin must be an exact HTTPS origin")
    }
    let identity = json!({"slug":slug,"lease_owner":slug,"listen":listen,"public_origin":origin,"release":crate::contract::RELEASE_VERSION,"transport":"server"});
    fs::create_dir_all(config)?;
    fs::set_permissions(config, fs::Permissions::from_mode(0o700))?;
    let path = config.join("install.json");
    if path.exists() {
        let current: serde_json::Value = serde_json::from_slice(&fs::read(&path)?)?;
        if current != identity {
            bail!("existing installation differs; refusing identity overwrite")
        }
    } else {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(path)?;
        file.write_all(&serde_json::to_vec_pretty(&identity)?)?;
        file.sync_all()?;
    }
    // Resume an interrupted init without overwriting any existing owner configuration.
    if !config.join("runtime.json").exists() {
        crate::core::runtime_config::RuntimeConfig::default().save(config)?;
    }
    if !config.join("instance-settings.json").exists() {
        let mut settings = crate::execution_target::InstanceSettings::default();
        settings.network.mode = crate::network::NetworkMode::Direct;
        settings.save(config)?;
    }
    println!(
        "{}",
        json!({"initialized":true,"slug":slug,"remote_registered":false})
    );
    Ok(true)
}
