//! CIOPS-2703: local `act` runner supervisor for on-instance CI.
//!
//! Spawn / wait / cancel with log capture. [`LocalCiRunner`] is mockable so
//! unit tests do not require a real `act` binary.

use crate::platform::PlatformError;
use serde::Serialize;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub trait LocalCiRunner: Send {
    fn start(
        &self,
        checkout: &Path,
        workflow: &str,
        log_path: &Path,
        inputs: &[(String, String)],
    ) -> Result<RunnerHandle, PlatformError>;

    fn poll(&self, handle: &mut RunnerHandle) -> Result<RunnerPoll, PlatformError>;

    fn cancel(&self, handle: &mut RunnerHandle) -> Result<(), PlatformError>;
}

/// Default branch embedded in the synthetic act event payload (CIOPS-2901).
pub const DEFAULT_ACT_DEFAULT_BRANCH: &str = "main";

/// CIOPS-2901: act event name so ci.yml `workflow_dispatch` job gates fire.
pub const DEFAULT_ACT_EVENT_NAME: &str = "workflow_dispatch";

/// CIOPS-2902: event file name under the act workdir (checkout).
///
/// Must live inside checkout: `act -b` only bind-mounts the workdir, and a
/// relative `-e` path is resolved from `current_dir(checkout)`.
pub const ACT_EVENT_FILE_NAME: &str = ".symbotree-act.event.json";

/// Build a minimal GitHub event JSON for act (`-e`).
///
/// Includes `repository.default_branch` so `dorny/paths-filter` does not fail
/// with "base input / default_branch required", and `inputs` for dispatch.
pub fn build_act_event_json(
    default_branch: &str,
    git_ref: &str,
    repo_full_name: Option<&str>,
) -> String {
    let branch = default_branch.trim();
    let branch = if branch.is_empty() {
        DEFAULT_ACT_DEFAULT_BRANCH
    } else {
        branch
    };
    let head_ref = {
        let t = git_ref.trim();
        if t.is_empty() {
            branch
        } else {
            t.trim_start_matches("refs/heads/")
        }
    };
    let (owner, name) = match repo_full_name {
        Some(full) if full.contains('/') => {
            let mut parts = full.splitn(2, '/');
            (
                parts.next().unwrap_or("local").to_string(),
                parts.next().unwrap_or("repo").to_string(),
            )
        }
        _ => ("local".into(), "repo".into()),
    };
    let full_name = format!("{owner}/{name}");
    serde_json::json!({
        "action": null,
        "inputs": {},
        "ref": format!("refs/heads/{head_ref}"),
        "repository": {
            "default_branch": branch,
            "name": name,
            "full_name": full_name,
            "owner": { "login": owner }
        },
        "sender": { "login": "symbotree-local-ci" }
    })
    .to_string()
}

pub fn resolve_act_default_branch() -> String {
    std::env::var("SYMBOTREE_ACT_DEFAULT_BRANCH")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| DEFAULT_ACT_DEFAULT_BRANCH.to_string())
}

pub fn resolve_act_event_name() -> String {
    std::env::var("SYMBOTREE_ACT_EVENT")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| DEFAULT_ACT_EVENT_NAME.to_string())
}

fn write_act_event_file(
    path: &Path,
    default_branch: &str,
    git_ref: &str,
    repo_full_name: Option<&str>,
) -> Result<(), PlatformError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| PlatformError::Message(e.to_string()))?;
    }
    let body = build_act_event_json(default_branch, git_ref, repo_full_name);
    fs::write(path, body)
        .map_err(|e| PlatformError::Message(format!("write act event {}: {e}", path.display())))?;
    Ok(())
}

fn detect_repo_full_name(checkout: &Path) -> Option<String> {
    let out = Command::new("git")
        .args(["remote", "get-url", "origin"])
        .current_dir(checkout)
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let url = String::from_utf8_lossy(&out.stdout);
    let url = url.trim();
    // https://github.com/owner/name.git or git@github.com:owner/name.git
    let trimmed = url
        .trim_end_matches(".git")
        .replace(':', "/")
        .replace("git@", "");
    let parts: Vec<&str> = trimmed.rsplit('/').take(2).collect();
    if parts.len() == 2 {
        Some(format!("{}/{}", parts[1], parts[0]))
    } else {
        None
    }
}

