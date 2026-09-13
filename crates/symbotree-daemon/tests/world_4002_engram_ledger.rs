//! WORLD-4002 — Site engram ledger (LOAD=0).
//!
//! Gates A1–A12 + B2 fixture:
//! admitted durable apply ⇒ exactly one ε; refuse ⇒ zero;
//! mean summary_tokens ≤ 80 (approx_cl100k_offline); stored source_bytes = 0.

#![cfg(test)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use symbotree_daemon::agent_leases::{
    acquire_lease, gate_durable_mutator_write, AcquireLeaseOpts, OverlapPolicy, MODE_WRITE,
    SCOPE_FILE,
};
use symbotree_daemon::engram_ledger::{
    append_engram, clamp_summary, count_summary_tokens, hash_engram, load_last, locus_dir,
    locus_engram_count, summarize_surgery, EngramAppendRequest, ENGRAM_TICKET, GENESIS_PARENT_H,
    SUMMARY_TOKEN_CAP, TOKENIZER_ID,
};
use symbotree_daemon::parse_epoch::note_and_bind_for_apply;
use symbotree_daemon::platform::{execute_ast_surgery, ExecuteAstSurgeryRequest};
use symbotree_daemon::world_commit::{
    git_tip_sha, load_world_commit, merkle_working_set, persist_world_commit, CommitLocus,
    LoadOutcome, WorkingSet, MATURITY_SHA256_PIN, WORLD_COMMIT_SCHEMA,
};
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
        .args(["config", "user.email", "world4002@test"])
        .current_dir(dir)
        .output();
    let _ = Command::new("git")
        .args(["config", "user.name", "world4002"])
        .current_dir(dir)
        .output();
    fs::write(dir.join("README"), b"world-4002").unwrap();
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

fn sample_ws(path: &str) -> (WorkingSet, String) {
    let locus = CommitLocus {
        path: path.into(),
        continent: "symbotree-daemon".into(),
        stream_tokens: 12,
        body: "module\nfunc sample".into(),
        value: 12.0,
        h_node: "abc".into(),
    };
    let h_s = merkle_working_set(std::slice::from_ref(&locus));
    let ws = WorkingSet {
        horizon: vec![locus.clone()],
        hub_bank: vec![locus],
        continents: vec![],
        retained_tokens: 12,
        candidate_stream_tokens: 12,
    };
    (ws, h_s)
}

fn append_ok<'a>(req: EngramAppendRequest<'a>) -> symbotree_daemon::engram_ledger::EngramRecord {
    append_engram(&req).unwrap_or_else(|h| panic!("append refused: {h:?}"))
}

#[allow(clippy::too_many_arguments)]
fn admitted_req<'a>(
    root: &'a Path,
    world_id: &'a str,
    agent_id: &'a str,
    h_node: &'a str,
    node_id: Option<u64>,
    git_sha: &'a str,
    h_s: &'a str,
    kind: &'a str,
    target: &'a str,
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
        h_s,
        j: 0,
        kind,
        target_name: target,
        path,
        dry_run: false,
        lease_admitted: true,
        persisted: true,
        applied: 1,
    }
}

#[test]
fn a1_append_load_last_roundtrip_bit_identical() {
    let dir = tempdir().unwrap();
    let git_sha = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    let req = admitted_req(
        dir.path(),
        "w4002-a1",
        "agent-A",
        "hash_alpha",
        None,
        git_sha,
        "hs1",
        "parameterized_query",
        "RawSQLExecution",
        "crates/foo.rs",
    );
    let e1 = append_ok(req);
    assert_eq!(e1.stored_source_bytes(), 0);
    assert!(e1.summary_tokens <= SUMMARY_TOKEN_CAP);
    assert_eq!(e1.tokenizer, TOKENIZER_ID);
    assert_eq!(e1.parent_h, GENESIS_PARENT_H);
    let loaded = load_last(dir.path(), "w4002-a1", "hash_alpha", None, 8);
    assert!(loaded.honesty.ok, "{:?}", loaded.honesty);
    assert_eq!(loaded.records.len(), 1);
    assert_eq!(loaded.records[0], e1);
}

