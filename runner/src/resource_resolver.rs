//! Single logical resource-resolution authority for Developer-managed runtime resources.
//!
//! Physical paths are deployment facts. Callers ask for logical resources and receive
//! management, path, version/integrity metadata and the authority that resolved them.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum ResourceManagement {
    DeveloperManaged,
    SystemManaged,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct ResolvedResource {
    pub logical_id: String,
    pub management: ResourceManagement,
    pub path: PathBuf,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub integrity_sha256: Option<String>,
    pub authority: String,
}

#[derive(Clone, Debug, Deserialize)]
struct StartupRegistry {
    schema: u32,
    release: String,
    resources: BTreeMap<String, StartupResource>,
}

#[derive(Clone, Debug, Deserialize)]
struct StartupResource {
    management: String,
    kind: String,
    path: String,
    #[serde(default)]
    version: Option<String>,
    #[serde(default)]
    sha256: Option<String>,
}

pub(crate) fn sha256_file(path: &Path) -> Result<String> {
    let bytes = fs::read(path).with_context(|| format!("cannot read {}", path.display()))?;
    let digest = Sha256::digest(bytes);
    let mut text = String::with_capacity(digest.len() * 2);
    for byte in digest {
        use std::fmt::Write as _;
        write!(&mut text, "{byte:02x}").expect("writing to String cannot fail");
    }
    Ok(text)
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Resolver<'a> {
    config_dir: &'a Path,
}

impl<'a> Resolver<'a> {
    pub(crate) fn new(config_dir: &'a Path) -> Self {
        Self { config_dir }
    }

    fn instance_path(&self, logical_id: &str, relative: &str) -> ResolvedResource {
        ResolvedResource {
            logical_id: logical_id.to_string(),
            management: ResourceManagement::DeveloperManaged,
            path: self.config_dir.join(relative),
            version: None,
            integrity_sha256: None,
            authority: "instance-layout".to_string(),
        }
    }

    fn relocatable_state(&self, logical_id: &str, relative: &str) -> Result<ResolvedResource> {
        let startup_path = self.config_dir.join("startup.json");
        if !startup_path.is_file() {
            return Ok(self.instance_path(logical_id, relative));
        }
        let registry = self.startup_registry()?;
        let Some(record) = registry.resources.get(logical_id) else {
            // Explicit compatibility with pre-relocation startup registries. New bootstrap output
            // always records relocatable state resources; no OS/AppData/TEMP fallback is consulted.
            let mut resource = self.instance_path(logical_id, relative);
            resource.authority = "legacy-explicit-config-dir".to_string();
            return Ok(resource);
        };
        if record.management != "developer" || record.kind != "state-directory" {
            bail!(
                "Developer relocatable resource {logical_id} must be a developer state-directory"
            );
        }
        self.startup(logical_id)
    }

    pub(crate) fn instance_state(&self) -> ResolvedResource {
        ResolvedResource {
            logical_id: "state.instance".to_string(),
            management: ResourceManagement::DeveloperManaged,
            path: self.config_dir.to_path_buf(),
            version: None,
            integrity_sha256: None,
            authority: "explicit-config-dir".to_string(),
        }
    }

    pub(crate) fn jobs_state(&self) -> Result<ResolvedResource> {
        self.relocatable_state("state.jobs", "jobs")
    }

    pub(crate) fn workspaces_state(&self) -> Result<ResolvedResource> {
        self.relocatable_state("state.workspaces", "workspaces")
    }

    pub(crate) fn temp_state(&self) -> Result<ResolvedResource> {
        self.relocatable_state("state.temp", "temp")
    }

    pub(crate) fn browser_profile(&self) -> Result<ResolvedResource> {
        self.relocatable_state("browser.profile", "browser/chrome-profile")
    }

