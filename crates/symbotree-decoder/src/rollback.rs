//! O(1) AST Memory Rollback Protocol (DECODER-504).
//!
//! As part of the Terminal Deny / Cascading Constraint Fallback cascade, the
//! decoder must instantly revert speculative surgery when the engine emits a
//! Stage 4 Deny (Z3 timeout / hallucination cascade).
//!
//! # Protocol
//!
//! 1. [`SurgeryWorkspace::begin`] captures a verified baseline: source buffer,
//!    AST root pointer, per-target subtree pointers keyed by \(H_{cached}\),
//!    and the SQLite root / content hashes.
//! 2. Speculative splices mutate only the workspace's working buffer — never
//!    the durable file and never the master SQLite cache.
//! 3. On Stage 4 Deny, [`SurgeryWorkspace::rollback`] aborts the in-memory
//!    transaction by resetting live pointers to the baseline [`Arc`]s — an
//!    \(O(1)\) pointer restore with **no** full-file re-parse.
//! 4. [`SurgeryWorkspace::commit`] is the sole path that may write disk or
//!    refresh the cache; terminal failure never reaches it.
//!
//! Dropping an uncommitted workspace is also a rollback (RAII).

use crate::admit::AdmissionGate;
use crate::localize::{find_by_hash, localize_intents};
use crate::surgery::{apply_surgery, SurgeryError, SurgeryReport};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};
use symbotree_cache::AstCache;
use symbotree_core::{AstNode, Language, NodeHash, SurgeryIntent};
use symbotree_engine::{GateVerdict, GatekeepingReport};
use symbotree_parser::parse_source;
use thiserror::Error;
use tracing::debug;

/// Reasons the Terminal Deny cascade aborts an in-memory surgery transaction.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stage4DenyReason {
    /// ENGINE-403 SMT wall/CPU budget exhausted (Z3 / OfflineSmt timeout).
    SmtTimeout,
    /// Cascading Constraint Fallback after a timed-out proof.
    CascadingFallback,
    /// SMT UNSAT / structural reject (also blocks decoder admission).
    Rejected,
    /// Solver error / poisoned gatekeeping report.
    Error,
    /// Explicit hallucination / integrity cascade signalled by the caller.
    HallucinationCascade,
}

impl Stage4DenyReason {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::SmtTimeout => "smt_timeout",
            Self::CascadingFallback => "cascading_constraint_fallback",
            Self::Rejected => "rejected",
            Self::Error => "error",
            Self::HallucinationCascade => "hallucination_cascade",
        }
    }
}

/// Detect Stage 4 Deny from an ENGINE-402/403 [`GatekeepingReport`].
///
/// A deny is any report that must not admit the decoder: TimedOut, Rejected,
/// Error, `decoder_admitted=false`, or the cascading timeout violation codes.
pub fn stage4_deny_reason(report: &GatekeepingReport) -> Option<Stage4DenyReason> {
    if report
        .violations
        .iter()
        .any(|v| v == "cascading_constraint_fallback")
    {
        return Some(Stage4DenyReason::CascadingFallback);
    }
    if report.violations.iter().any(|v| v == "smt_timeout")
        || matches!(report.verdict, GateVerdict::TimedOut)
    {
        return Some(Stage4DenyReason::SmtTimeout);
    }
    if matches!(report.verdict, GateVerdict::Rejected) {
        return Some(Stage4DenyReason::Rejected);
    }
    if matches!(report.verdict, GateVerdict::Error) {
        return Some(Stage4DenyReason::Error);
    }
    if !report.decoder_admitted {
        // Hallucination / non-admitted cascade without a more specific code.
        return Some(Stage4DenyReason::HallucinationCascade);
    }
    let gate = AdmissionGate::from_report(report);
    if !gate.admitted {
        return Some(Stage4DenyReason::HallucinationCascade);
    }
    None
}

pub fn is_stage4_deny(report: &GatekeepingReport) -> bool {
    stage4_deny_reason(report).is_some()
}

