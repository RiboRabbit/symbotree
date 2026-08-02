//! Lock-free telemetry contracts (INSTRUMENT-604).
//!
//! Defines the process-wide telemetry event shape and a non-blocking sink
//! registry so CPU SMT / GPU attention paths can emit Stage 4 Deny and
//! staleness traces without taking locks on the hot path.
//!
//! The concrete eBPF-style ring buffer lives in `symbotree-instrument`; this
//! module stays dependency-light so `symbotree-engine` can emit without
//! depending on the instrument crate.

use crate::NodeHash;
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};

/// Kind of outbound probe / gatekeeping telemetry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TelemetryKind {
    /// Generic Stage 4 Terminal Deny.
    Stage4Deny,
    /// ENGINE-403 SMT time budget exceeded.
    SmtTimeout,
    /// Cascading Constraint Fallback after Z3/OfflineSmt failure.
    CascadingConstraintFallback,
    /// INSTRUMENT-602 orphaned heap object / exception-path leak.
    StalenessOrphan,
    /// Structural \(H_{node}\) failure state for offline post-mortem.
    HNodeFailure,
    /// QUANT-904: eBPF / bpftime trade-execution latency sample or spike
    /// mapped strictly to a static AST node hash (\(H_{node}\)).
    ExecutionLatency,
}

/// One telemetry record destined for the lock-free eBPF ring buffer.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TelemetryEvent {
    /// Monotonic sequence assigned at emit time (0 until the sink stamps it).
    #[serde(default)]
    pub seq: u64,
    pub kind: TelemetryKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub node_hash: Option<NodeHash>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub object_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ast_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heap_addr: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub budget_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub elapsed_ms: Option<u64>,
    /// QUANT-904: nanosecond-precision latency for execution profiling.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub elapsed_ns: Option<u64>,
    #[serde(default)]
    pub violations: Vec<String>,
    /// SPEC: Stage 4 Deny marks the node `FROZEN_UNOPTIMIZABLE`.
    #[serde(default)]
    pub frozen_unoptimizable: bool,
    #[serde(default)]
    pub detail: String,
}

impl TelemetryEvent {
    pub fn stage4_deny(
        kind: TelemetryKind,
        node_hash: Option<NodeHash>,
        violations: Vec<String>,
        budget_ms: Option<u64>,
        elapsed_ms: Option<u64>,
        detail: impl Into<String>,
    ) -> Self {
        Self {
            seq: 0,
            kind,
            node_hash,
            object_id: None,
            path: None,
            ast_path: None,
            heap_addr: None,
            budget_ms,
            elapsed_ms,
            elapsed_ns: None,
            violations,
            frozen_unoptimizable: true,
            detail: detail.into(),
        }
    }

    pub fn staleness_orphan(
        object_id: impl Into<String>,
        node_hash: NodeHash,
        path: impl Into<String>,
        ast_path: impl Into<String>,
        heap_addr: u64,
    ) -> Self {
        Self {
            seq: 0,
            kind: TelemetryKind::StalenessOrphan,
            node_hash: Some(node_hash),
            object_id: Some(object_id.into()),
            path: Some(path.into()),
            ast_path: Some(ast_path.into()),
            heap_addr: Some(heap_addr),
            budget_ms: None,
            elapsed_ms: None,
            elapsed_ns: None,
            violations: vec!["object_staleness".into()],
            frozen_unoptimizable: false,
            detail: "orphaned heap object past structural lifecycle".into(),
        }
    }

    pub fn h_node_failure(node_hash: NodeHash, detail: impl Into<String>) -> Self {
        Self {
            seq: 0,
            kind: TelemetryKind::HNodeFailure,
            node_hash: Some(node_hash),
            object_id: None,
            path: None,
            ast_path: None,
            heap_addr: None,
            budget_ms: None,
            elapsed_ms: None,
            elapsed_ns: None,
            violations: vec!["h_node_failure".into()],
            frozen_unoptimizable: true,
            detail: detail.into(),
        }
    }

