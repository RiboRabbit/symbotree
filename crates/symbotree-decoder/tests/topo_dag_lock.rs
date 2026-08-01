//! DECODER-503 DoD: Topological DAG Locking for Concurrent Edits.
//!
//! Simulate a same-millisecond race: one agent deletes a function while
//! another alters a parameter inside that function. Assert the topological
//! lock forces children-before-parents processing and the tree stays
//! syntactically valid (no corruption / no panic).

use std::path::PathBuf;
use std::sync::{Arc, Barrier};
use std::thread;
use std::time::Duration;
use symbotree_core::{Language, SurgeryIntent, SurgeryOp};
use symbotree_decoder::{
    apply_surgery, apply_surgery_concurrent, apply_surgery_same_millisecond_race,
    find_named_subtree, find_parameter_under, nest_relation, reorder_intents_topologically,
    resolve_batch_dag_refs, resolve_concurrent_race, schedule_topological, ConcurrentIntent,
    ConflictPolicy, DagLockManager, NestRelation, SharedTopoGate,
};
use symbotree_parser::parse_source;

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("workspace root")
}

fn race_fixture() -> (String, String) {
    let path = workspace_root().join("samples/intent/concurrent_race.c");
    let source = std::fs::read_to_string(&path).expect("read concurrent_race.c");
    (path.to_string_lossy().into_owned(), source)
}

fn parent_and_child(
    source: &str,
    path: &str,
) -> (symbotree_core::AstNode, symbotree_core::AstNode) {
    let parsed = parse_source(path, source, Language::Cpp).unwrap();
    let parent = find_named_subtree(&parsed.root, source, "RaceTarget")
        .expect("RaceTarget function")
        .clone();
    let child = find_parameter_under(&parent, source, "user_id")
        .expect("user_id parameter under RaceTarget")
        .clone();
    assert_eq!(parent.kind, "function_definition");
    assert!(
        parent.start_byte <= child.start_byte && child.end_byte <= parent.end_byte,
        "child must nest inside parent"
    );
    (parent, child)
}

#[test]
fn topo_schedule_forces_child_before_parent_even_when_parent_listed_first() {
    let (path, source) = race_fixture();
    let parsed = parse_source(&path, &source, Language::Cpp).unwrap();
    let (parent, child) = parent_and_child(&source, &path);

    let intents = vec![
        SurgeryIntent {
            target_hash: parent.hash.clone(),
            operation: SurgeryOp::Excise,
            rationale: "agent-parent deletes function".into(),
        },
        SurgeryIntent {
            target_hash: child.hash.clone(),
            operation: SurgeryOp::Excise,
            rationale: "agent-child alters parameter".into(),
        },
    ];

    let schedule = schedule_topological(&parsed.root, &intents, ConflictPolicy::Queue).unwrap();
    assert_eq!(
        schedule.order,
        vec![1, 0],
        "child (index 1) must be scheduled before parent (index 0)"
    );
    assert!(
        schedule.queued.contains(&0),
        "parent must be queued behind its descendant"
    );

    let (ordered, _) = reorder_intents_topologically(&parsed.root, &intents).unwrap();
    assert_eq!(ordered[0].target_hash, child.hash);
    assert_eq!(ordered[1].target_hash, parent.hash);
}

#[test]
fn reject_policy_flags_out_of_sequence_parent_lock() {
    let (path, source) = race_fixture();
    let parsed = parse_source(&path, &source, Language::Cpp).unwrap();
    let (parent, child) = parent_and_child(&source, &path);

    let intents = vec![
        SurgeryIntent {
            target_hash: parent.hash.clone(),
            operation: SurgeryOp::Excise,
            rationale: "parent first in input".into(),
        },
        SurgeryIntent {
            target_hash: child.hash.clone(),
            operation: SurgeryOp::Excise,
            rationale: "child second in input".into(),
        },
    ];
    let schedule = schedule_topological(&parsed.root, &intents, ConflictPolicy::Reject).unwrap();
    assert!(
        !schedule.rejected.is_empty(),
        "parent-before-child input must be rejected under Reject policy"
    );
    assert_eq!(schedule.rejected[0].index, 0);
}

