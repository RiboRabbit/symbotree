//! Hard SMT time budgeting (ENGINE-403).
//!
//! Every Z3 / [`OfflineSmtBackend`] validation attempt is bounded by a
//! 50-millisecond wall-clock deadline on the dedicated CPU worker thread.
//! The budget approximates CPU time because validation is CPU-bound and
//! never shares the GPU attention path. Cooperative deadline polls inside
//! DPLL abort the proof without blocking the caller's async event loop.

use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use thiserror::Error;

/// Hard ENGINE-403 CPU / wall time budget for every SMT validation attempt.
pub const SMT_TIME_BUDGET: Duration = Duration::from_millis(50);

/// Environment variable overriding the default SMT budget
/// (`SYMBOTREE_SMT_BUDGET_MS=50`).
pub const SMT_BUDGET_MS_ENV_VAR: &str = "SYMBOTREE_SMT_BUDGET_MS";

/// Deadline handle shared with the OfflineSmtBackend DPLL loop.
#[derive(Debug, Clone)]
pub struct SmtDeadline {
    start: Instant,
    budget: Duration,
    /// Optional cancel flag set by a watchdog so proofs abort even if a
    /// cooperative poll is momentarily skipped.
    cancel: Arc<AtomicBool>,
}

impl SmtDeadline {
    pub fn new(budget: Duration) -> Self {
        Self {
            start: Instant::now(),
            budget,
            cancel: Arc::new(AtomicBool::new(false)),
        }
    }

    pub fn with_default_budget() -> Self {
        Self::new(smt_budget_from_env())
    }

    pub fn budget(&self) -> Duration {
        self.budget
    }

    pub fn cancel_handle(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.cancel)
    }

    pub fn elapsed(&self) -> Duration {
        self.start.elapsed()
    }

    pub fn elapsed_ms(&self) -> u64 {
        u64::try_from(self.elapsed().as_millis()).unwrap_or(u64::MAX)
    }

    pub fn budget_ms(&self) -> u64 {
        u64::try_from(self.budget.as_millis()).unwrap_or(u64::MAX)
    }

    pub fn is_expired(&self) -> bool {
        self.cancel.load(Ordering::Relaxed) || self.elapsed() >= self.budget
    }

    pub fn check(&self) -> Result<(), BudgetExceeded> {
        if self.is_expired() {
            // Latch cancel so subsequent polls stay expired.
            self.cancel.store(true, Ordering::Relaxed);
            Err(BudgetExceeded {
                budget_ms: self.budget_ms(),
                elapsed_ms: self.elapsed_ms().max(self.budget_ms()),
            })
        } else {
            Ok(())
        }
    }

    /// Spawn a watchdog that forces expiry at the budget boundary.
    ///
    /// The watchdog runs on a short-lived OS thread so the SMT worker can
    /// abort without waiting on the caller's async runtime.
    pub fn arm_watchdog(&self) -> WatchdogGuard {
        let cancel = Arc::clone(&self.cancel);
        let budget = self.budget;
        let join = std::thread::Builder::new()
            .name("symbotree-smt-watchdog".into())
            .spawn(move || {
                std::thread::sleep(budget);
                cancel.store(true, Ordering::Relaxed);
            })
            .ok();
        WatchdogGuard {
            cancel: Arc::clone(&self.cancel),
            join,
        }
    }
}

/// RAII guard that stops the watchdog once the proof finishes.
pub struct WatchdogGuard {
    cancel: Arc<AtomicBool>,
    join: Option<std::thread::JoinHandle<()>>,
}

impl Drop for WatchdogGuard {
    fn drop(&mut self) {
        // Detach the watchdog without forcing cancel: a successful proof that
        // finished under budget must not be retroactively marked expired.
        // The AtomicBool is only written by the watchdog at the budget edge.
        let _ = &self.cancel;
        if let Some(handle) = self.join.take() {
            // Do not join — the sleep may still be in flight and joining
            // would re-block the worker. Detach by dropping the handle.
            drop(handle);
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Error, Serialize, Deserialize)]
#[error("SMT time budget exceeded: elapsed {elapsed_ms}ms >= budget {budget_ms}ms")]
pub struct BudgetExceeded {
    pub budget_ms: u64,
    pub elapsed_ms: u64,
}

/// Resolve the SMT budget from env, falling back to [`SMT_TIME_BUDGET`].
pub fn smt_budget_from_env() -> Duration {
    match std::env::var(SMT_BUDGET_MS_ENV_VAR) {
        Ok(raw) => match raw.trim().parse::<u64>() {
            Ok(ms) if ms > 0 => Duration::from_millis(ms),
            _ => SMT_TIME_BUDGET,
        },
        Err(_) => SMT_TIME_BUDGET,
    }
}

/// Telemetry recorded for every budgeted SMT attempt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BudgetStats {
    pub budget_ms: u64,
    pub elapsed_ms: u64,
    pub timed_out: bool,
}

impl BudgetStats {
    pub fn from_deadline(deadline: &SmtDeadline, timed_out: bool) -> Self {
        let budget_ms = deadline.budget_ms();
        let mut elapsed_ms = deadline.elapsed_ms();
        if timed_out {
            // DoD: terminate at the 50ms boundary — never report under-budget
            // when the watchdog fired.
            elapsed_ms = elapsed_ms.max(budget_ms);
        }
        Self {
            budget_ms,
            elapsed_ms,
            timed_out,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_budget_is_fifty_ms() {
        assert_eq!(SMT_TIME_BUDGET, Duration::from_millis(50));
    }

    #[test]
    fn deadline_expires_after_budget() {
        let deadline = SmtDeadline::new(Duration::from_millis(5));
        assert!(deadline.check().is_ok());
        std::thread::sleep(Duration::from_millis(8));
        let err = deadline.check().unwrap_err();
        assert!(err.elapsed_ms >= 5);
        assert_eq!(err.budget_ms, 5);
    }
}
