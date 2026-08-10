//! WORLD-3606 integration: K∈{2,4} disjoint vs overlapping assignment under LOAD=0.
//!
//! Proves W6 speedup + J gates under stated fixture assumptions; overlap refuse
//! at plan time + 3605 acquire path; straggler honesty; W5/W4 non-regress handoff.

#![cfg(test)]

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use symbotree_daemon::agent_leases::{
    admit_write, gate_durable_mutator_write, now_epoch_secs, LeaseRefuseReason, AGENT_LEASE_TICKET,
};
use symbotree_daemon::platform::{PackContextRequest, DEFAULT_RESPONSE_BUDGET_TOKENS};
use symbotree_daemon::task_orchestrator::{
    apply_overlapping_plan_expect_refuse, apply_plan, evaluate_coordination,
    fixture_continent_scores, plan_disjoint_assignments, plan_overlapping_assignment,
    ORCHESTRATOR_TICKET, SPEEDUP_EFFICIENCY, SUPPORTED_K,
};
use symbotree_daemon::world::{
    complete_world_to_repo_after_merge, pack_context_land, WorldToRepoAfterMergeOpts,
};
use symbotree_daemon::world_commit::{load_world_commit, MATURITY_SHA256_PIN};
use tempfile::tempdir;

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("workspace root")
}

fn uuidish() -> u64 {
    static N: AtomicU64 = AtomicU64::new(1);
    let t = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    t ^ N.fetch_add(1, Ordering::Relaxed).wrapping_mul(0x9E37_79B9)
}

fn land_world(world_id: &str, cache: &Path) -> serde_json::Value {
    let root = workspace_root();
    let req = PackContextRequest {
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
    };
    pack_context_land(&req).expect("land")
}