#[derive(Debug, Error)]
pub enum RollbackError {
    #[error("rollback workspace error: {0}")]
    Surgery(#[from] SurgeryError),
    #[error("cache error: {0}")]
    Cache(#[from] anyhow::Error),
    #[error("workspace transaction already committed")]
    AlreadyCommitted,
    #[error("workspace has no speculative surgery to commit")]
    NothingToCommit,
    #[error("durable write refused: workspace is not in a clean committed state")]
    DurableWriteRefused,
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}

impl From<RollbackError> for SurgeryError {
    fn from(err: RollbackError) -> Self {
        match err {
            RollbackError::Surgery(inner) => inner,
            other => SurgeryError::Rollback(other.to_string()),
        }
    }
}

/// Pinned baseline subtree restored by \(H_{cached}\) without re-parse.
#[derive(Debug, Clone)]
pub struct CachedSubtreePin {
    pub hash: NodeHash,
    pub node_id: u64,
    pub subtree: Arc<AstNode>,
}

/// Verified pre-surgery baseline: source + AST pointers + SQLite hashes.
#[derive(Debug, Clone)]
pub struct VerifiedBaseline {
    pub path: String,
    pub language: Language,
    pub source: Arc<str>,
    pub root: Arc<AstNode>,
    pub root_hash: NodeHash,
    pub content_root_hash: NodeHash,
    pub source_hash: NodeHash,
    pub targets: HashMap<String, CachedSubtreePin>,
}

/// Lifecycle of an in-memory surgery transaction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TxnState {
    /// Baseline captured; no speculative mutation yet.
    Open,
    /// Working buffer holds uncommitted splices.
    Speculative,
    /// Rolled back to baseline pointers (terminal failure path).
    RolledBack,
    /// Successfully committed (durable +/or cache write allowed).
    Committed,
}

/// Telemetry from an \(O(1)\) pointer reset.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RollbackReport {
    pub path: String,
    pub reason: Option<String>,
    pub elapsed_ns: u128,
    pub elapsed_ms: f64,
    pub restored_root_hash: NodeHash,
    pub restored_content_root_hash: NodeHash,
    /// True when live AST/source pointers were Arc-cloned from the baseline
    /// (no `parse_source` of the original file).
    pub pointer_reset: bool,
    /// Must remain false for the O(1) protocol.
    pub reparsed: bool,
    pub durable_untouched: bool,
    pub cache_untouched: bool,
    pub targets_restored: usize,
    pub within_5ms: bool,
}

impl RollbackReport {
    pub fn elapsed(&self) -> Duration {
        Duration::from_nanos(self.elapsed_ns.min(u128::from(u64::MAX)) as u64)
    }
}

/// Outcome of a Stage-4-guarded surgery attempt.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum TxnOutcome {
    Committed {
        surgery: Box<SurgeryReport>,
    },
    RolledBack {
        rollback: RollbackReport,
        /// Present when speculative splices ran before the Stage 4 Deny.
        speculative_applied: bool,
    },
}

/// Options for [`excise_with_stage4_guard`] (keeps the call site under
/// clippy's argument-count budget).
#[derive(Debug, Clone, Default)]
pub struct Stage4GuardOptions<'a> {
    pub gatekeeping: Option<&'a GatekeepingReport>,
    pub durable_path: Option<&'a Path>,
    pub commit_durable: bool,
    pub commit_cache: bool,
}

/// In-memory transactional surgery workspace (DECODER-504).
///
/// Holds verified baseline pointers (`Arc`) and a speculative working buffer.
/// Rollback is an \(O(1)\) pointer reset to \(H_{cached}\) baseline Arcs —
/// never a full-file re-parse. Durable disk / SQLite writes are gated behind
/// [`Self::commit`].
pub struct SurgeryWorkspace {
    baseline: VerifiedBaseline,
    live_root: Arc<AstNode>,
    live_source: Arc<str>,
    live_targets: HashMap<String, Arc<AstNode>>,
    working_source: Option<String>,
    surgery: Option<SurgeryReport>,
    state: TxnState,
    durable_path: Option<PathBuf>,
    durable_baseline_bytes: Option<Vec<u8>>,
    wrote_durable: bool,
    wrote_cache: bool,
}

