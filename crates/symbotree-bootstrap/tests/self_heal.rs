//! AUTONOMY-1505 DoD: poisoned source fixture surgically healed with fidelity;
//! optimization candidate yields measurable improvement or H_current=H_cached
//! no-op halt; Stage-4 deny triggers DECODER-504 O(1) rollback; durable main
//! remains untouched.

use std::path::PathBuf;

use symbotree_bootstrap::{
    assert_self_heal_dod, build_self_heal_dod_queue, contains_poisoned_off_by_one,
    inject_micro_opt_fixture, inject_poisoned_bug_fixture, is_poisoned_bug_healed,
    run_self_heal_queue, HealClass, HealQueue, SelfHealOptions, POISONED_BUG_FIXTURE_PATH,
    POISONED_BUG_MARKER,
};
use symbotree_cache::AstCache;

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("workspace root")
}

#[test]
fn poisoned_fixture_is_buggy_before_heal() {
    let root = workspace_root();
    let source = std::fs::read_to_string(root.join(POISONED_BUG_FIXTURE_PATH)).unwrap();
    assert!(source.contains(POISONED_BUG_MARKER));
    assert!(contains_poisoned_off_by_one(&source));
    assert!(!is_poisoned_bug_healed(&source));
}

#[test]
fn surgical_heal_loop_meets_dod_without_mutating_main() {
    let root = workspace_root();
    let tmp = tempfile::tempdir().unwrap();
    let queue_path = tmp.path().join("heal-queue.json");
    let artifact_dir = tmp.path().join("artifacts");
    let durable = root.join(POISONED_BUG_FIXTURE_PATH);
    let before = std::fs::read(&durable).expect("read poisoned fixture");

    let queue = build_self_heal_dod_queue(&root, &queue_path).expect("dod queue");
    assert!(queue
        .items
        .iter()
        .any(|i| i.classification == HealClass::BugFix));
    assert!(queue
        .items
        .iter()
        .any(|i| i.classification == HealClass::PerformanceOptimize));

    let mut cache = AstCache::open_in_memory().unwrap();
    let options = SelfHealOptions {
        shadow_only: true,
        commit_durable: false,
        commit_cache: false,
        artifact_dir: Some(artifact_dir.clone()),
        persist_queue: true,
        ..SelfHealOptions::default()
    };
    let report = run_self_heal_queue(&root, &queue_path, &mut cache, &options).expect("self-heal");
    assert_self_heal_dod(&report).expect("DoD");

    let after = std::fs::read(&durable).expect("re-read poisoned fixture");
    assert_eq!(before, after, "durable main must remain byte-identical");
    assert!(report.durable_main_untouched);
    assert!(report.shadow_only);

    let bug = report
        .items
        .iter()
        .find(|r| r.healed && r.classification == HealClass::BugFix)
        .expect("healed bug item");
    assert!(bug.fidelity_outside_identical);
    assert!(bug.shadow.live_untouched);
    assert!(bug.shadow.durable_untouched);
    let artifact = bug.artifact_path.as_ref().expect("heal artifact");
    let healed = std::fs::read_to_string(artifact).expect("read artifact");
    assert!(is_poisoned_bug_healed(&healed) || healed.contains("heal_off_by_one"));

    let opt = report
        .items
        .iter()
        .find(|r| r.classification == HealClass::PerformanceOptimize)
        .expect("opt item");
    assert!(
        opt.optimized || opt.halted_on_hash_match,
        "opt must improve or noop-halt: {:?}",
        opt.detail
    );
}

#[test]
fn stage4_deny_rolls_back_without_main_mutation() {
    let root = workspace_root();
    let tmp = tempfile::tempdir().unwrap();
    let queue_path = tmp.path().join("heal-queue-rollback.json");
    let artifact_dir = tmp.path().join("artifacts");
    let durable = root.join(POISONED_BUG_FIXTURE_PATH);
    let before = std::fs::read(&durable).unwrap();

    let mut queue = HealQueue::empty(queue_path.display().to_string());
    inject_poisoned_bug_fixture(&mut queue, &root).unwrap();
    inject_micro_opt_fixture(&mut queue, &root).unwrap();
    symbotree_bootstrap::save_heal_queue(&queue, &queue_path).unwrap();

    let mut cache = AstCache::open_in_memory().unwrap();
    let options = SelfHealOptions {
        shadow_only: true,
        force_stage4_deny: true,
        artifact_dir: Some(artifact_dir),
        ..SelfHealOptions::default()
    };
    let report = run_self_heal_queue(&root, &queue_path, &mut cache, &options).expect("rollback");
    assert!(
        report.rolled_back >= 1,
        "expected Stage-4 rollback coverage: {}",
        report.detail
    );
    let rb = report
        .items
        .iter()
        .find(|r| r.rollback.is_some())
        .expect("rollback item");
    let summary = rb.rollback.as_ref().unwrap();
    assert!(summary.pointer_reset);
    assert!(summary.durable_untouched);
    assert!(summary.within_5ms);
    assert_eq!(std::fs::read(&durable).unwrap(), before);
}

#[test]
fn inject_helpers_enqueue_unique_items() {
    let root = workspace_root();
    let mut queue = HealQueue::empty("/tmp/self-heal-inject.json");
    let bug = inject_poisoned_bug_fixture(&mut queue, &root).unwrap();
    assert_eq!(bug.classification, HealClass::BugFix);
    assert_eq!(bug.path.as_deref(), Some(POISONED_BUG_FIXTURE_PATH));
    let opt = inject_micro_opt_fixture(&mut queue, &root).unwrap();
    assert_eq!(opt.classification, HealClass::PerformanceOptimize);
    assert_eq!(queue.len(), 2);
    let _ = inject_poisoned_bug_fixture(&mut queue, &root).unwrap();
    assert_eq!(queue.len(), 2);
    assert!(queue.rejected_noise >= 1);
}
