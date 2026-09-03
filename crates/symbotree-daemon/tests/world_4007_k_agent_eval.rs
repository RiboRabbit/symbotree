//! WORLD-4007 — K-agent PEG vs chat vs solo eval harness (LOAD=0).
//!
//! Gates: PEG/chat/solo W6 closed form; p→1 miss reported; live swarm honesty;
//! additive parse; 4002–4006 / 3606 / 3702 non-regress; mcp_tools_new=0.

#![cfg(test)]

use serde_json::json;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use tempfile::tempdir;

use symbotree_daemon::agent_leases::{MODE_WRITE, SCOPE_FILE};
use symbotree_daemon::engram_ledger::{
    append_engram, count_summary_tokens, locus_engram_count, summarize_surgery,
    EngramAppendRequest, SUMMARY_TOKEN_CAP,
};
use symbotree_daemon::engram_meaning::{
    check_engram_meaning, evidence_content_hash, MeaningCheckRequest,
};
use symbotree_daemon::engram_replay::{fixture_atlas, ENGRAM_E};
use symbotree_daemon::k_agent_eval::{
    attach_eval, attach_eval_quiet, evaluate, live_swarm_honest, load0_suite, EvalArm, EvalKind,
    EvalRequest, LiveSwarmTiming, EVAL_TICKET, SOLO_JOB_A_GAMMA, SOLO_JOB_A_J, SOLO_JOB_A_J_NAIVE,
    T_CHAT_K8, T_PEG_K8_P025, T_PEG_K8_P1, W6_BOUND_PIN,
};
use symbotree_daemon::mcp::mcp_tools;
use symbotree_daemon::mission_compiler::{compile_mission, mcp_mission_refuse, MissionGoal};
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
use symbotree_daemon::world_commit::{git_tip_sha, WorldCommit, WORLD_COMMIT_SCHEMA};

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("workspace root")
}

