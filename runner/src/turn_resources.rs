//! Turn resource reconciliation and non-secret process observations at existing lifecycle boundaries.
use std::{collections::HashMap, path::Path, sync::{Mutex, OnceLock}, time::Instant};
use serde_json::{Value, json};

pub(crate) async fn reconcile(runner: &crate::server::Runner) -> Vec<String> {
    let config = &runner.config_dir;
    let mut errors = Vec::new();
    match crate::workspace::list(config) {
        Ok(workspaces) => for workspace in workspaces {
            if let Some(root) = workspace["root"].as_str() {
                if let Err(error) = crate::host_job::cleanup_ended_turns(config, Path::new(root)) {
                    errors.push(format!("Managed job cleanup: {error:#}"));
                }
            }
        },
        Err(error) => errors.push(format!("Resource ownership discovery: {error:#}")),
    }
    #[cfg(target_os = "linux")]
    {
        let live_workspaces = runner.leases.live_leases().iter().map(|lease| lease.canonical_repository.clone()).collect();
        if let Err(error) = crate::linux_browser::reconcile_ended_targets(config, Some(&live_workspaces)).await {
            errors.push(format!("Browser cleanup: {error:#}"));
        }
    }
    errors
}

// Resource inactivity, never a Turn timeout. Thirty minutes permits normal reasoning/owner
// exchanges; only disposable, proven-owned resources are quiesced, and lazily reopen on use.
pub(crate) const IDLE_RESOURCE_GRACE: std::time::Duration = std::time::Duration::from_secs(30 * 60);

pub(crate) async fn wait_for_idle_resources(leases: &crate::lease::LeaseMap) {
    let deadline = leases.live_leases().iter().filter_map(|lease| lease.execution.idle_deadline(IDLE_RESOURCE_GRACE)).min();
    match deadline {
        Some(deadline) => tokio::time::sleep_until(deadline.into()).await,
        None => std::future::pending::<()>().await,
    }
}

pub(crate) async fn quiesce_idle_resources(runner: &crate::server::Runner, now: Instant, grace: std::time::Duration) -> Vec<String> {
    let mut errors = Vec::new();
    for lease in runner.leases.live_leases() {
        let Some(_transition) = lease.execution.begin_idle_quiescence(now, grace) else { continue; };
        // Waiting for an owner is active work, not abandoned disposable state.
        let sessions = lease.sessions.lock().unwrap_or_else(|e| e.into_inner()).values().cloned().collect::<Vec<_>>();
        let pending_owner = (|| -> anyhow::Result<bool> {
            let history = crate::repository_history::RepositoryHistory::open(&runner.config_dir, &lease.canonical_repository)?;
            for session in &sessions {
                if let Some(turn) = session.current_turn_id() {
                    if history.has_pending_owner_input(&turn)? { return Ok(true); }
                }
            }
            Ok(false)
        })();
        let waiting = match pending_owner {
            Ok(waiting) => waiting,
            Err(error) => { errors.push(format!("Owner-input resource ownership: {error:#}")); continue; },
        };
        // Durable downstream tasks may still need their provider connection.
        match crate::task_bridge::pending_awareness(&runner.config_dir, &lease.canonical_repository) {
            Ok(tasks) if tasks.iter().any(|task| !task.task.status().is_terminal()) => continue,
            Err(error) => { errors.push(format!("Provider task ownership: {error:#}")); continue; },
            _ => {}
        }
        if waiting {
            // Preserve the owner's live pages, not an idle MCP child heap.
            lease.runtime.close_providers().await;
            lease.activity.changed.notify_waiters();
            continue;
        }
        #[cfg(target_os = "linux")]
        {
            for session in &sessions {
                if let Some(turn) = session.current_turn_id() {
                    if let Err(error) = crate::linux_browser::close_turn_targets(&runner.config_dir, &lease.canonical_repository, &session.id, &turn).await {
                        errors.push(format!("Idle Browser cleanup: {error:#}"));
                    }
                }
            }
        }
        // Only temporary static-view jobs are disposable; arbitrary managed apps/jobs survive.
        match crate::host_job::running_jobs(&runner.config_dir, &lease.canonical_repository) {
            Ok(jobs) => for job in jobs {
                if job.command.starts_with(crate::host_job::STATIC_VIEW_COMMAND_PREFIX) {
                    if let Ok(Some(owner)) = crate::host_job::correlation(&runner.config_dir, &lease.canonical_repository, &job.job_id) {
                        if owner.turn_scoped {
                            if let Err(error) = crate::host_job::request_stop(&runner.config_dir, &lease.canonical_repository, &job.job_id) {
                                errors.push(format!("Idle static Preview cleanup: {error:#}"));
                            }
                        }
                    }
                }
            },
            Err(error) => errors.push(format!("Idle Preview ownership: {error:#}")),
        }
        lease.runtime.close().await;
        lease.activity.changed.notify_waiters();
    }
    errors
}