fn detect_head_ref(checkout: &Path) -> String {
    Command::new("git")
        .args(["rev-parse", "--abbrev-ref", "HEAD"])
        .current_dir(checkout)
        .output()
        .ok()
        .and_then(|o| {
            if o.status.success() {
                Some(String::from_utf8_lossy(&o.stdout).trim().to_string())
            } else {
                None
            }
        })
        .filter(|s| !s.is_empty() && s != "HEAD")
        .unwrap_or_else(resolve_act_default_branch)
}

#[derive(Debug)]
pub struct RunnerHandle {
    pub pid: Option<u32>,
    pub log_path: PathBuf,
    pub started_at: Instant,
    child: Option<Child>,
    finished: Option<RunnerPoll>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct RunnerPoll {
    pub status: String,
    pub exit_code: Option<i32>,
    pub elapsed_ms: u64,
}

pub struct ActRunner {
    pub act_bin: String,
}

/// Default medium-size act image (avoids first-run Large/Medium/Micro TTY survey).
pub const DEFAULT_ACT_IMAGE: &str = "catthehacker/ubuntu:act-latest";

/// Runner labels mapped to the default act image for non-interactive `-P` flags.
pub const DEFAULT_ACT_PLATFORM_LABELS: &[&str] = &[
    "ubuntu-latest",
    "ubuntu-24.04",
    "ubuntu-22.04",
    "ubuntu-20.04",
];

impl Default for ActRunner {
    fn default() -> Self {
        Self {
            act_bin: std::env::var("SYMBOTREE_ACT_BIN")
                .ok()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| "act".into()),
        }
    }
}

impl ActRunner {
    pub fn resolve_bin(&self) -> Result<PathBuf, PlatformError> {
        let bin = &self.act_bin;
        if Path::new(bin).is_file() {
            return Ok(PathBuf::from(bin));
        }
        which_bin(bin).ok_or_else(|| {
            PlatformError::Message(format!(
                "act binary not found ({bin}); set SYMBOTREE_ACT_BIN or install nektos/act"
            ))
        })
    }

    /// Image used for `-P` platform maps (`SYMBOTREE_ACT_IMAGE` or default).
    pub fn platform_image() -> String {
        std::env::var("SYMBOTREE_ACT_IMAGE")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| DEFAULT_ACT_IMAGE.to_string())
    }

    /// CIOPS-2801: `-P label=image` pairs so act never prompts for a default image.
    pub fn platform_args() -> Vec<String> {
        let image = Self::platform_image();
        let mut args = Vec::with_capacity(DEFAULT_ACT_PLATFORM_LABELS.len() * 2);
        for label in DEFAULT_ACT_PLATFORM_LABELS {
            args.push("-P".into());
            args.push(format!("{label}={image}"));
        }
        args
    }
}

fn which_bin(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path) {
        let candidate = dir.join(name);
        if candidate.is_file() {
            return Some(candidate);
        }
        #[cfg(windows)]
        {
            let exe = dir.join(format!("{name}.exe"));
            if exe.is_file() {
                return Some(exe);
            }
        }
    }
    None
}

