//! WORLD-4003 — Quotient hot set + replay into Evict_B (LOAD=0).
//!
//! Gates: Λ_hot ≤5120≤B; hub-hot 8320>B refused; evolve never_reland;
//! O(md) RAM; additive honesty; tenant partition; 4002 non-regress.

#![cfg(test)]

use serde_json::json;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use symbotree_daemon::engram_ledger::{append_engram, load_last, EngramAppendRequest};
use symbotree_daemon::engram_replay::{
    attach_lambda_hot, fixture_atlas, hub_hot_tokens, lambda_hot_budget_tokens, replay_lambda_hot,
    select_archetype_loci, AtlasLocus, LambdaHotHonesty, ReplayRequest, ENGRAM_E, HUBS_LIVE,
    HUB_HOT_BUDGET, LAMBDA_HOT_BUDGET, QUOTIENT_M, REPLAY_D, REPLAY_TICKET, RESPONSE_BUDGET_B,
};
use symbotree_daemon::platform::{
    pack_context, PackContextRequest, DEFAULT_RESPONSE_BUDGET_TOKENS,
};
use symbotree_daemon::world::{find_workspace_root, forget_world_for_test, peek_horizon_atlas};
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
        .args(["config", "user.email", "world4003@test"])
        .current_dir(dir)
        .output();
    let _ = Command::new("git")
        .args(["config", "user.name", "world4003"])
        .current_dir(dir)
        .output();
    fs::write(dir.join("README"), b"world-4003").unwrap();
    let _ = Command::new("git")
        .args(["add", "README"])
        .current_dir(dir)
        .output();
    let _ = Command::new("git")
        .args(["commit", "-m", "init"])
        .current_dir(dir)
        .output();
    symbotree_daemon::world_commit::git_tip_sha(dir).expect("tip")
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
        kind: "parameterized_query",
        target_name: "RawSQLExecution",
        path,
        dry_run: false,
        lease_admitted: true,
        persisted: true,
        applied: 1,
    }
}

fn seed_engrams(
    root: &Path,
    world_id: &str,
    atlas: &[AtlasLocus],
    per_locus: usize,
    git_sha: &str,
) {
    for loc in atlas {
        for _ in 0..per_locus {
            append_engram(&admitted_req(
                root,
                world_id,
                "agent-A",
                &loc.h_node,
                loc.node_id,
                git_sha,
                "hs",
                &loc.path,
            ))
            .unwrap_or_else(|h| panic!("append refused: {h:?}"));
        }
    }
}

fn replay_req<'a>(root: &'a Path, world_id: &'a str, atlas: &'a [AtlasLocus]) -> ReplayRequest<'a> {
    ReplayRequest {
        root,
        world_id,
        caller_tenant_world: None,
        atlas,
        budget: RESPONSE_BUDGET_B,
        d: REPLAY_D,
        m: QUOTIENT_M,
        e: ENGRAM_E,
        quotient_omitted: false,
        use_hub_hot: false,
    }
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

fn cleanup_world_dir(world_id: &str) {
    if let Ok(root) = find_workspace_root(&workspace_root()) {
        let dir = root.join(".symbotree/world").join(world_id);
        let _ = fs::remove_dir_all(dir);
    }
    forget_world_for_test(world_id);
}

/// A1: fixture ≥ m mapped loci with engrams → Λ_hot ≤ 5120 ≤ B.
#[test]
fn a1_lambda_hot_fits_b_on_quotient_fixture() {
    let dir = tempdir().unwrap();
    let git_sha = init_git_repo(dir.path());
    let atlas = fixture_atlas(QUOTIENT_M);
    seed_engrams(dir.path(), "w4003-a1", &atlas, 8, &git_sha);
    let report = replay_lambda_hot(&replay_req(dir.path(), "w4003-a1", &atlas));
    assert!(report.honesty.ok);
    assert!(report.honesty.lambda_hot_archetypes >= 1);
    assert!(report.honesty.lambda_hot_archetypes <= QUOTIENT_M);
    assert!(report.honesty.engrams_replayed >= 1);
    assert!(report.honesty.lambda_hot_tokens <= LAMBDA_HOT_BUDGET);
    assert!(report.honesty.lambda_hot_tokens <= RESPONSE_BUDGET_B);
    assert!(report.honesty.lambda_hot_fits_b);
    assert!(report.honesty.lambda_hot_budget_tokens <= RESPONSE_BUDGET_B);
    assert_eq!(report.honesty.lambda_hot_budget_tokens, 5120);
    assert!(report.honesty.records_loaded <= QUOTIENT_M * REPLAY_D);
    assert!(report.honesty.never_reland);
    assert!(!report.honesty.land_invoked);
    assert!(!report.honesty.hub_hot_used);
}