#[test]
fn a2_parent_chain_and_hash_mismatch_refuses() {
    let dir = tempdir().unwrap();
    let sha = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
    let e1 = append_ok(admitted_req(
        dir.path(),
        "w4002-a2",
        "agent-A",
        "hash_beta",
        None,
        sha,
        "hs",
        "parameterized_query",
        "RawSQLExecution",
        "crates/a.rs",
    ));
    let e2 = append_ok(admitted_req(
        dir.path(),
        "w4002-a2",
        "agent-A",
        "hash_beta",
        None,
        sha,
        "hs",
        "secure_copy",
        "BufCopy",
        "crates/a.rs",
    ));
    assert_eq!(e2.parent_h, e1.h_eps);
    assert_eq!(e2.seq, 2);
    let recomputed = hash_engram(&e2.parent_h, &e2.h_node, &e2.summary_stream, &e2.git_sha);
    assert_eq!(recomputed, e2.h_eps);

    // Tamper seq 2 JSON H(ε).
    let p = locus_dir(dir.path(), "w4002-a2", "hash_beta", None).join("2.json");
    let mut doc: serde_json::Value = serde_json::from_slice(&fs::read(&p).unwrap()).unwrap();
    doc.as_object_mut()
        .unwrap()
        .insert("H(ε)".into(), serde_json::json!("deadbeef"));
    fs::write(&p, serde_json::to_vec_pretty(&doc).unwrap()).unwrap();
    let loaded = load_last(dir.path(), "w4002-a2", "hash_beta", None, 8);
    assert!(!loaded.honesty.ok);
    assert_eq!(
        loaded.honesty.refuse_code.as_deref(),
        Some("engram_hash_mismatch")
    );
}

#[test]
fn a3_dry_run_does_not_append() {
    let dir = tempdir().unwrap();
    let sha = "cccccccccccccccccccccccccccccccccccccccc";
    let mut req = admitted_req(
        dir.path(),
        "w4002-a3",
        "agent-A",
        "hash_g",
        None,
        sha,
        "hs",
        "parameterized_query",
        "RawSQLExecution",
        "crates/a.rs",
    );
    req.dry_run = true;
    let err = append_engram(&req).expect_err("dry_run must refuse");
    assert_eq!(err.refuse_code.as_deref(), Some("engram_dry_run"));
    assert_eq!(
        locus_engram_count(dir.path(), "w4002-a3", "hash_g", None),
        0
    );
}

#[test]
fn a4_empty_lease_and_out_of_lease_apply_no_append() {
    let dir = tempdir().unwrap();
    let tip = init_git_repo(dir.path());
    let (ws, h_s) = sample_ws("crates/symbotree-daemon/src/engram_ledger.rs");
    persist_world_commit(dir.path(), "w4002-a4", &tip, &h_s, ws, None, None, vec![]).unwrap();

    // Empty lease set: gate refuses.
    let refuse = gate_durable_mutator_write(
        dir.path(),
        "w4002-a4",
        "agent-A",
        "crates/symbotree-daemon/src/engram_ledger.rs",
        None,
    )
    .unwrap();
    assert!(refuse.is_some(), "empty lease set must refuse");
    assert_eq!(
        locus_engram_count(dir.path(), "w4002-a4", "hash_x", None),
        0
    );

    let src = workspace_root().join("samples/intent/raw_sql.rs");
    let tmp = dir.path().join("raw_sql.rs");
    fs::copy(&src, &tmp).unwrap();
    let cache = dir.path().join("cache.db");
    let reply = execute_ast_surgery(ExecuteAstSurgeryRequest {
        bound_path: Some(note_and_bind_for_apply(&tmp.to_string_lossy())),
        node_id: None,
        hash: None,
        intent_json: None,
        target_name: "RawSQLExecution".into(),
        replacement_kind: "parameterized_query".into(),
        smt_gate: false,
        compile: false,
        cache: Some(cache.to_string_lossy().into_owned()),
        dry_run: false,
        apply: true,
        world_id: Some("w4002-a4".into()),
        agent_id: Some("agent-A".into()),
        caller_tenant_world: None,
        root: Some(dir.path().to_string_lossy().into_owned()),
        splice_ir: None,
        media_patch: None,
        working_set_cost: None,
        budget_tokens: None,
        force_verify_fail: false,
        force_verify_timeout: false,
    })
    .expect("surgery");
    assert_eq!(reply["applied"], 0, "{reply}");
    assert_eq!(reply["persisted"], false, "{reply}");
    assert_ne!(reply["engram_appended"], true);
}