#[test]
fn world_3606_k_agent_orchestrator_matrix() {
    let _load = std::env::var("LOAD").unwrap_or_else(|_| "0".into());
    assert_eq!(_load, "0", "integration under LOAD=0");

    let maturity_before =
        symbotree_daemon::online_plasticity::maturity_file_sha256().unwrap_or_default();
    if !maturity_before.is_empty() {
        assert_eq!(
            maturity_before, MATURITY_SHA256_PIN,
            "maturity pin must match {MATURITY_SHA256_PIN}"
        );
    }

    let root = workspace_root();
    let cache_dir = tempdir().unwrap();
    let cache = cache_dir.path().join("w3606.db");

    // Shared overlap world: plan-time + acquire-time refuse.
    {
        let world_id = format!("tenant:alpha:w3606-ov-{}", uuidish());
        let land = land_world(&world_id, &cache);
        assert_eq!(land["ok"], true);
        assert_eq!(land["plasticity"]["mcp_tools_new"], 0);

        let overlap_plan = plan_overlapping_assignment("symbotree-daemon", "ov");
        assert!(!overlap_plan.ok);
        assert!(overlap_plan.overlap_refuse);
        assert_eq!(overlap_plan.honesty["overlap_assignment_refuse"], true);
        assert_eq!(overlap_plan.honesty["ticket"], ORCHESTRATOR_TICKET);

        let overlap_apply = apply_overlapping_plan_expect_refuse(
            &root,
            &world_id,
            "symbotree-parser",
            "ov",
            Some("tenant:alpha:peer"),
        );
        assert!(!overlap_apply.ok);
        assert!(overlap_apply.overlap_refuse);
        assert_eq!(overlap_apply.honesty["acquire_time_refuse"], true);

        let _ = std::fs::remove_dir_all(
            symbotree_daemon::world_commit::commit_abs_path(&root, &world_id)
                .parent()
                .unwrap(),
        );
    }

    for &k in &SUPPORTED_K {
        let world_id = format!("tenant:alpha:w3606-k{k}-{}", uuidish());
        let land = land_world(&world_id, &cache);
        assert_eq!(land["ok"], true);
        // COGARCH-3515: CI pin SYMBOTREE_SIGMA_WEIGHTS_LOAD=0 ⇒ Fixed source ⇒
        // cal_gate.passed=false; expected_hash still echoes the maturity pin.
        let sigma_load = std::env::var("SYMBOTREE_SIGMA_WEIGHTS_LOAD").unwrap_or_default();
        let load0_pin = matches!(
            sigma_load.trim().to_ascii_lowercase().as_str(),
            "0" | "false" | "no" | "off"
        );
        assert_eq!(
            land["plasticity"]["cal_gate"]["expected_hash"],
            "57319b315ba20d4fe6f2178dae4e0cbab68f4ce60e3ae92dbd416dc23de5a740"
        );
        if load0_pin {
            assert_eq!(land["plasticity"]["cal_gate"]["passed"], false);
        } else {
            assert_eq!(land["plasticity"]["cal_gate"]["passed"], true);
        }
        assert_eq!(land["plasticity"]["mcp_tools_new"], 0);
        let prior_h_s = land["H(S)"].as_str().unwrap().to_string();

        let scores = fixture_continent_scores(k);
        let plan = plan_disjoint_assignments(&scores, k, &format!("k{k}"));
        assert!(plan.ok, "K={k} plan: {:?}", plan.refuse_reason);
        assert_eq!(plan.assignments.len(), k);
        assert_eq!(plan.complexity.assignment, "O(C log C)");
        assert_eq!(plan.complexity.full_repo_pack, "refused");

        let apply = apply_plan(&root, &world_id, &plan, Some("tenant:alpha:peer"));
        assert!(apply.ok, "K={k} apply: {:?}", apply.refuse_reason);
        assert_eq!(apply.acquired.len(), k);
        assert_eq!(apply.cross_tenant_leakage, 0);

        // A1: disjoint admits on own continent paths.
        let leases = load_world_commit(&root, &world_id).commit.unwrap().leases;
        let now = now_epoch_secs();
        for a in &plan.assignments {
            let locus = format!("crates/{}/src/lib.rs", a.target);
            let d = admit_write(&leases, &a.agent_id, &locus, now);
            assert!(d.admitted, "K={k} {} should admit on {}", a.agent_id, locus);
        }

        // W5 non-regress: out-of-lease refuse.
        let foreign = admit_write(
            &leases,
            &plan.assignments[0].agent_id,
            "crates/symbotree-sast/src/lib.rs",
            now,
        );
        assert!(!foreign.admitted);
        assert_eq!(
            foreign.reason,
            Some(LeaseRefuseReason::NoCoveringWriteLease)
        );

        // Gate: covering agent admits; other agent refuses on first lease locus.
        let locus0 = format!("crates/{}/src/lib.rs", plan.assignments[0].target);
        assert!(gate_durable_mutator_write(
            &root,
            &world_id,
            &plan.assignments[0].agent_id,
            &locus0,
            Some("tenant:alpha:peer"),
        )
        .unwrap()
        .is_none());
        if k >= 2 {
            let gated = gate_durable_mutator_write(
                &root,
                &world_id,
                &plan.assignments[1].agent_id,
                &locus0,
                Some("tenant:alpha:peer"),
            )
            .unwrap()
            .expect("refuse envelope");
            assert_eq!(gated["ticket"], AGENT_LEASE_TICKET);
            assert_eq!(gated["lease_violation_refuse"], true);
            assert_eq!(gated["cross_tenant_leakage"], 0);
        }

        // A3/A4/A5/A6: wall-clock + J + straggler under stated assumptions.
        let report = evaluate_coordination(
            &plan,
            Some(&format!("k{k}-1")),
            2.0,
            Some(&prior_h_s),
            Some(&root),
            Some(&world_id),
        );
        assert!(report.straggler_recorded);
        assert!(!report.straggler_corrupted_other_leases);
        assert!(!report.h_s_corrupted);
        assert!(
            report.speedup_ok,
            "K={k}: wall={} bound={} solo={} eff={}",
            report.wall_clock_leased,
            report.wall_clock_bound,
            report.wall_clock_solo,
            SPEEDUP_EFFICIENCY
        );
        assert!(report.j_own_lease_ok);
        assert!(
            report.j_vs_naive_ok,
            "K={k}: J reduction {} < 0.20",
            report.j_vs_naive_reduction
        );
        assert_eq!(report.lease_violation_refuse_rate, 1.0);
        assert_eq!(report.cross_tenant_leakage, 0);
        assert_eq!(report.honesty["ticket"], ORCHESTRATOR_TICKET);
        assert_eq!(report.honesty["multi_host_claimed"], false);

        // W4 handoff still green after allowed writes + fixture merge stamp.
        let status = cache_dir.path().join(format!("promote-status-k{k}.json"));
        std::fs::write(
            &status,
            serde_json::json!({
                "ticket": "AUTONOMY-1506",
                "mode": "apply-sandbox",
                "branch": "autonomy/heal-fixture",
                "ok": true,
                "rolled_back": false,
                "main_untouched": true,
                "force_push_main": false,
                "pr_artifact_path": ".symbotree/closed-loop-sandbox/PR_METADATA.json",
                "sandbox_path": ".symbotree/closed-loop-sandbox",
                "detail": "WORLD-3606 fixture",
                "world_to_repo_applied": true,
                "sandbox_branch": "autonomy/heal-fixture",
                "pr_created": true,
                "false_promote_to_main": 0,
                "lease_stub": "agent-single:write:sandbox"
            })
            .to_string(),
        )
        .unwrap();

        let handoff = complete_world_to_repo_after_merge(WorldToRepoAfterMergeOpts {
            world_id: world_id.clone(),
            root: Some(root.clone()),
            cache: Some(cache.clone()),
            budget_tokens: Some(DEFAULT_RESPONSE_BUDGET_TOKENS),
            threshold: Some(90.0),
            focus: vec![],
            promote_status: Some(status),
            agent_id: Some("agent-single".into()),
            lease_scope: Some("sandbox".into()),
            lease_target: Some("sandbox-pr".into()),
            require_promote_honesty: true,
        })
        .expect("handoff");
        assert_eq!(handoff["world_to_repo"]["main_untouched"], true);
        assert_eq!(handoff["world_to_repo"]["false_promote_to_main"], 0);
        assert_eq!(handoff["world_to_repo"]["mcp_tools_new"], 0);

        let _ = std::fs::remove_dir_all(
            symbotree_daemon::world_commit::commit_abs_path(&root, &world_id)
                .parent()
                .unwrap(),
        );
    }

    let maturity_after =
        symbotree_daemon::online_plasticity::maturity_file_sha256().unwrap_or_default();
    assert_eq!(maturity_before, maturity_after);
    if !maturity_after.is_empty() {
        assert_eq!(maturity_after, MATURITY_SHA256_PIN);
    }
}
