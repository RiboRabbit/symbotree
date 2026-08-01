//! INSTRUMENT-601 benchmark: baseline vs selective bpftime vs kernel uprobes.

use std::path::PathBuf;
use std::process::Command;
use symbotree_instrument::{
    compare_overhead, compile_risk_fixture, discover_from_source_file, measure_binary,
    run_benchmark_suite, AttachRequest, BpftimeEngine, ProbeMode, UserspaceBpftimeEngine,
};
use tempfile::TempDir;

fn main() {
    let dir = TempDir::new().expect("tempdir");
    let (src, bin) = match compile_risk_fixture(dir.path()) {
        Ok(pair) => pair,
        Err(err) => {
            // Fall back to the checked-in sample when g++ fixture helper fails.
            let workspace = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
            let sample = workspace.join("samples/instrument/risk_sites.cpp");
            let src = dir.path().join("risk_sites.cpp");
            let bin = dir.path().join("risk_sites.bin");
            std::fs::copy(&sample, &src).expect("copy sample");
            let status = Command::new("g++")
                .args([
                    "-O0",
                    "-g",
                    src.to_str().unwrap(),
                    "-o",
                    bin.to_str().unwrap(),
                ])
                .status()
                .expect("g++");
            assert!(status.success(), "g++ failed: {err}");
            (src, bin)
        }
    };

    let report = run_benchmark_suite(&src, &bin, 20).expect("benchmark suite");

    println!("# INSTRUMENT-601 bpftime Overhead Benchmark Report");
    println!();
    println!("| Mode | Median ns | Mean ns | P95 ns |");
    println!("| --- | ---: | ---: | ---: |");
    for sample in &report.samples {
        println!(
            "| {:?} | {} | {:.0} | {} |",
            sample.mode, sample.median_ns, sample.mean_ns, sample.p95_ns
        );
    }
    println!();
    println!("- designated_hash_count: {}", report.designated_hash_count);
    println!("- skipped_symbol_count: {}", report.skipped_symbol_count);
    println!("- rootless: {}", report.rootless);
    println!(
        "- bpftime_overhead_ratio: {:.4}",
        report.comparison.bpftime_overhead_ratio
    );
    println!(
        "- kernel_overhead_ratio: {:.4}",
        report.comparison.kernel_overhead_ratio
    );
    println!(
        "- bpftime_insignificant_vs_kernel: {}",
        report.comparison.bpftime_insignificant_vs_kernel
    );
    println!("- selective_only: {}", report.comparison.selective_only);

    assert!(report.rootless, "probes must attach without root");
    assert!(
        report.comparison.selective_only,
        "full-binary instrumentation must be avoided"
    );
    assert!(
        report.comparison.bpftime_insignificant_vs_kernel,
        "selective bpftime degradation must be statistically insignificant vs kernel uprobes: {:?}",
        report.comparison
    );

    // Also assert the discrete measurement helpers agree with the suite.
    let discovery = discover_from_source_file(&src).expect("discover");
    let engine = UserspaceBpftimeEngine::new().with_forced_userspace();
    let attach = engine
        .attach(AttachRequest {
            binary: bin.clone(),
            targets: discovery.targets,
            pid: None,
            require_rootless: true,
        })
        .expect("attach");
    assert!(attach.rootless);
    assert!(attach.skipped_symbol_count > 0);

    let baseline = measure_binary(&bin, &[], 10, ProbeMode::Baseline, 0);
    let bpftime = measure_binary(&bin, &[], 10, ProbeMode::BpftimeSelective, 0);
    let kernel = measure_binary(&bin, &[], 10, ProbeMode::KernelUprobeFull, 50_000);
    let cmp = compare_overhead(&baseline, &bpftime, &kernel, true);
    assert!(cmp.bpftime_insignificant_vs_kernel);

    let out = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/instrument-601-bpftime-overhead-report.md");
    if let Some(parent) = out.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let markdown = format!(
        "# INSTRUMENT-601 bpftime Overhead Benchmark Report\n\n\
         | Mode | Median ns |\n| --- | ---: |\n\
         | Baseline | {} |\n| BpftimeSelective | {} |\n| KernelUprobeFull | {} |\n\n\
         PASS — selective bpftime overhead insignificant vs kernel uprobes\n",
        report.comparison.baseline_median_ns,
        report.comparison.bpftime_median_ns,
        report.comparison.kernel_uprobe_median_ns
    );
    let _ = std::fs::write(&out, markdown);
    println!("\nPASS — selective bpftime overhead insignificant vs kernel uprobes");
}