impl LocalCiRunner for ActRunner {
    fn start(
        &self,
        checkout: &Path,
        workflow: &str,
        log_path: &Path,
        inputs: &[(String, String)],
    ) -> Result<RunnerHandle, PlatformError> {
        let bin = self.resolve_bin()?;
        if let Some(parent) = log_path.parent() {
            fs::create_dir_all(parent).map_err(|e| PlatformError::Message(e.to_string()))?;
        }
        let log_file = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(log_path)
            .map_err(|e| PlatformError::Message(format!("open log: {e}")))?;
        let log_err = log_file
            .try_clone()
            .map_err(|e| PlatformError::Message(format!("clone log: {e}")))?;

        // CIOPS-2902: write under checkout (not beside the log). Live fail
        // lci-1785872564280: sibling event path resolved under checkout → ENOENT.
        let event_path = checkout.join(ACT_EVENT_FILE_NAME);
        let default_branch = resolve_act_default_branch();
        let git_ref = detect_head_ref(checkout);
        let repo = detect_repo_full_name(checkout);
        write_act_event_file(&event_path, &default_branch, &git_ref, repo.as_deref())?;
        let event_name = resolve_act_event_name();

        let mut cmd = Command::new(&bin);
        cmd.current_dir(checkout)
            // CIOPS-2801: never inherit a TTY / never wait on stdin for image survey.
            .stdin(Stdio::null())
            // CIOPS-2901/2902: event name + payload under checkout for -b.
            .arg(&event_name)
            .arg("-W")
            .arg(workflow)
            .arg("-e")
            .arg(ACT_EVENT_FILE_NAME)
            .arg("-b");
        for arg in Self::platform_args() {
            cmd.arg(arg);
        }
        cmd.stdout(Stdio::from(log_file))
            .stderr(Stdio::from(log_err));
        for (k, v) in inputs {
            cmd.arg("--input").arg(format!("{k}={v}"));
        }
        let child = cmd
            .spawn()
            .map_err(|e| PlatformError::Message(format!("spawn act failed: {e}")))?;
        let pid = child.id();
        Ok(RunnerHandle {
            pid: Some(pid),
            log_path: log_path.to_path_buf(),
            started_at: Instant::now(),
            child: Some(child),
            finished: None,
        })
    }

    fn poll(&self, handle: &mut RunnerHandle) -> Result<RunnerPoll, PlatformError> {
        if let Some(done) = &handle.finished {
            return Ok(done.clone());
        }
        let child = handle
            .child
            .as_mut()
            .ok_or_else(|| PlatformError::Message("runner handle has no child".into()))?;
        match child.try_wait() {
            Ok(Some(status)) => {
                let poll = RunnerPoll {
                    status: if status.success() {
                        "completed".into()
                    } else {
                        "failed".into()
                    },
                    exit_code: status.code(),
                    elapsed_ms: handle.started_at.elapsed().as_millis() as u64,
                };
                handle.finished = Some(poll.clone());
                handle.child = None;
                Ok(poll)
            }
            Ok(None) => Ok(RunnerPoll {
                status: "running".into(),
                exit_code: None,
                elapsed_ms: handle.started_at.elapsed().as_millis() as u64,
            }),
            Err(e) => Err(PlatformError::Message(format!("wait act: {e}"))),
        }
    }

    fn cancel(&self, handle: &mut RunnerHandle) -> Result<(), PlatformError> {
        if handle.finished.is_some() {
            return Ok(());
        }
        if let Some(mut child) = handle.child.take() {
            let _ = child.kill();
            let _ = child.wait();
            handle.finished = Some(RunnerPoll {
                status: "cancelled".into(),
                exit_code: None,
                elapsed_ms: handle.started_at.elapsed().as_millis() as u64,
            });
        }
        Ok(())
    }
}

/// In-memory mock runner for pinning tests (no real act).
pub struct MockRunner {
    pub exit_code: i32,
    pub delay: Duration,
    pub started: Arc<Mutex<Vec<String>>>,
}

impl Default for MockRunner {
    fn default() -> Self {
        Self {
            exit_code: 0,
            delay: Duration::from_millis(0),
            started: Arc::new(Mutex::new(Vec::new())),
        }
    }
}

impl LocalCiRunner for MockRunner {
    fn start(
        &self,
        _checkout: &Path,
        workflow: &str,
        log_path: &Path,
        _inputs: &[(String, String)],
    ) -> Result<RunnerHandle, PlatformError> {
        if let Some(parent) = log_path.parent() {
            fs::create_dir_all(parent).ok();
        }
        let mut f = File::create(log_path).map_err(|e| PlatformError::Message(e.to_string()))?;
        writeln!(f, "mock act -W {workflow}").ok();
        self.started.lock().unwrap().push(workflow.to_string());
        Ok(RunnerHandle {
            pid: Some(0),
            log_path: log_path.to_path_buf(),
            started_at: Instant::now() - self.delay,
            child: None,
            finished: None,
        })
    }

