//! AUTONOMY-1506 DoD: dry-run plan-only; apply sandbox PR artifacts without
//! force-pushing main; CI regression rolls back cleanly; durable fixtures
//! remain untouched.

use std::path::PathBuf;

use std::sync::Mutex;

use symbotree_bootstrap::{
    assert_closed_loop_dod, check_ci_gate_surface, corpus_fixture_only, evaluate_l5_promote,
    load_promote_status, resolve_l5_unlock, run_closed_loop, ArtifactMapping, ClosedLoopOptions,
    L5GateInput, L5UnlockStatus, CLOSED_LOOP_TICKET, L5_PROMOTE_TICKET, L5_UNLOCK_ARTIFACT_REL,
    L5_UNLOCK_ENV, L5_UNLOCK_ID, POISONED_BUG_FIXTURE_PATH, REQUIRED_CI_GATES,
};
use symbotree_cache::AstCache;

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("workspace root")
}

#[test]
fn ci_gate_surface_includes_fmt_clippy_test_sast() {
    let root = workspace_root();
    let gates = check_ci_gate_surface(&root).expect("ci gates");
    for required in REQUIRED_CI_GATES {
        assert!(
            gates.iter().any(|g| g == required),
            "missing gate {required}: {gates:?}"
        );
    }
}

#[test]
fn dry_run_produces_plan_only_without_mutating_main() {
    let root = workspace_root();
    let tmp = tempfile::tempdir().unwrap();
    let queue = tmp.path().join("heal-queue.json");
    let artifacts = tmp.path().join("heal-artifacts");
    let sandbox = tmp.path().join("sandbox");
    let durable = root.join(POISONED_BUG_FIXTURE_PATH);
    let before = std::fs::read(&durable).expect("poisoned fixture");

    let mut cache = AstCache::open_in_memory().unwrap();
    let options = ClosedLoopOptions {
        dry_run: true,
        apply: false,
        demo: true,
        queue: Some(queue),
        artifact_dir: Some(artifacts),
        sandbox_dir: Some(sandbox.clone()),
        force_regression: false,
        overseer_hooks: true,
        persist_status: true,
        ..ClosedLoopOptions::default()
    };
    let report = run_closed_loop(&root, &mut cache, &options).expect("closed-loop dry-run");
    assert_eq!(report.ticket, CLOSED_LOOP_TICKET);
    assert_eq!(report.mode, "dry-run");
    assert!(!report.force_push_main);
    assert!(report.main_untouched);
    assert!(!report.rolled_back);
    assert_eq!(report.false_promote_to_main, 0);
    assert!(
        !report.world_to_repo_applied,
        "dry-run must not claim World→Repo apply"
    );
    assert!(!report.pr_created);
    assert!(report.sandbox_branch.is_some());
    assert_eq!(
        report.lease_stub.as_deref(),
        Some(symbotree_bootstrap::DEFAULT_LEASE_STUB)
    );
    assert_closed_loop_dod(&report).expect("dry-run DoD");

    let plan_path = report.pr_artifact_path.expect("plan path");
    assert!(plan_path.ends_with("plan.json"));
    assert!(std::path::Path::new(&plan_path).is_file());
    // Dry-run must not materialize a branches/ tree.
    assert!(!sandbox.join("branches").exists());
    assert_eq!(std::fs::read(&durable).unwrap(), before);

    let status = load_promote_status(
        &root,
        Some(std::path::Path::new(report.status_path.as_ref().unwrap())),
    )
    .expect("status");
    assert_eq!(status.mode, "dry-run");
    assert!(status.ok);
}