impl SurgeryWorkspace {
    /// Begin a workspace transaction: parse once, pin baseline Arcs, and
    /// record verified SQLite \(H_{cached}\) hashes for the file + targets.
    pub fn begin(
        cache: &mut AstCache,
        path: &str,
        source: &str,
        language: Language,
        target_hashes: &[NodeHash],
    ) -> Result<Self, RollbackError> {
        let parsed = parse_source(path, source, language)
            .map_err(|err| SurgeryError::Reparse(err.to_string()))?;
        cache.upsert_parse(&parsed)?;

        let root_hash = cache.root_hash(path)?.ok_or_else(|| {
            SurgeryError::Cache(anyhow::anyhow!("missing root_hash after upsert"))
        })?;
        let content_root_hash = cache.content_root_hash(path)?.ok_or_else(|| {
            SurgeryError::Cache(anyhow::anyhow!("missing content_root_hash after upsert"))
        })?;

        let mut targets = HashMap::new();
        for hash in target_hashes {
            let matches = cache.nodes_by_hash(path, hash)?;
            let cached = matches
                .into_iter()
                .next()
                .ok_or_else(|| SurgeryError::TargetMissing {
                    path: path.to_string(),
                    hash: hash.0.clone(),
                })?;
            let subtree = cache.subtree_as_ast(path, cached.node_id)?.ok_or_else(|| {
                SurgeryError::TargetMissing {
                    path: path.to_string(),
                    hash: hash.0.clone(),
                }
            })?;
            // Prefer the live parse-tree node (full positions) when present;
            // fall back to the cache-rebuilt subtree (H_cached restore path).
            let pinned = find_by_hash(&parsed.root, hash).cloned().unwrap_or(subtree);
            targets.insert(
                hash.0.clone(),
                CachedSubtreePin {
                    hash: hash.clone(),
                    node_id: cached.node_id,
                    subtree: Arc::new(pinned),
                },
            );
        }

        let source_arc: Arc<str> = Arc::from(source);
        let root_arc = Arc::new(parsed.root);
        let live_targets = targets
            .iter()
            .map(|(k, pin)| (k.clone(), Arc::clone(&pin.subtree)))
            .collect();

        let baseline = VerifiedBaseline {
            path: path.to_string(),
            language,
            source: Arc::clone(&source_arc),
            root: Arc::clone(&root_arc),
            root_hash,
            content_root_hash,
            source_hash: parsed.source_hash,
            targets,
        };

        Ok(Self {
            live_root: root_arc,
            live_source: source_arc,
            live_targets,
            baseline,
            working_source: None,
            surgery: None,
            state: TxnState::Open,
            durable_path: None,
            durable_baseline_bytes: None,
            wrote_durable: false,
            wrote_cache: false,
        })
    }

    /// Bind a durable filesystem path whose bytes must remain identical to
    /// the baseline until [`Self::commit`]. Reads the current file contents
    /// as the baseline snapshot for post-rollback assertions.
    pub fn bind_durable_path(&mut self, path: impl AsRef<Path>) -> Result<(), RollbackError> {
        let path = path.as_ref().to_path_buf();
        let bytes = std::fs::read(&path)?;
        self.durable_path = Some(path);
        self.durable_baseline_bytes = Some(bytes);
        Ok(())
    }

    pub fn state(&self) -> TxnState {
        self.state
    }

    pub fn baseline(&self) -> &VerifiedBaseline {
        &self.baseline
    }

    pub fn live_source(&self) -> &str {
        self.working_source
            .as_deref()
            .unwrap_or(self.live_source.as_ref())
    }

    pub fn live_root(&self) -> &AstNode {
        self.live_root.as_ref()
    }

    pub fn live_target(&self, hash: &NodeHash) -> Option<&AstNode> {
        self.live_targets.get(&hash.0).map(|a| a.as_ref())
    }

    pub fn surgery_report(&self) -> Option<&SurgeryReport> {
        self.surgery.as_ref()
    }

    pub fn is_speculative(&self) -> bool {
        matches!(self.state, TxnState::Speculative)
    }

