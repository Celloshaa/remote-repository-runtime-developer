#[path = "projects.rs"]
pub(crate) mod projects;
#[path = "runtime.rs"]
mod runtime;
pub(crate) use runtime::ProviderStartupFailure;
#[path = "runtime_config.rs"]
pub(crate) mod runtime_config;
#[path = "runtime_recovery.rs"]
pub(crate) mod runtime_recovery;

use std::path::{Path, PathBuf};

use serde_json::Value;
use tokio_util::sync::CancellationToken;

use crate::contract::{
    JsonObject, ManageProjectsInput, ManageProjectsOutput, OpenRepositoryOutputToolsItem,
    ToolErrorContentCode,
};
use crate::lease::LeaseMap;

pub struct RepositorySnapshot {
    pub canonical_repository: PathBuf,
    pub project_name: String,
    pub project_source_identity: String,
    pub instructions: String,
}

pub struct CoreBuild {
    pub runtime: CoreRuntime,
}

pub struct CoreRuntime {
    runtime: runtime::Runtime,
}

#[cfg(test)]
pub(crate) async fn component_fixture_runtime(
    config: &Path,
    repository: &Path,
    project: &str,
) -> anyhow::Result<CoreRuntime> {
    let workspace = crate::workspace::repository(config, project, repository)?;
    Ok(CoreRuntime {
        runtime: runtime::Runtime::build(config, &workspace).await?,
    })
}

pub const EXECUTION_TOOL_NAME: &str = "manage_execution";
pub const CLOUDFLARE_CREDENTIAL_ID: &str = projects::CLOUDFLARE_CREDENTIAL_ID;
pub const GITHUB_CREDENTIAL_ID: &str = projects::GITHUB_CREDENTIAL_ID;

pub(crate) async fn test_mcp_server(
    config_dir: &Path,
    repository: &Path,
    execution: &crate::execution_target::ExecutionTarget,
    name: &str,
    config: &runtime_config::ServerConfig,
) -> anyhow::Result<runtime::ProviderTestResult> {
    runtime::test_server(config_dir, repository, execution, name, config).await
}

impl CoreRuntime {
    pub fn contains(&self, tool: &str) -> bool {
        self.runtime.contains(tool)
    }

    pub fn is_child_tool(&self, tool: &str) -> bool {
        self.runtime.is_child_tool(tool)
    }

    pub async fn invocation_is_read_only(
        &self,
        tool: &str,
        arguments: &JsonObject,
        cancellation: &CancellationToken,
    ) -> Result<bool, CoreFailure> {
        self.runtime
            .invocation_is_read_only(tool, arguments, cancellation)
            .await
            .map_err(map_execution_failure)
    }

    pub fn catalog_output(&self) -> Result<Vec<OpenRepositoryOutputToolsItem>, CoreFailure> {
        self.runtime.catalog_output().map_err(CoreFailure::Internal)
    }

    pub fn capability_summary(&self) -> Value {
        self.runtime.capability_summary()
    }

    pub fn execution_target(&self) -> &crate::execution_target::ExecutionTarget {
        self.runtime.execution_target()
    }

    pub(crate) fn config_dir(&self) -> &Path {
        self.runtime.config_dir()
    }

    pub fn execution_instruction(&self) -> String {
        self.runtime.execution_instruction()
    }

    pub fn skill_text(&self, name: &str) -> anyhow::Result<String> {
        self.runtime.skill_text(name)
    }
    pub fn owner_server_names(&self) -> std::collections::BTreeSet<String> {
        self.runtime.owner_server_names()
    }

    pub fn owner_skill_identities(&self) -> std::collections::BTreeMap<String, Value> {
        self.runtime.owner_skill_identities()
    }

    pub(crate) async fn provider_processes(&self) -> Vec<(u32, String)> {
        self.runtime.provider_processes().await
    }

    pub(crate) async fn close_providers(&self) {
        self.runtime.close_providers().await;
    }

    pub async fn close(&self) {
        self.runtime.close().await;
    }
    pub(crate) async fn update_child_task(
        &self,
        provider_name: &str,
        downstream_task_id: &str,
        input_responses: std::collections::BTreeMap<String, Value>,
        cancellation: &CancellationToken,
    ) -> Result<(), CoreFailure> {
        self.runtime
            .update_child_task(
                provider_name,
                downstream_task_id,
                input_responses,
                cancellation,
            )
            .await
            .map_err(map_execution_failure)
    }