#[test]
fn apply_sandbox_creates_pr_artifacts_without_force_pushing_main() {
    let root = workspace_root();
    let tmp = tempfile::tempdir().unwrap();
    let queue = tmp.path().join("heal-queue.json");
    let artifacts = tmp.path().join("heal-artifacts");
    let sandbox = tmp.path().join("sandbox");
    let durable = root.join(POISONED_BUG_FIXTURE_PATH);
    let before = std::fs::read(&durable).unwrap();

    let mut cache = AstCache::open_in_memory().unwrap();
    let options = ClosedLoopOptions {
        dry_run: false,
        apply: true,
        demo: true,
        queue: Some(queue),
        artifact_dir: Some(artifacts),
        sandbox_dir: Some(sandbox.clone()),
        force_regression: false,
        overseer_hooks: true,
        persist_status: true,
        ..ClosedLoopOptions::default()
    };
    let report = run_closed_loop(&root, &mut cache, &options).expect("closed-loop apply");
    assert_eq!(report.mode, "apply-sandbox");
    assert!(!report.force_push_main);
    assert!(report.main_untouched);
    assert!(!report.rolled_back);
    assert_eq!(report.false_promote_to_main, 0);
    assert!(
        report.world_to_repo_applied,
        "apply must stamp world_to_repo_applied"
    );
    assert!(report.pr_created);
    assert_eq!(
        report.sandbox_branch.as_deref(),
        Some(report.plan.branch.as_str())
    );
    assert_closed_loop_dod(&report).expect("apply DoD");

    let pr_meta = report.pr_artifact_path.expect("PR_METADATA");
    assert!(pr_meta.ends_with("PR_METADATA.json"));
    let meta: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&pr_meta).unwrap()).unwrap();
    assert_eq!(meta["base"], "main");
    assert_eq!(meta["force_push_main"], false);
    assert_eq!(meta["merge_blocked_on_regression"], true);
    assert!(sandbox.join("branches").join(&report.plan.branch).is_dir());
    assert!(report
        .overseer_artifact
        .as_ref()
        .is_some_and(|p| p.contains("compliance-hook.json")));
    assert_eq!(std::fs::read(&durable).unwrap(), before);
}

#[test]
fn apply_regression_rolls_back_cleanly() {
    let root = workspace_root();
    let tmp = tempfile::tempdir().unwrap();
    let queue = tmp.path().join("heal-queue.json");
    let artifacts = tmp.path().join("heal-artifacts");
    let sandbox = tmp.path().join("sandbox");
    let durable = root.join(POISONED_BUG_FIXTURE_PATH);
    let before = std::fs::read(&durable).unwrap();

    let mut cache = AstCache::open_in_memory().unwrap();
    let options = ClosedLoopOptions {
        dry_run: false,
        apply: true,
        demo: true,
        queue: Some(queue),
        artifact_dir: Some(artifacts),
        sandbox_dir: Some(sandbox.clone()),
        force_regression: true,
        overseer_hooks: true,
        persist_status: true,
        ..ClosedLoopOptions::default()
    };
    let report = run_closed_loop(&root, &mut cache, &options).expect("regression loop");
    assert!(report.rolled_back, "expected rollback: {}", report.detail);
    assert_eq!(
        report.force_regression_rollback_rate, 1.0,
        "AGENT-3709: force_regression rollback rate must be 1.0"
    );
    assert_eq!(
        report.escape_rate, 0.0,
        "AGENT-3709: escape_rate must stay 0 under fail-closed"
    );
    assert!(report.main_untouched);
    assert!(!report.force_push_main);
    assert_eq!(report.false_promote_to_main, 0);
    assert!(
        !report.world_to_repo_applied,
        "rollback must clear world_to_repo_applied"
    );
    assert!(!report.pr_created);
    assert!(
        report.ok,
        "regression dress rehearsal should ok via rollback"
    );
    assert_closed_loop_dod(&report).expect("rollback DoD");
    assert!(!sandbox.join("branches").join(&report.plan.branch).exists());
    assert_eq!(std::fs::read(&durable).unwrap(), before);
}

#[test]
fn dry_run_empty_queue_is_soft_ok_without_status_claim() {
    let root = workspace_root();
    let tmp = tempfile::tempdir().unwrap();
    // Missing path → load_heal_queue synthesizes an empty queue.
    let queue = tmp.path().join("does-not-exist-yet.json");
    let mut cache = AstCache::open_in_memory().unwrap();
    let options = ClosedLoopOptions {
        dry_run: true,
        apply: false,
        demo: false,
        queue: Some(queue),
        artifact_dir: Some(tmp.path().join("artifacts")),
        sandbox_dir: Some(tmp.path().join("sandbox")),
        force_regression: false,
        overseer_hooks: false,
        persist_status: false,
        ..ClosedLoopOptions::default()
    };
    let report = run_closed_loop(&root, &mut cache, &options).expect("empty dry-run");
    assert!(report.ok, "empty dry-run should soft-ok: {}", report.detail);
    assert!(report.main_untouched);
    assert!(
        report.status_path.is_none(),
        "must not claim unpersisted status"
    );
    assert!(
        report.stages.iter().any(|s| s.name == "queue" && s.skipped),
        "queue stage should be skipped for empty dry-run"
    );
    assert!(
        report.ci_discovery.ci_discovery_ok,
        "LIVE-0009: empty dry-run still discovers CI gates"
    );
    assert!(!report.ci_discovery.world_to_repo_applied);
    assert!(!report.ci_discovery.promote_ready);
    assert_eq!(
        report.ci_discovery.ci_discovery_claim_bound,
        symbotree_bootstrap::CI_DISCOVERY_CLAIM_BOUND
    );
    for required in REQUIRED_CI_GATES {
        assert!(
            report.ci_discovery.ci_gates.iter().any(|g| g == required),
            "missing ci_discovery gate {required}"
        );
    }
}

