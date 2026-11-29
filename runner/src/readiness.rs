//! GitNexus owns index freshness. Developer exposes its existing read-only assessment.
use crate::core::runtime_config::{ServerConfig, ServerLifecycle};
use serde_json::{Value, json};
use std::path::Path;
use tokio_util::sync::CancellationToken;

pub fn project_has_gitnexus(
    config: &crate::core::runtime_config::RuntimeConfig,
    project: &str,
) -> bool {
    config.projects.contains_key(project)
        && config
            .servers
            .get("gitnexus")
            .is_some_and(|server| server.enabled)
}

async fn wait_for_status_output<T>(
    output: impl std::future::Future<Output = std::io::Result<T>>,
    cancellation: &CancellationToken,
) -> Option<std::io::Result<T>> {
    tokio::select! {
        biased;
        output = output => Some(output),
        _ = cancellation.cancelled() => None,
    }
}

pub async fn status(
    config_dir: &Path,
    repository: &Path,
    server: Option<&ServerConfig>,
    cancellation: &CancellationToken,
) -> Value {
    let remediation = "Run the configured official GitNexus CLI analyze --index-only in this repository when missing/stale, then repeat readiness. Never reindex a healthy graph merely to open a lease. LSP complements the graph.";
    let Some(server) = server else {
        return json!({"state":"not-enabled","repository":repository,"remediation":"Enable the existing GitNexus server for this project; no capability was removed."});
    };
    let Some(command) = &server.command else {
        return json!({"state":"unknown","repository":repository,"remediation":"This remote configuration has no local official CLI. Use its native index/context resource to establish freshness."});
    };
    let mut args = server.args.clone();
    if args.last().is_none_or(|arg| arg != "mcp") {
        return json!({"state":"unknown","repository":repository,"remediation":"Configured launch command is not the official CLI mcp invocation; inspect its supported status path."});
    };
    args.pop();
    args.extend(["status".into(), "--json".into()]);

    let mut environment = server.env.clone();

    #[cfg(windows)]
    let (resolved_command, resolved_args) = if server.lifecycle == ServerLifecycle::Release {
        if let Some((release_server, activation)) =
            crate::windows_release::parse_logical_command(command)
        {
            if crate::windows_release::augment_native_environment(
                config_dir,
                release_server,
                activation,
                &mut environment,
            )
            .is_err()
            {
                return json!({"state":"unknown","repository":repository,"remediation":"The Developer-managed GitNexus runtime dependency environment could not be resolved; repair the GitNexus/Git components."});
            }
            match crate::windows_release::native_stdio(
                config_dir,
                repository,
                release_server,
                activation,
                &args,
            ) {
                Ok(resolved) => resolved,
                Err(_) => {
                    return json!({"state":"unknown","repository":repository,"remediation":"The Developer-managed GitNexus activation could not be resolved; repair the GitNexus component."});
                }
            }
        } else {
            (command.clone(), args.clone())
        }
    } else {
        (command.clone(), args.clone())
    };
    #[cfg(not(windows))]
    let (resolved_command, resolved_args) = (command.clone(), args.clone());

    let mut process = tokio::process::Command::new(&resolved_command);
    process
        .args(&resolved_args)
        .envs(&environment)
        .current_dir(repository)
        .kill_on_drop(true);
    for (name, id) in &server.env_credentials {
        let value = match crate::vault::read(config_dir, id) {
            Ok(v) => v,
            Err(_) => {
                return json!({"state":"unknown","repository":repository,"remediation":"Configured credential reference is unavailable; inspect Vault metadata."});
            }
        };
        process.env(name, value);
    }
    let output = match wait_for_status_output(process.output(), cancellation).await {
        Some(output) => output,
        None => {
            return json!({"state":"unknown","repository":repository,"remediation":"Readiness was cancelled; repeat the read-only query."});
        }
    };
    let Ok(output) = output else {
        return json!({"state":"unknown","repository":repository,"remediation":"The configured official CLI could not start; inspect its installation."});
    };
    let Ok(receipt) = serde_json::from_slice::<Value>(&output.stdout) else {
        return json!({"state":"unknown","repository":repository,"remediation":"Official status did not return a JSON receipt; inspect the configured CLI version."});
    };
    #[cfg(target_os = "linux")]
    let remediation = {
        let quote = |arg: &str| format!("'{}'", arg.replace('\'', "'\"'\"'"));
        let analyze = std::iter::once(resolved_command.as_str())
            .chain(resolved_args[..resolved_args.len() - 2].iter().map(String::as_str))
            .chain(["analyze", "--index-only"])
            .map(quote).collect::<Vec<_>>().join(" ");
        format!("If the index is missing or stale, run this from the repository: {analyze}. Then repeat readiness. Keep a healthy index.")
    };
    project_receipt(repository, &resolved_command, &receipt, remediation.as_ref())
}