#[test]
fn same_millisecond_parent_child_race_keeps_tree_valid() {
    let (path, source) = race_fixture();
    let (parent, child) = parent_and_child(&source, &path);

    let agent_parent = ConcurrentIntent {
        agent_id: "agent-parent".into(),
        intent: SurgeryIntent {
            target_hash: parent.hash.clone(),
            operation: SurgeryOp::Excise,
            rationale: "delete RaceTarget".into(),
        },
    };
    let agent_child = ConcurrentIntent {
        agent_id: "agent-child".into(),
        intent: SurgeryIntent {
            target_hash: child.hash.clone(),
            operation: SurgeryOp::Excise,
            rationale: "alter user_id parameter".into(),
        },
    };

    let report = apply_surgery_same_millisecond_race(
        &path,
        &source,
        Language::Cpp,
        agent_parent,
        agent_child,
    )
    .expect("race must resolve without corruption");

    let race = report.race.expect("race report attached");
    assert!(
        race.child_before_parent,
        "topo lock must force child before parent"
    );
    assert_eq!(race.concurrent_submissions, 2);
    assert_eq!(race.processing_order_hashes.len(), 2);
    assert_eq!(race.processing_order_hashes[0], child.hash);
    assert_eq!(race.processing_order_hashes[1], parent.hash);

    assert!(report.reparsed_ok, "tree must remain syntactically valid");
    assert!(report.fidelity.outside_identical);
    assert!(
        !report.modified_source.contains("RaceTarget"),
        "parent excision must remove RaceTarget"
    );
    assert!(
        report.modified_source.contains("race_sibling_keep"),
        "sibling outside the race must survive"
    );
    // Re-parse independently to double-check no latent corruption.
    let reparsed = parse_source(&path, &report.modified_source, Language::Cpp).unwrap();
    assert!(reparsed.node_count > 0);
    assert!(find_named_subtree(&reparsed.root, &report.modified_source, "RaceTarget").is_none());
}

#[test]
fn concurrent_agents_barrier_race_no_panic_no_corruption() {
    let (path, source) = race_fixture();
    let parsed = parse_source(&path, &source, Language::Cpp).unwrap();
    let (parent, child) = parent_and_child(&source, &path);

    let barrier = Arc::new(Barrier::new(3)); // 2 agents + test harness
    let gate = SharedTopoGate::new(ConflictPolicy::Queue);
    let resolved =
        resolve_batch_dag_refs(&parsed.root, &[parent.hash.clone(), child.hash.clone()]).unwrap();
    let parent_ref = resolved[0].clone();
    let child_ref = resolved[1].clone();
    let dag = Arc::new({
        let mut m = std::collections::HashMap::new();
        m.insert(parent_ref.hash.clone(), parent_ref.clone());
        m.insert(child_ref.hash.clone(), child_ref.clone());
        m
    });
    assert_eq!(
        nest_relation(&parent_ref, &child_ref),
        NestRelation::Ancestor
    );

    let gate_a = gate.clone();
    let dag_a = Arc::clone(&dag);
    let barrier_a = Arc::clone(&barrier);
    let parent_ref_t = parent_ref.clone();
    let child_hash = child.hash.clone();

    let gate_b = gate.clone();
    let dag_b = Arc::clone(&dag);
    let barrier_b = Arc::clone(&barrier);
    let child_ref_t = child_ref.clone();

    let order = Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
    let order_a = Arc::clone(&order);
    let order_b = Arc::clone(&order);

    // Announce both intents before the go-barrier so the parent cannot
    // acquire before the child's pending lock is visible (same-ms race).
    gate.manager
        .announce("agent-parent", &parent_ref.hash)
        .unwrap();
    gate.manager
        .announce("agent-child", &child_ref.hash)
        .unwrap();

    let t_parent = thread::spawn(move || {
        barrier_a.wait();
        // Parent tries to lock immediately; must wait until child releases.
        gate_a
            .manager
            .acquire(
                "agent-parent",
                &parent_ref_t,
                &dag_a,
                ConflictPolicy::Queue,
                Duration::from_secs(5),
            )
            .expect("parent eventually acquires after child");
        order_a.lock().unwrap().push("parent".into());
        // Hold briefly so a buggy child-after-parent schedule would deadlock.
        thread::sleep(Duration::from_millis(20));
        gate_a
            .manager
            .release("agent-parent", &parent_ref_t.hash)
            .unwrap();
        let _ = child_hash;
    });

    let t_child = thread::spawn(move || {
        barrier_b.wait();
        gate_b
            .manager
            .acquire(
                "agent-child",
                &child_ref_t,
                &dag_b,
                ConflictPolicy::Queue,
                Duration::from_secs(5),
            )
            .expect("child acquires first");
        order_b.lock().unwrap().push("child".into());
        thread::sleep(Duration::from_millis(30));
        gate_b
            .manager
            .release("agent-child", &child_ref_t.hash)
            .unwrap();
    });

    // Release both agents at the same millisecond.
    barrier.wait();
    t_child.join().expect("child thread");
    t_parent.join().expect("parent thread");

    let acquired = order.lock().unwrap().clone();
    assert_eq!(
        acquired,
        vec!["child".to_string(), "parent".to_string()],
        "lock manager must serialize child before parent under contention"
    );
    assert_eq!(gate.manager.held_count().unwrap(), 0);
}

