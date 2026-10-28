//! Instance-scoped local installation state.
//!
//! Every concrete deployment identity belongs to one owner-selected local instance under
//! `~/.config/repository-runtime/instances/<instance>/`. The release bundle has no active
//! instance selector and no deployment-specific identity of its own.

use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use semver::Version;
use serde::{Deserialize, Serialize};

const CURRENT_STATE_VERSION: u32 = 2;

fn current_state_version() -> u32 {
    CURRENT_STATE_VERSION
}

/// The exact non-secret desired/applied identity of one local installation instance.
/// Secrets remain separate owner-only files in the same instance directory.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Install {
    #[serde(default = "current_state_version")]
    pub state_version: u32,
    pub instance: String,
    pub account_id: String,
    pub zone_id: String,
    pub zone_name: String,
    pub slug: String,
    pub public_origin: String,
    pub worker_script: String,
    pub runner_origin: String,
    pub tunnel_name: String,
    pub tunnel_id: String,
    pub listen: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub network_namespace: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub network_namespace_unit: Option<String>,
    pub release: String,
}

#[derive(Debug, Clone)]
pub struct Paths {
    pub config_dir: PathBuf,
    pub install_json: PathBuf,
    pub tunnel_token: PathBuf,
    pub cloudflare_token: PathBuf,
    pub runner_binary: PathBuf,
    pub cloudflared_binary: PathBuf,
}

pub fn read_secret_file(path: &Path) -> Result<String> {
    let value =
        fs::read_to_string(path).with_context(|| format!("cannot read {}", path.display()))?;
    let value = value.trim().to_string();
    if value.is_empty() {
        bail!("{} is empty", path.display());
    }
    Ok(value)
}

impl Paths {
    /// One instance directory. The caller validates `instance` before constructing this path.
    pub fn resolve(home: &Path, instance: &str) -> Self {
        let config_dir = home
            .join(".config")
            .join("repository-runtime")
            .join("instances")
            .join(instance);
        Self {
            install_json: config_dir.join("install.json"),
            tunnel_token: config_dir.join("tunnel.token"),
            cloudflare_token: config_dir.join("cloudflare.token"),
            runner_binary: config_dir.join("repository-runner"),
            cloudflared_binary: config_dir.join("cloudflared"),
            config_dir,
        }
    }

    pub fn read_install(&self) -> Result<Option<Install>> {
        match fs::read(&self.install_json) {
            Ok(bytes) => Ok(Some(serde_json::from_slice(&bytes).with_context(|| {
                format!(
                    "{} is not readable install metadata",
                    self.install_json.display()
                )
            })?)),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(error) => {
                Err(error).with_context(|| format!("cannot read {}", self.install_json.display()))
            }
        }
    }

    pub fn read_secret(&self, path: &Path) -> Result<String> {
        read_secret_file(path)
    }

    pub fn write_install(&self, install: &Install) -> Result<()> {
        fs::create_dir_all(&self.config_dir)
            .with_context(|| format!("cannot create {}", self.config_dir.display()))?;
        let mut text = serde_json::to_string_pretty(install)?;
        text.push('\n');
        fs::write(&self.install_json, text)
            .with_context(|| format!("cannot write {}", self.install_json.display()))
    }

    /// Writes one owner-only (0600) secret. The value is never printed and never enters
    /// `install.json`.
    pub fn write_secret(&self, path: &Path, value: &str) -> Result<()> {
        fs::create_dir_all(&self.config_dir)
            .with_context(|| format!("cannot create {}", self.config_dir.display()))?;
        let mut options = fs::OpenOptions::new();
        options.write(true).create(true).truncate(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options
            .open(path)
            .with_context(|| format!("cannot write {}", path.display()))?;
        file.write_all(value.as_bytes())?;
        file.write_all(b"\n")?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(path, fs::Permissions::from_mode(0o600))?;
        }
        Ok(())
    }
}

/// A rerun of one local instance is an idempotent reconcile, not an identity retarget.
/// A different deployment identity always uses a different instance.
pub fn guard_existing(existing: Option<&Install>, desired: &Install) -> Result<()> {
    let Some(existing) = existing else {
        return Ok(());
    };
    let mut comparable = desired.clone();
    comparable.tunnel_id = existing.tunnel_id.clone();
    comparable.release = existing.release.clone();
    if existing == &comparable {
        return Ok(());
    }
    bail!(
        "ExistingInstallation: instance {} already owns a different deployment identity; \
         create a new instance",
        existing.instance
    )
}

fn comparable_release(value: &str) -> Result<Version> {
    let normalized = if value.matches('.').count() == 1 {
        format!("{value}.0")
    } else {
        value.to_owned()
    };
    Version::parse(&normalized)
        .with_context(|| format!("release {value:?} is not numeric X.Y or SemVer"))
}

pub fn guard_update(
    installed_release: &str,
    candidate_release: &str,
    allow_release_rebase: bool,
) -> Result<()> {
    let installed = comparable_release(installed_release)?;
    let candidate = comparable_release(candidate_release)?;
    if installed > candidate && !allow_release_rebase {
        bail!(
            "DowngradeRejected: installed release {installed_release} is newer than candidate {candidate_release}; an intentional numbering rebase requires --allow-release-rebase"
        );
    }
    Ok(())
}

pub fn current_state_version_value() -> u32 {
    CURRENT_STATE_VERSION
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn instance_paths_are_isolated() {
        let home = Path::new("/home/tester");
        let a = Paths::resolve(home, "alpha");
        let b = Paths::resolve(home, "beta");
        assert_ne!(a.config_dir, b.config_dir);
        assert_eq!(
            a.install_json,
            PathBuf::from("/home/tester/.config/repository-runtime/instances/alpha/install.json")
        );
    }
    #[test]
    fn forward_update_allows_equal_or_newer_and_requires_explicit_release_rebase() {
        guard_update("16.0.0", "16.0.0", false).unwrap();
        guard_update("16.0.0", "17.0.0", false).unwrap();
        guard_update("20.5", "20.6", false).unwrap();
        assert!(guard_update("21.4.7", "20.5", false).is_err());
        guard_update("21.4.7", "20.5", true).unwrap();
    }
}
