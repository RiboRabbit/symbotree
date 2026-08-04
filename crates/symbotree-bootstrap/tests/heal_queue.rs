//! AUTONOMY-1504 DoD: known-bug fixture enqueues heal item with component +
//! repro; synthetic soak/CI failure → queue item; benign noise does not
//! enqueue duplicates.

use std::path::PathBuf;

use serde_json::json;
use symbotree_bootstrap::{
    assert_heal_queue_dod, build_heal_queue_dod_demo, enqueue_unique, ingest_ci_report,
    ingest_soak_summary, ingest_telemetry_events, inject_known_bug_fixture, load_heal_queue,
    run_heal_queue_ingest, HealClass, HealIngestPaths, HealQueue, HealQueueOptions, HealSource,
    KNOWN_BUG_FIXTURE_PATH, KNOWN_BUG_MARKER,
};

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("workspace root")
}

#[test]
fn known_bug_fixture_enqueues_component_and_repro() {
    let root = workspace_root();
    let tmp = tempfile::tempdir().unwrap();
    let queue_path = tmp.path().join("heal-queue.json");
    let mut queue = HealQueue::empty(queue_path.display().to_string());

    let item = inject_known_bug_fixture(&mut queue, &root).expect("inject");
    assert_eq!(item.source, HealSource::BugFixture);
    assert_eq!(item.classification, HealClass::BugFix);
    assert_eq!(item.component, "bootstrap");
    assert_eq!(item.path.as_deref(), Some(KNOWN_BUG_FIXTURE_PATH));
    assert!(!item.reproduction.is_empty());
    assert!(item.detail.contains(KNOWN_BUG_MARKER));
    assert_eq!(queue.len(), 1);

    // Re-inject must not duplicate.
    let again = inject_known_bug_fixture(&mut queue, &root).expect("re-inject");
    assert_eq!(again.fingerprint, item.fingerprint);
    assert_eq!(queue.len(), 1);
    assert!(queue.rejected_noise >= 1);

    assert_heal_queue_dod(&queue).expect("DoD");
}

#[test]
fn synthetic_soak_and_ci_failure_enqueue() {
    let mut queue = HealQueue::empty("/tmp/heal-queue-test.json");
    let soak = json!({
        "ok": false,
        "exit_reason": "crash",
        "restart_count": 1,
        "inject_crash": true,
        "component": "daemon"
    });
    assert_eq!(ingest_soak_summary(&mut queue, &soak), 1);
    assert_eq!(queue.items[0].classification, HealClass::BugFix);

    let ci = json!({
        "flakes": [{
            "job": "ci.yml",
            "test": "parser_flaky",
            "component": "parser",
            "flaky": true,
            "passed": false,
            "detail": "flake"
        }]
    });
    assert_eq!(ingest_ci_report(&mut queue, &ci), 1);
    assert!(queue
        .items
        .iter()
        .any(|i| i.source == HealSource::CiFlake && i.component == "parser"));
}

#[test]
fn benign_noise_does_not_enqueue_duplicates() {
    let mut queue = HealQueue::empty("/tmp/heal-queue-noise.json");
    let soak_fail = json!({
        "ok": false,
        "exit_reason": "crash",
        "restart_count": 2,
        "inject_crash": true,
        "component": "daemon"
    });
    assert_eq!(ingest_soak_summary(&mut queue, &soak_fail), 1);
    // Same soak again → dedupe.
    assert_eq!(ingest_soak_summary(&mut queue, &soak_fail), 0);
    assert_eq!(queue.len(), 1);

    let benign_soak = json!({
        "ok": true,
        "exit_reason": "completed",
        "restart_count": 0,
        "inject_crash": false
    });
    assert_eq!(ingest_soak_summary(&mut queue, &benign_soak), 0);

    let benign_ci = json!({
        "flakes": [{
            "job": "ci.yml",
            "test": "ok",
            "flaky": false,
            "passed": true,
            "benign": true
        }]
    });
    assert_eq!(ingest_ci_report(&mut queue, &benign_ci), 0);

    let benign_telem = json!([{
        "kind": "ExecutionLatency",
        "spike": false,
        "detail": "noise"
    }]);
    assert_eq!(ingest_telemetry_events(&mut queue, &benign_telem), 0);
    assert_eq!(queue.len(), 1);
}

#[test]
fn local_ci_sample_fixture_ingests() {
    let root = workspace_root();
    let tmp = tempfile::tempdir().unwrap();
    let queue_path = tmp.path().join("heal-queue-local.json");
    let sample = root.join("samples/heal-queue/local_ci_failure_report.json");
    let paths = HealIngestPaths {
        local_ci_report: Some(sample),
        ..Default::default()
    };
    let queue = run_heal_queue_ingest(
        &root,
        &queue_path,
        &paths,
        false,
        &HealQueueOptions { persist: true },
    )
    .expect("local ci ingest");
    assert!(queue.len() >= 1);
    assert!(queue
        .items
        .iter()
        .any(|i| i.source == HealSource::CiFlake));
}

#[test]
fn sample_fixtures_build_durable_dod_queue() {
    let root = workspace_root();
    let tmp = tempfile::tempdir().unwrap();
    let queue_path = tmp.path().join("heal-queue.json");
    let queue = build_heal_queue_dod_demo(&root, &queue_path).expect("dod demo");
    assert_heal_queue_dod(&queue).expect("DoD");
    assert!(
        queue.len() >= 5,
        "expected multi-source items, got {}",
        queue.len()
    );
    assert!(queue
        .items
        .iter()
        .any(|i| i.classification == HealClass::BugFix));
    assert!(queue_path.is_file(), "queue must be durable on disk");

    let reloaded = load_heal_queue(&queue_path).expect("reload");
    assert_eq!(reloaded.len(), queue.len());

    // Full re-ingest of the same sources must not grow the queue.
    let samples = root.join("samples/heal-queue");
    let paths = HealIngestPaths {
        soak_summary: Some(samples.join("soak_failure_summary.json")),
        ci_report: Some(samples.join("ci_flake_report.json")),
        local_ci_report: None,
        sast_doc: Some(samples.join("sast_findings.json")),
        telemetry: Some(samples.join("telemetry_anomalies.jsonl")),
        test_report: Some(samples.join("failing_tests.json")),
    };
    let again = run_heal_queue_ingest(
        &root,
        &queue_path,
        &paths,
        true,
        &HealQueueOptions { persist: true },
    )
    .expect("re-ingest");
    assert_eq!(again.len(), queue.len());
}

#[test]
fn enqueue_unique_rejects_identical_fingerprint() {
    let mut queue = HealQueue::empty("/tmp/x.json");
    let root = workspace_root();
    let item = inject_known_bug_fixture(&mut queue, &root).unwrap();
    let dup = item.clone();
    assert!(!enqueue_unique(&mut queue, dup));
    assert_eq!(queue.len(), 1);
}
