//! bpftime User-Space Probe Integration (INSTRUMENT-601 / INSTRUMENT-603).
//!
//! Embeds a userspace eBPF / bpftime-compatible execution engine that attaches
//! lightweight probes **only** to high-risk AST nodes (memory allocation,
//! database queries, crypto operations). Physical instruction-pointer
//! addresses are dynamically linked back to static AST node hashes (`H_node`)
//! stored in the CACHE-201 SQLite AST cache.
//!
//! **INSTRUMENT-603:** for JIT / GC languages, probes attach to static USDT
//! markers injected by the Local AST Surgery Decoder rather than shifting
//! physical addresses.
//!
//! Attachments never require root / `CAP_SYS_ADMIN` / kernel uprobes: when the
//! SETUP-004 bpftime CLI is present the engine shells out to it; otherwise a
//! pure-userspace probe session resolves ELF symbols and records selective
//! attachments (optionally via `LD_PRELOAD` of a designated-symbol agent).

mod bench;
mod elf;
mod engine;
mod ip_map;
mod risk;
mod session;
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
pub use ip_map::{IpHashMap, IpLookup, IpMapEntry};
pub use risk::{
    classify_risk_name, is_crypto_operation_name, is_database_query_name, is_jit_allocation_name,
    HighRiskKind,
};
pub use session::{ProbeManager, ProbeSessionSnapshot};
pub use target::{
    attach_symbol_for, designated_attach_symbols, discover_from_source_file,
    discover_high_risk_targets, discover_high_risk_targets_from_cache, discovery_with_binary,
    ProbeTarget, TargetDiscovery,
};
pub use usdt::{
    attach_preferring_usdt, attach_usdt_markers, simulate_gc_stability, stable_marker_id,
    usdt_targets_from_probe_targets, AttachMode, GcStabilityReport, UsdtAttachTarget,
};
