//! WORLD-4008 — BREF fleet KPI gate (B1–B8), LOAD=0.
//!
//! Fixture-only cannot set gate_pass (3405). Optional B5 live / B7 neural
//! quarantined. 3608 W-vector not aliased. 4002–4007 / 3606 / 3702 non-regress.

#![cfg(test)]

use serde_json::json;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use tempfile::tempdir;

use symbotree_daemon::agent_leases::{MODE_WRITE, SCOPE_FILE};
use symbotree_daemon::bref_fleet_gate::{
    attach_bref_gate, attach_bref_gate_quiet, ci_gate_report, evaluate_bref_gate, load0_gate,
    BrefGateInput, BI_COUNT, BREF_GATE_TICKET, DUMP_CALLS_AT_B, SCHEMA,
};
use symbotree_daemon::engram_ledger::{
    append_engram, count_summary_tokens, locus_engram_count, summarize_surgery,
    EngramAppendRequest, SUMMARY_TOKEN_CAP,
};
use symbotree_daemon::engram_meaning::{
    check_engram_meaning, evidence_content_hash, MeaningCheckRequest, NLI_BACKEND,
};
use symbotree_daemon::engram_replay::{fixture_atlas, ENGRAM_E, HUB_HOT_BUDGET, LAMBDA_HOT_BUDGET};
use symbotree_daemon::fleet_kpi_gate::{evaluate_fleet_gate, FleetGateInput, FLEET_KPI_TICKET};
use symbotree_daemon::k_agent_eval::{
    evaluate, live_swarm_honest, load0_suite, EvalArm, EvalKind, EvalRequest, LiveSwarmTiming,
    SOLO_JOB_A_GAMMA, T_CHAT_K8, T_PEG_K8_P025, T_PEG_K8_P1,
};
use symbotree_daemon::mcp::mcp_tools;
use symbotree_daemon::mission_compiler::{compile_mission, mcp_mission_refuse, MissionGoal};
use symbotree_daemon::online_plasticity::DurableHonesty;
use symbotree_daemon::peg::{
    c_chat, c_peg_expected, predict_all, refuse_chat_protocol, reset_predictors_for_test, run_peg,
    wall_clock_with_comm, PegHonesty, PegRequest, PEG_SURPRISE_P, PEG_TAU, TOUCHED_SITES,
    WATCH_CAP,
};
use symbotree_daemon::platform::{
    pack_context, PackContextRequest, DEFAULT_RESPONSE_BUDGET_TOKENS,
};
use symbotree_daemon::task_orchestrator::{plan_overlapping_assignment, SUPPORTED_K};
use symbotree_daemon::team_fluency::{
    compile_fixture_team, compile_team_missions, p1_noisy_swarm_honesty, TeamCompileRequest,
};
use symbotree_daemon::world::forget_world_for_test;
use symbotree_daemon::world_commit::{
    git_tip_sha, WorldCommit, MATURITY_SHA256_PIN, WORLD_COMMIT_SCHEMA,
};

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("workspace root")
}

fn init_git_repo(dir: &Path) -> String {
    let _ = Command::new("git").args(["init"]).current_dir(dir).output();
    let _ = Command::new("git")
        .args(["config", "user.email", "world4008@test"])
        .current_dir(dir)
        .output();
    let _ = Command::new("git")
        .args(["config", "user.name", "world4008"])
        .current_dir(dir)
        .output();
    fs::write(dir.join("README"), b"world-4008").unwrap();
    let _ = Command::new("git")
        .args(["add", "README"])
        .current_dir(dir)
        .output();
    let _ = Command::new("git")
        .args(["commit", "-m", "init"])
        .current_dir(dir)
        .output();
    git_tip_sha(dir).expect("tip")
}

fn land_request(world_id: &str, cache: &Path) -> PackContextRequest {
    let root = workspace_root();
    PackContextRequest {
        paths: vec![root.to_string_lossy().into_owned()],
        path: None,
        hash: None,
        node_id: None,
        content_hash: None,
        mode: "land".into(),
        threshold: Some(90.0),
        depth: None,
        budget_tokens: Some(DEFAULT_RESPONSE_BUDGET_TOKENS),
        session_id: Some(world_id.to_string()),
        cache: Some(cache.to_string_lossy().into_owned()),
        world_id: Some(world_id.to_string()),
        since: None,
        h_s: None,
        focus: vec![],
        policy: None,
        from: None,
        to: None,
        dest: None,
        k: None,
        context: None,
        quest: None,
    }
}

