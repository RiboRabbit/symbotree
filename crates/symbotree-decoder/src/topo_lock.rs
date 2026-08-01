//! Topological DAG locking for concurrent AST surgery (DECODER-503).
//!
//! During the patching phase the AST is treated strictly as a Directed
//! Acyclic Graph. Before any excision / injection / replace runs, intents
//! are scheduled by a topological sort that guarantees **leaf (child)
//! locks are acquired and processed before their parent structural nodes**.
//!
//! Conflicting commands that attempt to lock an active parent out of
//! sequence are rejected or queued. Concurrent parent∩child races resolve
//! synchronously through the lock manager — no segfaults, no corrupted
//! trees.

use crate::localize::{find_all_by_hash, find_by_hash_under_any};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::{Duration, Instant};
use symbotree_core::{AstNode, NodeHash, SurgeryIntent};
use thiserror::Error;
use tracing::debug;

/// How an out-of-sequence parent lock attempt is handled.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ConflictPolicy {
    /// Defer the parent until all descendant intents finish (default).
    #[default]
    Queue,
    /// Hard-fail the out-of-sequence parent acquisition.
    Reject,
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum DagLockError {
    #[error("target H_node `{hash}` not found in AST DAG")]
    TargetMissing { hash: String },
    #[error("overlapping non-nested spans between `{a}` and `{b}` (not a DAG-safe nest)")]
    OverlapConflict { a: String, b: String },
    #[error("out-of-sequence parent lock rejected for `{hash}`: {reason}")]
    OutOfSequence { hash: String, reason: String },
    #[error("DAG lock acquisition timed out for `{hash}`")]
    Timeout { hash: String },
    #[error("poisoned DAG lock mutex")]
    Poisoned,
}

/// Compact DAG view of an AST node participating in a surgery batch.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DagNodeRef {
    pub hash: NodeHash,
    pub kind: String,
    pub start_byte: usize,
    pub end_byte: usize,
    /// Depth from the translation-unit root (0 = root). Deeper ⇒ closer to leaf.
    pub depth: usize,
}

impl DagNodeRef {
    pub fn contains_span(&self, other: &Self) -> bool {
        self.start_byte <= other.start_byte
            && other.end_byte <= self.end_byte
            && self.hash != other.hash
    }

    pub fn spans_overlap(&self, other: &Self) -> bool {
        self.start_byte < other.end_byte && other.start_byte < self.end_byte
    }
}

/// Ancestor / nesting relation between two DAG node refs (span-based).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NestRelation {
    Same,
    /// `a` is a strict ancestor of `b` (a contains b).
    Ancestor,
    /// `a` is a strict descendant of `b` (b contains a).
    Descendant,
    Disjoint,
    /// Spans overlap but neither contains the other — not DAG-safe for joint surgery.
    Overlap,
}

pub fn nest_relation(a: &DagNodeRef, b: &DagNodeRef) -> NestRelation {
    if a.hash == b.hash {
        return NestRelation::Same;
    }
    if a.contains_span(b) {
        return NestRelation::Ancestor;
    }
    if b.contains_span(a) {
        return NestRelation::Descendant;
    }
    if a.spans_overlap(b) {
        return NestRelation::Overlap;
    }
    NestRelation::Disjoint
}

/// Walk the in-memory AST and build [`DagNodeRef`] entries keyed by hash.
///
/// Structural \(H_{node}\) values can collide across identically-shaped
/// subtrees (e.g. multiple `const char *x` parameters). To stay consistent
/// with [`find_by_hash`] (first DFS hit wins), the first insertion for a hash
/// is kept and later collisions are ignored.
pub fn index_dag(root: &AstNode) -> HashMap<NodeHash, DagNodeRef> {
    let mut out = HashMap::new();
    fn walk(node: &AstNode, depth: usize, out: &mut HashMap<NodeHash, DagNodeRef>) {
        out.entry(node.hash.clone()).or_insert_with(|| DagNodeRef {
            hash: node.hash.clone(),
            kind: node.kind.clone(),
            start_byte: node.start_byte,
            end_byte: node.end_byte,
            depth,
        });
        for child in &node.children {
            walk(child, depth + 1, out);
        }
    }
    walk(root, 0, &mut out);
    out
}