#[test]
fn apply_surgery_concurrent_parent_delete_child_alter() {
    let (path, source) = race_fixture();
    let (parent, child) = parent_and_child(&source, &path);

    let concurrent = vec![
        ConcurrentIntent {
            agent_id: "A".into(),
            intent: SurgeryIntent {
                target_hash: parent.hash.clone(),
                operation: SurgeryOp::Excise,
                rationale: "delete function".into(),
            },
        },
        ConcurrentIntent {
            agent_id: "B".into(),
            intent: SurgeryIntent {
                target_hash: child.hash.clone(),
                operation: SurgeryOp::Excise,
                rationale: "alter parameter".into(),
            },
        },
    ];

    let report = apply_surgery_concurrent(&path, &source, Language::Cpp, &concurrent).unwrap();
    assert!(report.reparsed_ok);
    assert!(report.race.as_ref().unwrap().child_before_parent);
    assert!(!report.modified_source.contains("int RaceTarget"));
}

#[test]
fn reject_active_parent_lock_out_of_sequence() {
    let (path, source) = race_fixture();
    let parsed = parse_source(&path, &source, Language::Cpp).unwrap();
    let (parent, child) = parent_and_child(&source, &path);
    let resolved =
        resolve_batch_dag_refs(&parsed.root, &[parent.hash.clone(), child.hash.clone()]).unwrap();
    let parent_ref = &resolved[0];
    let child_ref = &resolved[1];
    let mut dag = std::collections::HashMap::new();
    dag.insert(parent_ref.hash.clone(), parent_ref.clone());
    dag.insert(child_ref.hash.clone(), child_ref.clone());

    let mgr = DagLockManager::new();
    mgr.acquire(
        "parent-holder",
        parent_ref,
        &dag,
        ConflictPolicy::Queue,
        Duration::from_millis(50),
    )
    .unwrap();

    let err = mgr
        .acquire(
            "child-racer",
            child_ref,
            &dag,
            ConflictPolicy::Reject,
            Duration::from_millis(50),
        )
        .expect_err("child must not lock under active parent");
    let msg = err.to_string();
    assert!(
        msg.contains("out-of-sequence") || msg.contains("cannot lock"),
        "unexpected error: {msg}"
    );
    mgr.release("parent-holder", &parent.hash).unwrap();
}

#[test]
fn disjoint_sibling_intents_preserve_decoder_501_path() {
    // Non-nested intents must still apply (DECODER-501 regress).
    let path = workspace_root().join("samples/intent/raw_sql.c");
    let source = std::fs::read_to_string(&path).unwrap();
    let path = path.to_string_lossy().into_owned();
    let parsed = parse_source(&path, &source, Language::Cpp).unwrap();
    let a = find_named_subtree(&parsed.root, &source, "RawSQLExecution").unwrap();
    let b = find_named_subtree(&parsed.root, &source, "execute_sql_bound").unwrap();

    let intents = vec![
        SurgeryIntent {
            target_hash: a.hash.clone(),
            operation: SurgeryOp::Replace {
                replacement_kind: "parameterized_query".into(),
            },
            rationale: "replace".into(),
        },
        SurgeryIntent {
            target_hash: b.hash.clone(),
            operation: SurgeryOp::Inject {
                replacement_kind: "risk_guard".into(),
            },
            rationale: "inject".into(),
        },
    ];
    let report = apply_surgery(&path, &source, Language::Cpp, &intents).unwrap();
    assert!(report.replaced >= 1);
    assert!(report.injected >= 1);
    assert!(report.reparsed_ok);
    assert!(report.topo_schedule.is_some());
}

#[test]
fn resolve_race_reports_agents_in_topo_order() {
    let (path, source) = race_fixture();
    let parsed = parse_source(&path, &source, Language::Cpp).unwrap();
    let (parent, child) = parent_and_child(&source, &path);
    let concurrent = vec![
        ConcurrentIntent {
            agent_id: "parent-agent".into(),
            intent: SurgeryIntent {
                target_hash: parent.hash,
                operation: SurgeryOp::Excise,
                rationale: "del".into(),
            },
        },
        ConcurrentIntent {
            agent_id: "child-agent".into(),
            intent: SurgeryIntent {
                target_hash: child.hash,
                operation: SurgeryOp::Excise,
                rationale: "alter".into(),
            },
        },
    ];
    let report = resolve_concurrent_race(&parsed.root, &concurrent, ConflictPolicy::Queue).unwrap();
    assert_eq!(report.processing_order_agents[0], "child-agent");
    assert_eq!(report.processing_order_agents[1], "parent-agent");
    assert!(report.child_before_parent);
}
