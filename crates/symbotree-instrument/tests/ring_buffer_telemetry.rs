//! INSTRUMENT-604: lock-free eBPF ring buffer telemetry stress + wiring tests.

use std::sync::Mutex;
use std::time::Duration;
use symbotree_core::telemetry::{TelemetryEvent, TelemetryKind};
use symbotree_core::{NodeHash, SurgeryIntent, SurgeryOp};
use symbotree_engine::{
    emit_stage4_ring_telemetry, BmcReport, BmcScope, CascadingFallback, GateDecision, GateVerdict,
    GatekeepingReport,
};
use symbotree_instrument::{
    analyze_exception_leak_fixture, ensure_global_telemetry_sink, global_ring_buffer,
    observe_drain_under_contention, stress_ring_buffer_leaks, EbpfRingBuffer, ProbeManager,
};

fn leak_fixture() -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../samples/instrument/exception_leak.cpp")
}

/// Tests that drain the process-wide sink must not interleave: another test's
/// `drain_all` otherwise steals Stage 4 / staleness events (workspace flake).
static GLOBAL_RING_TEST_LOCK: Mutex<()> = Mutex::new(());

fn lock_global_ring() -> std::sync::MutexGuard<'static, ()> {
    GLOBAL_RING_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[test]
fn stress_100k_leaks_per_second_async_drain() {
    let report = stress_ring_buffer_leaks(100_000, Duration::from_secs(1));
    eprintln!("ring stress report: {report:?}");
    assert!(
        report.produced >= 90_000,
        "expected ~100k produced in 1s, got {}",
        report.produced
    );
    assert!(
        report.async_capture_ok,
        "ring must capture events asynchronously: {report:?}"
    );
    assert!(
        report.host_latency_unaffected,
        "host CPU latency must remain unaffected by wait-free emit: {report:?}"
    );
    assert!(
        report.drained > 0,
        "consumer must drain H_node / leak events for post-mortem"
    );
}

#[test]
fn emit_never_blocks_when_ring_full() {
    let ring = EbpfRingBuffer::with_capacity(8);
    for i in 0..8 {
        assert!(ring.try_push(TelemetryEvent::h_node_failure(
            NodeHash(format!("{i:064x}")),
            "fill"
        )));
    }
    let start = std::time::Instant::now();
    for i in 0..10_000 {
        assert!(!ring.try_push(TelemetryEvent::h_node_failure(
            NodeHash(format!("{:064x}", 1000 + i)),
            "overflow"
        )));
    }
    // Bound: 10k drop-on-full tries must finish well under 50ms (no lock wait).
    assert!(
        start.elapsed() < Duration::from_millis(50),
        "drop-on-full took {:?}; emit must never block",
        start.elapsed()
    );
    assert!(ring.dropped() >= 10_000);
}

#[test]
fn staleness_traces_land_in_ring_for_postmortem() {
    let _guard = lock_global_ring();
    let path = leak_fixture();
    if !path.is_file() {
        return;
    }
    let ring = ensure_global_telemetry_sink();
    // Drain any prior noise from other tests sharing the process sink.
    let _ = ring.drain_all();

    let report = analyze_exception_leak_fixture(&path).expect("staleness");
    assert!(report.orphan_count >= 1);

    let events = ring.drain_all();
    assert!(
        !events.is_empty(),
        "expected staleness telemetry in ring buffer"
    );
    let has_orphan = events
        .iter()
        .any(|e| e.kind == TelemetryKind::StalenessOrphan);
    let has_hnode = events.iter().any(|e| e.kind == TelemetryKind::HNodeFailure);
    assert!(has_orphan, "missing StalenessOrphan: {events:?}");
    assert!(has_hnode, "missing HNodeFailure: {events:?}");
    assert!(
        events.iter().any(|e| {
            e.object_id.as_deref() == Some("#OBJ_SessionContext")
                || e.ast_path
                    .as_deref()
                    .is_some_and(|p| p.contains("catch_clause"))
        }),
        "expected SessionContext / catch_clause post-mortem payload: {events:?}"
    );
}

#[test]
fn stage4_deny_routes_into_ring_without_gpu_path() {
    let _guard = lock_global_ring();
    let ring = global_ring_buffer();
    let _ = ring.drain_all();

    let target = NodeHash("abcd".repeat(16));
    let intent = SurgeryIntent {
        target_hash: target.clone(),
        operation: SurgeryOp::Excise,
        rationale: "timeout".into(),
    };
    let mut report = GatekeepingReport::poisoned();
    report.verdict = GateVerdict::TimedOut;
    report.decoder_admitted = false;
    report.sat = symbotree_engine::SatResult::Timeout;
    report.rejected_intents = vec![intent.clone()];
    report.per_intent = vec![symbotree_engine::smt::IntentGateResult {
        intent,
        decision: GateDecision::TimedOut,
        reason: "budget".into(),
    }];
    report.violations = vec!["smt_timeout".into(), "cascading_constraint_fallback".into()];
    report.bmc = Some(BmcReport {
        scope: BmcScope {
            modified_hashes: vec![target.clone()],
            parent_hashes: vec![],
            child_hashes: vec![],
            scope_hashes: vec![target],
            excluded_global_symbols: 0,
            evaluated_global: false,
        },
        budget: symbotree_engine::smt::BudgetStats {
            budget_ms: 50,
            elapsed_ms: 51,
            timed_out: true,
        },
        fallback: Some(CascadingFallback::timeout()),
        np_hard_injected: true,
    });

    emit_stage4_ring_telemetry(&report);
    let events = ring.drain_all();
    assert!(!events.is_empty(), "Stage 4 Deny must reach the ring");
    assert!(
        events
            .iter()
            .any(|e| e.kind == TelemetryKind::SmtTimeout && e.frozen_unoptimizable),
        "expected SmtTimeout FROZEN_UNOPTIMIZABLE: {events:?}"
    );
    assert!(
        events.iter().any(|e| e.kind == TelemetryKind::HNodeFailure),
        "expected H_node failure post-mortem event: {events:?}"
    );
}

#[test]
fn probe_manager_drains_ring_for_offline_analysis() {
    let _guard = lock_global_ring();
    let probes = ProbeManager::new();
    assert!(probes.emit_telemetry(TelemetryEvent::h_node_failure(
        NodeHash("ff".repeat(32)),
        "manual"
    )));
    let drained = probes.drain_telemetry_all();
    assert!(drained.iter().any(|e| e.detail == "manual"));
    let snap = probes.snapshot();
    assert!(snap.telemetry_capacity > 0);
}

#[test]
fn opt_ringbuf_drain_observe_contention_p95_gate() {
    // LOAD=0 harness: relative gates only (no absolute wall-clock SLO).
    // More events → enough post-warmup drain samples even when drains are fat.
    let report = observe_drain_under_contention(
        /*capacity*/ 4096, /*producers*/ 8, /*events_per_producer*/ 500,
        /*drain_batch*/ 32, /*warm_up*/ 5,
    );
    eprintln!("OPT-ringbuf-drain-observe contention: {report:?}");
    assert!(report.accounting_ok, "{report:?}");
    assert!(
        report.sample_count >= 20,
        "sample_count={}",
        report.sample_count
    );
    assert!(report.p95_in_sample_range, "{report:?}");
    assert!(report.drained > 0);
    // Adequate capacity → prefer zero drops; if any, they must be counted.
    assert_eq!(report.emitted + report.dropped, report.produced);
}