#[test]
fn a5_cross_tenant_write_refuses_no_append() {
    let dir = tempdir().unwrap();
    let sha = "dddddddddddddddddddddddddddddddddddddddd";
    let mut req = admitted_req(
        dir.path(),
        "tenant:alpha:w4002",
        "agent-A",
        "hash_ct",
        None,
        sha,
        "hs",
        "parameterized_query",
        "RawSQLExecution",
        "crates/a.rs",
    );
    req.caller_tenant_world = Some("tenant:beta:peer");
    let err = append_engram(&req).expect_err("cross-tenant");
    assert_eq!(err.refuse_code.as_deref(), Some("cross_tenant"));
    assert_eq!(err.cross_tenant_leakage, 0);
    assert_eq!(
        locus_engram_count(dir.path(), "tenant:alpha:w4002", "hash_ct", None),
        0
    );
}

#[test]
fn a6_missing_ledger_dir_is_honesty_not_panic() {
    let dir = tempdir().unwrap();
    let loaded = load_last(dir.path(), "no-world", "no-hash", None, 8);
    assert!(loaded.honesty.ok);
    assert!(loaded.honesty.missing);
    assert!(loaded.records.is_empty());
    assert_eq!(loaded.honesty.reason, "engram_ledger_absent");
}

#[test]
fn a7_corrupt_json_structured_refuse() {
    let dir = tempdir().unwrap();
    let sha = "eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee";
    append_ok(admitted_req(
        dir.path(),
        "w4002-a7",
        "agent-A",
        "hash_c",
        None,
        sha,
        "hs",
        "parameterized_query",
        "T",
        "p.rs",
    ));
    let p = locus_dir(dir.path(), "w4002-a7", "hash_c", None).join("1.json");
    fs::write(&p, b"{not json").unwrap();
    let loaded = load_last(dir.path(), "w4002-a7", "hash_c", None, 8);
    assert!(!loaded.honesty.ok);
    assert_eq!(
        loaded.honesty.refuse_code.as_deref(),
        Some("engram_corrupt")
    );
}

#[test]
fn a8_summary_over_80_truncated_and_stored_leq_cap() {
    let long = "ident[ x] ".repeat(200);
    let (body, tokens, truncated) = clamp_summary(&long, SUMMARY_TOKEN_CAP);
    assert!(truncated);
    assert!(tokens <= SUMMARY_TOKEN_CAP, "tokens={tokens} body={body}");
    assert_eq!(count_summary_tokens(&body), tokens);
    let (s, n, t) = summarize_surgery("parameterized_query", "RawSQLExecution", "crates/foo.rs");
    assert!(!t);
    assert!(n <= SUMMARY_TOKEN_CAP);
    assert!(s.contains("parameterized_query"));
    assert!(!s.contains("SELECT")); // no source SQL
}