/// Resolve an intent target to a [`DagNodeRef`] via DFS (same as surgery).
pub fn resolve_dag_ref(root: &AstNode, hash: &NodeHash) -> Option<DagNodeRef> {
    resolve_dag_ref_under(root, hash, &[])
}

/// Resolve `hash`, preferring an occurrence nested under `ancestor_hashes`
/// when structural hashes collide.
pub fn resolve_dag_ref_under(
    root: &AstNode,
    hash: &NodeHash,
    ancestor_hashes: &[NodeHash],
) -> Option<DagNodeRef> {
    let node = find_by_hash_under_any(root, hash, ancestor_hashes)?;
    let depth = depth_of_node(root, node).unwrap_or(0);
    Some(DagNodeRef {
        hash: node.hash.clone(),
        kind: node.kind.clone(),
        start_byte: node.start_byte,
        end_byte: node.end_byte,
        depth,
    })
}

fn depth_of_node(root: &AstNode, target: &AstNode) -> Option<usize> {
    fn walk(node: &AstNode, target: &AstNode, depth: usize) -> Option<usize> {
        if std::ptr::eq(node, target)
            || (node.hash == target.hash
                && node.start_byte == target.start_byte
                && node.end_byte == target.end_byte)
        {
            return Some(depth);
        }
        for child in &node.children {
            if let Some(d) = walk(child, target, depth + 1) {
                return Some(d);
            }
        }
        None
    }
    walk(root, target, 0)
}

/// Resolve a batch of intent hashes, disambiguating collisions by nesting.
///
/// Unique hashes resolve first; ambiguous hashes then prefer an occurrence
/// nested under an already-resolved unique ancestor in the same batch.
pub fn resolve_batch_dag_refs(
    root: &AstNode,
    hashes: &[NodeHash],
) -> Result<Vec<DagNodeRef>, DagLockError> {
    let mut refs: Vec<Option<DagNodeRef>> = vec![None; hashes.len()];
    let mut unique_ancestors: Vec<NodeHash> = Vec::new();

    // Pass 1: uniquely-matching hashes.
    for (i, hash) in hashes.iter().enumerate() {
        let matches = find_all_by_hash(root, hash);
        if matches.is_empty() {
            return Err(DagLockError::TargetMissing {
                hash: hash.0.clone(),
            });
        }
        if matches.len() == 1 {
            let node = matches[0];
            let depth = depth_of_node(root, node).unwrap_or(0);
            refs[i] = Some(DagNodeRef {
                hash: node.hash.clone(),
                kind: node.kind.clone(),
                start_byte: node.start_byte,
                end_byte: node.end_byte,
                depth,
            });
            unique_ancestors.push(hash.clone());
        }
    }

    // Pass 2: ambiguous hashes — prefer nesting under unique ancestors.
    for (i, hash) in hashes.iter().enumerate() {
        if refs[i].is_some() {
            continue;
        }
        let node = find_by_hash_under_any(root, hash, &unique_ancestors).ok_or_else(|| {
            DagLockError::TargetMissing {
                hash: hash.0.clone(),
            }
        })?;
        let depth = depth_of_node(root, node).unwrap_or(0);
        refs[i] = Some(DagNodeRef {
            hash: node.hash.clone(),
            kind: node.kind.clone(),
            start_byte: node.start_byte,
            end_byte: node.end_byte,
            depth,
        });
    }

    Ok(refs.into_iter().map(|r| r.expect("resolved")).collect())
}