/// A2: hub-hot 13·8·80=8320>B; selecting hub-hot is refused.
#[test]
fn a2_hub_hot_8320_exceeds_b_and_is_refused() {
    assert_eq!(HUB_HOT_BUDGET, 8320);
    assert_eq!(hub_hot_tokens(HUBS_LIVE, REPLAY_D, ENGRAM_E), 8320);
    assert!(hub_hot_tokens(HUBS_LIVE, REPLAY_D, ENGRAM_E) > RESPONSE_BUDGET_B);
    let dir = tempdir().unwrap();
    let git_sha = init_git_repo(dir.path());
    let atlas = fixture_atlas(HUBS_LIVE);
    seed_engrams(dir.path(), "w4003-a2", &atlas, 8, &git_sha);
    let mut req = replay_req(dir.path(), "w4003-a2", &atlas);
    req.use_hub_hot = true;
    let refused = replay_lambda_hot(&req);
    assert_eq!(
        refused.honesty.refuse_code.as_deref(),
        Some("hub_hot_exceeds_B")
    );
    assert!(!refused.honesty.hub_hot_used);
    assert_eq!(refused.honesty.engrams_replayed, 0);
    assert_eq!(refused.honesty.hub_hot_tokens, 8320);
    assert!(!refused.honesty.hub_hot_fits_b);
    assert!(refused.honesty.never_reland);

    let allowed = replay_lambda_hot(&replay_req(dir.path(), "w4003-a2", &atlas));
    assert!(!allowed.honesty.hub_hot_used);
    assert_eq!(allowed.honesty.hub_hot_tokens, 8320);
    assert!(!allowed.honesty.hub_hot_fits_b);
    assert!(allowed.honesty.lambda_hot_fits_b);
    assert!(allowed.honesty.lambda_hot_archetypes <= QUOTIENT_M);
    assert!(allowed.honesty.records_loaded <= QUOTIENT_M * REPLAY_D);
}

/// A3: evolve with injected ε → engrams_replayed≥1, never_reland, land not invoked.
#[test]
fn a3_evolve_replays_engrams_and_never_relands() {
    let cache_dir = tempdir().unwrap();
    let cache = cache_dir.path().join("world-4003-evolve.db");
    let world_id = format!("test-4003-a3-{}", std::process::id());
    cleanup_world_dir(&world_id);
    let land = pack_context(land_request(&world_id, &cache)).expect("land");
    assert_eq!(land["mode"], "land");
    let h_s = land["H(S)"].as_str().unwrap().to_string();
    let atlas = peek_horizon_atlas(&world_id);
    assert!(!atlas.is_empty(), "land must leave a horizon atlas");
    let root = find_workspace_root(&workspace_root()).expect("root");
    let git_sha =
        symbotree_daemon::world_commit::git_tip_sha(&root).unwrap_or_else(|_| "g".repeat(40));
    let seeded: Vec<AtlasLocus> = atlas
        .iter()
        .filter(|l| !l.h_node.is_empty())
        .take(QUOTIENT_M)
        .cloned()
        .collect();
    assert!(!seeded.is_empty());
    seed_engrams(&root, &world_id, &seeded, 1, &git_sha);
    let focus = seeded
        .first()
        .map(|l| vec![l.path.clone()])
        .unwrap_or_default();
    let evolved = pack_context(evolve_request(&world_id, &cache, &h_s, focus)).expect("evolve");
    assert_eq!(evolved["mode"], "evolve");
    assert_eq!(evolved["never_reland"], true);
    assert_eq!(evolved["guidance"]["never_reland"], true);
    assert_eq!(evolved["lambda_hot_land_invoked"], false);
    let replayed = evolved["engrams_replayed"].as_u64().unwrap_or(0);
    assert!(
        replayed >= 1,
        "engrams_replayed={replayed} payload={evolved}"
    );
    assert_eq!(evolved["lambda_hot_fits_B"], true);
    assert_eq!(evolved["hub_hot_fits_B"], false);
    cleanup_world_dir(&world_id);
}