fn cleanup_world_dir(world_id: &str) {
    forget_world_for_test(world_id);
    reset_predictors_for_test(world_id);
}

fn evolve_request(
    world_id: &str,
    cache: &Path,
    since: &str,
    focus: Vec<String>,
) -> PackContextRequest {
    PackContextRequest {
        paths: vec![],
        path: None,
        hash: None,
        node_id: None,
        content_hash: None,
        mode: "evolve".into(),
        threshold: Some(90.0),
        depth: None,
        budget_tokens: Some(DEFAULT_RESPONSE_BUDGET_TOKENS),
        session_id: Some(world_id.to_string()),
        cache: Some(cache.to_string_lossy().into_owned()),
        world_id: Some(world_id.to_string()),
        since: Some(since.to_string()),
        h_s: Some(since.to_string()),
        focus,
        policy: None,
        from: None,
        to: None,
        dest: None,
        k: None,
        context: None,
        quest: None,
    }
}

fn peg_req<'a>(
    root: &'a Path,
    world_id: &'a str,
    agent_id: &'a str,
    atlas: &'a [symbotree_daemon::engram_replay::AtlasLocus],
    leases: &'a [symbotree_daemon::world_commit::LeaseRecord],
    git_sha: &'a str,
) -> PegRequest<'a> {
    PegRequest {
        root,
        world_id,
        agent_id,
        caller_tenant_world: None,
        atlas,
        leases,
        git_sha,
        h_s: "hs",
        now: 1,
        dry_run: false,
    }
}

fn write_lease(agent: &str, path: &str) -> symbotree_daemon::world_commit::LeaseRecord {
    symbotree_daemon::world_commit::LeaseRecord {
        agent_id: agent.into(),
        scope: SCOPE_FILE.into(),
        target: path.into(),
        mode: MODE_WRITE.into(),
        expires_at: None,
        gen: Some(1),
    }
}

#[allow(clippy::too_many_arguments)]
fn admitted_req<'a>(
    root: &'a Path,
    world_id: &'a str,
    agent_id: &'a str,
    h_node: &'a str,
    git_sha: &'a str,
    path: &'a str,
) -> EngramAppendRequest<'a> {
    EngramAppendRequest {
        root,
        world_id,
        agent_id,
        caller_tenant_world: None,
        h_node,
        node_id: None,
        git_sha,
        h_s: "hs",
        j: 0,
        kind: "parameterized_query",
        target_name: "RawSQLExecution",
        path,
        dry_run: false,
        lease_admitted: true,
        persisted: true,
        applied: 1,
    }
}

/// A1: Fixture-only / LOAD=0 ⇒ gate_pass=false (3405).
#[test]
fn a1_fixture_only_cannot_set_gate_pass() {
    let r = load0_gate();
    assert!(!r.gate_pass);
    assert!(!r.phase_51_complete);
    assert!(r.fixture_only_refuse);
    assert_eq!(r.measurement_kind, "fixture_only");
    assert_eq!(r.ticket, BREF_GATE_TICKET);
    assert_eq!(r.mcp_tools_new, 0);
    assert!(!r.chat_used);
    let report = ci_gate_report();
    assert_eq!(report["product_outcome"]["gate_pass"], false);
    assert_eq!(report["product_outcome"]["phase_51_complete"], false);
}

/// A2: Each required Bi has metric, target, actual, pass, measurement_kind.
#[test]
fn a2_required_bi_rows_complete() {
    let r = load0_gate();
    assert_eq!(r.rows.len(), BI_COUNT);
    for (i, row) in r.rows.iter().enumerate() {
        assert_eq!(row.id, format!("B{}", i + 1));
        assert!(!row.metric.is_empty());
        assert!(!row.target.is_empty());
        assert!(!row.actual.is_empty());
        assert!(!row.measurement_kind.is_empty());
        assert!(row.required);
    }
    assert!(r.b1.pass);
    const { assert!(DUMP_CALLS_AT_B > 1.0) };
    const { assert!(LAMBDA_HOT_BUDGET <= 8000) };
    const { assert!(HUB_HOT_BUDGET > 8000) };
    assert_eq!(r.phase_51_complete, r.gate_pass);
}