    fn poll(&self, handle: &mut RunnerHandle) -> Result<RunnerPoll, PlatformError> {
        if let Some(done) = &handle.finished {
            return Ok(done.clone());
        }
        if handle.started_at.elapsed() >= self.delay {
            let poll = RunnerPoll {
                status: if self.exit_code == 0 {
                    "completed".into()
                } else {
                    "failed".into()
                },
                exit_code: Some(self.exit_code),
                elapsed_ms: handle.started_at.elapsed().as_millis() as u64,
            };
            handle.finished = Some(poll.clone());
            Ok(poll)
        } else {
            Ok(RunnerPoll {
                status: "running".into(),
                exit_code: None,
                elapsed_ms: handle.started_at.elapsed().as_millis() as u64,
            })
        }
    }

    fn cancel(&self, handle: &mut RunnerHandle) -> Result<(), PlatformError> {
        handle.finished = Some(RunnerPoll {
            status: "cancelled".into(),
            exit_code: None,
            elapsed_ms: handle.started_at.elapsed().as_millis() as u64,
        });
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn mock_runner_completes_and_cancels() {
        let dir = TempDir::new().unwrap();
        let checkout = dir.path().join("checkout");
        fs::create_dir_all(&checkout).unwrap();
        let log = dir.path().join("run.log");
        let runner = MockRunner::default();
        let mut h = runner
            .start(&checkout, ".github/workflows/ci.yml", &log, &[])
            .unwrap();
        let poll = runner.poll(&mut h).unwrap();
        assert_eq!(poll.status, "completed");
        assert_eq!(poll.exit_code, Some(0));
        assert!(log.is_file());

        let mut h2 = runner
            .start(&checkout, ".github/workflows/ci.yml", &log, &[])
            .unwrap();
        runner.cancel(&mut h2).unwrap();
        let poll = runner.poll(&mut h2).unwrap();
        assert_eq!(poll.status, "cancelled");
    }

    #[test]
    fn act_runner_missing_bin_errors() {
        let runner = ActRunner {
            act_bin: "/nonexistent/act-binary-ciops-2703".into(),
        };
        let err = runner.resolve_bin().unwrap_err();
        let msg = format!("{err}");
        assert!(msg.contains("act binary not found"), "{msg}");
    }

    #[test]
    fn platform_args_are_noninteractive_pairs() {
        let args = ActRunner::platform_args();
        assert!(args.len() >= 2);
        assert_eq!(args[0], "-P");
        assert!(
            args[1].starts_with("ubuntu-latest="),
            "expected ubuntu-latest map, got {}",
            args[1]
        );
        assert!(args[1].contains(DEFAULT_ACT_IMAGE) || args[1].contains('='));
        assert!(args
            .windows(2)
            .any(|w| w[0] == "-P" && w[1].starts_with("ubuntu-22.04=")));
        // No bare survey — every -P has a value.
        let mut i = 0;
        while i < args.len() {
            assert_eq!(args[i], "-P");
            assert!(args[i + 1].contains('='));
            i += 2;
        }
    }

    #[test]
    fn act_event_json_includes_default_branch_for_paths_filter() {
        // Avoid `&raw`: tree-sitter-rust 0.23 misparses it as a Rust-2024
        // raw-ref (`&raw const` / `&raw mut`) and injects an ERROR node.
        let payload = build_act_event_json("main", "feature/x", Some("RiboRabbit/symbotree"));
        let v: serde_json::Value = serde_json::from_str(&payload).unwrap();
        assert_eq!(v["repository"]["default_branch"], "main");
        assert_eq!(v["repository"]["full_name"], "RiboRabbit/symbotree");
        assert_eq!(v["ref"], "refs/heads/feature/x");
        assert!(v["inputs"].is_object());
    }

    #[test]
    fn act_event_file_roundtrip() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("evt.json");
        write_act_event_file(&path, "main", "main", Some("owner/name")).unwrap();
        let text = fs::read_to_string(&path).unwrap();
        assert!(text.contains("\"default_branch\":\"main\""));
        assert!(text.contains("owner/name"));
    }

    #[test]
    fn act_event_file_name_is_checkout_relative() {
        assert_eq!(ACT_EVENT_FILE_NAME, ".symbotree-act.event.json");
        assert!(!ACT_EVENT_FILE_NAME.contains('/'));
        assert!(!Path::new(ACT_EVENT_FILE_NAME).is_absolute());
    }
}
