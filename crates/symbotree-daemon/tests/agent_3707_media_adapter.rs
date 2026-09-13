//! AGENT-3707 — Non-AST adapter lattice integration gates.
//!
//! 1. JSON dry_run Admit with applied=0
//! 2. Lockfile mutate refuse = 1.0
//! 3. Path escape refuse
//! 4. Invalid patch / schema miss structured refuse
//! 5. Verify suite ≥ 0.90
//! 6. Knapsack ∑c+c_m ≤ B
//! 7. Mission playbook non_ast_adapt Full
//! 8. Maturity pin unchanged; mcp_tools_new=0

use serde_json::json;
use std::fs;
use std::path::PathBuf;
use symbotree_daemon::mission_compiler::{compile_mission, MissionGoal, MATURITY_SHA256_PIN};
use symbotree_daemon::parse_epoch::note_and_bind_for_apply;
use symbotree_daemon::platform::{execute_ast_surgery, ExecuteAstSurgeryRequest};
use symbotree_decoder::{
    default_verify_fixtures, knapsack_evict_b, media_cost_tokens, run_adapter_verify_suite,
    BudgetItem, JsonPatchOp, MediaPatch, MEDIA_ADAPTER_KIND, MEDIA_ADAPTER_SCHEMA,
    MEDIA_ADAPTER_TICKET,
};
use tempfile::tempdir;

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn media_req(
    path: &str,
    patch: MediaPatch,
    dry_run: bool,
    working_set_cost: Option<usize>,
    budget_tokens: Option<usize>,
) -> ExecuteAstSurgeryRequest {
    ExecuteAstSurgeryRequest {
        bound_path: Some(note_and_bind_for_apply(path)),
        node_id: None,
        hash: None,
        intent_json: None,
        target_name: "n/a".into(),
        replacement_kind: MEDIA_ADAPTER_KIND.into(),
        smt_gate: false,
        compile: false,
        cache: None,
        dry_run,
        apply: !dry_run,
        world_id: None,
        agent_id: None,
        caller_tenant_world: None,
        root: Some(workspace_root().to_string_lossy().into_owned()),
        splice_ir: None,
        media_patch: Some(patch),
        working_set_cost,
        budget_tokens,
        force_verify_fail: false,
        force_verify_timeout: false,
    }
}

#[test]
fn agent_3707_json_dry_run_admit_applied_zero() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("app.json");
    fs::write(&path, r#"{"name":"demo","version":1}"#).unwrap();
    let path_s = path.to_string_lossy().into_owned();
    let patch = {
        let mut p = MediaPatch::json_replace("/version", json!(2));
        p.schema_required = vec!["name".into(), "version".into()];
        p
    };
    let reply =
        execute_ast_surgery(media_req(&path_s, patch, true, Some(0), Some(8_000))).expect("dry");
    assert_eq!(reply["ok"], true, "{reply}");
    assert_eq!(reply["applied"], 0, "{reply}");
    assert_eq!(reply["persisted"], false, "{reply}");
    assert_eq!(reply["dry_run"], true, "{reply}");
    assert_eq!(reply["rail"], MEDIA_ADAPTER_KIND);
    assert_eq!(reply["ticket"], MEDIA_ADAPTER_TICKET);
    assert_eq!(reply["mcp_tools_new"], 0);
    assert_eq!(reply["verified"], true);
    let original = fs::read_to_string(&path).unwrap();
    assert!(original.contains("\"version\":1") || original.contains("\"version\": 1"));
}