fn project_receipt(repository: &Path, command: &str, receipt: &Value, remediation: &str) -> Value {
    let state = match receipt.get("status").and_then(Value::as_str) {
        Some("up-to-date") => "ready",
        Some("stale") => "stale",
        _ => match receipt.get("error").and_then(Value::as_str) {
            Some("not-indexed") => "missing",
            Some("stale-kuzu-index") => "indexing-required",
            _ => "unknown",
        },
    };
    json!({"state":state,"repository":repository,"cli_command":command,"provider_status":receipt.get("status"),"index_commit":receipt.pointer("/index/commit"),"indexed_at":receipt.pointer("/index/indexedAt"),"analyzer_status":receipt.pointer("/index/runnerIdentityStatus"),"index_artifact":receipt.pointer("/index/runnerIdentity/invokedArtifact"),"current_artifact":receipt.pointer("/current/runnerIdentity/invokedArtifact"),"incomplete_reasons":receipt.pointer("/index/incompleteReasons"),"content_drift":receipt.get("contentDrift"),"remediation":remediation})
}

#[cfg(windows)]
fn windows_browser_managed_with_chrome(
    config_dir: &Path,
    server: &ServerConfig,
    skill_available: bool,
    chrome_available: bool,
) -> bool {
    let Some(command) = server.command.as_deref() else {
        return false;
    };
    let Some(("browser", activation_digest)) =
        crate::windows_release::parse_logical_command(command)
    else {
        return false;
    };
    let mcp_available = crate::resource_resolver::Resolver::new(config_dir)
        .activation("component.browser.entry", activation_digest, "entry")
        .is_some();
    server.args.is_empty()
        && server.execution_binding
            == Some(crate::core::runtime_config::ServerExecutionBinding::Host)
        && skill_available
        && chrome_available
        && mcp_available
}

#[cfg(windows)]
fn windows_browser_managed(
    config_dir: &Path,
    server: &ServerConfig,
    skill_available: bool,
) -> bool {
    windows_browser_managed_with_chrome(
        config_dir,
        server,
        skill_available,
        crate::windows_release::chrome_stable_path(config_dir).is_ok(),
    )
}

pub async fn browser(
    config_dir: &Path,
    server: Option<&ServerConfig>,
    instance: &str,
    _cancellation: &CancellationToken,
) -> Value {
    let Some(server) = server else {
        return json!({"configured":false,"state":"not-enabled"});
    };
    #[cfg(not(windows))]
    let _ = config_dir;
    #[cfg(windows)]
    {
        let _ = instance;
        let managed = windows_browser_managed(
            config_dir,
            server,
            crate::windows_release::packaged_skill_path(config_dir, "chrome-devtools").is_some(),
        );
        let chrome_available = crate::windows_release::chrome_stable_path(config_dir).is_ok();
        let profile_managed = crate::resource_resolver::Resolver::new(config_dir)
            .browser_profile()
            .is_ok();
        json!({
            "configured": true,
            "state": if managed {"ready"} else {"misconfigured"},
            "launcher": "Developer Browser",
            "mcp_provider": "chrome-devtools-mcp",
            "chrome_resource": if chrome_available {"resolved"} else {"missing"},
            "profile_resource": if profile_managed {"managed"} else {"unavailable"},
            "remediation": if managed {
                "Use Developer-provided Chrome MCP page tools only. Developer resolves the Chrome executable, persistent profile and loopback CDP endpoint internally; models must not construct or inspect those paths/ports."
            } else if !chrome_available {
                "Install Google Chrome Stable in a standard Windows location or repair the Developer-managed Browser resource, then retry Developer Browser."
            } else {
                "Install or repair the Browser component from Tools, then reconcile this Runner."
            }
        })
    }
    #[cfg(not(windows))]
    {
        let expected_launcher = format!("/usr/local/bin/developer-browser-{instance}");
        let expected_mcp = format!("/usr/local/bin/developer-browser-mcp-{instance}");
        let managed = server.command.as_deref() == Some(expected_mcp.as_str())
            && server.args.is_empty()
            && Path::new(&expected_launcher).is_file()
            && Path::new(&expected_mcp).is_file();
        json!({
            "configured": true,
            "state": if managed {"ready"} else {"misconfigured"},
            "launcher": "Developer Browser",
            "mcp_provider": "chrome-devtools-mcp",
            "remediation": if managed {
                "Use Developer-provided Chrome MCP page tools only. Developer owns browser/profile/CDP resolution internally and model-facing tools never require those paths."
            } else {
                "Reconcile this Runner with the current release so Developer owns Browser lifecycle and the official chrome-devtools-mcp provider owns the CDP session."
            }
        })
    }
}

