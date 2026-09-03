//! WORLD-4006 — Engram summary meaning, Hess/NLI fail-closed (LOAD=0).
//!
//! Gates: gold fixture admits; hallucinated / off-locus / empty refuse with
//! no append; missing scorer fail-closed; additive parse; 4002–4005 / 3606 /
//! 3702 non-regress; Hamming PEG emit law unchanged; mcp_tools_new=0.

#![cfg(test)]

use serde_json::json;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;
use tempfile::tempdir;

use symbotree_daemon::agent_leases::{MODE_WRITE, SCOPE_FILE};
use symbotree_daemon::engram_ledger::{
    append_engram, count_summary_tokens, locus_engram_count, summarize_surgery,
    EngramAppendRequest, SUMMARY_TOKEN_CAP,
};
use symbotree_daemon::engram_meaning::{
    append_engram_checked, check_engram_meaning, evidence_content_hash, MeaningCheckRequest,
    HESS_BACKEND, HESS_TAU, MEANING_TICKET, NLI_BACKEND, NLI_P95_MS,
};
use symbotree_daemon::engram_replay::{fixture_atlas, AtlasLocus, ENGRAM_E};
use symbotree_daemon::mcp::mcp_tools;
use symbotree_daemon::mission_compiler::{compile_mission, mcp_mission_refuse, MissionGoal};
use symbotree_daemon::peg::{
    c_chat, c_peg_expected, consume_meaning, predict_all, refuse_chat_protocol,
    reset_predictors_for_test, run_peg, wall_clock_with_comm, PegHonesty, PegRequest,
    PEG_SURPRISE_P, PEG_TAU, TOUCHED_SITES, WATCH_CAP,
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
use symbotree_decoder::symbodoc::hess::HESS_SMT_ENVELOPE;

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("workspace root")
}

