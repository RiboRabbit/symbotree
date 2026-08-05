//! CIOPS-2704: local CI MCP tool handlers + in-memory run registry.
//!
//! **DISCONTINUED** with the cinf plane — do not extend. Live private-plane
//! MCP is tinf (`TINF-2500` / `MCPOPS-3000`). Modules remain for historical
//! tests / provenance until a dedicated deletion PR.
//!
//! Orchestrates capacity admit → workspace sync → act runner. Remote GitHub
//! Actions tools in `ci_ops` stay untouched (also discontinued operationally).

use crate::ci_ops::redact_secrets;
use crate::local_ci_capacity::{admit_live, snapshot_live, CapacitySnapshot};
use crate::local_ci_runner::{ActRunner, LocalCiRunner, MockRunner, RunnerHandle};
use crate::local_ci_workspace::{local_ci_root, run_dir, sync_workspace};
use crate::platform::PlatformError;
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};
use symbotree_bootstrap::{
    build_local_ci_failure_report, LocalCiFailureInput, LOCAL_CI_FAILURE_REPORT_NAME,
};

static REGISTRY: OnceLock<Mutex<RunRegistry>> = OnceLock::new();

fn registry() -> &'static Mutex<RunRegistry> {
    REGISTRY.get_or_init(|| Mutex::new(RunRegistry::default()))
}

#[derive(Debug, Clone)]
pub struct LocalCiRun {
    pub run_id: String,
    pub repo: String,
    pub git_ref: String,
    pub workflow: String,
    pub status: String,
    pub conclusion: Option<String>,
    pub exit_code: Option<i32>,
    pub checkout_path: PathBuf,
    pub log_path: PathBuf,
    pub commit_sha: String,
    pub created_ms: u64,
    pub updated_ms: u64,
}

#[derive(Default)]
struct RunRegistry {
    runs: HashMap<String, LocalCiRun>,
    handles: HashMap<String, RunnerHandle>,
    order: Vec<String>,
    use_mock: bool,
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn new_run_id() -> String {
    format!("lci-{}", now_ms())
}

fn active_count(reg: &RunRegistry) -> u64 {
    reg.runs
        .values()
        .filter(|r| r.status == "queued" || r.status == "running")
        .count() as u64
}

fn refresh_run(reg: &mut RunRegistry, run_id: &str) -> Result<(), PlatformError> {
    let Some(handle) = reg.handles.get_mut(run_id) else {
        return Ok(());
    };
    let runner: Box<dyn LocalCiRunner> = if reg.use_mock {
        Box::new(MockRunner::default())
    } else {
        Box::new(ActRunner::default())
    };
    let poll = runner.poll(handle)?;
    if let Some(run) = reg.runs.get_mut(run_id) {
        run.status = poll.status.clone();
        run.exit_code = poll.exit_code;
        run.updated_ms = now_ms();
        if poll.status == "completed" {
            run.conclusion = Some("success".into());
        } else if poll.status == "failed" {
            run.conclusion = Some("failure".into());
        } else if poll.status == "cancelled" {
            run.conclusion = Some("cancelled".into());
        }
        if run.conclusion.as_deref() == Some("failure") {
            let _ = write_failure_report(run);
        }
    }
    if poll.status != "running" && poll.status != "queued" {
        reg.handles.remove(run_id);
    }
    Ok(())
}

fn failure_report_path(run: &LocalCiRun) -> PathBuf {
    run.log_path
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join(LOCAL_CI_FAILURE_REPORT_NAME)
}

fn write_failure_report(run: &LocalCiRun) -> Result<PathBuf, PlatformError> {
    let path = failure_report_path(run);
    // Avoid `&raw`: tree-sitter-rust 0.23 misparses it as a Rust-2024
    // raw-ref (`&raw const` / `&raw mut`) and injects an ERROR node.
    let log_text = fs::read_to_string(&run.log_path).unwrap_or_default();
    let excerpt = redact_secrets(&log_text);
    let report = build_local_ci_failure_report(&LocalCiFailureInput {
        run_id: &run.run_id,
        repo: &run.repo,
        git_ref: &run.git_ref,
        workflow: &run.workflow,
        status: &run.status,
        conclusion: run.conclusion.as_deref(),
        exit_code: run.exit_code,
        commit_sha: &run.commit_sha,
        log_excerpt: &excerpt,
    });
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| PlatformError::Message(format!("create local ci report dir: {e}")))?;
    }
    fs::write(
        &path,
        serde_json::to_vec_pretty(&report).map_err(|e| {
            PlatformError::Message(format!("serialize local ci failure report: {e}"))
        })?,
    )
    .map_err(|e| PlatformError::Message(format!("write local ci failure report: {e}")))?;
    Ok(path)
}