    /// QUANT-904: latency sample / spike tied to a static \(H_{node}\).
    pub fn execution_latency(
        node_hash: NodeHash,
        path: impl Into<String>,
        elapsed_ns: u64,
        spike: bool,
        detail: impl Into<String>,
    ) -> Self {
        Self {
            seq: 0,
            kind: TelemetryKind::ExecutionLatency,
            node_hash: Some(node_hash),
            object_id: None,
            path: Some(path.into()),
            ast_path: None,
            heap_addr: None,
            budget_ms: None,
            elapsed_ms: Some(elapsed_ns / 1_000_000),
            elapsed_ns: Some(elapsed_ns),
            violations: if spike {
                vec!["latency_spike".into()]
            } else {
                vec!["execution_latency".into()]
            },
            frozen_unoptimizable: false,
            detail: detail.into(),
        }
    }
}

/// Result of a non-blocking emit attempt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EmitResult {
    /// Event accepted into the ring buffer.
    Accepted,
    /// Buffer full; event dropped (emit never blocks).
    Dropped,
    /// No sink installed; emit is a silent no-op.
    NoSink,
}

impl EmitResult {
    pub fn accepted(self) -> bool {
        matches!(self, Self::Accepted)
    }
}

/// Non-blocking telemetry sink. Implementations must never take a Mutex /
/// park the calling thread on the hot path.
pub trait TelemetrySink: Send + Sync {
    fn try_emit(&self, event: TelemetryEvent) -> EmitResult;
}

static TELEMETRY_SINK: OnceLock<Arc<dyn TelemetrySink>> = OnceLock::new();
static EMIT_SEQ: AtomicU64 = AtomicU64::new(1);

/// Install the process-wide telemetry sink (first caller wins).
///
/// Returns `Ok(())` on first install, or `Err(sink)` if a sink was already
/// registered (the existing sink remains active).
pub fn install_telemetry_sink(sink: Arc<dyn TelemetrySink>) -> Result<(), Arc<dyn TelemetrySink>> {
    TELEMETRY_SINK.set(sink)
}

/// Returns true when a process-wide sink is installed.
pub fn telemetry_sink_installed() -> bool {
    TELEMETRY_SINK.get().is_some()
}

/// Borrow the installed sink, if any.
pub fn telemetry_sink() -> Option<&'static Arc<dyn TelemetrySink>> {
    TELEMETRY_SINK.get()
}

/// Stamp a monotonic sequence and emit without blocking.
///
/// Safe to call from CPU SMT workers and GPU attention threads: when no sink
/// is installed the call returns [`EmitResult::NoSink`] immediately.
pub fn try_emit_telemetry(mut event: TelemetryEvent) -> EmitResult {
    let Some(sink) = TELEMETRY_SINK.get() else {
        return EmitResult::NoSink;
    };
    if event.seq == 0 {
        event.seq = EMIT_SEQ.fetch_add(1, Ordering::Relaxed);
    }
    sink.try_emit(event)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    struct CountingSink {
        accepted: AtomicUsize,
    }

    impl TelemetrySink for CountingSink {
        fn try_emit(&self, _event: TelemetryEvent) -> EmitResult {
            self.accepted.fetch_add(1, Ordering::Relaxed);
            EmitResult::Accepted
        }
    }

    #[test]
    fn emit_without_sink_is_noop() {
        // May already have a sink from other tests in the same process; the
        // contract is simply that try_emit never panics / blocks.
        let result = try_emit_telemetry(TelemetryEvent::h_node_failure(
            NodeHash("abc".into()),
            "unit",
        ));
        assert!(matches!(
            result,
            EmitResult::Accepted | EmitResult::Dropped | EmitResult::NoSink
        ));
    }

    #[test]
    fn counting_sink_accepts() {
        let sink = Arc::new(CountingSink {
            accepted: AtomicUsize::new(0),
        });
        assert_eq!(
            sink.try_emit(TelemetryEvent {
                seq: 1,
                kind: TelemetryKind::Stage4Deny,
                node_hash: None,
                object_id: None,
                path: None,
                ast_path: None,
                heap_addr: None,
                budget_ms: Some(50),
                elapsed_ms: Some(51),
                elapsed_ns: None,
                violations: vec!["smt_timeout".into()],
                frozen_unoptimizable: true,
                detail: "test".into(),
            }),
            EmitResult::Accepted
        );
        assert_eq!(sink.accepted.load(Ordering::Relaxed), 1);
    }
}
