//! Read-only view of Shrimp's existing files. No leases, child startup or second task store.
use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use anyhow::{Context, Result, bail};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tokio_util::sync::CancellationToken;

use crate::core::runtime_config::RuntimeConfig;
use crate::host_job::DirectoryEvents;

fn directory(config_dir: &Path, project: &str) -> Result<PathBuf> {
    let config = RuntimeConfig::load(config_dir)?;
    let entry = config
        .projects
        .get(project)
        .context("project is not registered")?;
    if !config
        .servers
        .get("shrimp")
        .is_some_and(|server| server.enabled)
    {
        bail!("This Runner has no enabled Shrimp planner");
    }
    let data = config
        .servers
        .get("shrimp")
        .and_then(|server| server.env.get("DATA_DIR"))
        .context("Shrimp DATA_DIR must identify the authoritative task files")?;
    let root = Path::new(data);
    Ok(if root.is_absolute() {
        root.to_path_buf()
    } else {
        Path::new(&entry.repository).join(root)
    })
}

fn modified(path: &Path) -> u64 {
    fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|t| t.as_millis() as u64)
        .unwrap_or(0)
}

fn read_document(root: &Path, path: &Path) -> Result<(bool, Vec<Value>)> {
    let metadata = match fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok((false, Vec::new()));
        }
        Err(error) => return Err(error.into()),
    };
    if !metadata.is_file() || !path.canonicalize()?.starts_with(root.canonicalize()?) {
        bail!("Shrimp document must be a regular file inside its configured DATA_DIR");
    }
    let document: Value = serde_json::from_slice(&fs::read(path)?)
        .with_context(|| format!("Invalid Shrimp document {}", path.display()))?;
    let tasks = document
        .get("tasks")
        .and_then(Value::as_array)
        .context("Shrimp document must contain a tasks array")?
        .clone();
    let mut ids = std::collections::HashSet::new();
    for task in &tasks {
        let id = task
            .get("id")
            .and_then(Value::as_str)
            .context("Shrimp task has no id")?;
        if !ids.insert(id) {
            bail!("Shrimp document has duplicate task IDs");
        }
        for key in ["name", "status"] {
            if task.get(key).and_then(Value::as_str).is_none() {
                bail!("Shrimp task {id} has no {key}");
            }
        }
        if let Some(dependencies) = task.get("dependencies") {
            let dependencies = dependencies
                .as_array()
                .context("Shrimp dependencies must be an array")?;
            if dependencies
                .iter()
                .any(|dependency| dependency.get("taskId").and_then(Value::as_str).is_none())
            {
                bail!("Shrimp dependency must identify a taskId");
            }
        }
    }
    Ok((true, tasks))
}

pub fn snapshot(config_dir: &Path, project: &str, selected: Option<&str>) -> Result<Value> {
    let root = directory(config_dir, project)?;
    let selected = selected.unwrap_or("current");
    let mut documents = vec![(
        "current".to_string(),
        root.join("tasks.json"),
        "Current plan".to_string(),
    )];
    let memory = root.join("memory");
    if memory.exists() {
        if !memory.canonicalize()?.starts_with(root.canonicalize()?) {
            bail!("Shrimp memory directory escapes its configured DATA_DIR");
        }
        for entry in fs::read_dir(&memory)? {
            let entry = entry?;
            let name = entry
                .file_name()
                .into_string()
                .map_err(|_| anyhow::anyhow!("Shrimp archive filename is not UTF-8"))?;
            // Official Shrimp clear_all_tasks writes these native memory documents.
            if entry.file_type()?.is_file()
                && name.starts_with("tasks_memory_")
                && name.ends_with(".json")
            {
                documents.push((
                    format!("memory/{name}"),
                    entry.path(),
                    name.trim_start_matches("tasks_memory_")
                        .trim_end_matches(".json")
                        .replace('_', " "),
                ));
            }
        }
    }
    documents[1..].sort_by(|a, b| b.0.cmp(&a.0));
    let path = &documents
        .iter()
        .find(|(id, _, _)| id == selected)
        .context("Plan is not an existing Shrimp document; select an ID returned in plans")?
        .1;
    let (exists, tasks) = read_document(&root, path)?;
    let plans = documents
        .iter()
        .map(|(id, path, label)| json!({"id": id, "label": label, "updated_at": modified(path)}))
        .collect::<Vec<_>>();
    // Revision is derived, not stored; full content matters even when filesystem timestamps coincide.
    let bytes = serde_json::to_vec(&json!([&plans, &tasks, exists]))?;
    let revision = Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    Ok(
        json!({"kind":"plan_snapshot", "project":project, "selected":selected,
        "revision":revision, "exists":exists, "plans":plans, "tasks":tasks}),
    )
}