    pub fn is_clean(&self) -> bool {
        matches!(
            self.state,
            TxnState::Open | TxnState::RolledBack | TxnState::Committed
        ) && self.working_source.is_none()
            && !self.wrote_durable
            && !self.wrote_cache
    }

    /// Speculatively apply structural intents into the working buffer.
    ///
    /// Mutates only in-memory workspace state. Does **not** touch the durable
    /// file or the master SQLite cache.
    pub fn speculate_surgery(
        &mut self,
        intents: &[SurgeryIntent],
    ) -> Result<&SurgeryReport, RollbackError> {
        if matches!(self.state, TxnState::Committed) {
            return Err(RollbackError::AlreadyCommitted);
        }
        if matches!(self.state, TxnState::RolledBack) {
            // Allow a fresh speculative attempt after an explicit reopen would
            // be needed; refuse silently-dirty reuse after rollback.
            return Err(RollbackError::Surgery(SurgeryError::Rollback(
                "cannot speculate on a rolled-back workspace; begin a new transaction".into(),
            )));
        }

        let report = apply_surgery(
            &self.baseline.path,
            self.baseline.source.as_ref(),
            self.baseline.language,
            intents,
        )?;

        // Speculative live view: keep baseline Arc root for O(1) restore;
        // working source holds the dirty splice buffer.
        self.working_source = Some(report.modified_source.clone());
        self.surgery = Some(report);
        self.state = TxnState::Speculative;
        debug!(
            path = %self.baseline.path,
            targets = intents.len(),
            "speculative surgery applied in workspace (uncommitted)"
        );
        Ok(self.surgery.as_ref().expect("surgery just stored"))
    }

    /// Abort on Stage 4 Deny: roll back the in-memory transaction in \(O(1)\).
    pub fn abort_on_stage4_deny(
        &mut self,
        report: &GatekeepingReport,
    ) -> Result<RollbackReport, RollbackError> {
        let reason = stage4_deny_reason(report).ok_or_else(|| {
            RollbackError::Surgery(SurgeryError::Rollback(
                "abort_on_stage4_deny called without a Stage 4 Deny verdict".into(),
            ))
        })?;
        Ok(self.rollback_with_reason(Some(reason.as_str().to_string())))
    }

    /// Explicit \(O(1)\) pointer reset to the last verified \(H_{cached}\) baseline.
    pub fn rollback(&mut self) -> RollbackReport {
        self.rollback_with_reason(None)
    }

    fn rollback_with_reason(&mut self, reason: Option<String>) -> RollbackReport {
        let start = Instant::now();

        // O(1) pointer reset — Arc::clone of baseline pins; no parse_source.
        self.live_root = Arc::clone(&self.baseline.root);
        self.live_source = Arc::clone(&self.baseline.source);
        self.live_targets = self
            .baseline
            .targets
            .iter()
            .map(|(k, pin)| (k.clone(), Arc::clone(&pin.subtree)))
            .collect();
        let targets_restored = self.live_targets.len();

        // Abort the speculative working buffer / surgery report.
        self.working_source = None;
        self.surgery = None;
        self.state = TxnState::RolledBack;

        let elapsed = start.elapsed();
        let durable_untouched = self.durable_untouched();
        let cache_untouched = !self.wrote_cache;

        debug!(
            path = %self.baseline.path,
            elapsed_ns = elapsed.as_nanos(),
            reason = reason.as_deref().unwrap_or("manual"),
            "O(1) AST memory rollback complete"
        );

        RollbackReport {
            path: self.baseline.path.clone(),
            reason,
            elapsed_ns: elapsed.as_nanos(),
            elapsed_ms: elapsed.as_secs_f64() * 1000.0,
            restored_root_hash: self.baseline.root_hash.clone(),
            restored_content_root_hash: self.baseline.content_root_hash.clone(),
            pointer_reset: true,
            reparsed: false,
            durable_untouched,
            cache_untouched,
            targets_restored,
            within_5ms: elapsed < Duration::from_millis(5),
        }
    }