#[test]
fn persist_status_false_omits_status_path_even_when_demo_ok() {
    let root = workspace_root();
    let tmp = tempfile::tempdir().unwrap();
    let status_probe = tmp.path().join("promote-status.json");
    let mut cache = AstCache::open_in_memory().unwrap();
    let options = ClosedLoopOptions {
        dry_run: true,
        apply: false,
        demo: true,
        queue: Some(tmp.path().join("heal-queue.json")),
        artifact_dir: Some(tmp.path().join("artifacts")),
        sandbox_dir: Some(tmp.path().join("sandbox")),
        force_regression: false,
        overseer_hooks: false,
        persist_status: false,
        ..ClosedLoopOptions::default()
    };
    let report = run_closed_loop(&root, &mut cache, &options).expect("demo dry-run");
    assert!(report.ok);
    assert!(report.status_path.is_none());
    assert!(
        !status_probe.is_file(),
        "persist_status=false must not write a durable status file"
    );
}

/// LIVE-0009: k≥3 dry-runs under LOAD=0 yield identical ci_gates + CiDisc honesty.
#[test]
fn live_0009_ci_discovery_deterministic_across_k_dry_runs() {
    let root = workspace_root();
    let mut cache = AstCache::open_in_memory().unwrap();
    let mut gate_sets: Vec<Vec<String>> = Vec::new();
    for i in 0..3 {
        let tmp = tempfile::tempdir().unwrap();
        let options = ClosedLoopOptions {
            dry_run: true,
            apply: false,
            demo: false,
            queue: Some(tmp.path().join(format!("heal-queue-{i}.json"))),
            artifact_dir: Some(tmp.path().join("artifacts")),
            sandbox_dir: Some(tmp.path().join("sandbox")),
            force_regression: false,
            overseer_hooks: false,
            persist_status: false,
            ..ClosedLoopOptions::default()
        };
        let report = run_closed_loop(&root, &mut cache, &options).expect("dry-run");
        assert!(report.ok, "dry-run {i}: {}", report.detail);
        assert!(report.ci_discovery.ci_discovery_ok);
        assert_eq!(
            report.ci_discovery.ticket,
            symbotree_bootstrap::CI_DISCOVERY_TICKET
        );
        assert_eq!(
            report.ci_discovery.ci_discovery_claim_bound,
            symbotree_bootstrap::CI_DISCOVERY_CLAIM_BOUND
        );
        assert!(!report.ci_discovery.world_to_repo_applied);
        assert!(!report.ci_discovery.promote_ready);
        assert_eq!(report.ci_discovery.workflows_scanned, 3);
        assert_eq!(report.ci_discovery.complexity.discover, "O(|W|)");
        assert_eq!(report.ci_discovery.complexity.full_repo_pack, "refused");
        assert!(!report.world_to_repo_applied);
        assert_eq!(report.false_promote_to_main, 0);
        gate_sets.push(report.ci_discovery.ci_gates.clone());
    }
    assert_eq!(gate_sets[0], gate_sets[1]);
    assert_eq!(gate_sets[1], gate_sets[2]);
    for required in REQUIRED_CI_GATES {
        assert!(
            gate_sets[0].iter().any(|g| g == required),
            "stable gate set missing {required}: {:?}",
            gate_sets[0]
        );
    }
}

