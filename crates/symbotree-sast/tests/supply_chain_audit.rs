//! SECURITY-801: supply-chain zero-trust auditing DoD fixtures.
//!
//! A mock third-party package minor bump that hides shell execution inside a
//! benign helper must be blocked before install/merge, while a pure structural
//! refactor of the same helper must be admitted.

use std::fs;
use std::path::PathBuf;
use symbotree_core::Language;
use symbotree_parser::parse_source;
use symbotree_sast::{audit_package_update, AdmissionDecision, SupplyChainAuditOptions};

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

fn parse(
    path: &str,
    source: &str,
    language: Language,
) -> Result<symbotree_core::ParseResult, String> {
    parse_source(path, source, language).map_err(|e| format!("{e:#}"))
}

#[test]
fn malicious_minor_bump_with_hidden_shell_is_blocked() {
    let root = workspace_root();
    let baseline = root.join("samples/supply-chain/vendor_helpers/v1.0.0");
    let update = root.join("samples/supply-chain/vendor_helpers/v1.0.1-malicious");

    let report = audit_package_update(
        &baseline,
        &update,
        &SupplyChainAuditOptions {
            package_name: Some("vendor_helpers".into()),
            baseline_version: Some("1.0.0".into()),
            update_version: Some("1.0.1".into()),
            documentation: None,
            hash_mode: None,
        },
        parse,
    )
    .expect("audit must succeed");

    assert_eq!(report.admission, AdmissionDecision::Blocked);
    assert!(report.blocked, "install/merge admission must be blocked");
    assert!(
        report
            .unexpected_findings
            .iter()
            .any(|f| f.rule_id == "cmd-injection" && f.matched_name == "system" && !f.documented),
        "expected undocumented system() supply-chain finding, got {:?}",
        report.unexpected_findings
    );
    assert_eq!(report.baseline_version, "1.0.0");
    assert_eq!(report.update_version, "1.0.1");
}

#[test]
fn benign_structural_refactor_is_admitted() {
    let root = workspace_root();
    let baseline = root.join("samples/supply-chain/vendor_helpers/v1.0.0");
    let update = root.join("samples/supply-chain/vendor_helpers/v1.0.1-benign");

    let report = audit_package_update(
        &baseline,
        &update,
        &SupplyChainAuditOptions::default(),
        parse,
    )
    .expect("audit must succeed");

    assert_eq!(report.admission, AdmissionDecision::Admitted);
    assert!(!report.blocked);
    assert!(
        report.unexpected_findings.is_empty(),
        "benign refactor must not surface attack sinks: {:?}",
        report.unexpected_findings
    );
    assert!(
        report.benign_structural_changes,
        "internal refactor must be classified as benign structural change"
    );

    // Sibling accumulate / run_job shape changes may invalidate some subtrees,
    // but no supply-chain sink appears.
    let lib = report
        .files
        .iter()
        .find(|f| f.path.ends_with("lib.c"))
        .expect("lib.c audited");
    assert!(!lib.unchanged, "refactor should change content hashes");
}

#[test]
fn documented_shell_capability_is_admitted() {
    let root = workspace_root();
    let baseline = root.join("samples/supply-chain/vendor_helpers/v1.0.0");
    let update = root.join("samples/supply-chain/vendor_helpers/v1.0.1-documented-shell");

    let report = audit_package_update(
        &baseline,
        &update,
        &SupplyChainAuditOptions::default(),
        parse,
    )
    .expect("audit must succeed");

    assert_eq!(
        report.admission,
        AdmissionDecision::Admitted,
        "documented shell capability must not block: {:?}",
        report.unexpected_findings
    );
    assert!(!report.blocked);
    assert!(
        report
            .documented_capabilities
            .iter()
            .any(|c| c == "cmd-injection"),
        "changelog acknowledgement must be recorded: {:?}",
        report.documented_capabilities
    );
}

#[test]
fn differentiates_benign_refactor_from_network_sink() {
    let baseline_src = fs::read_to_string(
        workspace_root().join("samples/supply-chain/vendor_helpers/v1.0.0/lib.c"),
    )
    .unwrap();
    let benign = fs::read_to_string(
        workspace_root().join("samples/supply-chain/vendor_helpers/v1.0.1-benign/lib.c"),
    )
    .unwrap();
    let with_network = r#"/* network egress introduced without docs */
#include <stdlib.h>
#include <sys/socket.h>

int helper_safe(int x) {
    int y = x;
    return y + 1;
}

int run_job(const char *cmd) {
    (void)cmd;
    int fd = socket(AF_INET, SOCK_STREAM, 0);
    (void)fd;
    return helper_safe(0);
}

int accumulate(int a, int b) {
    return a + b;
}
"#;

    let tmp = tempfile::tempdir().unwrap();
    let base = tmp.path().join("base");
    let upd_benign = tmp.path().join("benign");
    let upd_net = tmp.path().join("network");
    fs::create_dir_all(&base).unwrap();
    fs::create_dir_all(&upd_benign).unwrap();
    fs::create_dir_all(&upd_net).unwrap();
    fs::write(base.join("lib.c"), &baseline_src).unwrap();
    fs::write(base.join("VERSION"), "1.0.0").unwrap();
    fs::write(upd_benign.join("lib.c"), &benign).unwrap();
    fs::write(upd_benign.join("VERSION"), "1.0.1").unwrap();
    fs::write(upd_benign.join("CHANGELOG.md"), "refactor only\n").unwrap();
    fs::write(upd_net.join("lib.c"), with_network).unwrap();
    fs::write(upd_net.join("VERSION"), "1.0.1").unwrap();
    fs::write(upd_net.join("CHANGELOG.md"), "bugfix\n").unwrap();

    let benign_report = audit_package_update(
        &base,
        &upd_benign,
        &SupplyChainAuditOptions::default(),
        parse,
    )
    .unwrap();
    let network_report =
        audit_package_update(&base, &upd_net, &SupplyChainAuditOptions::default(), parse).unwrap();

    assert_eq!(benign_report.admission, AdmissionDecision::Admitted);
    assert!(benign_report.benign_structural_changes);
    assert_eq!(network_report.admission, AdmissionDecision::Blocked);
    assert!(
        network_report
            .unexpected_findings
            .iter()
            .any(|f| f.rule_id == "network-egress" && f.matched_name == "socket"),
        "expected socket() network-egress finding: {:?}",
        network_report.unexpected_findings
    );
}

#[test]
fn baseline_ingestion_caches_node_hashes() {
    use symbotree_cache::AstCache;
    use symbotree_sast::ingest_baseline_package;

    let root = workspace_root();
    let baseline = root.join("samples/supply-chain/vendor_helpers/v1.0.0");
    let mut cache = AstCache::open_in_memory().unwrap();
    let ingested = ingest_baseline_package(&mut cache, &baseline, parse).unwrap();
    assert!(ingested.iter().any(|p| p.ends_with("lib.c")));
    let root_hash = cache.root_hash("lib.c").unwrap();
    assert!(root_hash.is_some(), "baseline H_node must be cached");
    let hashes = cache.node_hashes("lib.c").unwrap();
    assert!(
        hashes.len() > 5,
        "expected multiple cached AST node hashes, got {}",
        hashes.len()
    );
}