/// A3: B5 live row is false unless live_K=true; estimator T=13.28 labeled estimator.
#[test]
fn a3_b5_live_false_estimator_labeled() {
    let r = load0_gate();
    assert!(!r.live_k_agent_cursor_swarm);
    assert_eq!(r.b5.measurement_kind, "estimator");
    assert!(r.b5.optional_quarantine);
    assert!(r.b5.actual.contains("eval_kind=estimator"));
    assert!((r.t_peg_k8_p025 - T_PEG_K8_P025).abs() < 0.05);
    assert!(!live_swarm_honest(EvalKind::Estimator, None, 8));
    let stuffed = LiveSwarmTiming {
        k_agents: 8,
        wall_clock: 13.28,
        world_id: "world-4008-bref-gate".into(),
        session_id: "world-4008-bref-gate".into(),
        host_count: 8,
        single_process_loop: false,
    };
    let est = evaluate(&EvalRequest {
        arm: EvalArm::Peg,
        k: 8,
        p: 0.25,
        eval_kind: EvalKind::Estimator,
        live: Some(stuffed),
        claimed_live: true,
        ..Default::default()
    });
    assert!(!est.live_k_agent_cursor_swarm);
    assert_eq!(est.eval_kind, "estimator");
}

/// A4: B7 optional — exact-hash schema; neural NLI quarantined; Hess not required for PEG.
#[test]
fn a4_b7_optional_neural_quarantine() {
    let r = load0_gate();
    assert!(r.b7.pass);
    assert!(r.b7.optional_quarantine);
    assert_eq!(NLI_BACKEND, "unshipped");
    let path = "crates/foo.rs";
    let (summary, n, truncated) = summarize_surgery("parameterized_query", "RawSQLExecution", path);
    assert!(!truncated);
    assert!(n <= SUMMARY_TOKEN_CAP);
    let gold = evidence_content_hash(&summary);
    let m = check_engram_meaning(&MeaningCheckRequest::on_locus(
        &summary, "h", path, "sha", &gold,
    ));
    assert!(m.admitted(), "{:?}", m);
    let hall = "the operator password was stored in the engram at 02:14 UTC";
    let bad = check_engram_meaning(&MeaningCheckRequest::on_locus(
        hall, "h", path, "sha", &gold,
    ));
    assert!(bad.meaning_refused);
}

/// A5: B4/B5 p→1 miss still visible; chat_used=false; no switch to chat.
#[test]
fn a5_p1_miss_visible_no_chat_switch() {
    let r = load0_gate();
    assert!(r.p1_w6_miss);
    assert!((r.t_peg_k8_p1 - T_PEG_K8_P1).abs() < 0.05);
    assert!((r.t_chat_k8 - T_CHAT_K8).abs() < 0.05);
    assert!(!r.chat_used);
    assert!(r.b4.pass);
    let p1 = evaluate(&EvalRequest {
        arm: EvalArm::Peg,
        k: 8,
        p: 1.0,
        eval_kind: EvalKind::Estimator,
        ..Default::default()
    });
    assert!(!p1.w6_pass);
    assert!(!p1.switches_to_chat);
    assert!(!p1.chat_used);
    let chat = refuse_chat_protocol();
    assert!(!chat.chat_used);
}