/// MCPOPS-3001: resolve a local CI run and ensure a durable failure report exists.
///
/// Returns `(report_path, run_json)`. Errors if the run is missing. Success /
/// cancelled runs still return a path only when a prior failure report exists;
/// otherwise writes nothing and returns `Ok((None, run_json))`.
pub fn ensure_local_ci_failure_report(
    run_id: &str,
) -> Result<(Option<PathBuf>, Value), PlatformError> {
    let mut reg = registry()
        .lock()
        .map_err(|_| PlatformError::Message("local ci registry lock poisoned".into()))?;
    let _ = refresh_run(&mut reg, run_id);
    let run = reg
        .runs
        .get(run_id)
        .ok_or_else(|| PlatformError::Message(format!("local ci run not found: {run_id}")))?
        .clone();
    let path = failure_report_path(&run);
    if run.conclusion.as_deref() == Some("failure") || run.status == "failed" {
        let written = write_failure_report(&run)?;
        return Ok((Some(written), run_to_json(&run)));
    }
    if path.is_file() {
        return Ok((Some(path), run_to_json(&run)));
    }
    Ok((None, run_to_json(&run)))
}

fn run_to_json(run: &LocalCiRun) -> Value {
    json!({
        "run_id": run.run_id,
        "repo": run.repo,
        "ref": run.git_ref,
        "workflow": run.workflow,
        "status": run.status,
        "conclusion": run.conclusion,
        "exit_code": run.exit_code,
        "commit_sha": run.commit_sha,
        "checkout_path": run.checkout_path.to_string_lossy(),
        "created_ms": run.created_ms,
        "updated_ms": run.updated_ms,
    })
}

#[derive(Debug, Deserialize)]
pub struct RunLocalCiRequest {
    pub repo: String,
    #[serde(default = "default_ref")]
    pub r#ref: String,
    pub workflow: String,
    #[serde(default)]
    pub inputs: Option<HashMap<String, String>>,
}

fn default_ref() -> String {
    "main".into()
}

#[derive(Debug, Deserialize)]
pub struct ListLocalCiRunsRequest {
    #[serde(default)]
    pub repo: Option<String>,
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub per_page: Option<usize>,
}

#[derive(Debug, Deserialize)]
pub struct GetLocalCiRunRequest {
    pub run_id: String,
}

#[derive(Debug, Deserialize)]
pub struct GetLocalCiLogsRequest {
    pub run_id: String,
    #[serde(default)]
    pub max_chars: Option<usize>,
}

#[derive(Debug, Deserialize)]
pub struct CancelLocalCiRunRequest {
    pub run_id: String,
}

/// Test-only: force mock runner for subsequent starts.
pub fn set_use_mock_runner(enabled: bool) {
    if let Ok(mut reg) = registry().lock() {
        reg.use_mock = enabled;
    }
}

pub fn get_local_ci_capacity() -> Result<Value, PlatformError> {
    let active = {
        let mut reg = registry()
            .lock()
            .map_err(|_| PlatformError::Message("local ci registry lock poisoned".into()))?;
        for id in reg.order.clone() {
            let _ = refresh_run(&mut reg, &id);
        }
        active_count(&reg)
    };
    let snap = snapshot_live(active)?;
    Ok(json!({
        "ok": true,
        "capacity": snap,
    }))
}

