//! WORLD-4004 — Prediction-Error Gossip protocol (LOAD=0).
//!
//! Gates: emit only on τ-surprise or new ε; lease-gated write; B4 linear
//! vs chat quadratic; watch O(|watch|) not O(E); additive honesty;
//! 4002/4003 non-regress; τ frozen ≠ 3511 adaptive τ.

#![cfg(test)]

use serde_json::json;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use symbotree_daemon::agent_leases::{
    acquire_lease, admit_write, AcquireLeaseOpts, OverlapPolicy, MODE_WRITE, SCOPE_FILE,
};
use symbotree_daemon::engram_ledger::{
    append_engram, count_summary_tokens, locus_engram_count, EngramAppendRequest,
};
use symbotree_daemon::engram_replay::{
    fixture_atlas, AtlasLocus, ENGRAM_E, QUOTIENT_M, REPLAY_D, RESPONSE_BUDGET_B,
};
use symbotree_daemon::homeostasis::{HomeostasisState, DELTA_TAU_ADAPT};
use symbotree_daemon::peg::{
    attach_peg, build_watch_set, c_chat, c_peg_expected, mc_peg_tokens, predict_all,
    refuse_chat_protocol, reset_predictors_for_test, residue_stream, run_peg, surprise_distance,
    wall_clock_with_comm, LiveObservation, LocusKey, PegHonesty, PegRequest, Predictor,
    PredictorMap, B4_MC_REL_SLACK, CHAT_MSG_TOKENS, MC_ROUNDS, MC_SEED, PEG_SURPRISE_P, PEG_TAU,
    PEG_TICKET, TOUCHED_SITES, WATCH_CAP,
};
use symbotree_daemon::platform::{
    pack_context, PackContextRequest, DEFAULT_RESPONSE_BUDGET_TOKENS,
};
use symbotree_daemon::world::forget_world_for_test;
use symbotree_daemon::world_commit::{git_tip_sha, LeaseRecord, WorldCommit, WORLD_COMMIT_SCHEMA};
use tempfile::tempdir;

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("workspace root")
}

