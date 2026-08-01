//! CACHE-204 concurrency DoD:
//!
//! 1. Multiple agents read/write concurrently with zero `SQLITE_BUSY` /
//!    `SQLITE_LOCKED` errors surfaced to callers.
//! 2. Two agents editing the same subtree produce exactly one commit and one
//!    graceful rejection carrying expected vs. actual hashes.
//! 3. ~50 agents edit distinct subtrees simultaneously without deadlocking,
//!    finishing inside the ticket's 60-second window (asserted directly).

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use symbotree_cache::{AgentReplica, MergeOutcome, SharedAstCache};
use symbotree_core::{rehash_node, AstNode, Language, NodeHash, ParseResult};
use symbotree_parser::parse_source;

/// Wall-clock budget for the 50-agent stress test.
///
/// The ticket's testing strategy asks for a 60-second execution window with
/// zero deadlocks. Fifty distinct-subtree CAS merges against an in-process
/// mutex typically finish in well under a second on CI; asserting the full
/// 60s budget keeps the test CI-safe under load while still failing if the
/// writer path ever livelocks or waits on SQLite locks for the whole window.
const STRESS_BUDGET: Duration = Duration::from_secs(60);

/// Number of simulated agents. Matches the ticket ("spawning 50 simulated
/// agents") exactly -- not inflated for coverage and not reduced for CI.
const AGENT_COUNT: usize = 50;

fn leaf(id: u64, text: &str, span: (usize, usize)) -> AstNode {
    let mut node = AstNode {
        id,
        kind: "identifier".into(),
        start_byte: span.0,
        end_byte: span.1,
        start_row: 0,
        start_column: span.0,
        end_row: 0,
        end_column: span.1,
        named: true,
        children: vec![],
        hash: NodeHash::default(),
        content_hash: NodeHash::default(),
    };
    rehash_node(&mut node, Some(text));
    node
}

fn block(id: u64, child: AstNode, span: (usize, usize)) -> AstNode {
    let mut node = AstNode {
        id,
        kind: "block".into(),
        start_byte: span.0,
        end_byte: span.1,
        start_row: 0,
        start_column: span.0,
        end_row: 0,
        end_column: span.1,
        named: true,
        children: vec![child],
        hash: NodeHash::default(),
        content_hash: NodeHash::default(),
    };
    rehash_node(&mut node, None);
    node
}

fn module(children: Vec<AstNode>) -> AstNode {
    let end = children.iter().map(|c| c.end_byte).max().unwrap_or(0);
    let mut node = AstNode {
        id: 0,
        kind: "module".into(),
        start_byte: 0,
        end_byte: end,
        start_row: 0,
        start_column: 0,
        end_row: 0,
        end_column: end,
        named: true,
        children,
        hash: NodeHash::default(),
        content_hash: NodeHash::default(),
    };
    rehash_node(&mut node, None);
    node
}

fn count_nodes(node: &AstNode) -> usize {
    1 + node.children.iter().map(count_nodes).sum::<usize>()
}

/// Wide tree: root -> N sibling blocks -> one leaf each. Block node ids are
/// `1 + 2*i`, leaf ids `2 + 2*i`.
fn wide_tree(n: usize) -> (AstNode, Vec<u64>) {
    let mut blocks = Vec::with_capacity(n);
    let mut block_ids = Vec::with_capacity(n);
    for i in 0..n {
        let block_id = 1 + 2 * i as u64;
        let leaf_id = 2 + 2 * i as u64;
        let start = i * 8;
        let end = start + 7;
        block_ids.push(block_id);
        blocks.push(block(
            block_id,
            leaf(leaf_id, &format!("v{i:02}"), (start, end)),
            (start, end),
        ));
    }
    (module(blocks), block_ids)
}

fn seed_master(master: &SharedAstCache, n: usize) -> Vec<u64> {
    let (root, block_ids) = wide_tree(n);
    let parsed = ParseResult {
        path: "wide.py".into(),
        language: Language::Python,
        node_count: count_nodes(&root),
        root,
        source_hash: NodeHash::from_bytes(b"wide"),
        redactions: Vec::new(),
    };
    master.upsert_parse(&parsed).expect("seed master");
    block_ids
}

fn is_lock_error(err: &anyhow::Error) -> bool {
    for part in err.chain() {
        if let Some(sql) = part.downcast_ref::<rusqlite::Error>() {
            if let Some(code) = sql.sqlite_error_code() {
                if matches!(
                    code,
                    rusqlite::ErrorCode::DatabaseBusy | rusqlite::ErrorCode::DatabaseLocked
                ) {
                    return true;
                }
            }
        }
        let text = part.to_string().to_ascii_lowercase();
        if text.contains("database is locked")
            || text.contains("database is busy")
            || text.contains("sqlite_busy")
            || text.contains("sqlite_locked")
        {
            return true;
        }
    }
    false
}

