//! CI-1003 end-to-end: PR-style unsafe string-execution delta is flagged,
//! sibling subtrees stay skipped, and SARIF targets the offending line.

use serde_json::Value;
use std::fs;
use symbotree_cache::{AstCache, HashMode};
use symbotree_core::Language;
use symbotree_parser::parse_source;
use symbotree_sast::{findings_to_sarif, scan_changed_subtrees};

fn workspace_root() -> std::path::PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

use std::path::PathBuf;

#[test]
fn pr_style_unsafe_exec_flags_system_and_skips_sibling() {
    let root = workspace_root();
    let baseline = fs::read_to_string(root.join("samples/sast/safe_baseline.c")).unwrap();
    let current = fs::read_to_string(root.join("samples/sast/unsafe_exec.c")).unwrap();

    let base = parse_source("samples/sast/unsafe_exec.c", &baseline, Language::Cpp).unwrap();
    let head = parse_source("samples/sast/unsafe_exec.c", &current, Language::Cpp).unwrap();

    let mut cache = AstCache::open_in_memory().unwrap();
    cache.upsert_parse(&base).unwrap();
    let diff = cache.diff_parse_with(&head, HashMode::Content).unwrap();

    assert!(
        !diff.is_unchanged(),
        "PR delta must invalidate some subtrees"
    );
    assert!(
        !diff.unchanged_subtree_roots.is_empty(),
        "helper_safe sibling must remain an unchanged subtree root"
    );
    let report = scan_changed_subtrees(&head, &current, &diff);
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.rule_id == "cmd-injection" && f.matched_name == "system"),
        "expected cmd-injection/system finding, got {:?}",
        report.findings
    );
    assert!(
        report.stats.skipped_unchanged_node_estimate > 0,
        "unmodified siblings must be skipped during the SAST walk"
    );
    assert!(
        report.stats.scanned_node_count < head.node_count,
        "SAST must not re-walk the entire AST when siblings are cached"
    );

    let finding = report
        .findings
        .iter()
        .find(|f| f.matched_name == "system")
        .unwrap();
    let annotated = current.lines().nth(finding.start_row).unwrap_or("");
    assert!(
        annotated.contains("system"),
        "SARIF region must land on the system() line, got: {annotated}"
    );

    let sarif: Value = findings_to_sarif(&report.findings);
    let region = &sarif["runs"][0]["results"][0]["locations"][0]["physicalLocation"]["region"];
    assert_eq!(region["startLine"], finding.start_row + 1);
    assert_eq!(sarif["runs"][0]["results"][0]["ruleId"], "cmd-injection");
}

#[test]
fn identical_reparse_produces_zero_findings() {
    let root = workspace_root();
    let src = fs::read_to_string(root.join("samples/sast/unsafe_exec.c")).unwrap();
    let a = parse_source("samples/sast/unsafe_exec.c", &src, Language::Cpp).unwrap();
    let b = parse_source("samples/sast/unsafe_exec.c", &src, Language::Cpp).unwrap();
    let mut cache = AstCache::open_in_memory().unwrap();
    cache.upsert_parse(&a).unwrap();
    let diff = cache.diff_parse_with(&b, HashMode::Content).unwrap();
    assert!(diff.is_unchanged());
    let report = scan_changed_subtrees(&b, &src, &diff);
    assert!(report.findings.is_empty());
    assert_eq!(report.stats.scanned_node_count, 0);
}