fn init_git_repo(dir: &Path) -> String {
    let _ = Command::new("git").args(["init"]).current_dir(dir).output();
    let _ = Command::new("git")
        .args(["config", "user.email", "world4007@test"])
        .current_dir(dir)
        .output();
    let _ = Command::new("git")
        .args(["config", "user.name", "world4007"])
        .current_dir(dir)
        .output();
    fs::write(dir.join("README"), b"world-4007").unwrap();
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

/// A1: PEG arm K=4 (3606 fixture) and K=8 (estimator) p=0.25 match 4004 closed form.
#[test]
fn a1_peg_k4_k8_w6_closed_form() {
    let k4 = evaluate(&EvalRequest {
        arm: EvalArm::Peg,
        k: 4,
        p: PEG_SURPRISE_P,
        eval_kind: EvalKind::Fixture,
        compile_tapes: true,
        world_id: Some("world-4007-eval".into()),
        ..Default::default()
    });
    assert_eq!(k4.arm, "peg");
    assert_eq!(k4.k, 4);
    assert!(!k4.chat_used);
    assert!(!k4.live_k_agent_cursor_swarm);
    assert_eq!(k4.eval_kind, "fixture");
    assert_eq!(k4.mcp_tools_new, 0);
    assert_eq!(k4.comm_tokens, 320.0);
    assert!(k4.w6_pass, "K=4 PEG should meet W6");
    assert_eq!(k4.supported_k_3606, &[2, 4]);
    assert_eq!(k4.plan_ok, Some(true));
    assert!(k4.tapes_compiled >= 2);

    let k8 = evaluate(&EvalRequest {
        arm: EvalArm::Peg,
        k: 8,
        p: PEG_SURPRISE_P,
        eval_kind: EvalKind::Estimator,
        ..Default::default()
    });
    assert!(
        (k8.wall_clock - T_PEG_K8_P025).abs() < 0.05,
        "t={}",
        k8.wall_clock
    );
    assert!((k8.w6_bound - W6_BOUND_PIN).abs() < 0.02);
    assert!(k8.w6_pass);
    assert!(!k8.live_k_agent_cursor_swarm);
    assert_eq!(k8.eval_kind, "estimator");
    assert!(k8.compiler_k8_not_3606_w6);
    assert_eq!(c_peg_expected(8, 0.25, 4, 80), 640.0);
}

/// A2: Chat arm K=8 fails W6; product path still chat_used=false.
#[test]
fn a2_chat_k8_fails_w6_protocol_refused() {
    let r = evaluate(&EvalRequest {
        arm: EvalArm::Chat,
        k: 8,
        eval_kind: EvalKind::Estimator,
        ..Default::default()
    });
    assert_eq!(r.arm, "chat");
    assert!(
        (r.wall_clock - T_CHAT_K8).abs() < 0.05,
        "t={}",
        r.wall_clock
    );
    assert!(!r.w6_pass);
    assert!(!r.chat_used);
    assert_eq!(r.protocol_refused, Some("chat_protocol_forbidden"));
    assert!(!r.switches_to_chat);
    let chat = refuse_chat_protocol();
    assert!(!chat.chat_used);
    assert_eq!(c_chat(8, 400), 22400);
}

/// A3: Solo Job A Γ=8.64; locate_edit Ĵ=220 land_emitted=false; beats p=1 PEG K=8.
#[test]
fn a3_solo_job_a_beats_p1_swarm() {
    let r = evaluate(&EvalRequest {
        arm: EvalArm::SoloJobA,
        k: 1,
        eval_kind: EvalKind::Fixture,
        compile_tapes: true,
        ..Default::default()
    });
    assert_eq!(r.solo_job_a_gamma, SOLO_JOB_A_GAMMA);
    assert!((r.wall_clock - 8.64).abs() < 1e-9);
    assert_eq!(r.j_locate_edit, Some(SOLO_JOB_A_J));
    assert!(!r.land_emitted);
    assert!(r.solo_beats_p1_peg_k8);
    let (t_p1, _, pass) = wall_clock_with_comm(8, c_peg_expected(8, 1.0, 4, 80));
    assert!((t_p1 - T_PEG_K8_P1).abs() < 0.05);
    assert!(!pass);
    assert!(SOLO_JOB_A_GAMMA < t_p1);
    let job_a = compile_mission(&MissionGoal {
        goal: "edit allowlist.rs::from_names".into(),
        ..Default::default()
    });
    assert_eq!(job_a.playbook_id, Some("locate_edit_known_symbol"));
    assert_eq!(job_a.j_estimate, Some(220.0));
    assert!(!job_a.land_emitted);
}

/// A4: p→1 PEG K=8 misses W6; harness does not switch to chat.
#[test]
fn a4_p1_peg_k8_miss_no_chat_switch() {
    let r = evaluate(&EvalRequest {
        arm: EvalArm::Peg,
        k: 8,
        p: 1.0,
        eval_kind: EvalKind::Estimator,
        ..Default::default()
    });
    assert!(
        (r.wall_clock - T_PEG_K8_P1).abs() < 0.05,
        "t={}",
        r.wall_clock
    );
    assert!(!r.w6_pass);
    assert!(r.p1_w6_miss);
    assert!(!r.switches_to_chat);
    assert!(!r.chat_used);
    assert_eq!(r.arm, "peg");
}

/// A5: eval_kind honesty — estimator/fixture cannot set live swarm.
#[test]
fn a5_eval_kind_cannot_fake_live_swarm() {
    assert!(!live_swarm_honest(EvalKind::Estimator, None, 8));
    assert!(!live_swarm_honest(EvalKind::Fixture, None, 4));
    let stuffed = LiveSwarmTiming {
        k_agents: 8,
        wall_clock: 13.28,
        world_id: "world-4007-eval".into(),
        session_id: "world-4007-eval".into(),
        host_count: 8,
        single_process_loop: false,
    };
    let est = evaluate(&EvalRequest {
        arm: EvalArm::Peg,
        k: 8,
        p: 0.25,
        eval_kind: EvalKind::Estimator,
        live: Some(stuffed.clone()),
        claimed_live: true,
        ..Default::default()
    });
    assert!(!est.live_k_agent_cursor_swarm);
    assert_eq!(est.eval_kind, "estimator");

    let loop_claim = evaluate(&EvalRequest {
        arm: EvalArm::Peg,
        k: 4,
        eval_kind: EvalKind::LiveSwarm,
        live: Some(LiveSwarmTiming {
            k_agents: 4,
            wall_clock: 12.0,
            world_id: "world-4007-eval".into(),
            session_id: "world-4007-eval".into(),
            host_count: 1,
            single_process_loop: true,
        }),
        claimed_live: true,
        ..Default::default()
    });
    assert!(!loop_claim.live_k_agent_cursor_swarm);
    assert_eq!(loop_claim.eval_kind, "estimator");

    // Honest live would require host_count>=2 and not a loop. This test does
    // not time K Cursor clients, so we do not set live=true here.
}

/// A6: WorldCommit / evolve / compile_mission / team reply without eval_* still parse.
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
    .expect("old WorldCommit without eval_*");
    assert_eq!(old.schema, WORLD_COMMIT_SCHEMA);

    let with_eval: WorldCommit = serde_json::from_value(json!({
        "schema": WORLD_COMMIT_SCHEMA,
        "world_id": "w",
        "git_sha": "abc",
        "H(S)": "def",
        "leases": [],
        "working_set": {},
        "eval_kind": "fixture",
        "w6_pass": true,
        "live_K_agent_cursor_swarm": false,
        "mcp_tools_new": 0,
        "chat_used": false
    }))
    .expect("additive eval_* ignored on WorldCommit");
    assert_eq!(with_eval.schema, WORLD_COMMIT_SCHEMA);

    let mission = compile_mission(&MissionGoal {
        goal: "edit allowlist.rs::from_names".into(),
        ..Default::default()
    })
    .to_json();
    assert_eq!(mission["mcp_tools_new"], 0);
    assert_eq!(mission["live_K_agent_cursor_swarm"], false);
    // Extra keys must not be required: a stripped object still has schema elsewhere.
    let team = compile_fixture_team(2, "world-4007-eval", &[]);
    let dump = team.to_json();
    assert_eq!(dump["chat_used"], false);
    assert_eq!(dump["mcp_tools_new"], 0);

    let mut evolve = json!({"ok": true, "mode": "evolve", "never_reland": true});
    attach_eval_quiet(&mut evolve);
    assert_eq!(evolve["eval_kind"], "fixture");
    assert_eq!(evolve["live_K_agent_cursor_swarm"], false);
    let report = evaluate(&EvalRequest {
        arm: EvalArm::Peg,
        k: 4,
        eval_kind: EvalKind::Fixture,
        ..Default::default()
    });
    attach_eval(&mut evolve, &report);
    assert_eq!(evolve["w6_pass"], true);
    assert_eq!(evolve["never_reland"], true);
}