#[test]
fn a9_old_world_commit_without_engrams_head_loads() {
    let dir = tempdir().unwrap();
    let tip = init_git_repo(dir.path());
    let (ws, h_s) = sample_ws("crates/a.rs");
    persist_world_commit(dir.path(), "w4002-a9", &tip, &h_s, ws, None, None, vec![]).unwrap();
    let path = symbotree_daemon::world_commit::commit_abs_path(dir.path(), "w4002-a9");
    let mut doc: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    doc.as_object_mut().unwrap().remove("engrams_head");
    fs::write(&path, serde_json::to_vec_pretty(&doc).unwrap()).unwrap();
    let loaded = load_world_commit(dir.path(), "w4002-a9");
    assert_eq!(loaded.outcome, LoadOutcome::MatchTip);
    let c = loaded.commit.unwrap();
    assert_eq!(c.schema, WORLD_COMMIT_SCHEMA);
    assert!(c.engrams_head.is_none());
}

#[test]
fn a10_two_agents_disjoint_loci_independent_chains() {
    let dir = tempdir().unwrap();
    let sha = "ffffffffffffffffffffffffffffffffffffffff";
    let e_a = append_ok(admitted_req(
        dir.path(),
        "w4002-a10",
        "agent-A",
        "hash_a",
        None,
        sha,
        "hs",
        "parameterized_query",
        "A",
        "crates/a.rs",
    ));
    let e_b = append_ok(admitted_req(
        dir.path(),
        "w4002-a10",
        "agent-B",
        "hash_b",
        None,
        sha,
        "hs",
        "secure_copy",
        "B",
        "crates/b.rs",
    ));
    let la = load_last(dir.path(), "w4002-a10", "hash_a", None, 8);
    let lb = load_last(dir.path(), "w4002-a10", "hash_b", None, 8);
    assert_eq!(la.records.len(), 1);
    assert_eq!(lb.records.len(), 1);
    assert_eq!(la.records[0].agent_id, "agent-A");
    assert_eq!(lb.records[0].agent_id, "agent-B");
    assert_ne!(e_a.h_eps, e_b.h_eps);
    assert_eq!(la.records[0].h_node, "hash_a");
    assert_eq!(lb.records[0].h_node, "hash_b");
}

#[test]
fn a11_same_h_node_two_seqs_monotonic() {
    let dir = tempdir().unwrap();
    let sha = "1111111111111111111111111111111111111111";
    let e1 = append_ok(admitted_req(
        dir.path(),
        "w4002-a11",
        "agent-A",
        "hash_s",
        None,
        sha,
        "hs",
        "parameterized_query",
        "T1",
        "p.rs",
    ));
    let e2 = append_ok(admitted_req(
        dir.path(),
        "w4002-a11",
        "agent-A",
        "hash_s",
        None,
        sha,
        "hs",
        "heal_off_by_one",
        "T2",
        "p.rs",
    ));
    assert_eq!(e1.seq, 1);
    assert_eq!(e2.seq, 2);
    assert!(e2.seq > e1.seq);
    let loaded = load_last(dir.path(), "w4002-a11", "hash_s", None, 8);
    assert_eq!(loaded.records.len(), 2);
    assert_eq!(loaded.records[0].seq, 1);
    assert_eq!(loaded.records[1].seq, 2);
    assert_eq!(loaded.records[1].parent_h, e1.h_eps);
}

#[test]
fn a12_node_id_disambiguation_separate_chains() {
    let dir = tempdir().unwrap();
    let sha = "2222222222222222222222222222222222222222";
    let h = "shared_structural_hash";
    append_ok(admitted_req(
        dir.path(),
        "w4002-a12",
        "agent-A",
        h,
        Some(10),
        sha,
        "hs",
        "parameterized_query",
        "SiteA",
        "p.rs",
    ));
    append_ok(admitted_req(
        dir.path(),
        "w4002-a12",
        "agent-B",
        h,
        Some(20),
        sha,
        "hs",
        "secure_copy",
        "SiteB",
        "p.rs",
    ));
    let la = load_last(dir.path(), "w4002-a12", h, Some(10), 8);
    let lb = load_last(dir.path(), "w4002-a12", h, Some(20), 8);
    assert_eq!(la.records.len(), 1);
    assert_eq!(lb.records.len(), 1);
    assert_eq!(la.records[0].node_id, Some(10));
    assert_eq!(lb.records[0].node_id, Some(20));
    assert_ne!(la.records[0].h_eps, lb.records[0].h_eps);
}

