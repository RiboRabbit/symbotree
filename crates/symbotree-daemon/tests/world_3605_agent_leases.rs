//! WORLD-3605 integration: 2-agent disjoint vs overlapping lease fixture under LOAD=0.
//!
//! Proves W5: lease-violation refuse rate = 1 on out-of-lease / overlap / steal /
//! cross-tenant; disjoint admits both; 3603/3604 handoff still green after allowed
//! writes + fixture merge stamp.

#![cfg(test)]

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use symbotree_daemon::agent_leases::{
    acquire_lease, admit_write, gate_durable_mutator_write, now_epoch_secs, release_lease,
    AcquireLeaseOpts, LeaseRefuseReason, OverlapPolicy, AGENT_LEASE_TICKET, MODE_WRITE,
    SCOPE_CONTINENT, SCOPE_FILE,
};
use symbotree_daemon::platform::{PackContextRequest, DEFAULT_RESPONSE_BUDGET_TOKENS};
use symbotree_daemon::world::{
    complete_world_to_repo_after_merge, pack_context_land, WorldToRepoAfterMergeOpts,
};
use symbotree_daemon::world_commit::{
    commit_abs_path, load_world_commit, LoadOutcome, MATURITY_SHA256_PIN,
};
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
fn world_3605_two_agent_disjoint_vs_overlap_matrix() {
    let _load = std::env::var("LOAD").unwrap_or_else(|_| "0".into());
    assert_eq!(_load, "0", "integration under LOAD=0");

    let maturity_before =
        symbotree_daemon::online_plasticity::maturity_file_sha256().unwrap_or_default();
    let root = workspace_root();
    let cache_dir = tempdir().unwrap();
    let cache = cache_dir.path().join("w3605.db");
    let world_id = format!("tenant:alpha:w3605-{}", uuidish());

    let land = land_world(&world_id, &cache);
    assert_eq!(land["ok"], true);
    // COGARCH-3515: under CI pin SYMBOTREE_SIGMA_WEIGHTS_LOAD=0 the active
    // WeightSource is Fixed ⇒ cal_gate.passed=false (fail-closed updates).
    // Pin identity still echoes on expected_hash; default-on LOAD keeps Cal.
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
        let reason = land["plasticity"]["reason"].as_str().unwrap_or("");
        assert!(
            reason == "load0_pin" || reason == "plasticity_disabled",
            "unexpected plasticity reason under LOAD=0: {reason}"
        );
    } else {
        assert_eq!(land["plasticity"]["cal_gate"]["passed"], true);
    }
    assert_eq!(land["plasticity"]["mcp_tools_new"], 0);

    // Agent A: daemon continent write. Agent B: decoder continent write.
    let a = acquire_lease(
        &root,
        &world_id,
        AcquireLeaseOpts {
            agent_id: "agent-A".into(),
            scope: SCOPE_CONTINENT.into(),
            target: "symbotree-daemon".into(),
            mode: MODE_WRITE.into(),
            expires_at: None,
            overlap_policy: OverlapPolicy::Refuse,
            caller_tenant_world: Some("tenant:alpha:peer".into()),
        },
    )
    .unwrap();
    assert!(a.ok, "agent-A acquire: {:?}", a.refuse);

    let b = acquire_lease(
        &root,
        &world_id,
        AcquireLeaseOpts {
            agent_id: "agent-B".into(),
            scope: SCOPE_CONTINENT.into(),
            target: "symbotree-decoder".into(),
            mode: MODE_WRITE.into(),
            expires_at: None,
            overlap_policy: OverlapPolicy::Refuse,
            caller_tenant_world: Some("tenant:alpha:peer".into()),
        },
    )
    .unwrap();
    assert!(b.ok, "agent-B acquire: {:?}", b.refuse);

    let leases = load_world_commit(&root, &world_id).commit.unwrap().leases;
    assert!(leases.len() >= 2);

    // A2 disjoint admits.
    let now = now_epoch_secs();
    assert!(
        admit_write(
            &leases,
            "agent-A",
            "crates/symbotree-daemon/src/agent_leases.rs",
            now
        )
        .admitted
    );
    assert!(
        admit_write(
            &leases,
            "agent-B",
            "crates/symbotree-decoder/src/surgery.rs",
            now
        )
        .admitted
    );

    // A1/A3 out-of-lease / cross-scope refuse.
    let refuse_cross = admit_write(
        &leases,
        "agent-A",
        "crates/symbotree-decoder/src/surgery.rs",
        now,
    );
    assert!(!refuse_cross.admitted);
    assert_eq!(
        refuse_cross.reason,
        Some(LeaseRefuseReason::NoCoveringWriteLease)
    );

    // Overlapping file write acquire refuses.
    let overlap = acquire_lease(
        &root,
        &world_id,
        AcquireLeaseOpts {
            agent_id: "agent-C".into(),
            scope: SCOPE_FILE.into(),
            target: "crates/symbotree-daemon/src/agent_leases.rs".into(),
            mode: MODE_WRITE.into(),
            expires_at: None,
            overlap_policy: OverlapPolicy::Refuse,
            caller_tenant_world: Some("tenant:alpha:peer".into()),
        },
    )
    .unwrap();
    assert!(!overlap.ok);
    assert_eq!(overlap.refuse, Some(LeaseRefuseReason::OverlapRefuse));

    // A4 steal refuse.
    let steal = release_lease(
        &root,
        &world_id,
        "agent-B",
        SCOPE_CONTINENT,
        "symbotree-daemon",
        None,
        Some("tenant:alpha:peer"),
    )
    .unwrap();
    assert!(!steal.ok);
    assert_eq!(steal.refuse, Some(LeaseRefuseReason::StealAttempt));

    // A5 cross-tenant refuse; leakage=0.
    let xt = acquire_lease(
        &root,
        &world_id,
        AcquireLeaseOpts {
            agent_id: "spy".into(),
            scope: SCOPE_CONTINENT.into(),
            target: "symbotree-cache".into(),
            mode: MODE_WRITE.into(),
            expires_at: None,
            overlap_policy: OverlapPolicy::Refuse,
            caller_tenant_world: Some("tenant:beta:spy".into()),
        },
    )
    .unwrap();
    assert!(!xt.ok);
    assert_eq!(xt.refuse, Some(LeaseRefuseReason::CrossTenant));
    assert_eq!(xt.cross_tenant_leakage, 0);

    // Gate mutator: agent-A admitted on daemon path; agent-B refused there.
    assert!(gate_durable_mutator_write(
        &root,
        &world_id,
        "agent-A",
        "crates/symbotree-daemon/src/lib.rs",
        Some("tenant:alpha:peer"),
    )
    .unwrap()
    .is_none());
    let gated = gate_durable_mutator_write(
        &root,
        &world_id,
        "agent-B",
        "crates/symbotree-daemon/src/lib.rs",
        Some("tenant:alpha:peer"),
    )
    .unwrap()
    .expect("refuse envelope");
    assert_eq!(gated["ticket"], AGENT_LEASE_TICKET);
    assert_eq!(gated["lease_violation_refuse"], true);
    assert_eq!(gated["cross_tenant_leakage"], 0);

    // Simulate 50-task refuse rate on out-of-lease locus.
    let mut refuses = 0u32;
    for i in 0..50 {
        let d = admit_write(
            &leases,
            "agent-A",
            &format!("crates/symbotree-decoder/src/f{i}.rs"),
            now,
        );
        if !d.admitted {
            refuses += 1;
        }
    }
    assert_eq!(refuses, 50, "lease_violation_refuse_rate must be 1.0");

    // W4 handoff still works: stamp via complete_world_to_repo path after tip match.
    let status = cache_dir.path().join("promote-status.json");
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
            "detail": "WORLD-3605 fixture",
            "world_to_repo_applied": true,
            "sandbox_branch": "autonomy/heal-fixture",
            "pr_created": true,
            "false_promote_to_main": 0,
            "lease_stub": "agent-single:write:sandbox"
        })
        .to_string(),
    )
    .unwrap();

    // Tip already matches after land — handoff should sync with lag 0 and keep leases.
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
    assert!(handoff["lease_stub_record"].is_object() || handoff["world_to_repo"]["ok"] == true);
    let after = load_world_commit(&root, &world_id);
    assert!(matches!(after.outcome, LoadOutcome::MatchTip));
    assert!(!after.commit.as_ref().unwrap().leases.is_empty());

    let maturity_after =
        symbotree_daemon::online_plasticity::maturity_file_sha256().unwrap_or_default();
    assert_eq!(maturity_before, maturity_after);
    if !maturity_after.is_empty() {
        assert_eq!(maturity_after, MATURITY_SHA256_PIN);
    }

    // Cleanup world artifact.
    let _ = std::fs::remove_dir_all(commit_abs_path(&root, &world_id).parent().unwrap());
}