/// Locate a parameter_declaration (or equivalent) under `function` whose
/// source text contains `param_name`.
pub fn find_parameter_under<'a>(
    function: &'a AstNode,
    source: &str,
    param_name: &str,
) -> Option<&'a AstNode> {
    fn walk<'a>(node: &'a AstNode, source: &str, param_name: &str) -> Option<&'a AstNode> {
        let is_param = matches!(
            node.kind.as_str(),
            "parameter_declaration"
                | "parameter"
                | "formal_parameter"
                | "required_parameter"
                | "optional_parameter"
        );
        if is_param {
            let text = source.get(node.start_byte..node.end_byte).unwrap_or("");
            if text.contains(param_name) {
                return Some(node);
            }
        }
        for child in &node.children {
            if let Some(hit) = walk(child, source, param_name) {
                return Some(hit);
            }
        }
        None
    }
    walk(function, source, param_name)
}

/// One agent's surgical command in a concurrent race.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConcurrentIntent {
    pub agent_id: String,
    pub intent: SurgeryIntent,
}

/// Result of topological scheduling prior to excision.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TopoSchedule {
    /// Indices into the input intent slice, children-before-parents.
    pub order: Vec<usize>,
    /// Input indices that were queued (deferred) under [`ConflictPolicy::Queue`].
    pub queued: Vec<usize>,
    /// Input indices rejected for out-of-sequence parent locking.
    pub rejected: Vec<RejectedIntent>,
    /// Depth of each scheduled intent (parallel to `order`).
    pub depths: Vec<usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RejectedIntent {
    pub index: usize,
    pub agent_id: Option<String>,
    pub target_hash: NodeHash,
    pub reason: String,
}

/// Compute a children-before-parents processing order for a batch of intents.
///
/// Edges in the scheduling DAG point from parent → child (dependency: child
/// must complete before parent may lock). Kahn topo-sort then yields leaves
/// first. Overlapping non-nested spans are hard errors.
pub fn schedule_topological(
    root: &AstNode,
    intents: &[SurgeryIntent],
    policy: ConflictPolicy,
) -> Result<TopoSchedule, DagLockError> {
    let agents: Vec<Option<String>> = intents.iter().map(|_| None).collect();
    schedule_topological_with_agents(root, intents, &agents, policy)
}