#[test]
fn b2_fixture_admitted_equals_appended_refuse_zero_mean_tokens() {
    let _load = std::env::var("LOAD").unwrap_or_else(|_| "0".into());
    assert_eq!(_load, "0");

    let dir = tempdir().unwrap();
    let sha = "3333333333333333333333333333333333333333";
    let mut admitted = 0u64;
    let mut tokens = Vec::new();
    for i in 0..20 {
        let rec = append_ok(admitted_req(
            dir.path(),
            "w4002-b2",
            "agent-A",
            "hash_b2",
            None,
            sha,
            "hs",
            "parameterized_query",
            "RawSQLExecution",
            &format!("crates/fixture_{i}.rs"),
        ));
        admitted += 1;
        tokens.push(rec.summary_tokens);
        assert_eq!(rec.stored_source_bytes(), 0);
        assert!(!rec.summary_stream.contains("SELECT"));
    }
    let count = locus_engram_count(dir.path(), "w4002-b2", "hash_b2", None);
    assert_eq!(count, admitted);
    assert_eq!(count, 20);
    let mean = tokens.iter().sum::<usize>() as f64 / tokens.len() as f64;
    assert!(
        mean <= SUMMARY_TOKEN_CAP as f64,
        "mean summary_tokens={mean} tokenizer={TOKENIZER_ID}"
    );

    // Refused applies append 0.
    let mut refuse_req = admitted_req(
        dir.path(),
        "w4002-b2",
        "agent-A",
        "hash_b2",
        None,
        sha,
        "hs",
        "parameterized_query",
        "RawSQLExecution",
        "crates/refused.rs",
    );
    refuse_req.lease_admitted = false;
    assert!(append_engram(&refuse_req).is_err());
    refuse_req.lease_admitted = true;
    refuse_req.dry_run = true;
    assert!(append_engram(&refuse_req).is_err());
    refuse_req.dry_run = false;
    refuse_req.persisted = false;
    refuse_req.applied = 1; // lie: applied without bytes
    assert!(append_engram(&refuse_req).is_err());
    assert_eq!(
        locus_engram_count(dir.path(), "w4002-b2", "hash_b2", None),
        20
    );

    let maturity = symbotree_daemon::online_plasticity::maturity_file_sha256().unwrap_or_default();
    assert!(
        maturity.is_empty() || maturity == MATURITY_SHA256_PIN,
        "maturity pin must stay {MATURITY_SHA256_PIN}, got {maturity}"
    );
}

