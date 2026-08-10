//! bpftime User-Space Probe Integration (INSTRUMENT-601 / INSTRUMENT-602 /
//! INSTRUMENT-603 / INSTRUMENT-604).
//!
//! Embeds a userspace eBPF / bpftime-compatible execution engine that attaches
//! lightweight probes **only** to high-risk AST nodes (memory allocation,
//! database queries, crypto operations). Physical instruction-pointer
//! addresses are dynamically linked back to static AST node hashes (`H_node`)
//! stored in the CACHE-201 SQLite AST cache.
//!
//! **INSTRUMENT-602:** maps dynamic heap addresses onto structural `#OBJ_*` /
//! `H_node` identities, monitors object lifecycles, and extracts the AST
//! exception path (unhandled catch / return branch) when an object is orphaned.
//!
//! **INSTRUMENT-603:** for JIT / GC languages, probes attach to static USDT
//! markers injected by the Local AST Surgery Decoder rather than shifting
//! physical addresses.
//!
//! **INSTRUMENT-604:** lock-free eBPF ring buffer drains Stage 4 Z3 failures
//! and staleness traces asynchronously with zero lock contention against CPU
//! parsing / GPU reasoning threads.
//!
//! Attachments never require root / `CAP_SYS_ADMIN` / kernel uprobes: when the
//! SETUP-004 bpftime CLI is present the engine shells out to it; otherwise a
//! pure-userspace probe session resolves ELF symbols and records selective
//! attachments (optionally via `LD_PRELOAD` of a designated-symbol agent).

mod bench;
mod elf;
mod engine;
mod exception;
mod ip_map;
mod object;
mod ringbuf;
mod risk;
mod session;
mod staleness;
mod target;
mod usdt;

pub use bench::{
    attach_selective, compare_overhead, compile_risk_fixture, measure_binary, run_benchmark_suite,
    BenchmarkReport, BenchmarkSample, OverheadComparison, ProbeMode,
};
pub use elf::{resolve_symbol, resolve_symbols, ElfError, SymbolAddress};
pub use engine::{
    launch_with_probe_env, AttachRequest, AttachResult, BackendKind, BpftimeEngine, DetachResult,
    EngineError, ProbeAttachment, UserspaceBpftimeEngine,
};
pub use exception::{
    discover_exception_sites, extract_exception_path, path_with_function_name, AstPathFrame,
    ExceptionError, ExceptionPath, ExceptionSite,
};
pub use ip_map::{IpHashMap, IpLookup, IpMapEntry};
pub use object::{
    object_id_for, prefer_typed_object_id, HeapObject, ObjectEvent, ObjectEventKind, ObjectState,
    ObjectTraceStore,
};
pub use ringbuf::{
    ensure_global_telemetry_sink, global_ring_buffer, new_shared_ring,
    observe_drain_under_contention, percentile_nearest_rank, record_drain_latency_ns,
    reset_drain_observe_for_tests, stress_ring_buffer_leaks, DrainObserveReport,
    DrainObserveSnapshot, EbpfRingBuffer, RingBufferStats, RingStressReport, SharedRingBuffer,
    DEFAULT_RING_CAPACITY, DRAIN_OBSERVE_CLAIM_BOUND, DRAIN_OBSERVE_TICKET, DRAIN_OBSERVE_WINDOW,
};
pub use risk::{
    classify_quant_latency_name, classify_risk_name, is_crypto_operation_name,
    is_database_query_name, is_jit_allocation_name, is_quant_order_execution_name,
    is_quant_risk_check_name, is_signal_generation_name, HighRiskKind,
};
pub use session::{ProbeManager, ProbeSessionSnapshot};
pub use staleness::{
    analyze_exception_leak_fixture, emit_staleness_telemetry, trace_object_staleness,
    trace_object_staleness_from_path, OrphanedObjectReport, StalenessError, StalenessReport,
};
pub use target::{
    attach_symbol_for, designated_attach_symbols, discover_from_source_file,
    discover_high_risk_targets, discover_high_risk_targets_from_cache, discovery_with_binary,
    ProbeTarget, TargetDiscovery,
};
pub use usdt::{
    attach_preferring_usdt, attach_usdt_markers, simulate_gc_stability, stable_marker_id,
    usdt_targets_from_probe_targets, AttachMode, GcStabilityReport, UsdtAttachTarget,
};