#[cfg(target_os = "linux")]
fn server_totals() -> Value {
    let memory = std::fs::read_to_string("/proc/meminfo").ok().and_then(|text| {
        let mut total = None;
        let mut available = None;
        for line in text.lines() {
            let mut parts = line.split_whitespace();
            match parts.next()? {
                "MemTotal:" => total = parts.next().and_then(|value| value.parse::<u64>().ok()).map(|value| value * 1024),
                "MemAvailable:" => available = parts.next().and_then(|value| value.parse::<u64>().ok()).map(|value| value * 1024),
                _ => {}
            }
        }
        total.zip(available).map(|(total, available)| (total.saturating_sub(available), total))
    });
    let cpu = std::fs::read_to_string("/proc/stat").ok().and_then(|text| {
        let values = text.lines().next()?.split_whitespace().skip(1)
            .map(str::parse::<u64>).collect::<Result<Vec<_>, _>>().ok()?;
        let total = values.iter().copied().sum::<u64>();
        let idle = values.get(3).copied().unwrap_or(0).saturating_add(values.get(4).copied().unwrap_or(0));
        (total > 0).then(|| ((total.saturating_sub(idle) as f64 / total as f64) * 1000.0).round() / 10.0)
    });
    let disk = {
        let mut stats = std::mem::MaybeUninit::<libc::statvfs>::uninit();
        let ok = unsafe { libc::statvfs(b"/\0".as_ptr().cast(), stats.as_mut_ptr()) } == 0;
        ok.then(|| unsafe { stats.assume_init() }).map(|stats| {
            let block = if stats.f_frsize > 0 { stats.f_frsize as u64 } else { stats.f_bsize as u64 };
            let total = (stats.f_blocks as u64).saturating_mul(block);
            let available = (stats.f_bavail as u64).saturating_mul(block);
            (total.saturating_sub(available), total)
        })
    };
    let percent = |pair: Option<(u64, u64)>| pair.and_then(|(used, total)|
        (total > 0).then(|| ((used as f64 / total as f64) * 1000.0).round() / 10.0));
    json!({
        "ram_used_bytes": memory.map(|pair| pair.0),
        "ram_total_bytes": memory.map(|pair| pair.1),
        "ram_percent": percent(memory),
        "cpu_percent": cpu,
        "disk_used_bytes": disk.map(|pair| pair.0),
        "disk_total_bytes": disk.map(|pair| pair.1),
        "disk_percent": percent(disk),
    })
}