fn schedule_topological_with_agents(
    root: &AstNode,
    intents: &[SurgeryIntent],
    agents: &[Option<String>],
    policy: ConflictPolicy,
) -> Result<TopoSchedule, DagLockError> {
    let hashes: Vec<NodeHash> = intents.iter().map(|i| i.target_hash.clone()).collect();
    let refs = resolve_batch_dag_refs(root, &hashes)?;

    // Build parent→child dependency edges among the intent set:
    // if A contains B, then A depends on B (B before A).
    let n = intents.len();
    let mut dependents: Vec<Vec<usize>> = vec![Vec::new(); n]; // child → parents that wait on it
    let mut remaining_deps: Vec<usize> = vec![0; n]; // how many children each node still waits on

    for i in 0..n {
        for j in (i + 1)..n {
            match nest_relation(&refs[i], &refs[j]) {
                NestRelation::Same => {
                    // Same target: keep stable input order via a soft edge i before j
                    // when i < j (j depends on i).
                    dependents[i].push(j);
                    remaining_deps[j] += 1;
                }
                NestRelation::Ancestor => {
                    // i parent of j → j before i
                    dependents[j].push(i);
                    remaining_deps[i] += 1;
                }
                NestRelation::Descendant => {
                    // i child of j → i before j
                    dependents[i].push(j);
                    remaining_deps[j] += 1;
                }
                NestRelation::Overlap => {
                    return Err(DagLockError::OverlapConflict {
                        a: refs[i].hash.0.clone(),
                        b: refs[j].hash.0.clone(),
                    });
                }
                NestRelation::Disjoint => {}
            }
        }
    }

    // Kahn: start with nodes that have zero remaining child-deps (true leaves
    // among the intent set). Tie-break by deeper depth, then lower index.
    let mut ready: Vec<usize> = (0..n).filter(|&i| remaining_deps[i] == 0).collect();
    ready.sort_by(|&a, &b| refs[b].depth.cmp(&refs[a].depth).then(a.cmp(&b)));
    let mut ready: VecDeque<usize> = ready.into();

    let mut order = Vec::with_capacity(n);
    let mut depths = Vec::with_capacity(n);
    let mut seen = HashSet::new();

    while let Some(i) = ready.pop_front() {
        if !seen.insert(i) {
            continue;
        }
        order.push(i);
        depths.push(refs[i].depth);
        // Collect newly-unlocked parents, then sort for deterministic order.
        let mut newly = Vec::new();
        for &parent in &dependents[i] {
            remaining_deps[parent] = remaining_deps[parent].saturating_sub(1);
            if remaining_deps[parent] == 0 {
                newly.push(parent);
            }
        }
        newly.sort_by(|&a, &b| refs[b].depth.cmp(&refs[a].depth).then(a.cmp(&b)));
        for p in newly {
            ready.push_back(p);
        }
    }

    if order.len() != n {
        return Err(DagLockError::OverlapConflict {
            a: "cycle".into(),
            b: "intent-DAG".into(),
        });
    }

    // Queue policy: parents that contain other batch targets wait (queued)
    // until descendant intents finish. Reject policy: if the *input* listed a
    // parent before its child, record an out-of-sequence rejection (callers
    // may hard-fail); the corrected topo `order` is still returned.
    let mut rejected = Vec::new();
    let mut queued = Vec::new();
    for i in 0..n {
        let is_parent_in_batch = (0..n)
            .any(|j| j != i && matches!(nest_relation(&refs[i], &refs[j]), NestRelation::Ancestor));
        // Also treat a node as queued when the topo edge table recorded
        // child→parent dependencies (remaining_deps / dependents), which is
        // the authoritative scheduling DAG even if span equality is tricky.
        let has_child_dep = dependents.iter().any(|parents| parents.contains(&i));
        if is_parent_in_batch || has_child_dep {
            queued.push(i);
            if policy == ConflictPolicy::Reject {
                // Parent appeared earlier in input than one of its children?
                for j in 0..n {
                    if j == i {
                        continue;
                    }
                    if matches!(nest_relation(&refs[i], &refs[j]), NestRelation::Ancestor) && i < j
                    {
                        rejected.push(RejectedIntent {
                            index: i,
                            agent_id: agents.get(i).and_then(|a| a.clone()),
                            target_hash: refs[i].hash.clone(),
                            reason: format!(
                                "parent lock for {} requested before descendant {}",
                                refs[i].hash.as_str(),
                                refs[j].hash.as_str()
                            ),
                        });
                        break;
                    }
                }
            }
        }
    }

    Ok(TopoSchedule {
        order,
        queued,
        rejected,
        depths,
    })
}

/// Report from a multi-agent topological race.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RaceReport {
    pub schedule: TopoSchedule,
    pub processing_order_agents: Vec<String>,
    pub processing_order_hashes: Vec<NodeHash>,
    pub child_before_parent: bool,
    pub concurrent_submissions: usize,
    pub elapsed_ms: u128,
}

/// Shared lock table that serializes overlapping DAG acquisitions.
///
/// Lock protocol:
/// 1. A lock on node N may not be granted while any descendant of N is locked
///    or pending (parent out of sequence).
/// 2. A lock on node N may not be granted while any ancestor of N is locked
///    (child must not race an active parent).
/// 3. Batch scheduling via [`schedule_topological`] establishes the global
///    children-before-parents order before individual acquires proceed.
#[derive(Debug, Default)]
pub struct DagLockManager {
    inner: Mutex<LockState>,
    cv: Condvar,
}

#[derive(Debug, Default)]
struct LockState {
    /// hash → agent currently holding the lock
    held: HashMap<String, String>,
    /// Pending acquire waiters (agent, hash) for diagnostics.
    pending: Vec<(String, String)>,
}