    pub(crate) fn component(
        &self,
        logical_id: &str,
        component: &str,
        version: Option<&str>,
        key: &str,
    ) -> Option<ResolvedResource> {
        let record = crate::components::resource_record(self.config_dir, component, version, key)?;
        let management = match record.management.as_str() {
            "developer" => ResourceManagement::DeveloperManaged,
            "system" => ResourceManagement::SystemManaged,
            _ => return None,
        };
        Some(ResolvedResource {
            logical_id: logical_id.to_string(),
            management,
            path: record.path,
            version: Some(record.version),
            integrity_sha256: record.artifact_sha256,
            authority: format!("component-receipt:{component}"),
        })
    }

    pub(crate) fn activation(
        &self,
        logical_id: &str,
        activation_digest: &str,
        key: &str,
    ) -> Option<ResolvedResource> {
        let activation =
            crate::components::read_activation(self.config_dir, activation_digest).ok()?;
        let path = PathBuf::from(activation.resources.get(key)?);
        if !path.is_file() {
            return None;
        }
        Some(ResolvedResource {
            logical_id: logical_id.to_string(),
            management: ResourceManagement::DeveloperManaged,
            path,
            version: None,
            integrity_sha256: Some(activation_digest.to_ascii_lowercase()),
            authority: format!("component-activation:{}", activation.server),
        })
    }

    fn startup_registry(&self) -> Result<StartupRegistry> {
        let path = self.config_dir.join("startup.json");
        let registry: StartupRegistry = serde_json::from_slice(
            &fs::read(&path).with_context(|| format!("cannot read {}", path.display()))?,
        )
        .with_context(|| format!("{} is not valid startup authority", path.display()))?;
        if registry.schema != 1 {
            bail!("Developer startup authority schema is unsupported");
        }
        Ok(registry)
    }

    pub(crate) fn startup(&self, logical_id: &str) -> Result<ResolvedResource> {
        self.startup_for_release(logical_id, crate::contract::RELEASE_VERSION)
    }

    pub(crate) fn startup_registered_release(&self, logical_id: &str) -> Result<ResolvedResource> {
        let release = self.startup_registry()?.release;
        self.startup_for_release(logical_id, &release)
    }

    pub(crate) fn startup_for_release(
        &self,
        logical_id: &str,
        expected_release: &str,
    ) -> Result<ResolvedResource> {
        let registry = self.startup_registry()?;
        let record = registry
            .resources
            .get(logical_id)
            .with_context(|| format!("Developer startup authority does not define {logical_id}"))?;
        // Relocatable instance state is shared across prepared and draining generations.
        // A committing host validates the prepared candidate's release, not its own.
        if record.kind != "state-directory" && registry.release != expected_release {
            bail!(
                "Developer startup authority release {} does not match Runner release {}",
                registry.release,
                expected_release
            );
        }
        let management = match record.management.as_str() {
            "developer" => ResourceManagement::DeveloperManaged,
            "system" => ResourceManagement::SystemManaged,
            _ => bail!("Developer startup resource {logical_id} has invalid management authority"),
        };
        let path = PathBuf::from(&record.path);
        if !path.is_absolute() {
            bail!("Developer startup resource {logical_id} path is not absolute");
        }

        match record.kind.as_str() {
            "file" => {
                if !path.is_file() {
                    bail!("Developer startup resource {logical_id} is unavailable");
                }
                if management == ResourceManagement::DeveloperManaged {
                    if record.version.as_deref() != Some(registry.release.as_str()) {
                        bail!(
                            "Developer startup resource {logical_id} is not compatible with release {}",
                            registry.release
                        );
                    }
                    let expected = record
                        .sha256
                        .as_deref()
                        .filter(|value| {
                            value.len() == 64
                                && value.bytes().all(|byte| byte.is_ascii_hexdigit())
                        })
                        .with_context(|| {
                            format!(
                                "Developer startup resource {logical_id} is missing SHA-256 integrity metadata"
                            )
                        })?;
                    let actual = sha256_file(&path)?;
                    if !actual.eq_ignore_ascii_case(expected) {
                        bail!("Developer startup resource {logical_id} failed SHA-256 validation");
                    }
                }
            }
            "directory" => {
                if !path.is_dir() {
                    bail!("Developer startup resource {logical_id} directory is unavailable");
                }
                if management == ResourceManagement::DeveloperManaged
                    && record.version.as_deref() != Some(registry.release.as_str())
                {
                    bail!(
                        "Developer startup resource {logical_id} is not compatible with release {}",
                        registry.release
                    );
                }
            }
            "state-directory" => {
                if !path.is_dir() {
                    bail!("Developer startup state resource {logical_id} is unavailable");
                }
            }
            _ => bail!("Developer startup resource {logical_id} has invalid resource kind"),
        }

        Ok(ResolvedResource {
            logical_id: logical_id.to_string(),
            management,
            path,
            version: record.version.clone(),
            integrity_sha256: record.sha256.clone(),
            authority: "startup-registry".to_string(),
        })
    }