/// A6: Additive parse — WorldCommit / evolve / compile_mission / team / eval without gate_pass.
#[test]
fn a6_additive_parse() {
    let old: WorldCommit = serde_json::from_value(json!({
        "schema": WORLD_COMMIT_SCHEMA,
        "world_id": "w",
        "git_sha": "abc",
        "H(S)": "def",
        "leases": [],
        "working_set": {}
    }))
    .expect("old WorldCommit without gate_pass");
    assert_eq!(old.schema, WORLD_COMMIT_SCHEMA);

    let with_gate: WorldCommit = serde_json::from_value(json!({
        "schema": WORLD_COMMIT_SCHEMA,
        "world_id": "w",
        "git_sha": "abc",
        "H(S)": "def",
        "leases": [],
        "working_set": {},
        "gate_pass": false,
        "measurement_kind": "fixture_only",
        "phase_51_complete": false,
        "eval_kind": "fixture",
        "live_K_agent_cursor_swarm": false,
        "mcp_tools_new": 0,
        "chat_used": false
    }))
    .expect("additive gate_* ignored on WorldCommit");
    assert_eq!(with_gate.schema, SCHEMA);

    let mission = compile_mission(&MissionGoal {
        goal: "edit allowlist.rs::from_names".into(),
        ..Default::default()
    })
    .to_json();
    assert_eq!(mission["mcp_tools_new"], 0);

    let team = compile_fixture_team(2, "world-4008-bref-gate", &[]);
    let dump = team.to_json();
    assert_eq!(dump["chat_used"], false);
    assert_eq!(dump["mcp_tools_new"], 0);

    let mut evolve = json!({"ok": true, "mode": "evolve", "never_reland": true});
    attach_bref_gate_quiet(&mut evolve);
    assert_eq!(evolve["gate_pass"], false);
    assert_eq!(evolve["phase_51_complete"], false);
    attach_bref_gate(&mut evolve, &load0_gate());
    assert_eq!(evolve["never_reland"], true);
    assert_eq!(evolve["mcp_tools_new"], 0);
}

/// A7: 4007 regression — PEG vs chat vs solo; live_K false; Γ vs T not mixed.
#[test]
fn a7_4007_regression_units() {
    let k8 = evaluate(&EvalRequest {
        arm: EvalArm::Peg,
        k: 8,
        p: 0.25,
        eval_kind: EvalKind::Estimator,
        ..Default::default()
    });
    assert!((k8.wall_clock - T_PEG_K8_P025).abs() < 0.05);
    assert!(!k8.live_k_agent_cursor_swarm);
    let chat = evaluate(&EvalRequest {
        arm: EvalArm::Chat,
        k: 8,
        eval_kind: EvalKind::Estimator,
        ..Default::default()
    });
    assert!(!chat.w6_pass);
    const { assert!(SOLO_JOB_A_GAMMA < T_PEG_K8_P1) };
    // 8.64/(0.6*8)=1.8 is not the W6 bound.
    assert!((SOLO_JOB_A_GAMMA / (0.6 * 8.0) - 1.8).abs() < 0.01);
    let suite = load0_suite();
    assert!(suite.iter().all(|r| !r.live_k_agent_cursor_swarm));
}

/// A8: 4004 Hamming τ=0; predict_all refused; dry_run no append; quiet peg_emitted=0.
#[test]
fn a8_4004_peg_hamming_unchanged() {
    assert_eq!(PEG_TAU, 0);
    assert_eq!(WATCH_CAP, 64);
    assert_eq!(TOUCHED_SITES, 4);
    assert_eq!(PEG_SURPRISE_P, 0.25);
    assert_eq!(c_peg_expected(4, 0.25, 4, 80), 320.0);
    assert_eq!(c_chat(8, 400), 22400);
    let pred = predict_all(&workspace_root(), "world-4008-bref-gate");
    assert_eq!(pred.refuse_code.as_deref(), Some("predict_all_refused"));

    let dir = tempdir().unwrap();
    let git_sha = init_git_repo(dir.path());
    let world = "w4008-a8";
    reset_predictors_for_test(world);
    let atlas = fixture_atlas(1);
    let leases = vec![write_lease("agent-A", &atlas[0].path)];
    let mut req = peg_req(dir.path(), world, "agent-A", &atlas, &leases, &git_sha);
    req.dry_run = true;
    let r = run_peg(&req);
    assert_eq!(r.honesty.peg_appended, 0);
    assert_eq!(
        locus_engram_count(dir.path(), world, &atlas[0].h_node, None),
        0
    );
    req.dry_run = false;
    reset_predictors_for_test(world);
    let quiet = run_peg(&req);
    assert_eq!(quiet.honesty.peg_emitted, 0);
    assert_eq!(quiet.honesty.peg_tau, 0);
    assert!(!quiet.honesty.chat_used);
}