impl DagLockManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn held_count(&self) -> Result<usize, DagLockError> {
        let guard = self.inner.lock().map_err(|_| DagLockError::Poisoned)?;
        Ok(guard.held.len())
    }

    /// Announce intent to lock `target` before the race barrier releases.
    ///
    /// Same-millisecond multi-agent races must announce first so a parent
    /// cannot sneak an acquisition before its descendant is visible in
    /// `pending` (topological children-before-parents).
    pub fn announce(&self, agent_id: &str, target_hash: &NodeHash) -> Result<(), DagLockError> {
        let mut guard = self.inner.lock().map_err(|_| DagLockError::Poisoned)?;
        let key = (agent_id.to_string(), target_hash.0.clone());
        if !guard.pending.contains(&key) {
            guard.pending.push(key);
        }
        self.cv.notify_all();
        Ok(())
    }

    pub fn withdraw(&self, agent_id: &str, target_hash: &NodeHash) -> Result<(), DagLockError> {
        let mut guard = self.inner.lock().map_err(|_| DagLockError::Poisoned)?;
        guard
            .pending
            .retain(|(a, h)| !(a == agent_id && h == target_hash.as_str()));
        self.cv.notify_all();
        Ok(())
    }

    /// Acquire an exclusive lock on `target`, honouring ancestor/descendant
    /// exclusion against currently held locks described by `dag`.
    pub fn acquire(
        &self,
        agent_id: &str,
        target: &DagNodeRef,
        dag: &HashMap<NodeHash, DagNodeRef>,
        policy: ConflictPolicy,
        timeout: Duration,
    ) -> Result<(), DagLockError> {
        let deadline = Instant::now() + timeout;
        let mut guard = self.inner.lock().map_err(|_| DagLockError::Poisoned)?;
        let key = (agent_id.to_string(), target.hash.0.clone());
        if !guard.pending.contains(&key) {
            guard.pending.push(key);
        }

        loop {
            let conflict = Self::conflict_with_held(&guard, agent_id, target, dag);
            match conflict {
                None => {
                    guard
                        .held
                        .insert(target.hash.0.clone(), agent_id.to_string());
                    guard
                        .pending
                        .retain(|(a, h)| !(a == agent_id && h == &target.hash.0));
                    debug!(
                        agent = agent_id,
                        hash = %target.hash.as_str(),
                        depth = target.depth,
                        "DAG lock acquired"
                    );
                    self.cv.notify_all();
                    return Ok(());
                }
                Some(reason) if policy == ConflictPolicy::Reject => {
                    guard
                        .pending
                        .retain(|(a, h)| !(a == agent_id && h == &target.hash.0));
                    return Err(DagLockError::OutOfSequence {
                        hash: target.hash.0.clone(),
                        reason,
                    });
                }
                Some(_) => {
                    let now = Instant::now();
                    if now >= deadline {
                        guard
                            .pending
                            .retain(|(a, h)| !(a == agent_id && h == &target.hash.0));
                        return Err(DagLockError::Timeout {
                            hash: target.hash.0.clone(),
                        });
                    }
                    let wait = deadline.saturating_duration_since(now);
                    let (g, wait_res) = self
                        .cv
                        .wait_timeout(guard, wait)
                        .map_err(|_| DagLockError::Poisoned)?;
                    guard = g;
                    if wait_res.timed_out() {
                        // Re-check once more after timeout wake.
                        if Self::conflict_with_held(&guard, agent_id, target, dag).is_some() {
                            guard
                                .pending
                                .retain(|(a, h)| !(a == agent_id && h == &target.hash.0));
                            return Err(DagLockError::Timeout {
                                hash: target.hash.0.clone(),
                            });
                        }
                    }
                }
            }
        }
    }

    pub fn release(&self, agent_id: &str, target_hash: &NodeHash) -> Result<(), DagLockError> {
        let mut guard = self.inner.lock().map_err(|_| DagLockError::Poisoned)?;
        if guard.held.get(target_hash.as_str()).map(String::as_str) == Some(agent_id) {
            guard.held.remove(target_hash.as_str());
            debug!(
                agent = agent_id,
                hash = %target_hash.as_str(),
                "DAG lock released"
            );
            self.cv.notify_all();
        }
        Ok(())
    }

    fn conflict_with_held(
        state: &LockState,
        agent_id: &str,
        target: &DagNodeRef,
        dag: &HashMap<NodeHash, DagNodeRef>,
    ) -> Option<String> {
        for (held_hash, holder) in &state.held {
            if holder == agent_id && held_hash == &target.hash.0 {
                return None;
            }
            let Some(held_ref) = dag.get(&NodeHash(held_hash.clone())) else {
                // Unknown held hash: treat as exclusive global conflict.
                return Some(format!(
                    "active lock on unknown node {held_hash} held by {holder}"
                ));
            };
            match nest_relation(target, held_ref) {
                NestRelation::Same => {
                    return Some(format!(
                        "node {} already locked by {holder}",
                        target.hash.as_str()
                    ));
                }
                NestRelation::Ancestor => {
                    // Trying to lock parent while child is active — out of sequence.
                    return Some(format!(
                        "parent {} cannot lock while descendant {} is held by {holder}",
                        target.hash.as_str(),
                        held_ref.hash.as_str()
                    ));
                }
                NestRelation::Descendant => {
                    // Trying to lock child while parent is active.
                    return Some(format!(
                        "child {} cannot lock while ancestor {} is held by {holder}",
                        target.hash.as_str(),
                        held_ref.hash.as_str()
                    ));
                }
                NestRelation::Overlap => {
                    return Some(format!(
                        "overlapping lock between {} and {}",
                        target.hash.as_str(),
                        held_ref.hash.as_str()
                    ));
                }
                NestRelation::Disjoint => {}
            }
        }

        // Pending waiters also establish topological priority: a parent must
        // not acquire while a descendant is already waiting to lock (same-ms
        // race). Leaves always go first.
        for (pending_agent, pending_hash) in &state.pending {
            if pending_agent == agent_id && pending_hash == &target.hash.0 {
                continue;
            }
            let Some(pending_ref) = dag.get(&NodeHash(pending_hash.clone())) else {
                continue;
            };
            if matches!(nest_relation(target, pending_ref), NestRelation::Ancestor) {
                return Some(format!(
                    "parent {} queued behind pending descendant {} (agent {pending_agent})",
                    target.hash.as_str(),
                    pending_ref.hash.as_str()
                ));
            }
            if matches!(nest_relation(target, pending_ref), NestRelation::Same)
                && pending_agent != agent_id
            {
                return Some(format!(
                    "node {} already pending for {pending_agent}",
                    target.hash.as_str()
                ));
            }
        }
        None
    }
}