#[test]
fn agent_3707_lockfile_mutate_refuse_rate_one() {
    for name in [
        "Cargo.lock",
        "package-lock.json",
        "poetry.lock",
        "yarn.lock",
        "pnpm-lock.yaml",
        "go.sum",
    ] {
        let dir = tempdir().unwrap();
        let path = dir.path().join(name);
        fs::write(&path, "x = 1\n").unwrap();
        let path_s = path.to_string_lossy().into_owned();
        // Lockfile refuse happens even without media_patch (any mutate attempt).
        let reply = execute_ast_surgery(ExecuteAstSurgeryRequest {
            bound_path: Some(note_and_bind_for_apply(&path_s)),
            node_id: None,
            hash: None,
            intent_json: None,
            target_name: "RawSQLExecution".into(),
            replacement_kind: "parameterized_query".into(),
            smt_gate: false,
            compile: false,
            cache: None,
            dry_run: true,
            apply: false,
            world_id: None,
            agent_id: None,
            caller_tenant_world: None,
            root: None,
            splice_ir: None,
            media_patch: None,
            working_set_cost: None,
            budget_tokens: None,
            force_verify_fail: false,
            force_verify_timeout: false,
        })
        .expect("lockfile");
        assert_eq!(reply["ok"], false, "{name}: {reply}");
        assert_eq!(
            reply["refuse_code"], "lockfile_mutate_refuse",
            "{name}: {reply}"
        );
        assert_eq!(reply["applied"], 0, "{name}: {reply}");
        assert_eq!(reply["persisted"], false, "{name}: {reply}");
    }
}

#[test]
fn agent_3707_path_escape_and_invalid_patch_structured() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("ok.json");
    fs::write(&path, r#"{"name":"a","version":1}"#).unwrap();

    let escape = execute_ast_surgery(media_req(
        "../outside.json",
        MediaPatch::json_replace("/version", json!(2)),
        true,
        Some(0),
        Some(8_000),
    ))
    .expect("escape");
    assert_eq!(escape["ok"], false, "{escape}");
    assert_eq!(escape["refuse_code"], "path_escape", "{escape}");
    assert_eq!(escape["applied"], 0);

    let bad = execute_ast_surgery(media_req(
        &path.to_string_lossy(),
        MediaPatch::json_replace("/missing", json!(1)),
        true,
        Some(0),
        Some(8_000),
    ))
    .expect("bad");
    assert_eq!(bad["ok"], false, "{bad}");
    assert_eq!(bad["refuse_code"], "invalid_json_patch", "{bad}");
    assert_eq!(bad["applied"], 0);

    let miss = MediaPatch {
        schema: MEDIA_ADAPTER_SCHEMA.into(),
        media: "json".into(),
        ops: vec![JsonPatchOp {
            op: "remove".into(),
            path: "/name".into(),
            from: None,
            value: None,
        }],
        heading: None,
        section_body: None,
        schema_required: vec!["name".into()],
        whole_file: None,
        dump: None,
        freeform: None,
    };
    let schema = execute_ast_surgery(media_req(
        &path.to_string_lossy(),
        miss,
        true,
        Some(0),
        Some(8_000),
    ))
    .expect("schema");
    assert_eq!(schema["refuse_code"], "schema_miss", "{schema}");
    assert_eq!(schema["applied"], 0);
}

#[test]
fn agent_3707_verify_suite_and_knapsack() {
    let fixtures = default_verify_fixtures();
    let report = run_adapter_verify_suite(&fixtures);
    assert!(
        report.gate_pass,
        "verify={} lockfile={}",
        report.verify_rate, report.lockfile_refuse_rate
    );
    assert!(report.verify_rate >= 0.90);
    assert_eq!(report.lockfile_refuse_rate, 1.0);

    let mut items = vec![
        BudgetItem {
            id: "ast".into(),
            cost: 50,
            value: 10.0,
        },
        BudgetItem {
            id: "media".into(),
            cost: media_cost_tokens(800),
            value: 1.0,
        },
        BudgetItem {
            id: "hub".into(),
            cost: 40,
            value: 9.0,
        },
    ];
    let budget = 100;
    knapsack_evict_b(&mut items, budget);
    let sum: usize = items.iter().map(|i| i.cost).sum();
    assert!(sum <= budget, "sum={sum} B={budget}");
}

#[test]
fn agent_3707_mission_playbook_and_maturity_pin() {
    let reply = compile_mission(&MissionGoal {
        goal: "rfc6902 json patch".into(),
        path: Some("samples/intent/media_adapter_fixture.json".into()),
        ..Default::default()
    });
    assert!(reply.ok, "{:?}", reply.refuse_code);
    assert_eq!(reply.playbook_id, Some("non_ast_adapt"));
    assert_eq!(reply.playbook_maturity, "full");
    assert_eq!(reply.mcp_tools_new, 0);
    assert_eq!(reply.maturity_sha256_pin, MATURITY_SHA256_PIN);
    assert!(!reply.land_emitted);
}