/// A7: 4004 PEG τ=0 Hamming; predict_all refused; dry_run no append; quiet peg_emitted=0.
#[test]
fn a7_4004_peg_hamming_unchanged() {
    assert_eq!(PEG_TAU, 0);
    assert_eq!(WATCH_CAP, 64);
    assert_eq!(TOUCHED_SITES, 4);
    assert_eq!(PEG_SURPRISE_P, 0.25);
    assert_eq!(c_peg_expected(4, 0.25, 4, 80), 320.0);
    assert_eq!(c_chat(8, 400), 22400);
    let pred = predict_all(&workspace_root(), "world-4007-eval");
    assert_eq!(pred.refuse_code.as_deref(), Some("predict_all_refused"));

    let dir = tempdir().unwrap();
    let git_sha = init_git_repo(dir.path());
    let world = "w4007-a7";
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
    // Quiet: first observation sets prior, peg_emitted=0.
    req.dry_run = false;
    reset_predictors_for_test(world);
    let quiet = run_peg(&req);
    assert_eq!(quiet.honesty.peg_emitted, 0);
    assert_eq!(quiet.honesty.peg_tau, 0);
    assert!(!quiet.honesty.chat_used);
}

/// A8: 4002 dry_run does not append; ||ε||≤80.
#[test]
fn a8_4002_dry_run_and_cap() {
    let dir = tempdir().unwrap();
    let git_sha = init_git_repo(dir.path());
    let path = "crates/foo.rs";
    let h_node = "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc";
    let mut req = admitted_req(dir.path(), "w4007-a8", "a", h_node, &git_sha, path);
    req.dry_run = true;
    let err = append_engram(&req).unwrap_err();
    assert!(!err.appended);
    assert_eq!(err.refuse_code.as_deref(), Some("engram_dry_run"));
    let (s, n, _) = summarize_surgery("peg_residue", "PredictionError", path);
    assert!(n <= SUMMARY_TOKEN_CAP);
    assert!(count_summary_tokens(&s) <= 80);
}