/// A9: 4002 dry_run no append; ||ε||≤80. 4003 never_reland.
#[test]
fn a9_4002_dry_run_and_4003_never_reland() {
    let dir = tempdir().unwrap();
    let git_sha = init_git_repo(dir.path());
    let path = "crates/foo.rs";
    let h_node = "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc";
    let mut req = admitted_req(dir.path(), "w4008-a9", "a", h_node, &git_sha, path);
    req.dry_run = true;
    let err = append_engram(&req).unwrap_err();
    assert!(!err.appended);
    assert_eq!(err.refuse_code.as_deref(), Some("engram_dry_run"));
    let (s, n, _) = summarize_surgery("peg_residue", "PredictionError", path);
    assert!(n <= SUMMARY_TOKEN_CAP);
    assert!(count_summary_tokens(&s) <= 80);

    let cache_dir = tempdir().unwrap();
    let cache = cache_dir.path().join("world-4008-a9.db");
    let world_id = format!("test-4008-a9-{}", std::process::id());
    cleanup_world_dir(&world_id);
    let land = pack_context(land_request(&world_id, &cache)).expect("land");
    let h1 = land["H(S)"].as_str().unwrap().to_string();
    let atlas = symbotree_daemon::world::peek_horizon_atlas(&world_id);
    let focus = atlas
        .first()
        .map(|l| vec![l.path.clone()])
        .unwrap_or_default();
    let ev = pack_context(evolve_request(&world_id, &cache, &h1, focus)).expect("evolve");
    assert_eq!(ev["never_reland"], true);
    assert_eq!(ev["mcp_tools_new"], 0);
    assert_eq!(ev["gate_pass"], false);
    assert_eq!(ev["phase_51_complete"], false);
    cleanup_world_dir(&world_id);
}

/// A10: 4005 K=2 team compile; Job A Ĵ=220 land_emitted=false; mcp_tools_new=0.
#[test]
fn a10_4005_team_job_a_non_steal() {
    let reply = compile_fixture_team(2, "world-4008-bref-gate", &[]);
    assert!(reply.ok, "{:?}", reply.refuse_code);
    assert_eq!(reply.team_k, 2);
    assert!(!reply.chat_used);
    assert_eq!(reply.mcp_tools_new, 0);
    let job_a = reply
        .playbooks
        .iter()
        .find(|p| p.playbook.playbook_id == Some("locate_edit_known_symbol"))
        .expect("job a");
    assert_eq!(job_a.playbook.j_estimate, Some(220.0));
    assert!(!job_a.playbook.land_emitted);
}

/// A11: 4006 gold admits; hallucinated refuse. Covered in A4; Hess not emit.
#[test]
fn a11_4006_hess_not_required_for_peg() {
    let dir = tempdir().unwrap();
    let git_sha = init_git_repo(dir.path());
    let world = "w4008-a11";
    reset_predictors_for_test(world);
    let atlas = fixture_atlas(1);
    let leases = vec![write_lease("agent-A", &atlas[0].path)];
    let r = run_peg(&peg_req(
        dir.path(),
        world,
        "agent-A",
        &atlas,
        &leases,
        &git_sha,
    ));
    assert_eq!(r.honesty.peg_emitted, 0);
    assert_eq!(r.honesty.peg_tau, 0);
    let mut inp = BrefGateInput::empty_fixture_only();
    inp.hess_required_for_peg = true;
    let g = evaluate_bref_gate(&inp);
    assert!(!g.b7.pass);
}