/// LIVE-0009: missing workflows → ci_discovery_ok=false (no invented green / promote).
#[test]
fn live_0009_ci_discovery_fails_closed_without_workflows() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    // Minimal tree without .github/workflows — discovery must fail closed.
    std::fs::create_dir_all(root.join(".symbotree")).unwrap();
    let mut cache = AstCache::open_in_memory().unwrap();
    let options = ClosedLoopOptions {
        dry_run: true,
        apply: false,
        demo: false,
        queue: Some(root.join("heal-queue.json")),
        artifact_dir: Some(root.join("artifacts")),
        sandbox_dir: Some(root.join("sandbox")),
        force_regression: false,
        overseer_hooks: false,
        persist_status: false,
        ..ClosedLoopOptions::default()
    };
    let report = run_closed_loop(root, &mut cache, &options).expect("blocked report");
    assert!(!report.ok);
    assert!(!report.ci_discovery.ci_discovery_ok);
    assert!(report.ci_discovery.ci_gates.is_empty());
    assert!(!report.ci_discovery.world_to_repo_applied);
    assert!(!report.ci_discovery.promote_ready);
    assert!(!report.world_to_repo_applied);
    assert_eq!(report.false_promote_to_main, 0);
    assert_eq!(
        report.ci_discovery.ci_discovery_claim_bound,
        symbotree_bootstrap::CI_DISCOVERY_CLAIM_BOUND
    );
}

/// LIVE-0009: default CiDisc honesty never invents green (serde fail-closed).
#[test]
fn live_0009_ci_discovery_default_is_fail_closed() {
    let d = symbotree_bootstrap::CiDiscoveryHonesty::default();
    assert!(!d.ci_discovery_ok);
    assert!(d.ci_gates.is_empty());
    assert!(!d.world_to_repo_applied);
    assert!(!d.promote_ready);
    assert_eq!(
        d.ci_discovery_claim_bound,
        symbotree_bootstrap::CI_DISCOVERY_CLAIM_BOUND
    );
}

static L5_ENV_LOCK: Mutex<()> = Mutex::new(());

fn clear_l5_unlock_env() {
    std::env::remove_var(L5_UNLOCK_ENV);
}

#[test]
fn agent_3710_evaluate_l5_conjunction_and_falsifiers() {
    let green = L5GateInput {
        unlock_present: true,
        verify_bundle_ok: true,
        ci_green: true,
        lease_ok: true,
        overseer_ok: true,
        fixture_only: false,
        apply: true,
        rolled_back: false,
        force_regression: false,
        main_untouched: true,
        false_promote_to_main: 0,
    };
    let ok = evaluate_l5_promote(&green);
    assert!(ok.promote_ready);
    assert!(ok.refuse_code.is_none());

    let mut absent = green.clone();
    absent.unlock_present = false;
    let d = evaluate_l5_promote(&absent);
    assert!(!d.promote_ready);
    assert_eq!(d.refuse_code, Some("l5_unlock_absent"));

    let mut fixture = green.clone();
    fixture.fixture_only = true;
    let d = evaluate_l5_promote(&fixture);
    assert!(!d.promote_ready);
    assert_eq!(d.refuse_code, Some("l5_fixture_only"));

    let mut dry = green.clone();
    dry.apply = false;
    assert!(!evaluate_l5_promote(&dry).promote_ready);

    let mut reg = green.clone();
    reg.force_regression = true;
    assert_eq!(
        evaluate_l5_promote(&reg).refuse_code,
        Some("l5_force_regression_or_rollback")
    );

    let mut verify = green.clone();
    verify.verify_bundle_ok = false;
    assert_eq!(
        evaluate_l5_promote(&verify).refuse_code,
        Some("l5_verify_bundle_not_ok")
    );
}