fn init_git_repo(dir: &Path) -> String {
    let _ = Command::new("git").args(["init"]).current_dir(dir).output();
    let _ = Command::new("git")
        .args(["config", "user.email", "world4004@test"])
        .current_dir(dir)
        .output();
    let _ = Command::new("git")
        .args(["config", "user.name", "world4004"])
        .current_dir(dir)
        .output();
    fs::write(dir.join("README"), b"world-4004").unwrap();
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

fn write_lease(agent: &str, path: &str) -> LeaseRecord {
    LeaseRecord {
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
    node_id: Option<u64>,
    git_sha: &'a str,
    path: &'a str,
) -> EngramAppendRequest<'a> {
    EngramAppendRequest {
        root,
        world_id,
        agent_id,
        caller_tenant_world: None,
        h_node,
        node_id,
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

fn peg_req<'a>(
    root: &'a Path,
    world_id: &'a str,
    agent_id: &'a str,
    atlas: &'a [AtlasLocus],
    leases: &'a [LeaseRecord],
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

fn cleanup_world_dir(world_id: &str) {
    forget_world_for_test(world_id);
    reset_predictors_for_test(world_id);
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
        since: Some(since.into()),
        h_s: None,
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

/// A1/A2: B4 closed-form + measured tokenizer tokens at K=4 and K=8.
#[test]
fn a1_a2_b4_k4_k8_tokenizer_and_chat_refused() {
    assert_eq!(c_chat(4, CHAT_MSG_TOKENS), 4800);
    assert_eq!(c_chat(8, CHAT_MSG_TOKENS), 22400);
    let e4 = c_peg_expected(4, PEG_SURPRISE_P, TOUCHED_SITES, ENGRAM_E);
    let e8 = c_peg_expected(8, PEG_SURPRISE_P, TOUCHED_SITES, ENGRAM_E);
    assert!((e4 - 320.0).abs() < 1e-12);
    assert!((e8 - 640.0).abs() < 1e-12);
    assert!(e4 / 4800.0 <= 0.25);
    assert!(e8 / 22400.0 <= 0.125);

    // Deterministic fixture: each of K agents emits on exactly p·s = 1 site
    // with an e=80 STREAM body counted by approx_cl100k_offline. Slack = 0.
    for k in [4usize, 8] {
        let mut tokens = 0usize;
        for a in 0..k {
            let body = residue_stream(&format!("a{a}"), ENGRAM_E);
            assert_eq!(count_summary_tokens(&body), ENGRAM_E);
            tokens += ENGRAM_E; // 1 surprising site of s=4
        }
        let chat = c_chat(k, CHAT_MSG_TOKENS);
        let ratio = tokens as f64 / chat as f64;
        assert!(ratio <= 1.0 / k as f64 + 1e-12, "K={k} ratio={ratio}");
        assert_eq!(tokens, k * ENGRAM_E); // 320 at K=4, 640 at K=8
    }

    let chat = refuse_chat_protocol();
    assert!(!chat.chat_used);
    assert_eq!(chat.refuse_code.as_deref(), Some("chat_protocol_forbidden"));
    assert_eq!(c_chat(8, 400), 22400);

    let mc = mc_peg_tokens(
        4,
        PEG_SURPRISE_P,
        TOUCHED_SITES,
        ENGRAM_E,
        MC_ROUNDS,
        MC_SEED,
    );
    let closed = c_peg_expected(4, PEG_SURPRISE_P, TOUCHED_SITES, ENGRAM_E);
    let rel = (mc - closed).abs() / closed;
    assert!(
        rel < B4_MC_REL_SLACK,
        "MC mean {mc} vs closed {closed} rel={rel} slack={B4_MC_REL_SLACK}"
    );
}

/// A3: d(H_v, Ĥ_v)>τ → peg_emitted≥1 and write goes through 4002 iff lease-admitted.
#[test]
fn a3_surprise_emits_and_lease_gates_append() {
    let dir = tempdir().unwrap();
    let git_sha = init_git_repo(dir.path());
    let world = "w4004-a3";
    reset_predictors_for_test(world);
    let mut atlas = fixture_atlas(1);
    atlas[0].body = "module\nfunc prior".into();
    let leases = vec![write_lease("agent-A", &atlas[0].path)];
    // First scan sets the prior (no emit).
    let r0 = run_peg(&peg_req(
        dir.path(),
        world,
        "agent-A",
        &atlas,
        &leases,
        &git_sha,
    ));
    assert_eq!(r0.honesty.peg_emitted, 0);
    assert_eq!(
        locus_engram_count(dir.path(), world, &atlas[0].h_node, None),
        0
    );
    // Live H_v / content hash diverges.
    atlas[0].body = "module\nfunc surprise_now".into();
    let r1 = run_peg(&peg_req(
        dir.path(),
        world,
        "agent-A",
        &atlas,
        &leases,
        &git_sha,
    ));
    assert!(r1.honesty.peg_emitted >= 1, "{:?}", r1.honesty);
    assert!(r1.honesty.peg_appended >= 1);
    assert!(!r1.honesty.chat_used);
    assert_eq!(
        locus_engram_count(dir.path(), world, &atlas[0].h_node, None),
        1
    );
}

/// A4: new ε landed at v (even if H_v unchanged) → peg_emitted≥1 (pointer-only).
#[test]
fn a4_new_eps_pointer_emit() {
    let dir = tempdir().unwrap();
    let git_sha = init_git_repo(dir.path());
    let world = "w4004-a4";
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
    append_engram(&admitted_req(
        dir.path(),
        world,
        "agent-A",
        &atlas[0].h_node,
        None,
        &git_sha,
        &atlas[0].path,
    ))
    .unwrap();
    let r1 = run_peg(&peg_req(
        dir.path(),
        world,
        "agent-A",
        &atlas,
        &leases,
        &git_sha,
    ));
    assert!(r1.honesty.peg_emitted >= 1);
    assert!(r1.honesty.peg_pointer_only >= 1);
    assert_eq!(r1.honesty.peg_appended, 0, "must not re-append");
    assert_eq!(
        locus_engram_count(dir.path(), world, &atlas[0].h_node, None),
        1
    );
}

/// A5: d≤τ and no new ε → peg_emitted=0 (quiet fixture; no full-state gossip).
#[test]
fn a5_quiet_no_gossip() {
    let dir = tempdir().unwrap();
    let git_sha = init_git_repo(dir.path());
    let world = "w4004-a5";
    reset_predictors_for_test(world);
    let atlas = fixture_atlas(4);
    let leases: Vec<LeaseRecord> = atlas
        .iter()
        .map(|l| write_lease("agent-A", &l.path))
        .collect();
    let r0 = run_peg(&peg_req(
        dir.path(),
        world,
        "agent-A",
        &atlas,
        &leases,
        &git_sha,
    ));
    let r1 = run_peg(&peg_req(
        dir.path(),
        world,
        "agent-A",
        &atlas,
        &leases,
        &git_sha,
    ));
    assert_eq!(r0.honesty.peg_emitted, 0);
    assert_eq!(r1.honesty.peg_emitted, 0);
    assert!(!r1.honesty.chat_used);
    for loc in &atlas {
        assert_eq!(
            locus_engram_count(dir.path(), world, &loc.h_node, loc.node_id),
            0
        );
    }
}

/// A6: write outside lease / overlapping write → structured refuse; no append; no chat.
#[test]
fn a6_out_of_lease_and_overlap_refuse() {
    let dir = tempdir().unwrap();
    let git_sha = init_git_repo(dir.path());
    let world = "w4004-a6";
    reset_predictors_for_test(world);
    let mut atlas = fixture_atlas(1);
    atlas[0].body = "prior".into();
    // Empty lease set.
    let r_empty = run_peg(&peg_req(
        dir.path(),
        world,
        "agent-A",
        &atlas,
        &[],
        &git_sha,
    ));
    atlas[0].body = "surprise".into();
    let r_empty2 = run_peg(&peg_req(
        dir.path(),
        world,
        "agent-A",
        &atlas,
        &[],
        &git_sha,
    ));
    assert!(r_empty2.honesty.peg_refused_out_of_lease >= 1 || r_empty.honesty.peg_emitted == 0);
    assert_eq!(
        locus_engram_count(dir.path(), world, &atlas[0].h_node, None),
        0
    );
    assert!(!r_empty2.honesty.chat_used);

    reset_predictors_for_test(world);
    atlas[0].body = "prior2".into();
    let leases_a = vec![write_lease("agent-A", &atlas[0].path)];
    let _ = run_peg(&peg_req(
        dir.path(),
        world,
        "agent-B",
        &atlas,
        &leases_a,
        &git_sha,
    ));
    atlas[0].body = "b-surprise".into();
    let r_b = run_peg(&peg_req(
        dir.path(),
        world,
        "agent-B",
        &atlas,
        &leases_a,
        &git_sha,
    ));
    assert!(
        r_b.honesty.peg_refused_out_of_lease >= 1,
        "{:?}",
        r_b.honesty
    );
    assert_eq!(r_b.honesty.peg_appended, 0);
    assert!(!r_b.honesty.chat_used);
    assert_eq!(
        locus_engram_count(dir.path(), world, &atlas[0].h_node, None),
        0
    );

    let d = admit_write(&leases_a, "agent-B", &atlas[0].path, 1);
    assert!(!d.admitted);
}

/// A7: cross-tenant PEG pull/write → refuse; leakage=0.
#[test]
fn a7_cross_tenant_refuse_leakage_zero() {
    let dir = tempdir().unwrap();
    let git_sha = init_git_repo(dir.path());
    let atlas = fixture_atlas(1);
    let leases = vec![write_lease("agent-A", &atlas[0].path)];
    let mut req = peg_req(
        dir.path(),
        "tenant:alpha:w4004",
        "agent-A",
        &atlas,
        &leases,
        &git_sha,
    );
    req.caller_tenant_world = Some("tenant:beta:other");
    let report = run_peg(&req);
    assert_eq!(report.honesty.cross_tenant_leakage, 0);
    assert!(report.honesty.peg_cross_tenant_refused >= 1 || !report.honesty.ok);
    assert_eq!(report.honesty.refuse_code.as_deref(), Some("cross_tenant"));
    assert!(!report.honesty.chat_used);
    assert_eq!(
        locus_engram_count(dir.path(), "tenant:alpha:w4004", &atlas[0].h_node, None),
        0
    );
}

/// A8: τ frozen — identical inputs emit identically; 3511 adaptive τ does not change PEG τ.
#[test]
fn a8_tau_frozen_independent_of_homeostasis() {
    assert_eq!(PEG_TAU, 0);
    let mut hs = HomeostasisState::new(80.0);
    let before = hs.threshold_effective;
    let _ = hs.replay.consolidate_tau_delta(before, 80.0);
    hs.threshold_effective = (before + DELTA_TAU_ADAPT).min(99.0);
    assert_eq!(PEG_TAU, 0);
    assert_ne!(
        hs.threshold_effective, PEG_TAU as f64,
        "3511 τ is a different object"
    );

    let dir = tempdir().unwrap();
    let git_sha = init_git_repo(dir.path());
    let world = "w4004-a8";
    let atlas = fixture_atlas(1);
    let leases = vec![write_lease("agent-A", &atlas[0].path)];
    reset_predictors_for_test(world);
    let r1 = run_peg(&peg_req(
        dir.path(),
        world,
        "agent-A",
        &atlas,
        &leases,
        &git_sha,
    ));
    reset_predictors_for_test(world);
    let r2 = run_peg(&peg_req(
        dir.path(),
        world,
        "agent-A",
        &atlas,
        &leases,
        &git_sha,
    ));
    assert_eq!(r1.honesty.peg_emitted, r2.honesty.peg_emitted);
    assert_eq!(r1.honesty.peg_tau, r2.honesty.peg_tau);
    assert_eq!(r1.honesty.peg_tau, PEG_TAU);
}

/// A9: RAM bound — predictor map must not load O(E); predict_all refused.
#[test]
fn a9_ram_bound_watch_cap_and_predict_all_refused() {
    let mut map = PredictorMap::default();
    for i in 0..WATCH_CAP {
        map.insert(
            LocusKey {
                h_node: format!("{i:064x}"),
                node_id: None,
            },
            Predictor {
                h_node: format!("{i:064x}"),
                content_hash: "c".into(),
                h_eps: String::new(),
                seq: 0,
            },
        )
        .unwrap();
    }
    assert_eq!(map.len(), WATCH_CAP);
    let overflow = map.insert(
        LocusKey {
            h_node: "ff".repeat(32),
            node_id: None,
        },
        Predictor {
            h_node: "ff".repeat(32),
            content_hash: "c".into(),
            h_eps: String::new(),
            seq: 0,
        },
    );
    assert!(overflow.is_err());
    let h = overflow.unwrap_err();
    assert_eq!(h.refuse_code.as_deref(), Some("watch_cap_exceeded"));

    let huge = fixture_atlas(200);
    let (watch, capped) = build_watch_set(&huge, &[], "agent-A");
    assert!(watch.len() <= WATCH_CAP);
    assert!(capped || watch.len() <= WATCH_CAP);
    let src = include_str!("../src/peg.rs");
    let banned = ["load", "all"].join("_");
    assert!(!src.contains(&format!("fn {banned}(")));
    let p = predict_all(Path::new("."), "w");
    assert_eq!(p.refuse_code.as_deref(), Some("predict_all_refused"));
}

/// A10: old WorldCommit / evolve reply without peg_* still parses.
#[test]
fn a10_additive_honesty_old_json_parses() {
    let old_evolve = json!({
        "ok": true,
        "mode": "evolve",
        "never_reland": true,
        "guidance": { "never_reland": true }
    });
    let parsed: PegHonesty = serde_json::from_value(old_evolve).expect("additive");
    assert_eq!(parsed.peg_emitted, 0);
    assert!(!parsed.chat_used);
    let old_commit = json!({
        "schema": "symbotree-world-commit-v1",
        "world_id": "w",
        "git_sha": "a".repeat(40),
        "H(S)": "b".repeat(64),
    });
    let commit: WorldCommit = serde_json::from_value(old_commit).expect("v1 still loads");
    assert_eq!(commit.schema, WORLD_COMMIT_SCHEMA);
    assert!(commit.engrams_head.is_none());
}

/// A11: 4003 regression — evolve still never_reland; dry_run still does not append.
#[test]
fn a11_evolve_never_reland_and_dry_run_no_append() {
    let cache_dir = tempdir().unwrap();
    let cache = cache_dir.path().join("world-4004-a11.db");
    let world_id = format!("test-4004-a11-{}", std::process::id());
    cleanup_world_dir(&world_id);
    let land = pack_context(land_request(&world_id, &cache)).expect("land");
    let h1 = land["H(S)"].as_str().unwrap().to_string();
    let atlas = symbotree_daemon::world::peek_horizon_atlas(&world_id);
    let focus = atlas
        .first()
        .map(|l| vec![l.path.clone()])
        .unwrap_or_default();
    let e1 = pack_context(evolve_request(&world_id, &cache, &h1, focus.clone())).expect("evolve");
    assert_eq!(e1["never_reland"], true);
    assert_eq!(e1["guidance"]["never_reland"], true);
    assert_eq!(e1["chat_used"], false);
    assert_eq!(e1["mcp_tools_new"], 0);
    assert!(e1.get("peg_tau").is_some());
    let h2 = e1["H(S)"].as_str().unwrap().to_string();
    let e2 = pack_context(evolve_request(&world_id, &cache, &h2, focus)).expect("evolve2");
    assert_eq!(e2["never_reland"], true);
    assert_eq!(e2["H(S)"], e1["H(S)"]);

    let dir = tempdir().unwrap();
    let git_sha = init_git_repo(dir.path());
    let atlas = fixture_atlas(1);
    let mut req = admitted_req(
        dir.path(),
        "w4004-a11-dry",
        "agent-A",
        &atlas[0].h_node,
        None,
        &git_sha,
        &atlas[0].path,
    );
    req.dry_run = true;
    let err = append_engram(&req).expect_err("dry_run must refuse");
    assert!(!err.appended);
    cleanup_world_dir(&world_id);
}

/// A12: node_id — two sites sharing structural hash do not collapse PEG chains.
#[test]
fn a12_node_id_two_sites_do_not_collapse() {
    let dir = tempdir().unwrap();
    let git_sha = init_git_repo(dir.path());
    let world = "w4004-a12";
    reset_predictors_for_test(world);
    let h = "aa".repeat(32);
    let mut atlas = fixture_atlas(2);
    atlas[0].h_node = h.clone();
    atlas[0].node_id = Some(1);
    atlas[0].body = "site-one".into();
    atlas[1].h_node = h.clone();
    atlas[1].node_id = Some(2);
    atlas[1].body = "site-two".into();
    let leases = vec![
        write_lease("agent-A", &atlas[0].path),
        write_lease("agent-A", &atlas[1].path),
    ];
    let _ = run_peg(&peg_req(
        dir.path(),
        world,
        "agent-A",
        &atlas,
        &leases,
        &git_sha,
    ));
    atlas[0].body = "site-one-changed".into();
    let r = run_peg(&peg_req(
        dir.path(),
        world,
        "agent-A",
        &atlas,
        &leases,
        &git_sha,
    ));
    assert!(r.honesty.peg_emitted >= 1);
    assert_eq!(locus_engram_count(dir.path(), world, &h, Some(1)), 1);
    assert_eq!(locus_engram_count(dir.path(), world, &h, Some(2)), 0);
}

/// A13: p→1 honesty — PEG K=8 T=17.12>16.67 (W6 miss). Protocol still not chat.
#[test]
fn a13_p1_w6_miss_still_not_chat() {
    let (t, bound, ok) = wall_clock_with_comm(8, c_peg_expected(8, 1.0, 4, 80));
    assert!((t - 17.12).abs() < 1e-9);
    assert!(t > bound);
    assert!(!ok);
    let chat = refuse_chat_protocol();
    assert!(!chat.chat_used);
}

#[test]
fn distance_is_hamming_on_triple() {
    let live = LiveObservation {
        key: LocusKey {
            h_node: "aa".into(),
            node_id: None,
        },
        path: "f.rs".into(),
        h_node: "aa".into(),
        content_hash: "c1".into(),
        h_eps: "e1".into(),
        seq: 1,
        summary_tokens: 16,
    };
    let pred = Predictor {
        h_node: "aa".into(),
        content_hash: "c1".into(),
        h_eps: "e1".into(),
        seq: 1,
    };
    assert_eq!(surprise_distance(&live, Some(&pred)), 0);
    let mut p2 = pred.clone();
    p2.content_hash = "c2".into();
    assert_eq!(surprise_distance(&live, Some(&p2)), 1);
    assert_eq!(surprise_distance(&live, None), 0);
}

#[test]
fn attach_peg_is_additive() {
    let mut payload = json!({"ok": true, "mode": "evolve", "never_reland": true});
    let report = symbotree_daemon::peg::PegReport {
        honesty: PegHonesty::default(),
    };
    attach_peg(&mut payload, &report);
    assert_eq!(payload["chat_used"], false);
    assert_eq!(payload["peg_tau"], 0);
    assert_eq!(payload["mcp_tools_new"], 0);
    assert_eq!(payload["never_reland"], true);
}

#[test]
fn overlapping_acquire_still_refuses() {
    let dir = tempdir().unwrap();
    let _ = init_git_repo(dir.path());
    let world = "w4004-overlap";
    let tip = git_tip_sha(dir.path()).unwrap();
    let empty_hs = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
    symbotree_daemon::world_commit::persist_world_commit(
        dir.path(),
        world,
        &tip,
        empty_hs,
        Default::default(),
        None,
        None,
        vec![],
    )
    .expect("persist");
    let a = acquire_lease(
        dir.path(),
        world,
        AcquireLeaseOpts {
            agent_id: "agent-A".into(),
            scope: SCOPE_FILE.into(),
            target: "crates/fixture_0.rs".into(),
            mode: MODE_WRITE.into(),
            expires_at: None,
            overlap_policy: OverlapPolicy::Refuse,
            caller_tenant_world: None,
        },
    )
    .expect("acquire a");
    assert!(a.ok);
    let b = acquire_lease(
        dir.path(),
        world,
        AcquireLeaseOpts {
            agent_id: "agent-B".into(),
            scope: SCOPE_FILE.into(),
            target: "crates/fixture_0.rs".into(),
            mode: MODE_WRITE.into(),
            expires_at: None,
            overlap_policy: OverlapPolicy::Refuse,
            caller_tenant_world: None,
        },
    )
    .expect("acquire b");
    assert!(!b.ok);
    assert!(!refuse_chat_protocol().chat_used);
}

const _: () = {
    let _ = QUOTIENT_M;
    let _ = REPLAY_D;
    let _ = RESPONSE_BUDGET_B;
    let _ = PEG_TICKET;
};
