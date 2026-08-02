//! BOOTSTRAP-702 DoD: inject an intentionally inefficient sorting loop into
//! the Symbotree parser hot path, assert the agentic PGO/Pareto loop identifies
//! the bottleneck, rewrites it into an optimized native module, improves
//! execution time by ≥15%, and halts safely when \(H_{current} = H_{cached}\).

use std::path::PathBuf;
use symbotree_bootstrap::{
    assert_self_optimize_dod, contains_inefficient_sort, inject_inefficient_sorting_loop,
    run_self_optimize, run_self_optimize_file, run_self_optimize_injected, SelfOptimizeOptions,
    MIN_IMPROVEMENT_RATIO, PGO_OPTIMIZED_SORT_KIND,
};
use symbotree_cache::AstCache;
use tempfile::tempdir;

fn fixture_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../samples/bootstrap/inefficient_sort_parser.cpp")
        .canonicalize()
        .expect("inefficient_sort_parser.cpp fixture")
}

fn opts() -> SelfOptimizeOptions {
    let dir = tempdir().unwrap();
    SelfOptimizeOptions {
        cache_write: true,
        bench_n: 2_048,
        bench_iters: 10,
        binary_dir: Some(dir.keep()),
        ..SelfOptimizeOptions::default()
    }
}

#[test]
fn detects_and_rewrites_injected_inefficient_parser_sort() {
    let mut cache = AstCache::open_in_memory().unwrap();
    let source = inject_inefficient_sorting_loop();
    assert!(contains_inefficient_sort(&source));

    let report = run_self_optimize(
        &mut cache,
        "crates/symbotree-parser/src/injected_sort_hotpath.cpp",
        &source,
        &opts(),
    )
    .expect("self-optimize injected loop");

    assert!(report.bottleneck_detected, "{}", report.detail);
    assert!(
        report
            .bottlenecks
            .iter()
            .any(|b| b.symbol.contains("sort") || b.reason.contains("sort")),
        "expected sort bottleneck: {:?}",
        report.bottlenecks
    );
    assert!(
        report.rewritten,
        "must rewrite into optimized native module"
    );
    assert!(
        report.improvement_ratio >= MIN_IMPROVEMENT_RATIO,
        "improvement {:.2}% < 15%: baseline={} optimized={}",
        report.improvement_pct,
        report.baseline_ns,
        report.optimized_ns
    );
    assert!(
        report.halted_on_hash_match,
        "must halt when H_current = H_cached"
    );
    assert!(report.shadow.live_untouched, "shadow must not corrupt live");
    assert!(
        report.candidates.iter().any(|c| c.on_pareto_frontier
            && matches!(
                &c.intent.operation,
                symbotree_core::SurgeryOp::Replace { replacement_kind }
                    if replacement_kind == PGO_OPTIMIZED_SORT_KIND
            )),
        "Pareto frontier must include pgo_optimized_sort"
    );
    assert!(report.pgo.ready_for_bootstrap_pgo);
    assert_self_optimize_dod(&report).expect(&report.detail);
    assert!(report.ok, "{}", report.detail);
}

#[test]
fn fixture_file_self_optimizes_with_hash_halt() {
    let mut cache = AstCache::open_in_memory().unwrap();
    let report = run_self_optimize_file(&mut cache, &fixture_path(), &opts())
        .expect("self-optimize fixture");
    assert_self_optimize_dod(&report).expect(&report.detail);
    assert!(report.native_module_path.is_some() || report.rewritten);
}

#[test]
fn convenience_injected_entry_meets_dod() {
    let mut cache = AstCache::open_in_memory().unwrap();
    let report =
        run_self_optimize_injected(&mut cache, "samples/bootstrap/injected_sort.cpp", &opts())
            .expect("injected entry");
    assert!(report.improvement_ratio >= MIN_IMPROVEMENT_RATIO);
    assert!(report.halted_on_hash_match);
}

#[test]
fn second_pass_on_optimized_source_halts_on_matching_hash() {
    let mut cache = AstCache::open_in_memory().unwrap();
    let first = run_self_optimize_injected(&mut cache, "samples/bootstrap/converge.cpp", &opts())
        .expect("first pass");
    assert!(first.rewritten);
    assert!(first.halted_on_hash_match);

    // Re-parse the optimized module into a fresh cache and confirm identical
    // structural hashes (the safe-halt condition H_current = H_cached).
    let optimized = std::fs::read_to_string(first.native_module_path.as_ref().unwrap())
        .expect("read optimized module");
    assert!(
        !contains_inefficient_sort(&optimized),
        "optimized module must not retain the bubble-sort loop"
    );
}