#[test]
fn agent_3710_unlock_absent_refuses_promote_ready_on_demo_apply() {
    let _g = L5_ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    clear_l5_unlock_env();
    let root = workspace_root();
    // Ensure no unlock artifact at workspace root affects this test.
    let art = root.join(L5_UNLOCK_ARTIFACT_REL);
    let _had_art = art.is_file();
    // Do not delete repo artifact if someone added one; prefer env-clear + assert via resolve.
    let unlock = resolve_l5_unlock(&root);
    // If a local grant file exists, skip unlock-absent path but still assert fixture refuse below.
    let tmp = tempfile::tempdir().unwrap();
    let queue = tmp.path().join("heal-queue.json");
    let artifacts = tmp.path().join("heal-artifacts");
    let sandbox = tmp.path().join("sandbox");
    let mut cache = AstCache::open_in_memory().unwrap();
    let options = ClosedLoopOptions {
        dry_run: false,
        apply: true,
        demo: true,
        queue: Some(queue),
        artifact_dir: Some(artifacts),
        sandbox_dir: Some(sandbox),
        force_regression: false,
        overseer_hooks: true,
        persist_status: true,
        ..ClosedLoopOptions::default()
    };
    let report = run_closed_loop(&root, &mut cache, &options).expect("apply");
    assert_eq!(report.false_promote_to_main, 0);
    assert!(report.main_untouched);
    assert!(!report.force_push_main);
    assert!(!report.promote_ready);
    assert!(report.fixture_only);
    if !unlock.is_present() {
        assert!(!report.l5_unlock_present);
        assert_eq!(report.l5_refuse_code.as_deref(), Some("l5_unlock_absent"));
    } else {
        // Unlock present locally still cannot promote fixture-only demo.
        assert_eq!(report.l5_refuse_code.as_deref(), Some("l5_fixture_only"));
    }
    assert_eq!(report.l5_unlock_id, L5_UNLOCK_ID);
}

#[test]
fn agent_3710_unlock_present_fixture_only_still_refuses() {
    let _g = L5_ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    clear_l5_unlock_env();
    std::env::set_var(L5_UNLOCK_ENV, "granted");
    let root = workspace_root();
    let tmp = tempfile::tempdir().unwrap();
    let queue = tmp.path().join("heal-queue.json");
    let artifacts = tmp.path().join("heal-artifacts");
    let sandbox = tmp.path().join("sandbox");
    let mut cache = AstCache::open_in_memory().unwrap();
    let options = ClosedLoopOptions {
        dry_run: false,
        apply: true,
        demo: true,
        queue: Some(queue),
        artifact_dir: Some(artifacts),
        sandbox_dir: Some(sandbox),
        force_regression: false,
        overseer_hooks: true,
        persist_status: true,
        ..ClosedLoopOptions::default()
    };
    let report = run_closed_loop(&root, &mut cache, &options).expect("apply");
    assert!(report.l5_unlock_present);
    assert!(report.fixture_only);
    assert!(!report.promote_ready);
    assert_eq!(report.l5_refuse_code.as_deref(), Some("l5_fixture_only"));
    assert_eq!(report.false_promote_to_main, 0);
    clear_l5_unlock_env();
}

#[test]
fn agent_3710_unlock_present_non_fixture_sets_promote_ready() {
    let _g = L5_ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    clear_l5_unlock_env();
    std::env::set_var(L5_UNLOCK_ENV, "granted");
    let root = workspace_root();
    let tmp = tempfile::tempdir().unwrap();
    let queue = tmp.path().join("heal-queue.json");
    // Non-empty queue so apply path proceeds with skip_heal.
    std::fs::write(
        &queue,
        r#"{"ticket":"AUTONOMY-1504","schema_version":1,"queue_path":"heal-queue.json","items":[{"id":"l5-1","fingerprint":"l5-1-fp","classification":"bug_fix","source":"bug_fixture","component":"daemon","title":"l5","detail":"non-fixture","reproduction":[],"path":"src/l5_non_fixture_handler.rs","severity":"medium","status":"open","enqueued_at":"2026-08-12T00:00:00Z"}],"rejected_noise":0,"ok":true,"detail":"l5 non-fixture queue"}"#,
    )
    .unwrap();
    let artifacts = tmp.path().join("heal-artifacts");
    std::fs::create_dir_all(&artifacts).unwrap();
    let artifact = artifacts.join("l5_non_fixture_handler.rs");
    std::fs::write(&artifact, "fn healed() {}\n").unwrap();
    let sandbox = tmp.path().join("sandbox");
    let status = tmp.path().join("promote-status.json");
    // Persist status under tmp by using sandbox parent — closed_loop writes to root/.symbotree.
    // We assert on the report fields directly (persist to workspace is ok; status is overwritten).
    let mut cache = AstCache::open_in_memory().unwrap();
    let options = ClosedLoopOptions {
        dry_run: false,
        apply: true,
        demo: false,
        queue: Some(queue),
        artifact_dir: Some(artifacts),
        sandbox_dir: Some(sandbox.clone()),
        skip_heal: true,
        force_regression: false,
        overseer_hooks: true,
        persist_status: false,
        promote_mappings: Some(vec![ArtifactMapping {
            item_id: "l5-1".into(),
            source_path: "src/l5_non_fixture_handler.rs".into(),
            artifact_path: artifact.display().to_string(),
        }]),
        ..ClosedLoopOptions::default()
    };
    assert!(!corpus_fixture_only(
        false,
        options.promote_mappings.as_ref().unwrap()
    ));
    let report = run_closed_loop(&root, &mut cache, &options).expect("l5 apply");
    assert!(report.ok, "{}", report.detail);
    assert!(report.l5_unlock_present);
    assert!(!report.fixture_only);
    assert!(report.ci_green);
    assert!(report.overseer_ok);
    assert!(report.verify_bundle_ok);
    assert!(report.promote_ready, "refuse={:?}", report.l5_refuse_code);
    assert!(report.human_merge_artifact.is_some());
    assert_eq!(report.false_promote_to_main, 0);
    assert!(report.main_untouched);
    assert!(!report.force_push_main);
    assert!(!report.world_to_repo_applied || report.pr_created);
    // Human merge artifact exists under sandbox branch.
    let merge = sandbox
        .join("branches")
        .join(&report.plan.branch)
        .join("HUMAN_MERGE.json");
    assert!(merge.is_file(), "missing {}", merge.display());
    let merge_json: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&merge).unwrap()).unwrap();
    assert_eq!(merge_json["auto_merge"], false);
    assert_eq!(merge_json["ticket"], L5_PROMOTE_TICKET);
    let _ = status;
    clear_l5_unlock_env();
}