pub fn run_local_ci(req: RunLocalCiRequest) -> Result<Value, PlatformError> {
    let mut reg = registry()
        .lock()
        .map_err(|_| PlatformError::Message("local ci registry lock poisoned".into()))?;
    for id in reg.order.clone() {
        let _ = refresh_run(&mut reg, &id);
    }
    let active = active_count(&reg);
    let capacity: CapacitySnapshot = admit_live(active)?;

    let run_id = new_run_id();
    let synced = sync_workspace(&run_id, &req.repo, &req.r#ref, None)?;
    let log_path = run_dir(&local_ci_root(), &run_id).join("act.log");

    let inputs: Vec<(String, String)> = req.inputs.unwrap_or_default().into_iter().collect();

    let runner: Box<dyn LocalCiRunner> = if reg.use_mock {
        Box::new(MockRunner::default())
    } else {
        Box::new(ActRunner::default())
    };
    let handle = runner.start(&synced.checkout_path, &req.workflow, &log_path, &inputs)?;

    let ts = now_ms();
    let run = LocalCiRun {
        run_id: run_id.clone(),
        repo: req.repo,
        git_ref: synced.git_ref,
        workflow: req.workflow,
        status: "running".into(),
        conclusion: None,
        exit_code: None,
        checkout_path: synced.checkout_path,
        log_path,
        commit_sha: synced.commit_sha,
        created_ms: ts,
        updated_ms: ts,
    };
    reg.runs.insert(run_id.clone(), run.clone());
    reg.handles.insert(run_id.clone(), handle);
    reg.order.push(run_id.clone());

    Ok(json!({
        "ok": true,
        "run": run_to_json(&run),
        "capacity": capacity,
    }))
}

pub fn list_local_ci_runs(req: ListLocalCiRunsRequest) -> Result<Value, PlatformError> {
    let mut reg = registry()
        .lock()
        .map_err(|_| PlatformError::Message("local ci registry lock poisoned".into()))?;
    for id in reg.order.clone() {
        let _ = refresh_run(&mut reg, &id);
    }
    let per_page = req.per_page.unwrap_or(20).clamp(1, 100);
    let mut rows: Vec<Value> = Vec::new();
    for id in reg.order.iter().rev() {
        if let Some(run) = reg.runs.get(id) {
            if let Some(repo) = &req.repo {
                if &run.repo != repo {
                    continue;
                }
            }
            if let Some(status) = &req.status {
                if &run.status != status {
                    continue;
                }
            }
            rows.push(run_to_json(run));
            if rows.len() >= per_page {
                break;
            }
        }
    }
    Ok(json!({ "ok": true, "runs": rows, "count": rows.len() }))
}

pub fn get_local_ci_run(req: GetLocalCiRunRequest) -> Result<Value, PlatformError> {
    let mut reg = registry()
        .lock()
        .map_err(|_| PlatformError::Message("local ci registry lock poisoned".into()))?;
    let _ = refresh_run(&mut reg, &req.run_id);
    let run = reg
        .runs
        .get(&req.run_id)
        .ok_or_else(|| PlatformError::Message(format!("local ci run not found: {}", req.run_id)))?;
    Ok(json!({ "ok": true, "run": run_to_json(run) }))
}

pub fn get_local_ci_logs(req: GetLocalCiLogsRequest) -> Result<Value, PlatformError> {
    let mut reg = registry()
        .lock()
        .map_err(|_| PlatformError::Message("local ci registry lock poisoned".into()))?;
    let _ = refresh_run(&mut reg, &req.run_id);
    let run = reg
        .runs
        .get(&req.run_id)
        .ok_or_else(|| PlatformError::Message(format!("local ci run not found: {}", req.run_id)))?;
    let max_chars = req.max_chars.unwrap_or(24_000).clamp(1_000, 100_000);
    let log_text = fs::read_to_string(&run.log_path).unwrap_or_default();
    let excerpt = if log_text.len() > max_chars {
        log_text[log_text.len() - max_chars..].to_string()
    } else {
        log_text
    };
    let redacted = redact_secrets(&excerpt);
    Ok(json!({
        "ok": true,
        "run_id": run.run_id,
        "status": run.status,
        "log_excerpt": redacted,
        "max_chars": max_chars,
    }))
}

pub fn cancel_local_ci_run(req: CancelLocalCiRunRequest) -> Result<Value, PlatformError> {
    let mut reg = registry()
        .lock()
        .map_err(|_| PlatformError::Message("local ci registry lock poisoned".into()))?;
    if !reg.runs.contains_key(&req.run_id) {
        return Err(PlatformError::Message(format!(
            "local ci run not found: {}",
            req.run_id
        )));
    }
    let runner: Box<dyn LocalCiRunner> = if reg.use_mock {
        Box::new(MockRunner::default())
    } else {
        Box::new(ActRunner::default())
    };
    if let Some(handle) = reg.handles.get_mut(&req.run_id) {
        runner.cancel(handle)?;
    }
    let _ = refresh_run(&mut reg, &req.run_id);
    if let Some(run) = reg.runs.get_mut(&req.run_id) {
        if run.status == "running" || run.status == "queued" {
            run.status = "cancelled".into();
            run.conclusion = Some("cancelled".into());
            run.updated_ms = now_ms();
        }
    }
    let run = reg.runs.get(&req.run_id).unwrap();
    Ok(json!({ "ok": true, "run": run_to_json(run) }))
}

#[cfg(test)]
mod tests {
    use crate::local_ci_capacity::{compute_capacity, CapacityConfig, HostResources};

    #[test]
    fn capacity_gate_matches_governor() {
        let host = HostResources {
            mem_available_mib: 16 * 1024,
            online_cpus: 8,
        };
        let snap = compute_capacity(host, CapacityConfig::default(), 6);
        assert!(!snap.admitted);
    }
}
