//! Single logical resource-resolution authority for Developer-managed runtime resources.
//!
//! Physical paths are deployment facts. Callers ask for logical resources and receive
//! management, path, version/integrity metadata and the authority that resolved them.

use std::path::{Path, PathBuf};

use serde::Serialize;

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

    pub(crate) fn jobs_state(&self) -> ResolvedResource {
        self.instance_path("state.jobs", "jobs")
    }

    pub(crate) fn temp_state(&self) -> ResolvedResource {
        self.instance_path("state.temp", "temp")
    }

    pub(crate) fn browser_profile(&self) -> ResolvedResource {
        self.instance_path("browser.profile", "desktop/webview2")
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
        let jobs = resolver.jobs_state();
        let temp = resolver.temp_state();
        let browser = resolver.browser_profile();

        assert_eq!(jobs.logical_id, "state.jobs");
        assert_eq!(jobs.path, config.join("jobs"));
        assert_eq!(jobs.management, ResourceManagement::DeveloperManaged);
        assert_eq!(jobs.authority, "instance-layout");
        assert_eq!(temp.path, config.join("temp"));
        assert_eq!(browser.path, config.join("desktop/webview2"));
        assert_ne!(jobs.path, temp.path);
        assert_ne!(jobs.path, browser.path);
    }

    #[test]
    fn separate_instance_roots_never_share_managed_state() {
        let first = Resolver::new(Path::new("D:/DeveloperV7/State/instance-a"));
        let second = Resolver::new(Path::new("E:/DeveloperV7/State/instance-b"));

        assert_ne!(first.jobs_state().path, second.jobs_state().path);
        assert_ne!(first.temp_state().path, second.temp_state().path);
        assert_ne!(first.browser_profile().path, second.browser_profile().path);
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
}
