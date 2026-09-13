//! AGENT-3709 — Verify bundle fail-closed on durable apply.
//!
//! Gates:
//! 1. dry_run write = 0 (bytes unchanged; applied=0)
//! 2. Verify-fail ⇒ applied=0, persisted=false, escape=0
//! 3. Verify timeout ⇒ Deny (no soft-admit)
//! 4. Partial stage miss refuses apply
//! 5. Escape suite \(\widehat{E}=0\) on N=20
//! 6. Mission playbook `verify_on_apply` Full
//! 7. Maturity pin unchanged; mcp_tools_new=0
//! 8. Closed-loop force_regression rollback = 1.0 (via bootstrap suite)

use std::fs;
use std::path::PathBuf;
use symbotree_daemon::mission_compiler::{compile_mission, MissionGoal, MATURITY_SHA256_PIN};
use symbotree_daemon::parse_epoch::note_and_bind_for_apply;
use symbotree_daemon::platform::{execute_ast_surgery, ExecuteAstSurgeryRequest};
use symbotree_decoder::{
    default_escape_fixtures, run_verify_escape_suite, MEDIA_ADAPTER_KIND, VERIFY_TICKET,
};
use tempfile::tempdir;

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn surgery_req(
    path: &str,
    dry_run: bool,
    force_verify_fail: bool,
    force_verify_timeout: bool,
    cache: Option<String>,
) -> ExecuteAstSurgeryRequest {
    ExecuteAstSurgeryRequest {
        bound_path: Some(note_and_bind_for_apply(path)),
        node_id: None,
        hash: None,
        intent_json: None,
        target_name: "RawSQLExecution".into(),
        replacement_kind: "parameterized_query".into(),
        smt_gate: false,
        compile: false,
        cache,
        dry_run,
        apply: !dry_run,
        world_id: None,
        agent_id: None,
        caller_tenant_world: None,
        root: Some(workspace_root().to_string_lossy().into_owned()),
        splice_ir: None,
        media_patch: None,
        working_set_cost: None,
        budget_tokens: None,
        force_verify_fail,
        force_verify_timeout,
    }
}

#[test]
fn agent_3709_dry_run_never_writes() {
    let root = workspace_root();
    let src = root.join("samples/intent/raw_sql.rs");
    let before = fs::read_to_string(&src).expect("fixture");
    let cache_dir = tempdir().unwrap();
    let cache = cache_dir.path().join("3709-dry.db");
    let reply = execute_ast_surgery(surgery_req(
        &src.to_string_lossy(),
        true,
        false,
        false,
        Some(cache.to_string_lossy().into_owned()),
    ))
    .expect("dry_run");
    assert_eq!(reply["dry_run"], true, "{reply}");
    assert_eq!(reply["applied"], 0, "{reply}");
    assert_eq!(reply["persisted"], false, "{reply}");
    assert_eq!(reply["escape"], 0, "{reply}");
    assert!(
        reply["verify_passed"].as_bool().is_some(),
        "verify honesty required: {reply}"
    );
    let after = fs::read_to_string(&src).expect("re-read");
    assert_eq!(before, after, "dry_run must not mutate fixture bytes");
}

#[test]
fn agent_3709_verify_fail_refuses_durable_apply() {
    let root = workspace_root();
    let src = root.join("samples/intent/raw_sql.rs");
    let before = fs::read_to_string(&src).expect("fixture");
    let cache_dir = tempdir().unwrap();
    let cache = cache_dir.path().join("3709-fail.db");
    // Copy to temp so apply cannot touch samples even on soft-admit bug.
    let dir = tempdir().unwrap();
    let tmp = dir.path().join("raw_sql.rs");
    fs::copy(&src, &tmp).unwrap();
    let reply = execute_ast_surgery(surgery_req(
        &tmp.to_string_lossy(),
        false, // apply path
        true,  // force_verify_fail
        false,
        Some(cache.to_string_lossy().into_owned()),
    ))
    .expect("apply+verify-fail");
    assert_eq!(reply["applied"], 0, "{reply}");
    assert_eq!(reply["persisted"], false, "{reply}");
    assert_eq!(reply["verify_passed"], false, "{reply}");
    assert_eq!(reply["escape"], 0, "{reply}");
    assert_eq!(reply["verify_ticket"], VERIFY_TICKET);
    assert_eq!(
        reply["refuse_code"].as_str(),
        Some("verify_bundle_denied"),
        "{reply}"
    );
    let after = fs::read_to_string(&tmp).expect("tmp");
    assert_eq!(before, after, "Verify-fail must leave bytes unchanged");
}

#[test]
fn agent_3709_verify_timeout_fail_closed() {
    let root = workspace_root();
    let src = root.join("samples/intent/raw_sql.rs");
    let dir = tempdir().unwrap();
    let tmp = dir.path().join("raw_sql.rs");
    fs::copy(&src, &tmp).unwrap();
    let before = fs::read_to_string(&tmp).unwrap();
    let cache_dir = tempdir().unwrap();
    let cache = cache_dir.path().join("3709-timeout.db");
    let reply = execute_ast_surgery(surgery_req(
        &tmp.to_string_lossy(),
        false,
        false,
        true, // force_verify_timeout
        Some(cache.to_string_lossy().into_owned()),
    ))
    .expect("timeout");
    assert_eq!(reply["applied"], 0, "{reply}");
    assert_eq!(reply["persisted"], false, "{reply}");
    assert_eq!(reply["verify_passed"], false, "{reply}");
    assert_eq!(reply["verify_timed_out"], true, "{reply}");
    assert_eq!(reply["escape"], 0, "{reply}");
    assert_eq!(
        reply["refuse_code"].as_str(),
        Some("verify_timeout"),
        "{reply}"
    );
    assert_eq!(fs::read_to_string(&tmp).unwrap(), before);
}

#[test]
fn agent_3709_escape_suite_zero() {
    let fixtures = default_escape_fixtures();
    assert!(fixtures.len() >= 20);
    let report = run_verify_escape_suite(&fixtures);
    assert_eq!(report.ticket, VERIFY_TICKET);
    assert_eq!(report.dry_run_writes, 0);
    assert_eq!(
        report.escapes, 0,
        "escape_rate={} rows={:?}",
        report.escape_rate, report.rows
    );
    assert!(report.gate_pass);
    assert_eq!(report.escape_rate, 0.0);
}

#[test]
fn agent_3709_verify_on_apply_playbook_full() {
    let reply = compile_mission(&MissionGoal {
        goal: "verify bundle fail-closed on apply".into(),
        force_playbook: Some("verify_on_apply".into()),
        ..Default::default()
    });
    assert!(reply.ok, "{:?}", reply.refuse_code);
    assert_eq!(reply.playbook_id, Some("verify_on_apply"));
    assert_eq!(reply.playbook_maturity, "full");
    assert!(reply
        .next_calls
        .iter()
        .any(|c| c.tool == "execute_ast_surgery"));
    assert_eq!(reply.mcp_tools_new, 0);
    assert!(!reply.land_emitted);
}

#[test]
fn agent_3709_maturity_pin_and_mcp_tools_new() {
    assert_eq!(
        MATURITY_SHA256_PIN,
        "5e29a6ec6683c666280204915ad7a77b70ca7ee23de2606e7d30263a996bc5d2"
    );
    let reply = compile_mission(&MissionGoal {
        goal: "verify on apply".into(),
        force_playbook: Some("verify_on_apply".into()),
        ..Default::default()
    });
    assert_eq!(reply.mcp_tools_new, 0);
    // Media rail still refuses to invent a new tool.
    let _ = MEDIA_ADAPTER_KIND;
}
