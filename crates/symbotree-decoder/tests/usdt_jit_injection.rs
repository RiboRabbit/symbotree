//! INSTRUMENT-603: Local AST Surgery injects USDT NOPs into JIT high-risk sites
//! with zero structural logic changes; markers survive javac / node parse.

use std::process::Command;
use symbotree_cache::AstCache;
use symbotree_core::Language;
use symbotree_decoder::{
    extract_usdt_markers_from_source, inject_usdt_nops_for_jit_source, java_usdt_helper_source,
    USDT_MARKER_PREFIX, USDT_PROVIDER,
};
use tempfile::TempDir;

fn workspace_sample(name: &str) -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../samples/instrument")
        .join(name)
}

#[test]
fn injects_usdt_nops_into_java_high_risk_sites_with_zero_logic_change() {
    let path = workspace_sample("GcHeavyApp.java");
    let source = std::fs::read_to_string(&path).expect("read java fixture");
    let mut cache = AstCache::open_in_memory().unwrap();

    let report = inject_usdt_nops_for_jit_source(
        &mut cache,
        path.to_str().unwrap(),
        &source,
        Language::Java,
    )
    .expect("inject USDT");

    assert!(report.reparsed_ok);
    assert!(report.zero_logic_change, "USDT markers must add zero logic");
    assert!(
        !report.markers.is_empty(),
        "expected USDT markers on high-risk sites"
    );
    assert!(report.markers.iter().all(|m| m.provider == USDT_PROVIDER));
    assert!(report
        .markers
        .iter()
        .any(|m| m.risk_kind == "memory_allocation"));
    assert!(report
        .markers
        .iter()
        .any(|m| m.risk_kind == "database_query"));
    assert!(report
        .markers
        .iter()
        .any(|m| m.risk_kind == "crypto_operation"));

    // High-risk method names preserved (no structural logic rewrite).
    for name in [
        "allocateBuffer",
        "executeSql",
        "encryptBuffer",
        "utilHelper",
    ] {
        assert!(
            report.modified_source.contains(name),
            "missing preserved symbol {name}"
        );
    }
    // Helpers must not receive USDT markers.
    assert!(
        !report.markers.iter().any(|m| m.name.contains("util")),
        "ordinary helpers must not receive USDT markers: {:?}",
        report.markers
    );

    let extracted =
        extract_usdt_markers_from_source(path.to_str().unwrap(), &report.modified_source);
    assert_eq!(extracted.len(), report.markers.len());
    assert!(report.modified_source.contains(USDT_MARKER_PREFIX));
    assert!(report.modified_source.contains("class SymbotreeUsdt"));

    // Native compile (javac) must succeed — markers are real statements.
    if Command::new("javac").arg("-version").output().is_err() {
        eprintln!("skipping javac check: javac not on PATH");
        return;
    }
    let dir = TempDir::new().unwrap();
    let src = dir.path().join("GcHeavyApp.java");
    std::fs::write(&src, &report.modified_source).unwrap();
    let status = Command::new("javac")
        .arg(src.to_str().unwrap())
        .status()
        .expect("javac");
    assert!(status.success(), "javac failed after USDT injection");
}

#[test]
fn injects_usdt_nops_into_nodejs_high_risk_sites() {
    let path = workspace_sample("gc_heavy_app.js");
    let source = std::fs::read_to_string(&path).expect("read js fixture");
    let mut cache = AstCache::open_in_memory().unwrap();

    let report = inject_usdt_nops_for_jit_source(
        &mut cache,
        path.to_str().unwrap(),
        &source,
        Language::Javascript,
    )
    .expect("inject USDT");

    assert!(report.reparsed_ok);
    assert!(report.zero_logic_change);
    assert!(!report.markers.is_empty());
    assert!(report.modified_source.contains("__symbotree_usdt_nop"));
    assert!(report.modified_source.contains(USDT_MARKER_PREFIX));

    // Node still parses / runs (USDT helper is optional short-circuit).
    if Command::new("node").arg("--version").output().is_err() {
        eprintln!("skipping node runtime check: node not on PATH");
        return;
    }
    let dir = TempDir::new().unwrap();
    let src = dir.path().join("gc_heavy_app.js");
    std::fs::write(&src, &report.modified_source).unwrap();
    let output = Command::new("node")
        .args([src.to_str().unwrap(), "4"])
        .output()
        .expect("node");
    assert!(
        output.status.success(),
        "node failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("gc_heavy_result="));
}

#[test]
fn java_usdt_helper_is_empty_nop() {
    let helper = java_usdt_helper_source();
    assert!(helper.contains("static void nop"));
    // Body must not contain application logic beyond the empty method.
    let after_nop = helper.split("static void nop").nth(1).unwrap();
    assert!(
        !after_nop.contains("return ") && !after_nop.contains("System."),
        "USDT helper must remain an empty NOP"
    );
}