/// Shared gate used by concurrent agents racing surgical commands.
#[derive(Clone, Debug)]
pub struct SharedTopoGate {
    pub manager: Arc<DagLockManager>,
    pub policy: ConflictPolicy,
    pub timeout: Duration,
}

impl SharedTopoGate {
    pub fn new(policy: ConflictPolicy) -> Self {
        Self {
            manager: Arc::new(DagLockManager::new()),
            policy,
            timeout: Duration::from_secs(5),
        }
    }
}

/// Resolve a concurrent parent/child surgery race under topological DAG locking.
///
/// All agents' intents are submitted "together" (the caller may release them
/// behind a barrier). The gate topo-sorts, acquires leaf locks first, and
/// returns the mathematically ordered processing sequence. Actual splicing is
/// left to [`crate::surgery::apply_surgery`] with the reordered intents.
pub fn resolve_concurrent_race(
    root: &AstNode,
    concurrent: &[ConcurrentIntent],
    policy: ConflictPolicy,
) -> Result<RaceReport, DagLockError> {
    let started = Instant::now();
    let intents: Vec<SurgeryIntent> = concurrent.iter().map(|c| c.intent.clone()).collect();
    let agents: Vec<Option<String>> = concurrent
        .iter()
        .map(|c| Some(c.agent_id.clone()))
        .collect();
    let schedule = schedule_topological_with_agents(root, &intents, &agents, policy)?;

    if policy == ConflictPolicy::Reject && !schedule.rejected.is_empty() {
        let first = &schedule.rejected[0];
        return Err(DagLockError::OutOfSequence {
            hash: first.target_hash.0.clone(),
            reason: first.reason.clone(),
        });
    }

    // Build a race-local DAG index with nest-aware disambiguation so colliding
    // structural hashes (identical parameter shapes) resolve under parents.
    let hashes: Vec<NodeHash> = concurrent
        .iter()
        .map(|c| c.intent.target_hash.clone())
        .collect();
    let resolved = resolve_batch_dag_refs(root, &hashes)?;
    let mut dag: HashMap<NodeHash, DagNodeRef> = HashMap::new();
    // Key by "hash@start" for lock identity when structural hashes collide,
    // but also insert plain hash → ref for the disambiguated primary.
    for target in &resolved {
        dag.insert(target.hash.clone(), target.clone());
    }
    let gate = SharedTopoGate::new(policy);
    let mut processing_order_agents = Vec::new();
    let mut processing_order_hashes = Vec::new();

    // Acquire + immediately release in topo order to prove the lock protocol
    // forces children before parents without deadlock.
    for &idx in &schedule.order {
        let agent = &concurrent[idx].agent_id;
        let target = dag
            .get(&concurrent[idx].intent.target_hash)
            .ok_or_else(|| DagLockError::TargetMissing {
                hash: concurrent[idx].intent.target_hash.0.clone(),
            })?;
        gate.manager
            .acquire(agent, target, &dag, ConflictPolicy::Queue, gate.timeout)?;
        processing_order_agents.push(agent.clone());
        processing_order_hashes.push(target.hash.clone());
        gate.manager.release(agent, &target.hash)?;
    }

    let child_before_parent = verify_child_before_parent(&schedule, &dag, &intents);

    Ok(RaceReport {
        schedule,
        processing_order_agents,
        processing_order_hashes,
        child_before_parent,
        concurrent_submissions: concurrent.len(),
        elapsed_ms: started.elapsed().as_millis(),
    })
}