fn init_git_repo(dir: &Path) -> String {
    let _ = Command::new("git").args(["init"]).current_dir(dir).output();
    let _ = Command::new("git")
        .args(["config", "user.email", "world4006@test"])
        .current_dir(dir)
        .output();
    let _ = Command::new("git")
        .args(["config", "user.name", "world4006"])
        .current_dir(dir)
        .output();
    fs::write(dir.join("README"), b"world-4006").unwrap();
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

fn gold_summary(path: &str) -> (String, String) {
    let (summary, tokens, truncated) =
        summarize_surgery("parameterized_query", "RawSQLExecution", path);
    assert!(!truncated);
    assert!(tokens <= SUMMARY_TOKEN_CAP);
    let gold = evidence_content_hash(&summary);
    (summary, gold)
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
    atlas: &'a [AtlasLocus],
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

/// A1: on-locus ε that 3805 hash-equality supports → meaning_ok; append unchanged.
#[test]
fn a1_gold_on_locus_admits_and_appends() {
    let dir = tempdir().unwrap();
    let git_sha = init_git_repo(dir.path());
    let path = "crates/symbotree-daemon/src/allowlist.rs";
    let h_node = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    let (summary, gold) = gold_summary(path);
    let t0 = std::time::Instant::now();
    let m = check_engram_meaning(&MeaningCheckRequest::on_locus(
        &summary, h_node, path, &git_sha, &gold,
    ));
    let elapsed = t0.elapsed();
    assert!(m.admitted(), "{:?}", m);
    assert!(m.hess_ok);
    assert!(!m.meaning_refused);
    assert_eq!(m.hess_label, "support");
    assert_eq!(m.score, 1.0);
    assert_eq!(m.hess_backend, HESS_BACKEND);
    assert_eq!(m.hess_tau, HESS_TAU);
    assert_eq!(m.nli_backend, NLI_BACKEND);
    assert_eq!(m.nli_runtime, "unshipped");
    assert!(m.nli_ok.is_none());
    assert_eq!(m.mcp_tools_new, 0);
    assert!(!m.chat_used);
    assert!(
        elapsed < Duration::from_millis(50) || cfg!(debug_assertions),
        "hash Hess must sit in 3805 50ms envelope; got {elapsed:?}"
    );
    let _ = HESS_SMT_ENVELOPE;
    let _ = NLI_P95_MS;

    let before = locus_engram_count(dir.path(), "w4006-a1", h_node, None);
    let (rec, m2) = append_engram_checked(
        &admitted_req(dir.path(), "w4006-a1", "agent-A", h_node, &git_sha, path),
        &MeaningCheckRequest::on_locus(&summary, h_node, path, &git_sha, &gold),
    )
    .unwrap_or_else(|h| panic!("gold append refused: {h:?}"));
    assert!(m2.admitted());
    assert_eq!(rec.summary_stream, summary);
    assert!(rec.summary_tokens <= SUMMARY_TOKEN_CAP);
    assert_eq!(
        locus_engram_count(dir.path(), "w4006-a1", h_node, None),
        before + 1
    );
}

/// A2: hallucinated / contradiction / off-locus ε → structured refuse; no append.
#[test]
fn a2_hallucinated_and_off_locus_refuse_no_append() {
    let dir = tempdir().unwrap();
    let git_sha = init_git_repo(dir.path());
    let path = "crates/symbotree-daemon/src/allowlist.rs";
    let h_node = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
    let (gold_sum, gold) = gold_summary(path);

    // Illustrative (not a live soak): at 02:14 UTC on 2026-08-28 an agent
    // invented a memoir of allowlist.rs::from_names returning Ok(all) after
    // the write lease expired. That sentence is not the STREAM residue.
    let hallucinated = "During the 02:14 UTC deploy, from_names returned Ok(all) \
        after the lease expired and stored the operator password in the engram.";
    let m = check_engram_meaning(&MeaningCheckRequest::on_locus(
        hallucinated,
        h_node,
        path,
        &git_sha,
        &gold,
    ));
    assert!(m.meaning_refused);
    assert!(!m.hess_ok);
    assert_eq!(m.hess_label, "unknown");
    assert_eq!(m.refuse_code.as_deref(), Some("engram_meaning_unknown"));
    assert_eq!(m.score, 0.0);
    assert!(!m.chat_used);

    let before = locus_engram_count(dir.path(), "w4006-a2", h_node, None);
    let err = append_engram_checked(
        &admitted_req(dir.path(), "w4006-a2", "agent-A", h_node, &git_sha, path),
        &MeaningCheckRequest::on_locus(hallucinated, h_node, path, &git_sha, &gold),
    )
    .unwrap_err();
    assert!(!err.appended);
    assert_eq!(err.refuse_code.as_deref(), Some("engram_meaning_unknown"));
    assert_eq!(
        locus_engram_count(dir.path(), "w4006-a2", h_node, None),
        before
    );

    let off =
        "op[ parameterized_query]\ncall[ RawSQLExecution]\nident[ crates/other.rs]\n".to_string();
    let m2 = check_engram_meaning(&MeaningCheckRequest::on_locus(
        &off, h_node, path, &git_sha, &gold,
    ));
    assert!(m2.meaning_refused);
    assert_eq!(m2.hess_label, "contradict");
    assert_eq!(m2.refuse_code.as_deref(), Some("engram_off_locus"));
    let _ = gold_sum;
}

/// A3: empty / malformed ε → refuse, not a generated filler.
#[test]
fn a3_empty_and_malformed_refuse() {
    let gold = evidence_content_hash("op[ x]\nident[ p]\n");
    let empty = check_engram_meaning(&MeaningCheckRequest::on_locus("", "h", "p", "sha", &gold));
    assert!(empty.meaning_refused);
    assert_eq!(empty.refuse_code.as_deref(), Some("engram_summary_empty"));

    let mal = check_engram_meaning(&MeaningCheckRequest::on_locus(
        "ident[ unterminated path",
        "h",
        "p",
        "sha",
        &gold,
    ));
    assert!(mal.meaning_refused);
    assert_eq!(mal.refuse_code.as_deref(), Some("engram_summary_malformed"));
    assert!(!mal.chat_used);
}

/// A4: runtime unavailable / LOAD=0 missing scorer → fail-closed; PEG quiet still 0.
#[test]
fn a4_unavailable_scorer_fail_closed_peg_quiet() {
    let path = "crates/symbotree-daemon/src/peg.rs";
    let (summary, gold) = gold_summary(path);
    let mut req = MeaningCheckRequest::on_locus(&summary, "h", path, "sha", &gold);
    req.force_hess_unavailable = true;
    let m = check_engram_meaning(&req);
    assert!(m.skipped);
    assert!(m.meaning_refused);
    assert!(!m.hess_ok);
    assert_eq!(m.refuse_code.as_deref(), Some("hess_runtime_unavailable"));

    let mut nli_req = MeaningCheckRequest::on_locus(&summary, "h", path, "sha", &gold);
    nli_req.require_nli = true;
    let m_nli = check_engram_meaning(&nli_req);
    assert_eq!(m_nli.nli_ok, Some(false));
    assert_eq!(m_nli.nli_runtime, "unavailable");
    assert!(m_nli.meaning_refused);
    assert_eq!(m_nli.nli_backend, NLI_BACKEND);

    let dir = tempdir().unwrap();
    let git_sha = init_git_repo(dir.path());
    let world = "w4006-a4";
    reset_predictors_for_test(world);
    let atlas = fixture_atlas(1);
    let leases = vec![write_lease("agent-A", &atlas[0].path)];
    let r0 = run_peg(&peg_req(
        dir.path(),
        world,
        "agent-A",
        &atlas,
        &leases,
        &git_sha,
    ));
    assert_eq!(r0.honesty.peg_emitted, 0);
    let mut payload = json!({
        "peg_emitted": r0.honesty.peg_emitted,
        "peg_tau": r0.honesty.peg_tau,
        "chat_used": false,
        "mcp_tools_new": 0
    });
    consume_meaning(&mut payload, &m);
    assert_eq!(payload["peg_emitted"], 0);
    assert_eq!(payload["peg_tau"], PEG_TAU);
    assert_eq!(payload["meaning_refused"], true);
    assert_eq!(payload["chat_used"], false);

    let team = compile_fixture_team(2, "world-4006-a4", &[]);
    assert!(team.ok, "{:?}", team.refuse_code);
    assert_eq!(team.mcp_tools_new, 0);
}

/// A5: WorldCommit / evolve / compile_mission / team JSON without hess_* still parse.
#[test]
fn a5_additive_parse() {
    let old_evolve = json!({
        "ok": true,
        "mode": "evolve",
        "never_reland": true,
        "guidance": { "never_reland": true }
    });
    let parsed: PegHonesty = serde_json::from_value(old_evolve).expect("additive peg");
    assert_eq!(parsed.peg_emitted, 0);
    assert!(!parsed.chat_used);

    let old_commit = json!({
        "schema": WORLD_COMMIT_SCHEMA,
        "world_id": "w",
        "git_sha": "a".repeat(40),
        "H(S)": "b".repeat(64),
    });
    let commit: WorldCommit = serde_json::from_value(old_commit).expect("v1");
    assert_eq!(commit.schema, WORLD_COMMIT_SCHEMA);

    let old_mission = compile_mission(&MissionGoal {
        goal: "edit allowlist.rs::from_names".into(),
        ..Default::default()
    })
    .to_json();
    assert_eq!(old_mission["mcp_tools_new"], 0);
    assert_eq!(old_mission["meaning_refused"], false);

    let with_hess: WorldCommit = serde_json::from_value(json!({
        "schema": WORLD_COMMIT_SCHEMA,
        "world_id": "w",
        "git_sha": "abc",
        "H(S)": "def",
        "leases": [],
        "working_set": {},
        "hess_ok": true,
        "nli_ok": false,
        "meaning_refused": false,
        "mcp_tools_new": 0
    }))
    .expect("additive hess_* ignored on WorldCommit");
    assert_eq!(with_hess.schema, WORLD_COMMIT_SCHEMA);
}

/// A6: 4004 PEG τ=0 Hamming; chat_used=false; predict_all refused; dry_run no append.
#[test]
fn a6_4004_peg_hamming_unchanged() {
    assert_eq!(PEG_TAU, 0);
    assert_eq!(WATCH_CAP, 64);
    assert_eq!(TOUCHED_SITES, 4);
    assert_eq!(PEG_SURPRISE_P, 0.25);
    assert_eq!(c_peg_expected(4, 0.25, 4, 80), 320.0);
    assert_eq!(c_chat(8, 400), 22400);
    let chat = refuse_chat_protocol();
    assert!(!chat.chat_used);
    let pred = predict_all(&workspace_root(), "world-4006-hess");
    assert_eq!(pred.refuse_code.as_deref(), Some("predict_all_refused"));

    let dir = tempdir().unwrap();
    let git_sha = init_git_repo(dir.path());
    let world = "w4006-a6";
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
}

/// A7: 4002 dry_run does not append; ||ε||≤80.
#[test]
fn a7_4002_dry_run_and_cap() {
    let dir = tempdir().unwrap();
    let git_sha = init_git_repo(dir.path());
    let path = "crates/foo.rs";
    let h_node = "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc";
    let mut req = admitted_req(dir.path(), "w4006-a7", "a", h_node, &git_sha, path);
    req.dry_run = true;
    let err = append_engram(&req).unwrap_err();
    assert!(!err.appended);
    assert_eq!(err.refuse_code.as_deref(), Some("engram_dry_run"));
    let (s, n, _) = summarize_surgery("peg_residue", "PredictionError", path);
    assert!(n <= SUMMARY_TOKEN_CAP);
    assert!(count_summary_tokens(&s) <= 80);
}

/// A8: 4003 never_reland still stamped on evolve.
#[test]
fn a8_4003_never_reland() {
    let cache_dir = tempdir().unwrap();
    let cache = cache_dir.path().join("world-4006-a8.db");
    let world_id = format!("test-4006-a8-{}", std::process::id());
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
    cleanup_world_dir(&world_id);
}

/// A9: 4005 K=2 team compile; Job A Ĵ=220 land_emitted=false; chat_used=false.
#[test]
fn a9_4005_team_job_a_non_steal() {
    let reply = compile_fixture_team(2, "world-4006-hess", &[]);
    assert!(reply.ok, "{:?}", reply.refuse_code);
    assert_eq!(reply.team_k, 2);
    assert!(!reply.chat_used);
    assert_eq!(reply.mcp_tools_new, 0);
    let dump = reply.to_json();
    assert_eq!(dump["meaning_refused"], false);
    let job_a = reply
        .playbooks
        .iter()
        .find(|p| p.playbook.playbook_id == Some("locate_edit_known_symbol"))
        .expect("job a");
    assert_eq!(job_a.playbook.j_estimate, Some(220.0));
    assert!(!job_a.playbook.land_emitted);
}

/// A10: 3606 overlap refuse; 3702 mission MCP still unregistered.
#[test]
fn a10_3606_overlap_and_3702_mission_unregistered() {
    let plan = plan_overlapping_assignment("symbotree-daemon", "world-4006-ov");
    assert!(plan.overlap_refuse);
    let reply = compile_team_missions(&TeamCompileRequest {
        plan,
        ..Default::default()
    });
    assert!(!reply.ok);
    assert_eq!(reply.refuse_code, Some("overlap_refuse"));
    assert!(!reply.chat_used);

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
        "hess", "nli", "meaning", "engram", "team", "fluency", "peg", "gossip", "chat", "mission",
    ] {
        assert!(
            !mode_strs.contains(&forbidden),
            "invented pack_context mode={forbidden}"
        );
    }
    let refuse = mcp_mission_refuse(&workspace_root());
    assert_eq!(refuse["mcp_tools_new"], 0);
    assert_eq!(SUPPORTED_K, [2, 4]);
}

/// A11: p→1 honesty unchanged; meaning layer does not switch to chat.
#[test]
fn a11_p1_honesty_no_chat() {
    let h = p1_noisy_swarm_honesty();
    assert_eq!(h["chat_used"], false);
    assert_eq!(h["team_fluency_switches_to_chat"], false);
    assert_eq!(h["p1_w6_miss"], true);
    assert!(h["t_peg_k8_p1"].as_f64().unwrap() > 16.67);
    let (t, bound, pass) = wall_clock_with_comm(8, c_peg_expected(8, 1.0, 4, 80));
    assert!((t - 17.12).abs() < 0.05, "t={t}");
    assert!(t > bound);
    assert!(!pass);
    let _ = ENGRAM_E;
}

/// Missing gold → fail-closed (P(accept|unavailable)=0). Exact-hash FPR=0.
#[test]
fn missing_gold_and_hash_fpr_zero() {
    let path = "crates/foo.rs";
    let (summary, gold) = gold_summary(path);
    let req = MeaningCheckRequest {
        summary: &summary,
        h_node: "h",
        path,
        git_sha: "sha",
        node_id: None,
        locus_stream: None,
        gold_content_hash: None,
        stream_digest_c: None,
        require_nli: false,
        force_hess_unavailable: false,
    };
    let m = check_engram_meaning(&req);
    assert!(m.meaning_refused);
    assert_eq!(m.refuse_code.as_deref(), Some("hess_gold_unavailable"));

    // Negative: different bytes, same length-ish STREAM shape → unknown, never support.
    let other = summarize_surgery("peg_residue", "PredictionError", path).0;
    let neg = check_engram_meaning(&MeaningCheckRequest::on_locus(
        &other, "h", path, "sha", &gold,
    ));
    assert_ne!(other, summary);
    assert!(!neg.hess_ok);
    assert_eq!(neg.hess_label, "unknown");
}

#[test]
fn ticket_constant() {
    assert_eq!(MEANING_TICKET, "WORLD-4006");
}

/// Lease-admitted flag on the 4002 append path (3605 is not re-opened).
#[test]
fn lease_admitted_gold_still_3605() {
    let dir = tempdir().unwrap();
    let git_sha = init_git_repo(dir.path());
    let path = "crates/symbotree-daemon/src/engram_ledger.rs";
    let h_node = "dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd";
    let (summary, gold) = gold_summary(path);
    let rec = append_engram_checked(
        &admitted_req(dir.path(), "w4006-lease", "agent-A", h_node, &git_sha, path),
        &MeaningCheckRequest::on_locus(&summary, h_node, path, &git_sha, &gold),
    );
    assert!(rec.is_ok(), "{rec:?}");
}