    /// Commit speculative surgery: optionally write durable file + refresh cache.
    ///
    /// This is the **only** path that may persist modified source. Calling
    /// commit after Stage 4 Deny / rollback is refused.
    pub fn commit(
        &mut self,
        cache: Option<&mut AstCache>,
        write_durable: bool,
    ) -> Result<SurgeryReport, RollbackError> {
        if matches!(self.state, TxnState::Committed) {
            return Err(RollbackError::AlreadyCommitted);
        }
        if matches!(self.state, TxnState::RolledBack | TxnState::Open) {
            return Err(RollbackError::NothingToCommit);
        }
        let modified = self
            .working_source
            .as_ref()
            .ok_or(RollbackError::NothingToCommit)?
            .clone();
        let report = self.surgery.clone().ok_or(RollbackError::NothingToCommit)?;

        if write_durable {
            let path = self
                .durable_path
                .as_ref()
                .ok_or(RollbackError::DurableWriteRefused)?;
            std::fs::write(path, modified.as_bytes())?;
            self.wrote_durable = true;
        }

        if let Some(cache) = cache {
            let parsed = parse_source(&self.baseline.path, &modified, self.baseline.language)
                .map_err(|err| SurgeryError::Reparse(err.to_string()))?;
            cache.upsert_parse(&parsed)?;
            self.wrote_cache = true;
        }

        // Promote working buffer to the live Arc view.
        let promoted: Arc<str> = Arc::from(modified.as_str());
        self.live_source = promoted;
        self.working_source = None;
        self.state = TxnState::Committed;
        Ok(report)
    }

    /// Assert durable file bytes still equal the pre-surgery baseline.
    pub fn durable_untouched(&self) -> bool {
        match (&self.durable_path, &self.durable_baseline_bytes) {
            (Some(path), Some(baseline)) => match std::fs::read(path) {
                Ok(now) => now == *baseline && !self.wrote_durable,
                Err(_) => false,
            },
            // No durable binding ⇒ vacuously untouched.
            _ => !self.wrote_durable,
        }
    }

    /// Verify the master SQLite hashes still equal the pinned baseline.
    pub fn cache_matches_baseline(&self, cache: &AstCache) -> Result<bool, RollbackError> {
        let root = cache.root_hash(&self.baseline.path)?;
        let content = cache.content_root_hash(&self.baseline.path)?;
        Ok(root.as_ref() == Some(&self.baseline.root_hash)
            && content.as_ref() == Some(&self.baseline.content_root_hash)
            && !self.wrote_cache)
    }

    /// True when live source Arc still points at the baseline allocation
    /// (pointer identity after rollback / before speculate).
    pub fn live_source_is_baseline_ptr(&self) -> bool {
        Arc::ptr_eq(&self.live_source, &self.baseline.source) && self.working_source.is_none()
    }

    /// True when live root Arc still points at the baseline AST allocation.
    pub fn live_root_is_baseline_ptr(&self) -> bool {
        Arc::ptr_eq(&self.live_root, &self.baseline.root)
    }
}

impl Drop for SurgeryWorkspace {
    fn drop(&mut self) {
        if matches!(self.state, TxnState::Speculative | TxnState::Open) {
            // RAII: never leave a dirty speculative buffer "committed" by drop.
            let _ = self.rollback_with_reason(Some("drop_uncommitted".into()));
        }
    }
}