#[test]
fn two_agents_same_subtree_one_commit_one_rejection_with_hashes() {
    let dir = tempfile::tempdir().unwrap();
    let master = Arc::new(SharedAstCache::open(dir.path().join("mvcc.db")).unwrap());
    let block_ids = seed_master(&master, 4);
    let target = block_ids[0];

    let mut a1 = master.branch().unwrap();
    let mut a2 = master.branch().unwrap();
    let expected = a1.observe("wide.py", target).unwrap();
    assert_eq!(expected, a2.observe("wide.py", target).unwrap());

    let edit1 = block(target, leaf(2, "COMMITTED", (0, 9)), (0, 9));
    let edit2 = block(target, leaf(2, "REJECTED", (0, 8)), (0, 8));
    a1.replace_subtree("wide.py", target, &edit1).unwrap();
    a2.replace_subtree("wide.py", target, &edit2).unwrap();

    let (o1, o2) = std::thread::scope(|scope| {
        let m1 = Arc::clone(&master);
        let m2 = Arc::clone(&master);
        let h1 = scope.spawn(move || a1.commit_subtree(&m1, "wide.py", target));
        // Stagger the second commit slightly so both still race the mutex,
        // but the first almost always lands -- either way exactly one must
        // commit and one must reject.
        std::thread::sleep(Duration::from_millis(5));
        let h2 = scope.spawn(move || a2.commit_subtree(&m2, "wide.py", target));
        (
            h1.join().expect("agent1 thread"),
            h2.join().expect("agent2 thread"),
        )
    });

    let o1 = o1.expect("agent1 CAS must not I/O-fail");
    let o2 = o2.expect("agent2 CAS must not I/O-fail");
    let outcomes = [o1, o2];
    let commits = outcomes.iter().filter(|o| o.is_committed()).count();
    let rejects = outcomes.iter().filter(|o| o.is_rejected()).count();
    assert_eq!(commits, 1, "exactly one commit: {outcomes:?}");
    assert_eq!(rejects, 1, "exactly one rejection: {outcomes:?}");

    let conflict = outcomes
        .iter()
        .find_map(MergeOutcome::conflict)
        .expect("rejection carries conflict");
    assert_eq!(conflict.expected, expected);
    assert_eq!(conflict.node_id, target);
    assert_ne!(conflict.actual, conflict.expected);
    // The winner's hash is what the loser observes as actual.
    let winner_hash = outcomes
        .iter()
        .find_map(|o| match o {
            MergeOutcome::Committed { new_hash } => Some(new_hash.clone()),
            MergeOutcome::Rejected(_) => None,
        })
        .unwrap();
    assert_eq!(conflict.actual, winner_hash);
}

#[test]
fn concurrent_agents_never_surface_sqlite_busy_or_locked() {
    let dir = tempfile::tempdir().unwrap();
    let master = Arc::new(SharedAstCache::open(dir.path().join("mvcc.db")).unwrap());
    let block_ids = seed_master(&master, AGENT_COUNT);
    let lock_errors = Arc::new(AtomicUsize::new(0));
    let other_errors = Arc::new(AtomicUsize::new(0));
    let commits = Arc::new(AtomicUsize::new(0));

    std::thread::scope(|scope| {
        for (agent_idx, block_id) in block_ids.iter().copied().enumerate() {
            let master = Arc::clone(&master);
            let lock_errors = Arc::clone(&lock_errors);
            let other_errors = Arc::clone(&other_errors);
            let commits = Arc::clone(&commits);
            scope.spawn(move || {
                let result = (|| {
                    let mut replica: AgentReplica = master.branch()?;
                    // Read + hash under the replica (no master contention).
                    let rows = replica.cache().subtree("wide.py", block_id)?;
                    let _ = replica.cache().node_content_hash("wide.py", block_id)?;
                    assert!(!rows.is_empty());
                    let leaf_id = 2 + 2 * agent_idx as u64;
                    let start = agent_idx * 8;
                    let edited = block(
                        block_id,
                        leaf(leaf_id, &format!("w{agent_idx:02}"), (start, start + 7)),
                        (start, start + 7),
                    );
                    replica.replace_subtree("wide.py", block_id, &edited)?;
                    let outcome = replica.commit_subtree(&master, "wide.py", block_id)?;
                    Ok::<MergeOutcome, anyhow::Error>(outcome)
                })();

                match result {
                    Ok(outcome) => {
                        if outcome.is_committed() {
                            commits.fetch_add(1, Ordering::Relaxed);
                        }
                    }
                    Err(err) => {
                        if is_lock_error(&err) {
                            lock_errors.fetch_add(1, Ordering::Relaxed);
                        } else {
                            other_errors.fetch_add(1, Ordering::Relaxed);
                            panic!("unexpected non-lock error from agent {agent_idx}: {err:#}");
                        }
                    }
                }
            });
        }
    });

    assert_eq!(
        lock_errors.load(Ordering::Relaxed),
        0,
        "MVCC path must not surface SQLITE_BUSY / SQLITE_LOCKED to callers"
    );
    assert_eq!(other_errors.load(Ordering::Relaxed), 0);
    assert_eq!(commits.load(Ordering::Relaxed), AGENT_COUNT);
}

