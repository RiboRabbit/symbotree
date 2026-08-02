//! AUTONOMY-1506 DoD: dry-run plan-only; apply sandbox PR artifacts without
//! force-pushing main; CI regression rolls back cleanly; durable fixtures
//! remain untouched.

use std::path::PathBuf;

use symbotree_bootstrap::{
    assert_closed_loop_dod, check_ci_gate_surface, load_promote_status, run_closed_loop,
    ClosedLoopOptions, CLOSED_LOOP_TICKET, POISONED_BUG_FIXTURE_PATH, REQUIRED_CI_GATES,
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
    assert!(report.main_untouched);
    assert!(!report.force_push_main);
    assert!(
        report.ok,
        "regression dress rehearsal should ok via rollback"
    );
    assert_closed_loop_dod(&report).expect("rollback DoD");
    assert!(!sandbox.join("branches").join(&report.plan.branch).exists());
    assert_eq!(std::fs::read(&durable).unwrap(), before);
}