/// A12: 3606 overlap refuse; SUPPORTED_K=[2,4]; 3702 mission MCP unregistered.
#[test]
fn a12_3606_overlap_supported_k_and_3702_unregistered() {
    let plan = plan_overlapping_assignment("symbotree-daemon", "world-4008-ov");
    assert!(plan.overlap_refuse);
    let reply = compile_team_missions(&TeamCompileRequest {
        plan,
        ..Default::default()
    });
    assert!(!reply.ok);
    assert_eq!(reply.refuse_code, Some("overlap_refuse"));
    assert_eq!(SUPPORTED_K, [2, 4]);

    let tools = mcp_tools();
    let names: Vec<&str> = tools.iter().map(|t| t.name.as_str()).collect();
    assert!(!names.contains(&"mission"));
    assert!(!names.contains(&"bref_fleet_gate"));
    assert_eq!(names.iter().filter(|n| **n == "pack_context").count(), 1);
    let pack = tools.iter().find(|t| t.name == "pack_context").unwrap();
    let modes = pack.input_schema["properties"]["mode"]["enum"]
        .as_array()
        .expect("mode enum");
    let mode_strs: Vec<&str> = modes.iter().filter_map(|v| v.as_str()).collect();
    for forbidden in [
        "eval", "swarm", "bench", "gate", "bref", "fleet", "hess", "nli", "meaning", "engram",
        "mission", "chat", "gossip",
    ] {
        assert!(
            !mode_strs.contains(&forbidden),
            "invented pack_context mode={forbidden}"
        );
    }
    let refuse = mcp_mission_refuse(&workspace_root());
    assert_eq!(refuse["mcp_tools_new"], 0);
}

/// A13: 3608 W1–W8 aggregator still compiles; BREF is a different type/ticket.
#[test]
fn a13_3608_not_aliased() {
    let w = evaluate_fleet_gate(&FleetGateInput::empty_fixture_only());
    let b = load0_gate();
    assert_eq!(w.ticket, FLEET_KPI_TICKET);
    assert_eq!(b.ticket, BREF_GATE_TICKET);
    assert_eq!(w.wi[0].id, "W1");
    assert_eq!(b.b1.id, "B1");
    assert_ne!(w.claim_bound, b.claim_bound);
}

/// A14: promote_ready false; maturity pin unchanged.
#[test]
fn a14_promote_ready_false_maturity_pin() {
    let r = load0_gate();
    assert!(!r.promote_ready);
    assert_eq!(r.maturity_sha256_pin, MATURITY_SHA256_PIN);
    assert_eq!(
        MATURITY_SHA256_PIN,
        "5e29a6ec6683c666280204915ad7a77b70ca7ee23de2606e7d30263a996bc5d2"
    );
    let inactive = DurableHonesty {
        durable_loaded: false,
        durable_written: false,
        durable_path: None,
        durable_content_hash: None,
        promote_ready: false,
        durable_reason: "test",
    };
    assert!(!inactive.promote_ready);
    let mut inp = BrefGateInput::synthetic_live_proven();
    inp.promote_ready = true;
    assert!(!evaluate_bref_gate(&inp).gate_pass);
}

#[test]
fn ticket_and_p1_team_honesty() {
    assert_eq!(BREF_GATE_TICKET, "WORLD-4008");
    let h = p1_noisy_swarm_honesty();
    assert_eq!(h["chat_used"], false);
    assert_eq!(h["p1_w6_miss"], true);
    let _ = ENGRAM_E;
    let _ = PegHonesty::default();
    let (t_p1, _, pass) = wall_clock_with_comm(8, c_peg_expected(8, 1.0, 4, 80));
    assert!((t_p1 - 17.12).abs() < 0.05);
    assert!(!pass);
}

#[test]
fn world_4009_not_invented() {
    let r = load0_gate();
    assert!(!r.world_4009_invented);
}

#[test]
fn live_envelope_conjunction_without_live_k() {
    let r = evaluate_bref_gate(&BrefGateInput::private_plane_live_envelope());
    assert!(r.gate_pass, "reasons={:?}", r.reasons);
    assert!(r.phase_51_complete);
    assert_eq!(r.measurement_kind, "live");
    assert!(!r.live_k_agent_cursor_swarm);
    assert_eq!(r.eval_kind, "estimator");
    assert!(r.b5.optional_quarantine);
    assert!(r.b7.optional_quarantine);
    assert!(r.p1_w6_miss);
    assert!(!r.world_4009_invented);
    assert!(!load0_gate().gate_pass);
    let mut lie = BrefGateInput::private_plane_live_envelope();
    lie.live_k_agent_cursor_swarm = true;
    let lied = evaluate_bref_gate(&lie);
    assert!(!lied.gate_pass);
    assert!(!lied.b5.pass);
}