#[test]
fn fifty_agents_distinct_subtrees_finish_inside_ticket_window() {
    let dir = tempfile::tempdir().unwrap();
    let master = Arc::new(SharedAstCache::open(dir.path().join("mvcc.db")).unwrap());
    let block_ids = seed_master(&master, AGENT_COUNT);
    let failures = Arc::new(AtomicUsize::new(0));
    let commits = Arc::new(AtomicUsize::new(0));

    let started = Instant::now();
    std::thread::scope(|scope| {
        for (agent_idx, block_id) in block_ids.iter().copied().enumerate() {
            let master = Arc::clone(&master);
            let failures = Arc::clone(&failures);
            let commits = Arc::clone(&commits);
            scope.spawn(move || {
                let run = (|| {
                    let mut replica = master.branch()?;
                    let _hash = replica.observe("wide.py", block_id)?;
                    let leaf_id = 2 + 2 * agent_idx as u64;
                    let start = agent_idx * 8;
                    let edited = block(
                        block_id,
                        leaf(leaf_id, &format!("x{agent_idx:02}"), (start, start + 7)),
                        (start, start + 7),
                    );
                    replica.replace_subtree("wide.py", block_id, &edited)?;
                    // Concurrent read of an unrelated subtree while others write.
                    let _ = replica
                        .cache()
                        .subtree("wide.py", block_ids_safe_other(block_id))?;
                    let outcome = replica.commit_subtree(&master, "wide.py", block_id)?;
                    if !outcome.is_committed() {
                        anyhow::bail!("distinct subtree CAS unexpectedly rejected: {outcome:?}");
                    }
                    Ok(())
                })();
                match run {
                    Ok(()) => {
                        commits.fetch_add(1, Ordering::Relaxed);
                    }
                    Err(err) => {
                        failures.fetch_add(1, Ordering::Relaxed);
                        panic!("agent {agent_idx} failed: {err:#}");
                    }
                }
            });
        }
    });
    let elapsed = started.elapsed();

    assert_eq!(
        failures.load(Ordering::Relaxed),
        0,
        "zero deadlocks / failures"
    );
    assert_eq!(commits.load(Ordering::Relaxed), AGENT_COUNT);
    assert!(
        elapsed < STRESS_BUDGET,
        "50-agent distinct-subtree stress took {elapsed:?}, exceeding the ticket's \
         60s window (STRESS_BUDGET={STRESS_BUDGET:?})"
    );

    master
        .with_master(|m| {
            let report = m.verify_merkle("wide.py")?;
            assert!(report.is_consistent(), "{report:?}");
            Ok(())
        })
        .unwrap();
}

fn block_ids_safe_other(block_id: u64) -> u64 {
    // Pick another block id in the wide tree without sharing the caller's.
    if block_id == 1 {
        3
    } else {
        1
    }
}

#[test]
fn cas_merge_refuses_plaintext_redactions() {
    let dir = tempfile::tempdir().unwrap();
    let master = SharedAstCache::open(dir.path().join("mvcc.db")).unwrap();
    let block_ids = seed_master(&master, 2);
    let target = block_ids[0];
    let mut agent = master.branch().unwrap();
    let expected = agent.observe("wide.py", target).unwrap();
    let edited = block(target, leaf(2, "safe", (0, 4)), (0, 4));
    agent.replace_subtree("wide.py", target, &edited).unwrap();

    let plaintext = symbotree_core::Redaction {
        mask: "AKIAIOSFODNN7EXAMPLE".into(),
        kind: "aws_access_key_id".into(),
        start_byte: 0,
        end_byte: 20,
        node_id: Some(2),
    };
    let err = master
        .cas_merge_subtree("wide.py", target, &expected, &edited, &[plaintext])
        .expect_err("plaintext must be refused");
    assert!(
        format!("{err:#}").contains("#CRED_"),
        "unexpected error: {err:#}"
    );
}

#[test]
fn unchanged_file_still_reports_zero_changed_subtrees_after_branch() {
    // CACHE-202 invariant must hold under the MVCC branching path: a re-parse
    // of an unchanged file reports zero changed subtrees against a replica
    // snapshot and against the master after a no-op round-trip.
    let dir = tempfile::tempdir().unwrap();
    let master = SharedAstCache::open(dir.path().join("mvcc.db")).unwrap();
    let source = "def add(x, y):\n    return x + y\n";
    let parsed = parse_source("add.py", source, Language::Python).unwrap();
    master.upsert_parse(&parsed).unwrap();

    let replica = master.branch().unwrap();
    let diff = replica.cache().diff_parse(&parsed).unwrap();
    assert!(
        diff.changes.is_empty(),
        "branch snapshot must preserve CACHE-202 zero-diff: {diff:?}"
    );

    let reparsed = parse_source("add.py", source, Language::Python).unwrap();
    let master_diff = master.with_master(|m| m.diff_parse(&reparsed)).unwrap();
    assert!(master_diff.changes.is_empty(), "{master_diff:?}");
}