/// A4: evolve null-Δ → never_reland; H(S) stable.
#[test]
fn a4_evolve_null_delta_never_relands_h_s_stable() {
    let cache_dir = tempdir().unwrap();
    let cache = cache_dir.path().join("world-4003-null.db");
    let world_id = format!("test-4003-a4-{}", std::process::id());
    cleanup_world_dir(&world_id);
    let land = pack_context(land_request(&world_id, &cache)).expect("land");
    let h1 = land["H(S)"].as_str().unwrap().to_string();
    let atlas = peek_horizon_atlas(&world_id);
    let focus = atlas
        .first()
        .map(|l| vec![l.path.clone()])
        .unwrap_or_default();
    let e1 = pack_context(evolve_request(&world_id, &cache, &h1, focus.clone())).expect("evolve1");
    assert_eq!(e1["never_reland"], true);
    let h2 = e1["H(S)"].as_str().unwrap().to_string();
    let e2 = pack_context(evolve_request(&world_id, &cache, &h2, focus)).expect("evolve2");
    assert_eq!(e2["never_reland"], true);
    assert_eq!(e2["H(S)"], e1["H(S)"]);
    assert_eq!(e2["mode"], "evolve");
    cleanup_world_dir(&world_id);
}

/// A5: missing ledger / no archetype mapping → empty Λ + structured miss.
#[test]
fn a5_missing_ledger_and_quotient_omit_are_structured_misses() {
    let dir = tempdir().unwrap();
    let atlas = fixture_atlas(QUOTIENT_M);
    let missing = replay_lambda_hot(&replay_req(dir.path(), "w4003-a5-absent", &atlas));
    assert!(missing.honesty.ok);
    assert_eq!(missing.honesty.engrams_replayed, 0);
    assert!(missing
        .honesty
        .misses
        .iter()
        .any(|m| m.contains("ledger_miss")
            || m.contains("engram_ledger")
            || m.contains("quotient")));
    assert!(missing.honesty.never_reland);

    let mut omit = replay_req(dir.path(), "w4003-a5-omit", &atlas);
    omit.quotient_omitted = true;
    let omitted = replay_lambda_hot(&omit);
    assert!(omitted
        .honesty
        .misses
        .iter()
        .any(|m| m == "quotient_omit_lean_floor"));
    assert_eq!(omitted.honesty.engrams_replayed, 0);
    assert_eq!(omitted.honesty.lambda_hot_archetypes, 0);

    let empty = replay_lambda_hot(&replay_req(dir.path(), "w4003-a5-empty", &[]));
    assert!(empty
        .honesty
        .misses
        .iter()
        .any(|m| m == "quotient_atlas_absent"));
}

/// A6: corrupt engram JSON during replay → locus refuse; evolve still never_reland.
#[test]
fn a6_corrupt_json_refuses_locus_not_panic() {
    let dir = tempdir().unwrap();
    let git_sha = init_git_repo(dir.path());
    let atlas = fixture_atlas(2);
    seed_engrams(dir.path(), "w4003-a6", &atlas[..1], 1, &git_sha);
    let loc_dir = symbotree_daemon::engram_ledger::locus_dir(
        dir.path(),
        "w4003-a6",
        &atlas[1].h_node,
        atlas[1].node_id,
    );
    fs::create_dir_all(&loc_dir).unwrap();
    fs::write(
        loc_dir.join("HEAD.json"),
        r#"{"seq":1,"h_eps":"x","parent_h":"0"}"#,
    )
    .unwrap();
    fs::write(loc_dir.join("1.json"), "not-json{").unwrap();
    let report = replay_lambda_hot(&replay_req(dir.path(), "w4003-a6", &atlas));
    assert!(report.honesty.ok);
    assert!(report.honesty.never_reland);
    assert!(
        !report.honesty.locus_refuses.is_empty()
            || report
                .honesty
                .misses
                .iter()
                .any(|m| m.contains("corrupt") || m.contains("ledger")),
        "expected locus refuse, got {:?}",
        report.honesty
    );
}