fn incomplete_json(error: &anyhow::Error) -> bool {
    error.chain().any(|cause| {
        cause
            .downcast_ref::<serde_json::Error>()
            .is_some_and(serde_json::Error::is_eof)
    })
}

fn existing_ancestor(path: &Path) -> Result<&Path> {
    let mut path = path;
    while !path.is_dir() {
        path = path
            .parent()
            .context("Shrimp directory has no existing ancestor")?;
    }
    Ok(path)
}

pub async fn observe(
    config_dir: &Path,
    project: &str,
    selected: Option<&str>,
    after: &str,
    cancellation: &CancellationToken,
) -> Result<Value> {
    loop {
        let configuration = DirectoryEvents::new(config_dir)?;
        let root = directory(config_dir, project)?;
        // Register before reading to close the snapshot/watch race; also observe archive creation.
        let events = DirectoryEvents::new(existing_ancestor(&root)?)?;
        let memory = root.join("memory");
        let archives = if memory.is_dir() {
            Some(DirectoryEvents::new(&memory)?)
        } else {
            None
        };
        match snapshot(config_dir, project, selected) {
            Ok(value) => {
                if value["revision"].as_str() != Some(after) {
                    return Ok(value);
                }
            }
            Err(error) if incomplete_json(&error) => {
                // Direct provider writes may publish a directory change before the original
                // descriptor is closed. Because watchers were registered before this read,
                // an EOF/incomplete JSON error is transient: keep those watchers and wait for
                // the next write/close-related directory event instead of exposing a
                // half-written Shrimp document. Other parse/schema errors still fail closed.
            }
            Err(error) => return Err(error),
        }
        tokio::select! {
            _ = cancellation.cancelled() => bail!("Plan observation cancelled"),
            result = events.changed() => result?,
            result = configuration.changed() => result?,
            result = async { match &archives { Some(events) => events.changed().await, None => std::future::pending().await } } => result?,
        }
    }
}