    #[cfg(windows)]
    pub(crate) fn validate_runner_startup(&self) -> Result<()> {
        let expected = self.startup("core.runner")?;
        for logical_id in [
            "core.channel",
            "core.component-catalog",
            "skill.chrome-devtools",
        ] {
            self.startup(logical_id)?;
        }

        let expected = fs::canonicalize(&expected.path)
            .with_context(|| format!("cannot canonicalize {}", expected.path.display()))?;
        let current =
            std::env::current_exe().context("cannot resolve current Runner executable")?;
        let current = fs::canonicalize(&current)
            .with_context(|| format!("cannot canonicalize {}", current.display()))?;
        if current != expected {
            bail!("Runner executable does not match startup authority core.runner");
        }
        Ok(())
    }

    pub(crate) fn system_program(logical_id: &str, command: &str) -> ResolvedResource {
        ResolvedResource {
            logical_id: logical_id.to_string(),
            management: ResourceManagement::SystemManaged,
            path: PathBuf::from(command),
            version: None,
            integrity_sha256: None,
            authority: "system-search-path".to_string(),
        }
    }

    pub(crate) fn component_or_system_program(
        &self,
        logical_id: &str,
        component: &str,
        key: &str,
        system_command: &str,
    ) -> ResolvedResource {
        self.component(logical_id, component, None, key)
            .unwrap_or_else(|| Self::system_program(logical_id, system_command))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn instance_resources_are_independent_and_metadata_is_explicit() {
        let config = Path::new("D:/state/instance");
        let resolver = Resolver::new(config);
        let jobs = resolver.jobs_state().unwrap();
        let temp = resolver.temp_state().unwrap();
        let browser = resolver.browser_profile().unwrap();

        assert_eq!(jobs.logical_id, "state.jobs");
        assert_eq!(jobs.path, config.join("jobs"));
        assert_eq!(jobs.management, ResourceManagement::DeveloperManaged);
        assert_eq!(jobs.authority, "instance-layout");
        assert_eq!(temp.path, config.join("temp"));
        assert_eq!(browser.path, config.join("browser/chrome-profile"));
        assert_ne!(jobs.path, temp.path);
        assert_ne!(jobs.path, browser.path);
    }

    #[test]
    fn separate_instance_roots_never_share_managed_state() {
        let first = Resolver::new(Path::new("D:/DeveloperV7/State/instance-a"));
        let second = Resolver::new(Path::new("E:/DeveloperV7/State/instance-b"));

        assert_ne!(
            first.jobs_state().unwrap().path,
            second.jobs_state().unwrap().path
        );
        assert_ne!(
            first.temp_state().unwrap().path,
            second.temp_state().unwrap().path
        );
        assert_ne!(
            first.browser_profile().unwrap().path,
            second.browser_profile().unwrap().path
        );
    }

    #[test]
    fn startup_registry_can_relocate_state_resources_independently() {
        let root = std::env::temp_dir().join(format!(
            "developer-state-relocation-{}",
            uuid::Uuid::new_v4().simple()
        ));
        let config = root.join("instance");
        fs::create_dir_all(&config).unwrap();
        let jobs = root.join("jobs-anywhere");
        let temp = root.join("temp-anywhere");
        let workspaces = root.join("workspaces-anywhere");
        let browser = root.join("browser-profile-anywhere");
        for path in [&jobs, &temp, &workspaces, &browser] {
            fs::create_dir_all(path).unwrap();
        }
        let state = |path: &Path| {
            serde_json::json!({
                "management": "developer",
                "kind": "state-directory",
                "path": path,
            })
        };
        fs::write(
            config.join("startup.json"),
            serde_json::to_vec_pretty(&serde_json::json!({
                "schema": 1,
                "release": crate::contract::RELEASE_VERSION,
                "resources": {
                    "state.jobs": state(&jobs),
                    "state.temp": state(&temp),
                    "state.workspaces": state(&workspaces),
                    "browser.profile": state(&browser),
                }
            }))
            .unwrap(),
        )
        .unwrap();
        let resolver = Resolver::new(&config);
        for (resolved, expected) in [
            (resolver.jobs_state().unwrap(), jobs),
            (resolver.temp_state().unwrap(), temp),
            (resolver.workspaces_state().unwrap(), workspaces),
            (resolver.browser_profile().unwrap(), browser),
        ] {
            assert_eq!(resolved.path, expected);
            assert_eq!(resolved.authority, "startup-registry");
        }
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn system_program_is_an_explicit_exception_not_a_developer_path() {
        let git = Resolver::system_program("system.git", "git");
        assert_eq!(git.management, ResourceManagement::SystemManaged);
        assert_eq!(git.path, PathBuf::from("git"));
        assert_eq!(git.authority, "system-search-path");
        assert!(git.version.is_none());
        assert!(git.integrity_sha256.is_none());
    }

    #[test]
    fn prepared_generation_shares_state_but_cannot_resolve_another_releases_core() {
        let root = std::env::temp_dir().join(format!(
            "developer-generation-state-{}",
            uuid::Uuid::new_v4()
        ));
        let jobs = root.join("relocated-jobs");
        fs::create_dir_all(&jobs).unwrap();
        let core = root.join("old-runner.exe");
        fs::write(&core, b"verified candidate").unwrap();
        let digest = sha256_file(&core).unwrap();
        fs::write(root.join("startup.json"), serde_json::to_vec(&serde_json::json!({
            "schema":1,"release":"0.0.0",
            "resources":{
                "state.jobs":{"management":"developer","kind":"state-directory","path":jobs},
                "core.runner":{"management":"developer","kind":"file","path":core,"version":"0.0.0","sha256":digest}
            }
        })).unwrap()).unwrap();
        let resolver = Resolver::new(&root);
        assert_eq!(resolver.jobs_state().unwrap().path, jobs);
        assert!(
            resolver
                .startup("core.runner")
                .unwrap_err()
                .to_string()
                .contains("does not match Runner release")
        );
        assert_eq!(
            resolver
                .startup_for_release("core.runner", "0.0.0")
                .unwrap()
                .path,
            core
        );
        assert_eq!(
            resolver
                .startup_registered_release("core.runner")
                .unwrap()
                .path,
            core
        );
        fs::write(&core, b"tampered candidate").unwrap();
        assert!(
            resolver
                .startup_for_release("core.runner", "0.0.0")
                .is_err()
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn startup_registry_accepts_relocated_resource_and_rejects_tampering() {
        let root = std::env::temp_dir().join(format!(
            "developer-startup-resolver-{}",
            uuid::Uuid::new_v4()
        ));
        let config = root.join("state").join("instance");
        let relocated = root.join("unrelated-drive-shape").join("core");
        fs::create_dir_all(&config).unwrap();
        fs::create_dir_all(&relocated).unwrap();
        let runner = relocated.join("runner-any-name.exe");
        fs::write(&runner, b"verified-runner").unwrap();
        let digest = sha256_file(&runner).unwrap();
        let startup = serde_json::json!({
            "schema": 1,
            "release": crate::contract::RELEASE_VERSION,
            "resources": {
                "core.runner": {
                    "management": "developer",
                    "kind": "file",
                    "path": runner,
                    "version": crate::contract::RELEASE_VERSION,
                    "sha256": digest
                }
            }
        });
        fs::write(
            config.join("startup.json"),
            serde_json::to_vec_pretty(&startup).unwrap(),
        )
        .unwrap();

        let resolved = Resolver::new(&config).startup("core.runner").unwrap();
        assert_eq!(resolved.path, relocated.join("runner-any-name.exe"));
        assert_eq!(resolved.authority, "startup-registry");
        assert_eq!(resolved.management, ResourceManagement::DeveloperManaged);

        fs::write(relocated.join("runner-any-name.exe"), b"tampered").unwrap();
        let error = Resolver::new(&config)
            .startup("core.runner")
            .unwrap_err()
            .to_string();
        assert!(error.contains("SHA-256"), "{error}");

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn startup_registry_rejects_relative_physical_paths() {
        let root = std::env::temp_dir().join(format!(
            "developer-startup-relative-{}",
            uuid::Uuid::new_v4()
        ));
        fs::create_dir_all(&root).unwrap();
        fs::write(
            root.join("startup.json"),
            serde_json::to_vec_pretty(&serde_json::json!({
                "schema": 1,
                "release": crate::contract::RELEASE_VERSION,
                "resources": {
                    "core.runner": {
                        "management": "developer",
                        "kind": "file",
                        "path": "relative/runner.exe",
                        "version": crate::contract::RELEASE_VERSION,
                        "sha256": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
                    }
                }
            }))
            .unwrap(),
        )
        .unwrap();

        let error = Resolver::new(&root)
            .startup("core.runner")
            .unwrap_err()
            .to_string();
        assert!(error.contains("not absolute"), "{error}");
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn component_resources_and_browser_profile_can_use_independent_roots() {
        let root = std::env::temp_dir().join(format!(
            "developer-component-relocation-{}",
            uuid::Uuid::new_v4().simple()
        ));
        let config = root.join("instance");
        let first_root = root.join("component-a-root");
        let second_root = root.join("component-b-root");
        let profile_root = root.join("browser-profile-root");
        fs::create_dir_all(config.join("components").join("active")).unwrap();
        fs::create_dir_all(&first_root).unwrap();
        fs::create_dir_all(&second_root).unwrap();
        fs::create_dir_all(&profile_root).unwrap();
        let first = first_root.join("first.exe");
        let second = second_root.join("browser.exe");
        fs::write(&first, b"component-a").unwrap();
        fs::write(&second, b"browser-component").unwrap();
        for (id, key, path) in [
            ("component-a", "binary", &first),
            ("browser-runtime", "browser", &second),
        ] {
            fs::write(
                config
                    .join("components")
                    .join("active")
                    .join(format!("{id}.json")),
                serde_json::to_vec_pretty(&serde_json::json!({
                    "id": id,
                    "version": "1.0.0",
                    "management": "developer",
                    "catalog_version": "7.0.0",
                    "artifact_sha256": null,
                    "installed_at": 1,
                    "resources": { (key): path.to_string_lossy() }
                }))
                .unwrap(),
            )
            .unwrap();
        }
        fs::write(
            config.join("startup.json"),
            serde_json::to_vec_pretty(&serde_json::json!({
                "schema": 1,
                "release": crate::contract::RELEASE_VERSION,
                "resources": {
                    "browser.profile": {
                        "management": "developer",
                        "kind": "state-directory",
                        "path": profile_root,
                    }
                }
            }))
            .unwrap(),
        )
        .unwrap();

        let resolver = Resolver::new(&config);
        let a = resolver
            .component("component.a.binary", "component-a", None, "binary")
            .unwrap();
        let browser = resolver
            .component("browser.binary", "browser-runtime", None, "browser")
            .unwrap();
        let profile = resolver.browser_profile().unwrap();
        assert_eq!(a.path, first);
        assert_eq!(browser.path, second);
        assert_eq!(profile.path, profile_root);
        assert_ne!(a.path.parent(), browser.path.parent());
        assert_ne!(browser.path.parent(), Some(profile.path.as_path()));
        assert_eq!(a.authority, "component-receipt:component-a");
        assert_eq!(browser.authority, "component-receipt:browser-runtime");
        assert_eq!(profile.authority, "startup-registry");
        fs::remove_dir_all(root).unwrap();
    }
}

#[cfg(test)]
mod source_contract_tests {
    #[test]
    fn durable_jobs_do_not_use_os_temp_as_runtime_authority() {
        let source = include_str!("host_job.rs");
        let production = source.split("#[cfg(test)]").next().unwrap_or(source);
        assert!(
            !production.contains("std::env::temp_dir"),
            "durable managed-execution state must resolve from state.jobs, not OS temp"
        );
        assert!(
            production.contains("resource_resolver::Resolver::new(config_dir)"),
            "host_job must obtain its durable root from the Resolver"
        );
    }

    #[test]
    fn migrated_component_consumers_do_not_bypass_the_resolver() {
        for (name, source) in [
            ("platform", include_str!("platform.rs")),
            ("windows_release", include_str!("windows_release.rs")),
            ("agent_lifecycle", include_str!("agent_lifecycle.rs")),
            ("readiness", include_str!("readiness.rs")),
        ] {
            assert!(
                !source.contains("components::resource("),
                "{name} must resolve component resources through resource_resolver"
            );
        }
    }

    #[test]
    fn windows_startup_has_no_implicit_runtime_path_authority() {
        let desktop = include_str!("../../desktop/Developer.Desktop/DesktopConfiguration.cs");
        for forbidden in [
            "DEVELOPER_CONFIG_DIR",
            "LocalApplicationData",
            "AppContext.BaseDirectory",
            "ChannelConfiguration",
        ] {
            assert!(
                !desktop.contains(forbidden),
                "DesktopConfiguration must not contain runtime fallback {forbidden}"
            );
        }
        assert!(desktop.contains("StartupResourceResolver.Load"));
        assert!(desktop.contains("ConfigDirectory"));

        let host = include_str!("../../desktop/Developer.Desktop/AgentProcessHost.cs");
        assert!(!host.contains("AppContext.BaseDirectory"));
        assert!(host.contains("configuration.RunnerExecutable"));
        assert!(host.contains("GenerationHostHeader"));
        assert!(host.contains("\"generation-host\""));
        assert!(host.contains("\"windows-generation\""));
        assert!(!host.contains("JobObjectLimitKillOnJobClose"));

        let lifecycle = include_str!("agent_lifecycle.rs");
        let production = lifecycle.split("#[cfg(test)]").next().unwrap_or(lifecycle);
        for forbidden in [
            "LOCALAPPDATA",
            "Developer.AgentStartup",
            "windows-startup",
            "__windows-agent-restart",
            "CurrentVersion\\Run",
            "RegSetValueExW",
        ] {
            assert!(
                !production.contains(forbidden),
                "Runner lifecycle must not contain startup fallback {forbidden}"
            );
        }
        assert!(production.contains("Desktop will relaunch the verified core.runner"));

        let components = include_str!("components.rs");
        assert!(!components.contains("fn package_root()"));
        let release = include_str!("windows_release.rs");
        assert!(!release.contains("fn package_root()"));
    }
}