    pub(crate) async fn cancel_child_task(
        &self,
        provider_name: &str,
        downstream_task_id: &str,
        cancellation: &CancellationToken,
    ) -> Result<(), CoreFailure> {
        self.runtime
            .cancel_child_task(provider_name, downstream_task_id, cancellation)
            .await
            .map_err(map_execution_failure)
    }
}

#[derive(Debug)]
pub enum CoreFailure {
    Cancelled,
    Tool {
        code: ToolErrorContentCode,
        message: String,
        details: Option<JsonObject>,
    },
    Internal(anyhow::Error),
}

impl CoreFailure {
    fn tool(code: ToolErrorContentCode, message: impl Into<String>) -> Self {
        Self::Tool {
            code,
            message: message.into(),
            details: None,
        }
    }
}

impl From<anyhow::Error> for CoreFailure {
    fn from(error: anyhow::Error) -> Self {
        Self::Internal(error)
    }
}

pub async fn manage_projects(
    config_dir: &Path,
    input: ManageProjectsInput,
    leases: &LeaseMap,
    transition: &tokio::sync::RwLock<()>,
) -> Result<ManageProjectsOutput, CoreFailure> {
    if matches!(
        &input,
        ManageProjectsInput::Repair(_)
            | ManageProjectsInput::ResetRuntimeResetMinimal(_)
            | ManageProjectsInput::SetWorkingDirs(_)
            | ManageProjectsInput::Delete(_)
    ) {
        let _configuration = transition
            .try_write()
            .map_err(|_| map_project_failure(projects::ProjectFailure::ConfigurationBusy))?;
        return projects::manage(config_dir, input, leases).map_err(map_project_failure);
    }

    let result = match input {
        ManageProjectsInput::ListRemoteRepositories(input) => {
            projects::list_remote_repositories(config_dir, input).await
        }
        ManageProjectsInput::Create(input) => {
            projects::create_ready_repository(config_dir, input, leases, transition).await
        }
        ManageProjectsInput::CloneRepository(input) => {
            projects::clone_repository(config_dir, input, leases, transition)
        }
        ManageProjectsInput::Materialize(input) => {
            projects::materialize_repository(config_dir, input, leases, transition)
        }
        ManageProjectsInput::FetchRepository(input) => {
            projects::fetch_repository(config_dir, input)
        }
        ManageProjectsInput::PullRepository(input) => {
            projects::pull_repository(config_dir, input, leases)
        }
        ManageProjectsInput::PushRepository(input) => {
            projects::push_repository(config_dir, input, leases)
        }
        input => projects::manage(config_dir, input, leases),
    };
    result.map_err(map_project_failure)
}

pub fn owner_projects(
    config_dir: &Path,
    leases: &LeaseMap,
) -> Result<ManageProjectsOutput, CoreFailure> {
    projects::owner_list(config_dir, leases).map_err(map_project_failure)
}

pub fn set_project_visibility(
    config_dir: &Path,
    project: &str,
    visible: bool,
) -> Result<(), CoreFailure> {
    projects::set_visibility(config_dir, project, visible).map_err(map_project_failure)
}

pub fn repository_root(config_dir: &Path) -> Result<Option<String>, CoreFailure> {
    projects::repository_root(config_dir).map_err(map_project_failure)
}

pub fn github_credential_configured(config_dir: &Path) -> bool {
    projects::github_credential_configured(config_dir)
}

pub fn set_repository_root(config_dir: &Path, root: &str) -> Result<String, CoreFailure> {
    projects::set_repository_root(config_dir, root).map_err(map_project_failure)
}

pub async fn set_github_credential(config_dir: &Path, token: &str) -> Result<(), CoreFailure> {
    projects::set_github_credential(config_dir, token)
        .await
        .map_err(map_project_failure)
}

pub fn promote_ephemeral_workspace(
    config_dir: &Path,
    workspace_id: &str,
    project_name: &str,
) -> Result<RepositorySnapshot, CoreFailure> {
    let snapshot = projects::promote_ephemeral_workspace(config_dir, workspace_id, project_name)
        .map_err(map_project_failure)?;
    Ok(RepositorySnapshot {
        canonical_repository: snapshot.canonical_repository,
        project_name: snapshot.project_name,
        project_source_identity: snapshot.project_source_identity,
        instructions: snapshot.instructions,
    })
}

pub fn resolve_repository(
    config_dir: &Path,
    repository: &str,
) -> Result<RepositorySnapshot, CoreFailure> {
    let snapshot =
        projects::resolve_repository(config_dir, repository).map_err(map_project_failure)?;
    Ok(RepositorySnapshot {
        canonical_repository: snapshot.canonical_repository,
        project_name: snapshot.project_name,
        project_source_identity: snapshot.project_source_identity,
        instructions: snapshot.instructions,
    })
}