/// A7: d-cap — locus with >8 seqs contributes at most 8.
#[test]
fn a7_d_cap_at_most_eight_summaries() {
    let dir = tempdir().unwrap();
    let git_sha = init_git_repo(dir.path());
    let atlas = fixture_atlas(1);
    seed_engrams(dir.path(), "w4003-a7", &atlas, 12, &git_sha);
    let loaded = load_last(dir.path(), "w4003-a7", &atlas[0].h_node, None, 8);
    assert!(loaded.records.len() <= 8);
    assert_eq!(loaded.records.len(), 8);
    let report = replay_lambda_hot(&replay_req(dir.path(), "w4003-a7", &atlas));
    let n = report
        .archetypes
        .iter()
        .find(|a| a.h_node == atlas[0].h_node)
        .map(|a| a.records.len())
        .unwrap_or(0);
    assert!(n <= 8);
    assert_eq!(n, 8);
}

/// A8: RAM bound O(md); no load_all API.
#[test]
fn a8_ram_bound_o_md_no_load_all() {
    let dir = tempdir().unwrap();
    let git_sha = init_git_repo(dir.path());
    let atlas = fixture_atlas(QUOTIENT_M);
    seed_engrams(dir.path(), "w4003-a8", &atlas, 8, &git_sha);
    let report = replay_lambda_hot(&replay_req(dir.path(), "w4003-a8", &atlas));
    assert!(report.honesty.records_loaded <= QUOTIENT_M * REPLAY_D);
    assert!(report.honesty.working_set_bound == QUOTIENT_M * REPLAY_D);
    let src = include_str!("../src/engram_replay.rs");
    let banned = ["load", "all"].join("_");
    assert!(!src.contains(&format!("fn {banned}(")));
}

/// A9: old evolve / WorldCommit reply without lambda_* still parses.
#[test]
fn a9_old_reply_without_lambda_fields_parses() {
    let old_evolve = json!({
        "ok": true,
        "mode": "evolve",
        "never_reland": true,
        "guidance": { "never_reland": true }
    });
    let parsed: LambdaHotHonesty =
        serde_json::from_value(old_evolve).expect("additive serde default");
    assert_eq!(parsed.lambda_hot_tokens, 0);
    assert!(parsed.never_reland);
    let old_commit = json!({
        "schema": "symbotree-world-commit-v1",
        "world_id": "w",
        "git_sha": "a".repeat(40),
        "H(S)": "b".repeat(64),
    });
    let commit: symbotree_daemon::world_commit::WorldCommit =
        serde_json::from_value(old_commit).expect("world-commit-v1 still loads");
    assert_eq!(commit.schema, "symbotree-world-commit-v1");
    assert!(commit.engrams_head.is_none());
}

/// A10: cross-tenant replay does not pull another tenant's ledger (leakage=0).
#[test]
fn a10_cross_tenant_replay_leakage_zero() {
    let dir = tempdir().unwrap();
    let git_sha = init_git_repo(dir.path());
    let atlas = fixture_atlas(2);
    seed_engrams(dir.path(), "tenant:alpha:w4003", &atlas, 2, &git_sha);
    let mut req = replay_req(dir.path(), "tenant:alpha:w4003", &atlas);
    req.caller_tenant_world = Some("tenant:beta:other");
    let report = replay_lambda_hot(&req);
    assert_eq!(report.honesty.cross_tenant_leakage, 0);
    assert_eq!(report.honesty.engrams_replayed, 0);
    assert_eq!(report.honesty.refuse_code.as_deref(), Some("cross_tenant"));
    let beta = replay_lambda_hot(&replay_req(dir.path(), "tenant:beta:other", &atlas));
    assert_eq!(beta.honesty.engrams_replayed, 0);
}