pub(crate) fn continuity(config_dir: &Path, project: &str) -> Result<Value> {
    let snapshot = snapshot(config_dir, project, None)?;
    let tasks = snapshot["tasks"]
        .as_array()
        .context("Shrimp continuity snapshot has no tasks")?;
    let completed_ids = tasks
        .iter()
        .filter(|task| task["status"] == "completed")
        .filter_map(|task| task["id"].as_str())
        .collect::<std::collections::HashSet<_>>();

    let current = tasks
        .iter()
        .filter(|task| task["status"] == "in_progress")
        .max_by_key(|task| task["updatedAt"].as_str().unwrap_or_default());

    let task_projection = |task: &Value| {
        json!({
            "id": task["id"],
            "name": task["name"],
            "status": task["status"],
            "description": task.get("description").cloned().unwrap_or(Value::Null),
            "updated_at": task.get("updatedAt").cloned().unwrap_or(Value::Null),
        })
    };

    let current_task = current.map(task_projection);
    let objective = current
        .and_then(|task| task.get("description").and_then(Value::as_str))
        .unwrap_or("Continue the current Shrimp plan from its authoritative task state.")
        .to_owned();

    let constraints = current
        .and_then(|task| task.get("notes").and_then(Value::as_str))
        .filter(|value| !value.trim().is_empty())
        .map(|value| vec![Value::String(value.to_owned())])
        .unwrap_or_default();

    let decisions = current
        .and_then(|task| task.get("analysisResult").and_then(Value::as_str))
        .filter(|value| !value.trim().is_empty())
        .map(|value| vec![Value::String(value.to_owned())])
        .unwrap_or_default();

    let current_dependencies = current
        .and_then(|task| task.get("dependencies").and_then(Value::as_array))
        .into_iter()
        .flatten()
        .filter_map(|dependency| dependency["taskId"].as_str())
        .collect::<std::collections::HashSet<_>>();

    let mut completed = tasks
        .iter()
        .filter(|task| task["status"] == "completed")
        .filter(|task| {
            task["id"]
                .as_str()
                .is_some_and(|id| current_dependencies.contains(id))
        })
        .map(task_projection)
        .collect::<Vec<_>>();
    if completed.len() < 6 {
        let mut recent = tasks
            .iter()
            .filter(|task| task["status"] == "completed")
            .filter(|task| {
                task["id"]
                    .as_str()
                    .is_none_or(|id| !current_dependencies.contains(id))
            })
            .collect::<Vec<_>>();
        recent
            .sort_by_key(|task| std::cmp::Reverse(task["updatedAt"].as_str().unwrap_or_default()));
        completed.extend(
            recent
                .into_iter()
                .take(6 - completed.len())
                .map(task_projection),
        );
    }

    let ready = tasks
        .iter()
        .filter(|task| task["status"] == "pending")
        .filter(|task| {
            task["dependencies"].as_array().is_none_or(|dependencies| {
                dependencies.iter().all(|dependency| {
                    dependency["taskId"]
                        .as_str()
                        .is_some_and(|id| completed_ids.contains(id))
                })
            })
        })
        .take(6)
        .map(task_projection)
        .collect::<Vec<_>>();

    let verification = current
        .and_then(|task| task.get("verificationCriteria").and_then(Value::as_str))
        .filter(|value| !value.trim().is_empty())
        .map(str::to_owned);

    let do_not_repeat = current
        .map(|_| {
            completed
                .iter()
                .filter_map(|task| {
                    Some(format!(
                        "Task {} ({}) is already completed; do not restart it unless Shrimp reopens it.",
                        task["id"].as_str()?,
                        task["name"].as_str()?
                    ))
                })
                .take(4)
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();

    let next_action = current
        .and_then(|task| {
            Some(format!(
                "Continue Shrimp task {} ({}); satisfy its verification criteria before starting a dependent task.",
                task["id"].as_str()?,
                task["name"].as_str()?
            ))
        })
        .unwrap_or_else(|| {
            ready.first()
                .and_then(|task| {
                    Some(format!(
                        "Start the next ready Shrimp task {} ({}).",
                        task["id"].as_str()?,
                        task["name"].as_str()?
                    ))
                })
                .unwrap_or_else(|| "Inspect Shrimp for the next authoritative action.".into())
        });

    Ok(json!({
        "plan_revision": snapshot["revision"],
        "objective": objective,
        "current_task": current_task,
        "completed_tasks": completed,
        "constraints": constraints,
        "decisions": decisions,
        "do_not_repeat": do_not_repeat,
        "unresolved_items": verification.into_iter().collect::<Vec<_>>(),
        "ready_tasks": ready,
        "next_action": next_action,
    }))
}

/// Exact current Shrimp authority only. Activity never selects an arbitrary in-progress task.
pub(crate) fn task_status(config_dir: &Path, project: &str, id: &str) -> Result<Option<String>> {
    let root = directory(config_dir, project)?;
    let (_, tasks) = read_document(&root, &root.join("tasks.json"))?;
    Ok(tasks
        .iter()
        .find(|task| task["id"].as_str() == Some(id))
        .and_then(|task| task["status"].as_str())
        .map(str::to_owned))
}

/// A current Shrimp projection, captured in Activity without a second task store.
pub(crate) fn activity_progress(
    config_dir: &Path,
    project: &str,
    task_id: Option<&str>,
) -> Result<Value> {
    let root = directory(config_dir, project)?;
    let (exists, tasks) = read_document(&root, &root.join("tasks.json"))?;
    let count = |state: &str| tasks.iter().filter(|t| t["status"] == state).count();
    let completed = count("completed");
    let active = count("in_progress");
    let completed_ids = tasks
        .iter()
        .filter(|t| t["status"] == "completed")
        .filter_map(|t| t["id"].as_str())
        .collect::<std::collections::HashSet<_>>();
    let blocked = tasks
        .iter()
        .filter(|t| {
            t["status"] == "pending"
                && t["dependencies"].as_array().is_some_and(|ds| {
                    ds.iter().any(|d| {
                        d["taskId"]
                            .as_str()
                            .is_none_or(|id| !completed_ids.contains(id))
                    })
                })
        })
        .count();
    Ok(
        json!({"document":"current","exists":exists,"total":tasks.len(),"completed":completed,"active":active,"remaining":tasks.len()-completed,"blocked":blocked,
        "percent":if exists && !tasks.is_empty() {Some(completed as f64*100.0/tasks.len() as f64)}else{None},
        "task":tasks.iter().enumerate().find(|(_,t)| t["id"].as_str() == task_id && task_id.is_some()).map(|(index,t)| json!({"id":t["id"],"name":t["name"],"status":t["status"],"position":index+1})) }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn activity_progress_is_authoritative_compact_and_not_an_estimate() {
        let root = fixture();
        fs::write(root.join("planner/tasks.json"),serde_json::to_vec(&json!({"tasks":[
            {"id":"a","name":"Accepted source gate","status":"completed","dependencies":[]},
            {"id":"b","name":"Verify runtime","status":"in_progress","dependencies":[{"taskId":"a"}]},
            {"id":"c","name":"Release exact artifact","status":"pending","dependencies":[{"taskId":"b"}]}
        ]})).unwrap()).unwrap();
        let p = activity_progress(&root, "test", Some("b")).unwrap();
        assert_eq!(p["completed"], 1);
        assert_eq!(p["active"], 1);
        assert_eq!(p["remaining"], 2);
        assert_eq!(p["blocked"], 1);
        assert_eq!(p["task"]["position"], 2);
        assert!(p.get("tasks").is_none());
        assert!((p["percent"].as_f64().unwrap() - 100.0 / 3.0).abs() < f64::EPSILON * 100.0);
        fs::remove_file(root.join("planner/tasks.json")).unwrap();
        let p = activity_progress(&root, "test", None).unwrap();
        assert_eq!(p["exists"], false);
        assert!(p["percent"].is_null());
        fs::remove_dir_all(root).unwrap();
    }
    fn fixture() -> PathBuf {
        let root = std::env::temp_dir().join(format!("developer-plan-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(root.join("planner/memory")).unwrap();
        fs::write(
            root.join("runtime.json"),
            serde_json::to_vec(&json!({
                "servers":{"shrimp":{"lifecycle":"owner","execution_binding":"repository","command":"unused","env":{"DATA_DIR":"planner"}}},
                "projects":{"test":{"repository":root}}
            }))
            .unwrap(),
        )
        .unwrap();
        root
    }
    #[test]
    fn continuity_projects_current_task_completed_dependencies_and_next_action_from_shrimp() {
        let root = fixture();
        fs::write(
            root.join("planner/tasks.json"),
            serde_json::to_vec(&json!({"tasks":[
                {
                    "id":"done",
                    "name":"Completed prerequisite",
                    "description":"Already finished work",
                    "status":"completed",
                    "dependencies":[],
                    "updatedAt":"2026-10-24T10:00:00Z"
                },
                {
                    "id":"current",
                    "name":"Current continuity slice",
                    "description":"Restore the current objective from Shrimp.",
                    "notes":"Preserve the dirty worktree.",
                    "analysisResult":"Activity is history; Shrimp owns task state.",
                    "verificationCriteria":"Prove bootstrap and pagination.",
                    "status":"in_progress",
                    "dependencies":[{"taskId":"done"}],
                    "updatedAt":"2026-10-25T10:00:00Z"
                },
                {
                    "id":"next",
                    "name":"Dependent follow-up",
                    "status":"pending",
                    "dependencies":[{"taskId":"current"}],
                    "updatedAt":"2026-10-25T10:01:00Z"
                }
            ]}))
            .unwrap(),
        )
        .unwrap();

        let value = continuity(&root, "test").unwrap();
        assert_eq!(value["current_task"]["id"], "current");
        assert_eq!(value["current_task"]["name"], "Current continuity slice");
        assert_eq!(
            value["objective"],
            "Restore the current objective from Shrimp."
        );
        assert_eq!(value["completed_tasks"][0]["id"], "done");
        assert_eq!(value["constraints"][0], "Preserve the dirty worktree.");
        assert_eq!(
            value["decisions"][0],
            "Activity is history; Shrimp owns task state."
        );
        assert!(
            value["do_not_repeat"][0]
                .as_str()
                .unwrap()
                .contains("already completed")
        );
        assert_eq!(
            value["unresolved_items"][0],
            "Prove bootstrap and pagination."
        );
        assert!(
            value["next_action"]
                .as_str()
                .unwrap()
                .contains("Current continuity slice")
        );
        assert!(value["ready_tasks"].as_array().unwrap().is_empty());
        assert_eq!(value["plan_revision"].as_str().unwrap().len(), 64);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn measure_activity_projection_against_existing_task_read() {
        let root = fixture();
        let tasks: Vec<_> = (0..112).map(|i| json!({"id":format!("task-{i}"),"name":"Representative engineering verification task","status":if i==111 {"in_progress"} else {"completed"},"dependencies":if i==0 {vec![]}else{vec![json!({"taskId":format!("task-{}",i-1)})]}})).collect();
        fs::write(
            root.join("planner/tasks.json"),
            serde_json::to_vec(&json!({"tasks":tasks})).unwrap(),
        )
        .unwrap();
        let mut baseline = Vec::new();
        let mut projected = Vec::new();
        for _ in 0..100 {
            let start = std::time::Instant::now();
            assert_eq!(
                task_status(&root, "test", "task-111").unwrap().as_deref(),
                Some("in_progress")
            );
            baseline.push(start.elapsed().as_micros());
            let start = std::time::Instant::now();
            let p = activity_progress(&root, "test", Some("task-111")).unwrap();
            projected.push(start.elapsed().as_micros());
            assert_eq!(p["completed"], 111);
        }
        baseline.sort();
        projected.sort();
        eprintln!(
            "Activity112-task warm-read comparison (100 paired samples): existing median={}us, compact progress median={}us; no production threshold/cap",
            baseline[50], projected[50]
        );
        fs::remove_dir_all(root).unwrap();
    }
    fn document(name: &str) -> Value {
        json!({"tasks":[{"id":"a","name":name,"status":"pending","dependencies":[],"implementationGuide":"preserved provider detail"}]})
    }
    #[test]
    fn current_and_native_archive_are_read_without_mutation_or_path_escape() {
        let root = fixture();
        let bytes = serde_json::to_vec(&document("current")).unwrap();
        fs::write(root.join("planner/tasks.json"), &bytes).unwrap();
        fs::write(
            root.join("planner/memory/tasks_memory_2026-10-02.json"),
            serde_json::to_vec(&document("history")).unwrap(),
        )
        .unwrap();
        let current = snapshot(&root, "test", None).unwrap();
        assert_eq!(current["plans"].as_array().unwrap().len(), 2);
        assert_eq!(
            current["tasks"][0]["implementationGuide"],
            "preserved provider detail"
        );
        assert_eq!(fs::read(root.join("planner/tasks.json")).unwrap(), bytes);
        assert_eq!(
            snapshot(&root, "test", Some("memory/tasks_memory_2026-10-02.json")).unwrap()["tasks"]
                [0]["name"],
            "history"
        );
        assert!(snapshot(&root, "test", Some("../runtime.json")).is_err());
        assert!(snapshot(&root, "unregistered", None).is_err());
        fs::remove_dir_all(root).unwrap();
    }
    #[tokio::test]
    async fn change_wait_detects_atomic_replacement_and_cancellation() {
        let root = fixture();
        fs::write(
            root.join("planner/tasks.json"),
            serde_json::to_vec(&document("before")).unwrap(),
        )
        .unwrap();
        let revision = snapshot(&root, "test", None).unwrap()["revision"]
            .as_str()
            .unwrap()
            .to_string();
        let token = CancellationToken::new();
        let wait = observe(&root, "test", None, &revision, &token);
        let change = async {
            tokio::task::yield_now().await;
            let tmp = root.join("planner/new.tmp");
            fs::write(&tmp, serde_json::to_vec(&document("after")).unwrap()).unwrap();
            fs::rename(tmp, root.join("planner/tasks.json")).unwrap();
        };
        let (value, ()) = tokio::join!(wait, change);
        assert_eq!(value.unwrap()["tasks"][0]["name"], "after");
        token.cancel();
        let revision = snapshot(&root, "test", None).unwrap()["revision"]
            .as_str()
            .unwrap()
            .to_string();
        assert!(
            observe(&root, "test", None, &revision, &token)
                .await
                .is_err()
        );
        fs::remove_dir_all(root).unwrap();
    }
    #[tokio::test]
    async fn direct_provider_write_waits_for_close_and_archive_creation() {
        use std::io::Write;
        let root = fixture();
        let revision = snapshot(&root, "test", None).unwrap()["revision"]
            .as_str()
            .unwrap()
            .to_string();
        let token = CancellationToken::new();
        let change = async {
            tokio::task::yield_now().await;
            let mut file = fs::File::create(root.join("planner/tasks.json")).unwrap();
            file.write_all(b"{\"tasks\":").unwrap();
            tokio::task::yield_now().await;
            tokio::task::yield_now().await;
            // Complete the provider's original descriptor, rather than atomic replacement.
            file.write_all(
                &serde_json::to_string(&document("direct"))
                    .unwrap()
                    .as_bytes()[9..],
            )
            .unwrap();
            drop(file);
        };
        let (value, ()) = tokio::join!(observe(&root, "test", None, &revision, &token), change);
        assert_eq!(value.unwrap()["tasks"][0]["name"], "direct");
        let revision = snapshot(&root, "test", None).unwrap()["revision"]
            .as_str()
            .unwrap()
            .to_string();
        let archive = async {
            tokio::task::yield_now().await;
            let mut file =
                fs::File::create(root.join("planner/memory/tasks_memory_direct.json")).unwrap();
            tokio::task::yield_now().await;
            file.write_all(serde_json::to_vec(&document("archive")).unwrap().as_slice())
                .unwrap();
        };
        let (value, ()) = tokio::join!(observe(&root, "test", None, &revision, &token), archive);
        assert_eq!(value.unwrap()["plans"].as_array().unwrap().len(), 2);
        fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    async fn configuration_change_reconciles_the_authoritative_directory() {
        let root = fixture();
        fs::write(
            root.join("planner/tasks.json"),
            serde_json::to_vec(&document("old")).unwrap(),
        )
        .unwrap();
        fs::create_dir(root.join("new-planner")).unwrap();
        fs::write(
            root.join("new-planner/tasks.json"),
            serde_json::to_vec(&document("new")).unwrap(),
        )
        .unwrap();
        let revision = snapshot(&root, "test", None).unwrap()["revision"]
            .as_str()
            .unwrap()
            .to_string();
        let token = CancellationToken::new();
        let change = async {
            tokio::task::yield_now().await;
            let mut config: Value =
                serde_json::from_slice(&fs::read(root.join("runtime.json")).unwrap()).unwrap();
            config["servers"]["shrimp"]["env"]["DATA_DIR"] = json!("new-planner");
            fs::write(
                root.join("runtime.json"),
                serde_json::to_vec(&config).unwrap(),
            )
            .unwrap();
        };
        let (value, ()) = tokio::join!(observe(&root, "test", None, &revision, &token), change);
        assert_eq!(value.unwrap()["tasks"][0]["name"], "new");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn missing_state_is_observed_without_creating_it_and_malformed_state_is_not_hidden() {
        let root = fixture();
        assert_eq!(snapshot(&root, "test", None).unwrap()["exists"], false);
        assert!(!root.join("planner/tasks.json").exists());
        fs::write(root.join("planner/tasks.json"), b"{").unwrap();
        assert!(snapshot(&root, "test", None).is_err());
        fs::remove_dir_all(root).unwrap();
    }
}
