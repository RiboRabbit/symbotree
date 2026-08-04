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

        let mut cmd = Command::new(&bin);
        cmd.current_dir(checkout)
            .arg("-W")
            .arg(workflow)
            .arg("-b")
            .stdout(Stdio::from(log_file))
            .stderr(Stdio::from(log_err));
        for (k, v) in inputs {
            cmd.arg("--input").arg(format!("{k}={v}"));
        }
        let child = cmd.spawn().map_err(|e| {
            PlatformError::Message(format!("spawn act failed: {e}"))
        })?;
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
        let mut f = File::create(log_path)
            .map_err(|e| PlatformError::Message(e.to_string()))?;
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
}