#[test]
fn b2_execute_ast_surgery_lease_admitted_appends_once() {
    let dir = tempdir().unwrap();
    let tip = init_git_repo(dir.path());
    let src_rel = "raw_sql.rs";
    let tmp = dir.path().join(src_rel);
    fs::copy(workspace_root().join("samples/intent/raw_sql.rs"), &tmp).unwrap();
    let (ws, h_s) = sample_ws(src_rel);
    persist_world_commit(dir.path(), "w4002-surg", &tip, &h_s, ws, None, None, vec![]).unwrap();
    let acq = acquire_lease(
        dir.path(),
        "w4002-surg",
        AcquireLeaseOpts {
            agent_id: "agent-A".into(),
            scope: SCOPE_FILE.into(),
            target: tmp.to_string_lossy().into_owned(),
            mode: MODE_WRITE.into(),
            expires_at: None,
            overlap_policy: OverlapPolicy::Refuse,
            caller_tenant_world: None,
        },
    )
    .unwrap();
    assert!(acq.ok, "acquire: {:?}", acq.refuse);

    let cache = dir.path().join("s.db");
    let path_s = tmp.to_string_lossy().into_owned();

    // dry_run: no append
    let dry = execute_ast_surgery(ExecuteAstSurgeryRequest {
        bound_path: Some(note_and_bind_for_apply(&path_s)),
        node_id: None,
        hash: None,
        intent_json: None,
        target_name: "RawSQLExecution".into(),
        replacement_kind: "parameterized_query".into(),
        smt_gate: false,
        compile: false,
        cache: Some(cache.to_string_lossy().into_owned()),
        dry_run: true,
        apply: false,
        world_id: Some("w4002-surg".into()),
        agent_id: Some("agent-A".into()),
        caller_tenant_world: None,
        root: Some(dir.path().to_string_lossy().into_owned()),
        splice_ir: None,
        media_patch: None,
        working_set_cost: None,
        budget_tokens: None,
        force_verify_fail: false,
        force_verify_timeout: false,
    })
    .expect("dry");
    assert_eq!(dry["persisted"], false, "{dry}");
    assert_eq!(dry["engram_appended"], false, "{dry}");

    let apply = execute_ast_surgery(ExecuteAstSurgeryRequest {
        bound_path: Some(note_and_bind_for_apply(&path_s)),
        node_id: None,
        hash: None,
        intent_json: None,
        target_name: "RawSQLExecution".into(),
        replacement_kind: "parameterized_query".into(),
        smt_gate: false,
        compile: false,
        cache: Some(cache.to_string_lossy().into_owned()),
        dry_run: false,
        apply: true,
        world_id: Some("w4002-surg".into()),
        agent_id: Some("agent-A".into()),
        caller_tenant_world: None,
        root: Some(dir.path().to_string_lossy().into_owned()),
        splice_ir: None,
        media_patch: None,
        working_set_cost: None,
        budget_tokens: None,
        force_verify_fail: false,
        force_verify_timeout: false,
    })
    .expect("apply");
    assert_eq!(apply["ok"], true, "{apply}");
    assert_eq!(apply["persisted"], true, "{apply}");
    assert!(apply["applied"].as_u64().unwrap_or(0) >= 1, "{apply}");
    assert_eq!(apply["engram_appended"], true, "{apply}");
    assert_eq!(apply["engram_stored_source_bytes"], 0, "{apply}");
    assert_eq!(apply["mcp_tools_new"], 0);
    assert_eq!(apply["engram_ticket"], ENGRAM_TICKET);

    // Out-of-lease second agent.
    let tmp2 = dir.path().join("raw_sql2.rs");
    fs::copy(workspace_root().join("samples/intent/raw_sql.rs"), &tmp2).unwrap();
    let ool = execute_ast_surgery(ExecuteAstSurgeryRequest {
        bound_path: Some(note_and_bind_for_apply(&tmp2.to_string_lossy())),
        node_id: None,
        hash: None,
        intent_json: None,
        target_name: "RawSQLExecution".into(),
        replacement_kind: "parameterized_query".into(),
        smt_gate: false,
        compile: false,
        cache: Some(cache.to_string_lossy().into_owned()),
        dry_run: false,
        apply: true,
        world_id: Some("w4002-surg".into()),
        agent_id: Some("agent-B".into()),
        caller_tenant_world: None,
        root: Some(dir.path().to_string_lossy().into_owned()),
        splice_ir: None,
        media_patch: None,
        working_set_cost: None,
        budget_tokens: None,
        force_verify_fail: false,
        force_verify_timeout: false,
    })
    .expect("ool");
    assert_eq!(ool["applied"], 0, "{ool}");
    assert_eq!(ool["persisted"], false, "{ool}");
    assert_ne!(ool["engram_appended"], true, "{ool}");
}