pub async fn preflight(
    config_dir: &Path,
    repository: &Path,
    _project: &str,
    gitnexus: Value,
    cancellation: &CancellationToken,
) -> anyhow::Result<Value> {
    let config = crate::core::runtime_config::RuntimeConfig::load(config_dir)?;
    let browser_server = config
        .servers
        .get("chrome-devtools")
        .filter(|server| server.enabled);
    let browser = browser(
        config_dir,
        browser_server,
        config_dir
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or_default(),
        cancellation,
    )
    .await;
    let git = tokio::process::Command::new(crate::platform::git_program(Some(config_dir)))
        .args(["config", "--get-all", "credential.helper"])
        .current_dir(repository)
        .output()
        .await?;
    // Do not disclose helper strings: custom helpers may contain credentials.
    let git_auth = json!({"configured":git.status.success() && !git.stdout.is_empty(),"state":"configured-not-auth-probed","remediation":"For a genuine remote Git task use git ls-remote origin HEAD to verify the existing helper; no token rotation or copying is required."});
    let servers = config.servers.iter().map(|(name, server)| json!({"name":name,"configured":server.enabled,"state":"configured-not-probed","remediation":"Use a representative read-only native tool when relevant; configuration is not live readiness."})).collect::<Vec<_>>();
    Ok(
        json!({"gitnexus":gitnexus,"browser":browser,"git_auth":git_auth,"servers":servers,"skills":crate::skills::inventory(config_dir)?["skills"]}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn completed_status_output_wins_when_request_is_already_cancelled() {
        let cancellation = CancellationToken::new();
        cancellation.cancel();

        let output =
            wait_for_status_output(async { Ok::<_, std::io::Error>("ready") }, &cancellation).await;

        assert!(matches!(output, Some(Ok("ready"))));
    }

    #[tokio::test]
    async fn pending_status_output_still_observes_explicit_cancellation() {
        let cancellation = CancellationToken::new();
        cancellation.cancel();

        let output =
            wait_for_status_output(std::future::pending::<std::io::Result<()>>(), &cancellation)
                .await;

        assert!(output.is_none());
    }
    #[test]
    fn official_current_receipt_is_ready_and_retains_provider_identity() {
        let receipt = json!({"status":"up-to-date","index":{"runnerIdentityStatus":"current"},"contentDrift":{"status":"current","coveredFiles":166}});
        let result = project_receipt(Path::new("/repo"), "/official/gitnexus", &receipt, "none");
        assert_eq!(result["state"], "ready");
        assert_eq!(result["provider_status"], "up-to-date");
        assert_eq!(result["content_drift"], receipt["contentDrift"]);
        assert_eq!(result["cli_command"], "/official/gitnexus");
    }
    #[cfg(not(windows))]
    #[tokio::test]
    async fn browser_requires_managed_lifecycle_launcher() {
        let old: ServerConfig = serde_json::from_value(json!({
            "lifecycle":"owner",
            "execution_binding":"host",
            "command":"chrome-devtools-mcp",
            "args":["--auto-connect","--user-data-dir","/nonexistent-profile"]
        }))
        .unwrap();
        let old_result = browser(
            Path::new("/tmp"),
            Some(&old),
            "test",
            &CancellationToken::new(),
        )
        .await;
        assert_eq!(old_result["state"], "misconfigured");

        let launcher = "/usr/local/bin/developer-browser-test";
        let mcp_launcher = "/usr/local/bin/developer-browser-mcp-test";
        std::fs::write(launcher, b"#!/bin/sh\n").unwrap();
        std::fs::write(mcp_launcher, b"#!/bin/sh\n").unwrap();
        let current: ServerConfig = serde_json::from_value(json!({
            "lifecycle":"release",
            "execution_binding":"host",
            "command":mcp_launcher,
            "args":[]
        }))
        .unwrap();
        let current_result = browser(
            Path::new("/tmp"),
            Some(&current),
            "test",
            &CancellationToken::new(),
        )
        .await;
        assert_eq!(current_result["state"], "ready");
        assert_eq!(current_result["launcher"], "Developer Browser");
        assert_eq!(current_result["mcp_provider"], "chrome-devtools-mcp");
        assert!(current_result.get("mcp_launcher").is_none());
        std::fs::remove_file(launcher).unwrap();
        std::fs::remove_file(mcp_launcher).unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn windows_browser_requires_host_binding_verified_mcp_and_chrome_stable() {
        let root = std::env::temp_dir().join(format!(
            "developer-browser-component-{}",
            uuid::Uuid::new_v4().simple()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let node = root.join("node.exe");
        let entry = root.join("chrome-devtools-mcp.js");
        std::fs::write(&node, b"fixture").unwrap();
        std::fs::write(&entry, b"fixture").unwrap();
        let activation = crate::components::write_activation(
            &root,
            "browser",
            std::collections::BTreeMap::from([("node".into(), node), ("entry".into(), entry)]),
        )
        .unwrap();
        let command = crate::windows_release::logical_command("browser", &activation);

        let current: ServerConfig = serde_json::from_value(json!({
            "command": command,
            "lifecycle":"release",
            "args": [],
            "execution_binding": "host"
        }))
        .unwrap();
        assert!(windows_browser_managed_with_chrome(
            &root, &current, true, true
        ));
        assert!(!windows_browser_managed_with_chrome(
            &root, &current, true, false
        ));
        assert!(!windows_browser_managed_with_chrome(
            &root, &current, false, true
        ));

        let repository_bound: ServerConfig = serde_json::from_value(json!({
            "command": crate::windows_release::logical_command("browser", &activation),
            "lifecycle":"release",
            "args": [],
            "execution_binding": "repository"
        }))
        .unwrap();
        assert!(!windows_browser_managed_with_chrome(
            &root,
            &repository_bound,
            true,
            true
        ));
        std::fs::remove_dir_all(root).unwrap();
    }
}