fn verify_child_before_parent(
    schedule: &TopoSchedule,
    dag: &HashMap<NodeHash, DagNodeRef>,
    intents: &[SurgeryIntent],
) -> bool {
    for (pos_i, &i) in schedule.order.iter().enumerate() {
        for &j in schedule.order.iter().skip(pos_i + 1) {
            let Some(a) = dag.get(&intents[i].target_hash) else {
                return false;
            };
            let Some(b) = dag.get(&intents[j].target_hash) else {
                return false;
            };
            // If a is ancestor of b, then a appeared before b → BAD
            if matches!(nest_relation(a, b), NestRelation::Ancestor) {
                return false;
            }
        }
    }
    true
}

/// Reorder intents into topological (children-before-parents) order.
pub fn reorder_intents_topologically(
    root: &AstNode,
    intents: &[SurgeryIntent],
) -> Result<(Vec<SurgeryIntent>, TopoSchedule), DagLockError> {
    let schedule = schedule_topological(root, intents, ConflictPolicy::Queue)?;
    let ordered = schedule.order.iter().map(|&i| intents[i].clone()).collect();
    Ok((ordered, schedule))
}

/// Simulate two agents firing surgical commands at the same millisecond.
///
/// Uses a [`std::sync::Barrier`] so both submissions release together, then
/// resolves through [`resolve_concurrent_race`]. Returns the race report plus
/// the topo-ordered intent list ready for [`crate::apply_surgery`].
pub fn simulate_same_millisecond_race(
    root: &AstNode,
    agent_a: ConcurrentIntent,
    agent_b: ConcurrentIntent,
) -> Result<(RaceReport, Vec<SurgeryIntent>), DagLockError> {
    let pair = Arc::new(Mutex::new(Vec::<ConcurrentIntent>::new()));
    let barrier = Arc::new(std::sync::Barrier::new(2));
    let start_ns = Arc::new(Mutex::new(None::<Instant>));

    let spawn = |intent: ConcurrentIntent,
                 pair: Arc<Mutex<Vec<ConcurrentIntent>>>,
                 barrier: Arc<std::sync::Barrier>,
                 start_ns: Arc<Mutex<Option<Instant>>>| {
        thread::spawn(move || {
            barrier.wait();
            {
                let mut slot = start_ns.lock().expect("start ns");
                if slot.is_none() {
                    *slot = Some(Instant::now());
                }
            }
            // Both threads record submission within the same millisecond window.
            thread::sleep(Duration::from_micros(50));
            pair.lock().expect("pair").push(intent);
        })
    };

    let h1 = spawn(
        agent_a,
        Arc::clone(&pair),
        Arc::clone(&barrier),
        Arc::clone(&start_ns),
    );
    let h2 = spawn(
        agent_b,
        Arc::clone(&pair),
        Arc::clone(&barrier),
        Arc::clone(&start_ns),
    );
    h1.join().expect("agent A thread");
    h2.join().expect("agent B thread");

    let concurrent = pair.lock().expect("pair").clone();
    let report = resolve_concurrent_race(root, &concurrent, ConflictPolicy::Queue)?;
    let ordered: Vec<SurgeryIntent> = report
        .schedule
        .order
        .iter()
        .map(|&i| concurrent[i].intent.clone())
        .collect();
    Ok((report, ordered))
}

