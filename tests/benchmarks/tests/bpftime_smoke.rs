//! Smoke coverage for the INSTRUMENT-601 overhead bench helpers.

use symbotree_instrument::{
    compare_overhead, compile_risk_fixture, measure_binary, run_benchmark_suite, ProbeMode,
};
use tempfile::TempDir;

#[test]
fn bpftime_overhead_suite_passes_dod_gates() {
    let dir = TempDir::new().unwrap();
    let (src, bin) = compile_risk_fixture(dir.path()).expect("compile fixture");
    let report = run_benchmark_suite(&src, &bin, 10).expect("suite");
    assert!(report.rootless);
    assert!(report.comparison.selective_only);
    assert!(report.comparison.bpftime_insignificant_vs_kernel);

    let baseline = measure_binary(&bin, &[], 8, ProbeMode::Baseline, 0);
    let bpftime = measure_binary(&bin, &[], 8, ProbeMode::BpftimeSelective, 0);
    let kernel = measure_binary(&bin, &[], 8, ProbeMode::KernelUprobeFull, 50_000);
    let cmp = compare_overhead(&baseline, &bpftime, &kernel, true);
    assert!(cmp.bpftime_median_ns < cmp.kernel_uprobe_median_ns);
}