#[test]
fn agent_3710_force_regression_never_promote_ready() {
    let _g = L5_ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    clear_l5_unlock_env();
    std::env::set_var(L5_UNLOCK_ENV, "granted");
    let root = workspace_root();
    let tmp = tempfile::tempdir().unwrap();
    let queue = tmp.path().join("heal-queue.json");
    let artifacts = tmp.path().join("heal-artifacts");
    let sandbox = tmp.path().join("sandbox");
    let mut cache = AstCache::open_in_memory().unwrap();
    let options = ClosedLoopOptions {
        dry_run: false,
        apply: true,
        demo: true,
        queue: Some(queue),
        artifact_dir: Some(artifacts),
        sandbox_dir: Some(sandbox),
        force_regression: true,
        overseer_hooks: true,
        persist_status: false,
        ..ClosedLoopOptions::default()
    };
    let report = run_closed_loop(&root, &mut cache, &options).expect("regression");
    assert!(report.rolled_back);
    assert_eq!(report.force_regression_rollback_rate, 1.0);
    assert!(!report.promote_ready);
    assert_eq!(report.false_promote_to_main, 0);
    clear_l5_unlock_env();
}

#[test]
fn agent_3710_unlock_artifact_file_grants() {
    let _g = L5_ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    clear_l5_unlock_env();
    let tmp = tempfile::tempdir().unwrap();
    let art_dir = tmp.path().join(".symbotree");
    std::fs::create_dir_all(&art_dir).unwrap();
    std::fs::write(
        art_dir.join("human_unlock_3710_l5.json"),
        format!(
            r#"{{"unlock_id":"{L5_UNLOCK_ID}","granted":true,"status":"granted","authority":"product_owner","granted_at":"2026-08-12T18:32:00Z"}}"#
        ),
    )
    .unwrap();
    let u = resolve_l5_unlock(tmp.path());
    assert!(u.is_present());
    assert!(matches!(u, L5UnlockStatus::Present { .. }));
}

#[test]
fn agent_3710_dry_run_never_promote_ready_even_with_unlock() {
    let _g = L5_ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    clear_l5_unlock_env();
    std::env::set_var(L5_UNLOCK_ENV, "granted");
    let root = workspace_root();
    let tmp = tempfile::tempdir().unwrap();
    let mut cache = AstCache::open_in_memory().unwrap();
    let options = ClosedLoopOptions {
        dry_run: true,
        apply: false,
        demo: true,
        queue: Some(tmp.path().join("q.json")),
        artifact_dir: Some(tmp.path().join("a")),
        sandbox_dir: Some(tmp.path().join("s")),
        persist_status: false,
        ..ClosedLoopOptions::default()
    };
    let report = run_closed_loop(&root, &mut cache, &options).expect("dry");
    assert!(report.l5_unlock_present);
    assert!(!report.promote_ready);
    assert_eq!(report.false_promote_to_main, 0);
    clear_l5_unlock_env();
}