/// A11: 4002 dry_run still does not append (library law untouched).
#[test]
fn a11_dry_run_still_does_not_append() {
    let dir = tempdir().unwrap();
    let git_sha = init_git_repo(dir.path());
    let atlas = fixture_atlas(1);
    let mut req = admitted_req(
        dir.path(),
        "w4003-a11",
        "agent-A",
        &atlas[0].h_node,
        None,
        &git_sha,
        "hs",
        &atlas[0].path,
    );
    req.dry_run = true;
    let err = append_engram(&req).expect_err("dry_run must refuse append");
    assert!(!err.appended);
    let loaded = load_last(dir.path(), "w4003-a11", &atlas[0].h_node, None, 8);
    assert!(loaded.records.is_empty());
}

/// A12: node_id disambiguation — shared structural hash does not collapse chains.
#[test]
fn a12_node_id_two_sites_do_not_collapse() {
    let dir = tempdir().unwrap();
    let git_sha = init_git_repo(dir.path());
    let h = "aa".repeat(32);
    let mut a = fixture_atlas(1);
    a[0].h_node = h.clone();
    a[0].node_id = Some(1);
    a[0].body = super_body(0);
    let mut b = a[0].clone();
    b.node_id = Some(2);
    b.path = "crates/other.rs".into();
    b.body = super_body(1);
    seed_engrams(dir.path(), "w4003-a12", &[a[0].clone()], 3, &git_sha);
    seed_engrams(dir.path(), "w4003-a12", &[b.clone()], 5, &git_sha);
    let l1 = load_last(dir.path(), "w4003-a12", &h, Some(1), 8);
    let l2 = load_last(dir.path(), "w4003-a12", &h, Some(2), 8);
    assert_eq!(l1.records.len(), 3);
    assert_eq!(l2.records.len(), 5);
    let atlas = vec![a[0].clone(), b];
    let report = replay_lambda_hot(&replay_req(dir.path(), "w4003-a12", &atlas));
    let n1 = report
        .archetypes
        .iter()
        .filter(|x| x.node_id == Some(1))
        .map(|x| x.records.len())
        .sum::<usize>();
    let n2 = report
        .archetypes
        .iter()
        .filter(|x| x.node_id == Some(2))
        .map(|x| x.records.len())
        .sum::<usize>();
    assert!(
        n1 + n2 >= 3,
        "replay should not collapse node_id chains: n1={n1} n2={n2}"
    );
}

fn super_body(i: usize) -> String {
    symbotree_daemon::engram_replay::distinct_archetype_body(i)
}

/// Closed-form B1 reconfirm + attach does not rewrite clamp.
#[test]
fn b1_closed_form_and_attach_preserves_clamp_honesty() {
    assert_eq!(lambda_hot_budget_tokens(8, 8, 80), 5120);
    let lam = lambda_hot_budget_tokens(8, 8, 80);
    let hub = hub_hot_tokens(HUBS_LIVE, REPLAY_D, ENGRAM_E);
    assert!(lam <= RESPONSE_BUDGET_B);
    assert!(hub > RESPONSE_BUDGET_B);
    let dir = tempdir().unwrap();
    let atlas = fixture_atlas(QUOTIENT_M);
    let report = replay_lambda_hot(&replay_req(dir.path(), "w4003-b1", &atlas));
    let mut payload = json!({
        "ok": true,
        "mode": "evolve",
        "clamped": true,
        "context_loss": true,
        "guidance": { "never_reland": true },
    });
    attach_lambda_hot(&mut payload, &report, 100);
    assert_eq!(payload["clamped"], true);
    assert_eq!(payload["context_loss"], true);
    assert_eq!(payload["never_reland"], true);
    assert_eq!(payload["lambda_hot_ticket"], REPLAY_TICKET);
}

/// Selection is O(|H|) buckets, not a corpus scan (m≤8 from 13 hubs).
#[test]
fn select_from_thirteen_hubs_caps_at_m8() {
    let atlas = fixture_atlas(HUBS_LIVE);
    let (sel, _miss) = select_archetype_loci(&atlas, QUOTIENT_M, false);
    assert!(sel.len() <= QUOTIENT_M);
    assert!(!sel.is_empty());
}