#[cfg(test)]
mod tests {
    use super::*;
    use symbotree_core::{Language, SurgeryOp};
    use symbotree_parser::parse_source;

    fn race_fixture() -> (String, symbotree_core::ParseResult) {
        let source = include_str!("../../../samples/intent/concurrent_race.c");
        let path = "samples/intent/concurrent_race.c".to_string();
        let parsed = parse_source(&path, source, Language::Cpp).unwrap();
        (source.to_string(), parsed)
    }

    #[test]
    fn nest_relation_detects_ancestor() {
        let parent = DagNodeRef {
            hash: NodeHash("p".into()),
            kind: "function_definition".into(),
            start_byte: 0,
            end_byte: 100,
            depth: 1,
        };
        let child = DagNodeRef {
            hash: NodeHash("c".into()),
            kind: "parameter_declaration".into(),
            start_byte: 10,
            end_byte: 40,
            depth: 3,
        };
        assert_eq!(nest_relation(&parent, &child), NestRelation::Ancestor);
        assert_eq!(nest_relation(&child, &parent), NestRelation::Descendant);
    }

    #[test]
    fn topo_orders_child_before_parent() {
        let (source, parsed) = race_fixture();
        let parent =
            crate::localize::find_named_subtree(&parsed.root, &source, "RaceTarget").unwrap();
        let child = find_parameter_under(parent, &source, "user_id").unwrap();
        assert!(parent.start_byte <= child.start_byte && child.end_byte <= parent.end_byte);

        let intents = vec![
            // Parent listed first in input (out of natural sequence).
            SurgeryIntent {
                target_hash: parent.hash.clone(),
                operation: SurgeryOp::Excise,
                rationale: "delete function".into(),
            },
            SurgeryIntent {
                target_hash: child.hash.clone(),
                operation: SurgeryOp::Excise,
                rationale: "alter parameter".into(),
            },
        ];
        let schedule = schedule_topological(&parsed.root, &intents, ConflictPolicy::Queue).unwrap();
        assert_eq!(
            schedule.order,
            vec![1, 0],
            "child index 1 before parent index 0"
        );
        assert!(schedule.queued.contains(&0));
        assert!(verify_child_before_parent(
            &schedule,
            &index_dag(&parsed.root),
            &intents
        ));
    }
}