#[cfg(target_os = "linux")]
pub(crate) async fn snapshot(config: &Path, leases: &crate::lease::LeaseMap, cleanup_errors: Vec<String>) -> Value {
    type Samples = HashMap<u32, (u64, u64)>; // start ticks, CPU ticks; PID reuse is not a sample.
    static PREVIOUS: OnceLock<Mutex<Option<(Instant, Samples)>>> = OnceLock::new();
    let mut owner = HashMap::new();
    if let Ok(workspaces) = crate::workspace::list(config) {
        for workspace in workspaces {
            let Some(root) = workspace["root"].as_str() else { continue; };
            if let Ok(jobs) = crate::host_job::running_jobs(config, Path::new(root)) {
                for job in jobs {
                    if let Ok(Some(correlation)) = crate::host_job::correlation(config, Path::new(root), &job.job_id) {
                        owner.insert(job.pid, json!({"job":job.job_id,"turn":correlation.turn_id,
                            "lifetime":if correlation.turn_scoped {"turn"} else {"legacy_unclassified"}}));
                    }
                }
            }
        }
    }
    for lease in leases.live_leases() {
        let session = lease.current_session.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let turn = session.as_ref().and_then(|id| lease.sessions.lock().unwrap_or_else(|e| e.into_inner()).get(id).and_then(|session| session.current_turn_id()));
        for (pid, provider) in lease.runtime.provider_processes().await {
            owner.insert(pid, json!({"kind":"provider_child", "provider":provider, "lease_id":crate::activity::hash(lease.token().as_bytes()),
                "project":lease.project_name, "repository":lease.project_repository(), "workspace_id":lease.workspace.id,
                "branch":lease.workspace.branch, "conversation":session, "turn":turn}));
        }
    }
    // SAFETY: sysconf has no pointer arguments and does not mutate process state.
    let ticks = unsafe { libc::sysconf(libc::_SC_CLK_TCK) } as f64;
    let page_size = unsafe { libc::sysconf(libc::_SC_PAGESIZE) } as u64;
    let now = Instant::now();
    let mut previous = PREVIOUS.get_or_init(|| Mutex::new(None)).lock().unwrap_or_else(|e| e.into_inner());
    let elapsed = previous.as_ref().map(|(time, _)| now.duration_since(*time).as_secs_f64());
    let mut samples = HashMap::new();
    let mut processes = Vec::new();
    if let Ok(entries) = std::fs::read_dir("/proc") {
        for entry in entries.flatten() {
            let Ok(pid) = entry.file_name().to_string_lossy().parse::<u32>() else { continue; };
            let Ok(stat) = std::fs::read_to_string(entry.path().join("stat")) else { continue; };
            let Some((name, fields)) = process_fields(&stat) else { continue; };
            let Some(cpu_ticks) = fields[11].parse::<u64>().ok().zip(fields[12].parse::<u64>().ok()).map(|(a,b)|a+b) else { continue; };
            let Ok(start) = fields[19].parse::<u64>() else { continue; };
            let Ok(rss) = fields[21].parse::<u64>() else { continue; };
            if rss == 0 { continue; }
            let cpu = previous.as_ref().and_then(|(_, samples)| samples.get(&pid))
                .filter(|(old_start, _)| *old_start == start)
                .and_then(|(_, old_cpu)| elapsed.filter(|seconds| *seconds > 0.0 && ticks > 0.0)
                    .map(|seconds| (cpu_ticks.saturating_sub(*old_cpu) as f64 / ticks / seconds * 100.0 * 10.0).round()/10.0));
            samples.insert(pid, (start, cpu_ticks));
            // Names only: never command lines, environment, URLs, tokens or job commands.
            let service = std::fs::read_to_string(entry.path().join("cgroup")).ok()
                .and_then(|groups| groups.lines().flat_map(|line| line.split('/'))
                    .find(|part| part.ends_with(".service")).map(str::to_owned));
            processes.push(json!({"pid":pid,"name":name,"rss_bytes":rss*page_size,
                "cpu_percent":cpu,"service":service,"owner":owner.get(&pid)}));
        }
    }
    processes.sort_by_key(|row| std::cmp::Reverse(row["rss_bytes"].as_u64().unwrap_or(0)));
    *previous = Some((now, samples));
    json!({"cpu_interval_seconds":elapsed,"cpu_basis":"one logical CPU; null until two matching process samples",
        "processes":processes,"server":server_totals(),"cleanup_errors":cleanup_errors})
}

#[cfg(target_os = "linux")]
fn process_fields(stat: &str) -> Option<(&str, Vec<&str>)> {
    let open = stat.find('(')?;
    let close = stat.rfind(')')?;
    let fields = stat.get(close+2..)?.split_whitespace().collect::<Vec<_>>();
    (fields.len() > 21).then(|| (&stat[open+1..close], fields))
}

#[cfg(not(target_os = "linux"))]
pub(crate) async fn snapshot(_config: &Path, _leases: &crate::lease::LeaseMap, cleanup_errors: Vec<String>) -> Value {
    json!({"processes":[],"availability":"Process telemetry is currently Linux-only","cleanup_errors":cleanup_errors})
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;
    #[test]
    fn turn_resources_process_names_do_not_break_stat_identity_or_expose_arguments() {
        let mut fields = vec!["0"; 22];
        fields[0] = "S"; fields[11] = "10"; fields[12] = "20";
        fields[19] = "100"; fields[21] = "200";
        let stat = format!("123 (worker (one)) {}", fields.join(" "));
        let (name, parsed) = process_fields(&stat).unwrap();
        assert_eq!(name, "worker (one)");
        assert_eq!(parsed[19], "100");
        assert_eq!(parsed[21], "200");
        assert!(process_fields("invalid").is_none());
    }
}