/// Run complex subtree excision under a Stage 4 Deny guard.
///
/// 1. Begin workspace transaction (pin \(H_{cached}\)).
/// 2. Speculatively apply `intents` in memory.
/// 3. If `gatekeeping` is a Stage 4 Deny, abort with \(O(1)\) rollback —
///    durable file + SQLite baseline remain untouched.
/// 4. Otherwise commit (optional durable write / cache refresh).
pub fn excise_with_stage4_guard(
    cache: &mut AstCache,
    path: &str,
    source: &str,
    language: Language,
    intents: &[SurgeryIntent],
    options: Stage4GuardOptions<'_>,
) -> Result<TxnOutcome, RollbackError> {
    let hashes: Vec<NodeHash> = intents.iter().map(|i| i.target_hash.clone()).collect();
    // begin() upserts the verified baseline into SQLite and pins H_cached
    // subtree pointers — localization failure surfaces as TargetMissing.
    let mut workspace = SurgeryWorkspace::begin(cache, path, source, language, &hashes)?;
    if let Some(dur) = options.durable_path {
        workspace.bind_durable_path(dur)?;
    }
    // Confirm intents still resolve through the CACHE-201 hash index.
    let _ = localize_intents(cache, path, intents).map_err(|err| match err {
        crate::localize::LocalizationError::NotFound { path, hash } => {
            SurgeryError::TargetMissing { path, hash }
        }
        crate::localize::LocalizationError::Cache(e) => SurgeryError::Cache(e),
    })?;

    // If Stage 4 Deny is already known before speculate, still exercise the
    // mid-excision path for DoD: apply in memory, then abort.
    let deny = options.gatekeeping.and_then(stage4_deny_reason);

    workspace.speculate_surgery(intents)?;
    let speculative_applied = true;

    if let Some(_reason) = deny {
        let report = options.gatekeeping.expect("deny implies report");
        let rollback = workspace.abort_on_stage4_deny(report)?;
        return Ok(TxnOutcome::RolledBack {
            rollback,
            speculative_applied,
        });
    }

    // Approved path: commit when requested.
    let cache_arg = if options.commit_cache {
        Some(&mut *cache)
    } else {
        None
    };
    let surgery = workspace.commit(cache_arg, options.commit_durable)?;
    Ok(TxnOutcome::Committed {
        surgery: Box::new(surgery),
    })
}

/// Convenience: begin + speculate + Stage-4 abort, returning the rollback
/// report. Used by integration tests that intentionally inject Z3 timeout.
pub fn rollback_after_stage4_deny(
    cache: &mut AstCache,
    path: &str,
    source: &str,
    language: Language,
    intents: &[SurgeryIntent],
    gatekeeping: &GatekeepingReport,
    durable_path: Option<&Path>,
) -> Result<RollbackReport, RollbackError> {
    match excise_with_stage4_guard(
        cache,
        path,
        source,
        language,
        intents,
        Stage4GuardOptions {
            gatekeeping: Some(gatekeeping),
            durable_path,
            commit_durable: false,
            commit_cache: false,
        },
    )? {
        TxnOutcome::RolledBack { rollback, .. } => Ok(rollback),
        TxnOutcome::Committed { .. } => Err(RollbackError::Surgery(SurgeryError::Rollback(
            "expected Stage 4 Deny rollback, but transaction committed".into(),
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use symbotree_core::SurgeryOp;
    use symbotree_engine::smt::BudgetStats;
    use symbotree_engine::{BmcReport, BmcScope, CascadingFallback, SatResult};

    fn deny_timeout_report() -> GatekeepingReport {
        let mut report = GatekeepingReport::poisoned();
        report.verdict = GateVerdict::TimedOut;
        report.decoder_admitted = false;
        report.sat = SatResult::Timeout;
        report.violations = vec!["smt_timeout".into(), "cascading_constraint_fallback".into()];
        report.bmc = Some(BmcReport {
            scope: BmcScope {
                modified_hashes: vec![],
                parent_hashes: vec![],
                child_hashes: vec![],
                scope_hashes: vec![],
                excluded_global_symbols: 0,
                evaluated_global: false,
            },
            budget: BudgetStats {
                budget_ms: 50,
                elapsed_ms: 50,
                timed_out: true,
            },
            fallback: Some(CascadingFallback::timeout()),
            np_hard_injected: true,
        });
        report
    }

    #[test]
    fn stage4_detects_smt_timeout() {
        let report = deny_timeout_report();
        assert!(is_stage4_deny(&report));
        assert_eq!(
            stage4_deny_reason(&report),
            Some(Stage4DenyReason::CascadingFallback)
        );
    }

    #[test]
    fn approved_report_is_not_stage4() {
        let mut report = GatekeepingReport::poisoned();
        report.verdict = GateVerdict::Approved;
        report.decoder_admitted = true;
        report.approved_intents = vec![SurgeryIntent {
            target_hash: NodeHash::from_bytes(b"x"),
            operation: SurgeryOp::Excise,
            rationale: "ok".into(),
        }];
        assert!(!is_stage4_deny(&report));
    }
}
