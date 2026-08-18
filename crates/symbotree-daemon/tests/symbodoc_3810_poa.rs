//! SYMBODOC-3810 PoA: session remeasure + gate_pass vs committed evidence.

use serde_json::Value;
use std::path::PathBuf;
use symbotree_daemon::symbodoc_edge_poa::{
    ci_gate_report, evaluate_workspace, evidence_document, historical_3809_unmodified,
    write_evidence_document, EVIDENCE_REL, HISTORICAL_3809_RHO, SESSION_3810_REL, SESSION_FLOOR,
};
use symbotree_daemon::symbodoc_session::{
    run_docs_session_accounting, DocsSessionAccountingOptions, DEFAULT_BASELINE_PAGES_PER_TURN,
};

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("workspace root")
}

#[test]
fn symbodoc_3810_session_remeasure_is_honest() {
    let root = repo_root();
    let options = DocsSessionAccountingOptions {
        root: root.clone(),
        budget_tokens: None,
        baseline_pages_per_turn: DEFAULT_BASELINE_PAGES_PER_TURN,
        pass_since_h_s: true,
        ticket: "SYMBODOC-3810".into(),
    };
    let report = run_docs_session_accounting(&options).expect("3810 harness");
    assert_eq!(report.ticket, "SYMBODOC-3810");
    assert_eq!(report.codec_version, "v2-since");
    assert!(report.pass_since_h_s);
    assert_eq!(report.mcp_tools_new, 0);
    assert!(!report.joules_reported);
    assert_eq!(report.clamped_replies, 0);
    assert_eq!(report.context_loss_silent_must, 0);
    assert!(report.schema_prefix_docs_tokens <= 400);
    assert!(report.card_p95 <= 16);
    assert!(report.tool_schema_delta <= 80);
    assert!(report.dual_baseline_ok);
    assert_eq!(report.baseline_pages_per_turn, 4);
    assert!(report.short_session.session_reduction_ratio < 0.0);
    assert_eq!(report.short_session.baseline_pages_per_turn, 1);
    assert!(report.must_recall + f64::EPSILON >= 0.95);
    assert!(historical_3809_unmodified(&root));
    // Dual-Baseline floor is claimed only when measured rho clears it.
    if report.session_reduction_ratio + f64::EPSILON < SESSION_FLOOR {
        assert!(!report.meets_session_target);
    } else {
        assert!(report.meets_session_target);
    }
    assert!(
        report.ok,
        "3810 harness contracts failed rho={:.4} honesty={}",
        report.session_reduction_ratio, report.honesty
    );
}

#[test]
fn committed_3810_session_report_matches_harness_headlines_if_present() {
    let root = repo_root();
    let path = root.join(SESSION_3810_REL);
    if !path.exists() {
        return;
    }
    let committed: Value =
        serde_json::from_str(&std::fs::read_to_string(&path).expect("read")).expect("json");
    assert_eq!(committed["ticket"], "SYMBODOC-3810");
    assert_eq!(committed["codec_version"], "v2-since");
    assert_eq!(committed["mcp_tools_new"], 0);
    assert_eq!(committed["dual_baseline_ok"], true);
    assert!(committed["short_session"].is_object());
    let hist: Value = serde_json::from_str(
        &std::fs::read_to_string(
            root.join("docs/project-files/17-symbodoc/SYMBODOC-3809-session-report.json"),
        )
        .expect("3809"),
    )
    .expect("3809 json");
    assert!(
        (hist["session_reduction_ratio"].as_f64().unwrap() - HISTORICAL_3809_RHO).abs() < 1e-12
    );
}

#[test]
fn poa_evaluator_is_fail_closed_without_cooking_hat_p() {
    let root = repo_root();
    let live = evaluate_workspace(&root);
    assert_eq!(live.ticket, "SYMBODOC-3810");
    assert!(live.mcp_tools_new == 0 || !live.gate_pass);
    assert!(live.historical_3809_unmodified);
    if live.hat_p < 2 && live.session_rho.is_some() {
        assert!(!live.gate_pass, "must not claim rho floor with hat_p<2");
    }
    let report = ci_gate_report(&root);
    assert_eq!(report["joules_reported"], false);
    assert_eq!(report["cheeger_eval"], "skipped");
    assert_eq!(report["historical_3809_rho"], HISTORICAL_3809_RHO);
    let doc = evidence_document(&root);
    assert_eq!(doc["ticket"], "SYMBODOC-3810");
    assert_eq!(doc["cheeger_eval"], "skipped");
    assert_eq!(doc["joules_reported"], false);
    if !root.join(SESSION_3810_REL).exists() {
        assert_eq!(doc["gate_pass"], false);
        assert_eq!(doc["catalog_close_allowed"], false);
    }
    if std::env::var("SYMBODOC_3810_WRITE_EVIDENCE").as_deref() == Ok("1") {
        let path = write_evidence_document(&root).expect("write poa json");
        eprintln!("wrote {}", path.display());
    }
    let _ = EVIDENCE_REL;
}