pub async fn build_runtime(
    config_dir: &Path,
    workspace: &crate::workspace::Workspace,
) -> Result<CoreBuild, CoreFailure> {
    let runtime = runtime::Runtime::build(config_dir, workspace)
        .await
        .map_err(CoreFailure::Internal)?;
    runtime
        .verify_file_workspace()
        .await
        .map_err(CoreFailure::Internal)?;
    Ok(CoreBuild {
        runtime: CoreRuntime { runtime },
    })
}

pub fn server_instructions() -> &'static str {
    static INSTRUCTIONS: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    INSTRUCTIONS
        .get_or_init(|| {
            let contract: Value = serde_json::from_str(include_str!("../../CONTRACT.json"))
                .expect("embedded CONTRACT.json must be valid");
            contract
                .pointer("/serverDiscover/result/instructions")
                .and_then(Value::as_str)
                .expect("CONTRACT.json must define serverDiscover.result.instructions")
                .to_string()
        })
        .as_str()
}

pub async fn execute(
    runtime: &CoreRuntime,
    tool: &str,
    arguments: &JsonObject,
    cancellation: &CancellationToken,
) -> Result<JsonObject, CoreFailure> {
    runtime
        .runtime
        .execute_native(tool, arguments, cancellation)
        .await
        .map_err(map_execution_failure)
        .and_then(|result| runtime::native_json(&result).map_err(CoreFailure::Internal))
}

fn map_project_failure(failure: projects::ProjectFailure) -> CoreFailure {
    match failure {
        projects::ProjectFailure::ProjectNotFound => CoreFailure::tool(
            ToolErrorContentCode::ProjectNotFound,
            "Developer Project was not found",
        ),
        projects::ProjectFailure::AmbiguousWorkingDir => CoreFailure::tool(
            ToolErrorContentCode::AmbiguousWorkingDir,
            "repository is registered by more than one Developer Project",
        ),
        projects::ProjectFailure::RepositoryNotFound => CoreFailure::tool(
            ToolErrorContentCode::RepositoryNotFound,
            "repository path is not an existing registered directory",
        ),
        projects::ProjectFailure::ProjectInUse => CoreFailure::tool(
            ToolErrorContentCode::ProjectInUse,
            "Project mutation would affect a live repository lease",
        ),
        projects::ProjectFailure::ConfigurationBusy => CoreFailure::tool(
            ToolErrorContentCode::ExecutionInProgress,
            "Runner configuration is changing; retry the same repository action and do not switch to an Ephemeral Workspace",
        ),
        projects::ProjectFailure::InvalidConfig(message) => {
            CoreFailure::tool(ToolErrorContentCode::InvalidConfig, message)
        }
        projects::ProjectFailure::Internal(error) => CoreFailure::Internal(error),
    }
}

fn map_execution_failure(failure: runtime::ExecutionFailure) -> CoreFailure {
    match failure {
        runtime::ExecutionFailure::Cancelled => CoreFailure::Cancelled,
        runtime::ExecutionFailure::Tool {
            code,
            message,
            details,
        } => CoreFailure::Tool {
            code,
            message,
            details,
        },
        runtime::ExecutionFailure::Internal(error) => CoreFailure::Internal(error),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn server_instructions_keep_discovery_and_document_lifecycle_guidance() {
        let instructions = super::server_instructions();
        assert!(instructions.contains("continuous working session"));
        assert!(instructions.contains("review.owner_input_requests"));
        assert!(instructions.contains("Owner replies continue the same Turn"));
        assert!(instructions.contains("Continue independent work while waiting"));
        assert!(instructions.contains("Do not send a final answer or finalize merely to request input"));
        assert!(instructions.contains("discover_tools"));
        assert!(instructions.contains("manage_projects create"));
        assert!(instructions.contains("GitHub MCP, not Browser"));
        assert!(instructions.contains("gh not required"));
        assert!(
            instructions.contains("register it with manage_artifacts before Turn finalization")
        );
        assert!(instructions.contains("exact live lease/work_session/turn_id"));
        assert!(instructions.contains("Finalize/close never publish Git"));
        assert!(instructions.contains("Review Handoff and Onboarding every Turn"));
        assert!(!instructions.contains("staging only those Turn-owned document paths"));
        assert!(!instructions.contains("verifying the tracking remote contains the commit"));
    }
}