/// A9: 4003 never_reland still stamped on evolve.
#[test]
fn a9_4003_never_reland() {
    let cache_dir = tempdir().unwrap();
    let cache = cache_dir.path().join("world-4007-a9.db");
    let world_id = format!("test-4007-a9-{}", std::process::id());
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
    assert_eq!(ev["guidance"]["never_reland"], true);
    assert_eq!(ev["mcp_tools_new"], 0);
    assert_eq!(ev["live_K_agent_cursor_swarm"], false);
    cleanup_world_dir(&world_id);
}

/// A10: 4005 K=2 team compile; Job A Ĵ=220 land_emitted=false; chat_used=false.
#[test]
fn a10_4005_team_job_a_non_steal() {
    let reply = compile_fixture_team(2, "world-4007-eval", &[]);
    assert!(reply.ok, "{:?}", reply.refuse_code);
    assert_eq!(reply.team_k, 2);
    assert!(!reply.chat_used);
    assert_eq!(reply.mcp_tools_new, 0);
    let dump = reply.to_json();
    assert_eq!(dump["live_K_agent_cursor_swarm"], false);
    let job_a = reply
        .playbooks
        .iter()
        .find(|p| p.playbook.playbook_id == Some("locate_edit_known_symbol"))
        .expect("job a");
    assert_eq!(job_a.playbook.j_estimate, Some(220.0));
    assert!(!job_a.playbook.land_emitted);
}

/// A11: 4006 gold ε admits; hallucinated refuse; Hess not required for PEG emit.
#[test]
fn a11_4006_meaning_and_hess_not_required_for_peg() {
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

    // PEG emit does not depend on hess_ok: quiet fixture still peg_emitted=0.
    let dir = tempdir().unwrap();
    let git_sha = init_git_repo(dir.path());
    let world = "w4007-a11";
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
}

/// A12: 3606 overlap refuse; SUPPORTED_K=[2,4]; 3702 mission MCP unregistered.
#[test]
fn a12_3606_overlap_supported_k_and_3702_unregistered() {
    let plan = plan_overlapping_assignment("symbotree-daemon", "world-4007-ov");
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
    assert_eq!(names.iter().filter(|n| **n == "pack_context").count(), 1);
    let pack = tools.iter().find(|t| t.name == "pack_context").unwrap();
    let modes = pack.input_schema["properties"]["mode"]["enum"]
        .as_array()
        .expect("mode enum");
    let mode_strs: Vec<&str> = modes.iter().filter_map(|v| v.as_str()).collect();
    for forbidden in [
        "eval",
        "swarm",
        "bench",
        "wall_clock",
        "hess",
        "nli",
        "meaning",
        "engram",
        "mission",
        "chat",
        "gossip",
    ] {
        assert!(
            !mode_strs.contains(&forbidden),
            "invented pack_context mode={forbidden}"
        );
    }
    let refuse = mcp_mission_refuse(&workspace_root());
    assert_eq!(refuse["mcp_tools_new"], 0);
}

/// A13: p→1 honesty on team Fluency; suite labels live_K false.
#[test]
fn a13_suite_and_p1_team_honesty() {
    let h = p1_noisy_swarm_honesty();
    assert_eq!(h["chat_used"], false);
    assert_eq!(h["live_K_agent_cursor_swarm"], false);
    assert_eq!(h["p1_w6_miss"], true);
    let suite = load0_suite();
    assert!(suite.iter().all(|r| !r.live_k_agent_cursor_swarm));
    assert!(suite.iter().all(|r| !r.chat_used));
    assert!(suite.iter().all(|r| r.mcp_tools_new == 0));
    let _ = ENGRAM_E;
    let _ = PegHonesty::default();
}

#[test]
fn ticket_constant() {
    assert_eq!(EVAL_TICKET, "WORLD-4007");
    assert!((SOLO_JOB_A_GAMMA - SOLO_JOB_A_J_NAIVE / SOLO_JOB_A_J).abs() < 0.01);
}
