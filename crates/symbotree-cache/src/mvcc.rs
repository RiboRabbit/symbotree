//! Actor-model MVCC for the SQLite AST cache (CACHE-204).
//!
//! # Why replicas instead of contending on the master file
//!
//! Autonomous agents edit ASTs concurrently. If every agent opened the
//! on-disk cache directly, writers would serialize inside SQLite and -- under
//! enough contention -- surface `SQLITE_BUSY` / `SQLITE_LOCKED` to callers
//! even with CACHE-201's WAL + `busy_timeout`. The MVCC layer therefore gives
//! each agent workflow a **private in-memory replica** of the master cache:
//! all of an agent's reads and speculative writes hit that replica, and only
//! a finished subtree merge touches the master.
//!
//! # Concurrency model: serialized commits on a single writer connection
//!
//! Chosen model: **one writer [`AstCache`] connection guarded by a
//! [`std::sync::Mutex`]**, with agent work happening off-lock against
//! in-memory replicas.
//!
//! | Approach | Why accepted / rejected |
//! |---|---|
//! | **Serialized commits (this crate)** | CAS merges are short critical sections; a mutex makes the busy/locked error codes unreachable on the MVCC path, and the Compare-And-Swap itself needs mutual exclusion to be atomic w.r.t. other merges. |
//! | Connection pool of writers | SQLite still allows only one writer at a time; a pool would re-introduce `SQLITE_BUSY` handling without buying parallelism on the commit path. |
//! | Rely on WAL + `busy_timeout` alone | Fine for opportunistic CLI overlap (and still configured on every connection as defence-in-depth), but "retry until the timeout then fail" is not the zero-busy guarantee this ticket requires for agent workflows. |
//!
//! WAL remains essential: [`SharedAstCache::branch`] takes a consistent
//! snapshot via SQLite's online backup API while readers (and the single
//! writer) may be active, and non-MVCC callers such as `symbotree-cli` can
//! still open the same file under CACHE-201's WAL + `busy_timeout` settings.
//! The mutex does **not** replace those pragmas; it is the MVCC commit
//! arbiter sitting above them.
//!
//! # Compare-And-Swap merge
//!
//! A merge is keyed on the content hash of the target subtree at the moment
//! the agent branched (or last observed it). If the master's
//! \(H_{\text{cached}}\) for that node changed -- another agent committed
//! first -- the merge returns [`MergeOutcome::Rejected`] carrying the
//! expected and actual hashes. Nothing is overwritten, and nothing panics.

use crate::{AstCache, HashMode};
use anyhow::{bail, Context, Result};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use symbotree_core::{AstNode, NodeHash, ParseResult, Redaction, MASK_PREFIX};
use thiserror::Error;

/// Typed rejection of a CAS merge: the subtree's cached hash moved under the
/// agent while it was working.
///
/// Callers can inspect `expected` (the hash the agent branched from) and
/// `actual` (what the master holds now) without parsing error strings.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error(
    "CAS merge rejected for {path} node {node_id}: expected hash {}, actual hash {}",
    .expected.as_str(),
    .actual.as_str()
)]
pub struct CasConflict {
    pub path: String,
    pub node_id: u64,
    /// Content hash the agent believed was current (branch / observe time).
    pub expected: NodeHash,
    /// Content hash currently stored on the master for the same node.
    pub actual: NodeHash,
}

/// Result of a CAS merge that did not hit an I/O or schema error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MergeOutcome {
    /// Master accepted the subtree; `new_hash` is the content hash now stored
    /// for the merged subtree root.
    Committed { new_hash: NodeHash },
    /// Another writer landed first. See [`CasConflict`].
    Rejected(CasConflict),
}

impl MergeOutcome {
    pub fn is_committed(&self) -> bool {
        matches!(self, Self::Committed { .. })
    }

    pub fn is_rejected(&self) -> bool {
        matches!(self, Self::Rejected(_))
    }

    pub fn conflict(&self) -> Option<&CasConflict> {
        match self {
            Self::Rejected(conflict) => Some(conflict),
            Self::Committed { .. } => None,
        }
    }
}

/// Thread-safe handle to the on-disk master AST cache.
///
/// Agent workflows should [`Self::branch`] a replica, mutate the replica, then
/// [`Self::cas_merge_subtree`] (or [`AgentReplica::commit_subtree`]) to publish
/// changes. Direct [`AstCache`] access for the master is available via
/// [`Self::with_master`] when a caller needs the pre-MVCC API under the same
/// serialized writer.
pub struct SharedAstCache {
    path: PathBuf,
    writer: Mutex<AstCache>,
}

impl SharedAstCache {
    /// Open (or create) the master cache at `path` with CACHE-201 WAL
    /// hardening and take exclusive ownership of its writer connection.
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref().to_path_buf();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("creating cache directory {}", parent.display()))?;
        }
        let path_str = path
            .to_str()
            .ok_or_else(|| anyhow::anyhow!("cache path is not valid UTF-8: {}", path.display()))?;
        let writer = AstCache::open(path_str)?;
        Ok(Self {
            path,
            writer: Mutex::new(writer),
        })
    }

    /// Filesystem path of the master database.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Run `f` with exclusive access to the master [`AstCache`].
    pub fn with_master<R>(&self, f: impl FnOnce(&mut AstCache) -> Result<R>) -> Result<R> {
        let mut guard = lock_writer(&self.writer)?;
        f(&mut guard)
    }

    /// Seed the master with a parse under the writer lock.
    pub fn upsert_parse(&self, parsed: &ParseResult) -> Result<()> {
        self.with_master(|master| master.upsert_parse(parsed))
    }

    /// Snapshot the master into a private in-memory [`AgentReplica`].
    ///
    /// The snapshot is taken under the writer lock via SQLite's online backup
    /// API so the replica is a transactionally consistent cut of files /
    /// nodes / edges / redactions / metadata. The lock is released before the
    /// agent begins work, so replicas never contend with each other.
    pub fn branch(&self) -> Result<AgentReplica> {
        let guard = lock_writer(&self.writer)?;
        let cache = guard
            .snapshot_in_memory()
            .context("branching agent replica")?;
        Ok(AgentReplica {
            cache,
            observed: HashMap::new(),
        })
    }

    /// Atomically merge `subtree` into the master if the target node's
    /// content hash still equals `expected`.
    ///
    /// Uses [`HashMode::Content`] as the CAS key (CACHE-202's invalidation
    /// hash). A structural-only CAS would treat renames as no-ops and allow
    /// dirty writes that change leaf text.
    pub fn cas_merge_subtree(
        &self,
        path: &str,
        node_id: u64,
        expected: &NodeHash,
        subtree: &AstNode,
        redactions: &[Redaction],
    ) -> Result<MergeOutcome> {
        self.cas_merge_subtree_with(
            path,
            node_id,
            expected,
            subtree,
            redactions,
            HashMode::Content,
        )
    }

    /// [`Self::cas_merge_subtree`] with an explicit CAS hash mode.
    pub fn cas_merge_subtree_with(
        &self,
        path: &str,
        node_id: u64,
        expected: &NodeHash,
        subtree: &AstNode,
        redactions: &[Redaction],
        mode: HashMode,
    ) -> Result<MergeOutcome> {
        if subtree.id != node_id {
            bail!(
                "CAS subtree root id {} does not match target node_id {node_id}",
                subtree.id
            );
        }
        for redaction in redactions {
            if !redaction.mask.starts_with(MASK_PREFIX) {
                bail!(
                    "refusing to CAS-merge a redaction whose token is not a {MASK_PREFIX} mask \
                     (path {path}, span {}..{})",
                    redaction.start_byte,
                    redaction.end_byte
                );
            }
        }

        let mut guard = lock_writer(&self.writer)?;
        let actual = match mode {
            HashMode::Content => guard.node_content_hash(path, node_id)?,
            HashMode::Structural => guard.node_structural_hash(path, node_id)?,
        };
        let Some(actual) = actual else {
            bail!("CAS merge target {path} node {node_id} does not exist on the master");
        };
        if &actual != expected {
            return Ok(MergeOutcome::Rejected(CasConflict {
                path: path.to_string(),
                node_id,
                expected: expected.clone(),
                actual,
            }));
        }

        guard
            .install_subtree(path, node_id, subtree, redactions)
            .with_context(|| format!("installing CAS subtree for {path} node {node_id}"))?;

        let new_hash = match mode {
            HashMode::Content => subtree.content_hash.clone(),
            HashMode::Structural => subtree.hash.clone(),
        };
        Ok(MergeOutcome::Committed { new_hash })
    }

    /// Whole-file CAS: publish the replica's parse of `path` when the master's
    /// content root hash still matches `expected`.
    pub fn cas_merge_file(
        &self,
        expected_content_root: &NodeHash,
        parsed: &ParseResult,
    ) -> Result<MergeOutcome> {
        for redaction in &parsed.redactions {
            if !redaction.mask.starts_with(MASK_PREFIX) {
                bail!(
                    "refusing to CAS-merge a redaction whose token is not a {MASK_PREFIX} mask \
                     (path {}, span {}..{})",
                    parsed.path,
                    redaction.start_byte,
                    redaction.end_byte
                );
            }
        }

        let mut guard = lock_writer(&self.writer)?;
        let actual = guard.content_root_hash(&parsed.path)?;
        let Some(actual) = actual else {
            bail!(
                "CAS file merge target {} does not exist on the master",
                parsed.path
            );
        };
        if &actual != expected_content_root {
            let root_id = guard.root_node_id(&parsed.path)?.unwrap_or(parsed.root.id);
            return Ok(MergeOutcome::Rejected(CasConflict {
                path: parsed.path.clone(),
                node_id: root_id,
                expected: expected_content_root.clone(),
                actual,
            }));
        }

        guard.upsert_parse(parsed)?;
        Ok(MergeOutcome::Committed {
            new_hash: parsed.root.content_hash.clone(),
        })
    }
}

/// Private in-memory replica an agent reads and writes against.
pub struct AgentReplica {
    cache: AstCache,
    /// Content hashes observed before the agent's first local mutation of
    /// each `(path, node_id)`, i.e. the CAS expected values.
    observed: HashMap<(String, u64), NodeHash>,
}

impl AgentReplica {
    /// Borrow the replica cache (read APIs: subtree, hashes, diff, ...).
    pub fn cache(&self) -> &AstCache {
        &self.cache
    }

    /// Borrow the replica cache mutably (local upserts / subtree replaces).
    pub fn cache_mut(&mut self) -> &mut AstCache {
        &mut self.cache
    }

    /// Record the master's content hash for `node_id` (no-op if already
    /// recorded) and return it. Call before mutating so a later commit knows
    /// what to Compare-And-Swap against.
    pub fn observe(&mut self, path: &str, node_id: u64) -> Result<NodeHash> {
        let key = (path.to_string(), node_id);
        if let Some(hash) = self.observed.get(&key) {
            return Ok(hash.clone());
        }
        let hash = self
            .cache
            .node_content_hash(path, node_id)?
            .with_context(|| format!("observe: {path} node {node_id} missing from replica"))?;
        self.observed.insert(key, hash.clone());
        Ok(hash)
    }

    /// Replace a subtree on the replica after observing its base hash.
    pub fn replace_subtree(&mut self, path: &str, node_id: u64, subtree: &AstNode) -> Result<()> {
        self.observe(path, node_id)?;
        self.cache
            .install_subtree(path, node_id, subtree, &[])
            .with_context(|| format!("replica replace_subtree {path} node {node_id}"))
    }

    /// Local whole-file write on the replica, observing the prior content
    /// root hash for a later [`Self::commit_file`].
    pub fn upsert_parse(&mut self, parsed: &ParseResult) -> Result<()> {
        if let Some(root_id) = self.cache.root_node_id(&parsed.path)? {
            let _ = self.observe(&parsed.path, root_id);
        } else if let Some(hash) = self.cache.content_root_hash(&parsed.path)? {
            // File row exists without nodes -- still record something useful.
            self.observed
                .insert((parsed.path.clone(), parsed.root.id), hash);
        }
        self.cache.upsert_parse(parsed)
    }

    /// CAS-publish a previously replaced subtree to `master`.
    pub fn commit_subtree(
        &self,
        master: &SharedAstCache,
        path: &str,
        node_id: u64,
    ) -> Result<MergeOutcome> {
        let expected = self
            .observed
            .get(&(path.to_string(), node_id))
            .cloned()
            .or_else(|| self.cache.node_content_hash(path, node_id).ok().flatten())
            .with_context(|| {
                format!("commit_subtree: no observed hash for {path} node {node_id}")
            })?;
        let subtree = self
            .cache
            .subtree_as_ast(path, node_id)?
            .with_context(|| format!("commit_subtree: missing subtree {path} node {node_id}"))?;
        let redactions = self.redactions_for_subtree(path, node_id)?;
        master.cas_merge_subtree(path, node_id, &expected, &subtree, &redactions)
    }

    /// CAS-publish a whole file from the replica to `master`.
    pub fn commit_file(&self, master: &SharedAstCache, path: &str) -> Result<MergeOutcome> {
        let root_id = self
            .cache
            .root_node_id(path)?
            .with_context(|| format!("commit_file: no root for {path}"))?;
        let expected = self
            .observed
            .get(&(path.to_string(), root_id))
            .cloned()
            .or_else(|| self.cache.content_root_hash(path).ok().flatten())
            .with_context(|| format!("commit_file: no observed content root for {path}"))?;

        // Rebuild a ParseResult from the replica's cached rows. Row/column
        // positions are not persisted (CACHE-201 stores byte spans only), so
        // they are zeroed -- hashes and structure are what the master needs.
        let root = self
            .cache
            .subtree_as_ast(path, root_id)?
            .with_context(|| format!("commit_file: missing tree for {path}"))?;
        let language = self
            .cache
            .file_language(path)?
            .with_context(|| format!("commit_file: missing language for {path}"))?;
        let source_hash = self
            .cache
            .source_hash(path)?
            .with_context(|| format!("commit_file: missing source_hash for {path}"))?;
        let redactions = self.cache.redactions(path)?;
        let parsed = ParseResult {
            path: path.to_string(),
            language,
            node_count: count_ast_nodes(&root),
            root,
            source_hash,
            redactions: redactions
                .into_iter()
                .map(|r| Redaction {
                    mask: r.mask,
                    kind: r.kind,
                    start_byte: r.start_byte,
                    end_byte: r.end_byte,
                    node_id: r.node_id,
                })
                .collect(),
        };
        master.cas_merge_file(&expected, &parsed)
    }

    fn redactions_for_subtree(&self, path: &str, node_id: u64) -> Result<Vec<Redaction>> {
        let rows = self.cache.subtree(path, node_id)?;
        let ids: std::collections::HashSet<u64> = rows.iter().map(|n| n.node_id).collect();
        let min_start = rows.iter().map(|n| n.start_byte).min().unwrap_or(0);
        let max_end = rows.iter().map(|n| n.end_byte).max().unwrap_or(0);
        Ok(self
            .cache
            .redactions(path)?
            .into_iter()
            .filter(|r| {
                r.node_id.map(|id| ids.contains(&id)).unwrap_or(false)
                    || (r.start_byte >= min_start && r.end_byte <= max_end)
            })
            .map(|r| Redaction {
                mask: r.mask,
                kind: r.kind,
                start_byte: r.start_byte,
                end_byte: r.end_byte,
                node_id: r.node_id,
            })
            .collect())
    }
}

fn lock_writer(mutex: &Mutex<AstCache>) -> Result<MutexGuard<'_, AstCache>> {
    mutex
        .lock()
        .map_err(|_| anyhow::anyhow!("shared AST cache writer mutex poisoned"))
}

fn count_ast_nodes(node: &AstNode) -> usize {
    1 + node.children.iter().map(count_ast_nodes).sum::<usize>()
}

#[cfg(test)]
mod tests {
    use super::*;
    use symbotree_core::{rehash_node, Language};

    fn leaf(id: u64, kind: &str, text: &str, span: (usize, usize)) -> AstNode {
        let mut node = AstNode {
            id,
            kind: kind.into(),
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

    fn block(id: u64, children: Vec<AstNode>, span: (usize, usize)) -> AstNode {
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
            children,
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

    fn seed_two_blocks(master: &SharedAstCache) -> (u64, u64, NodeHash, NodeHash) {
        let a = block(1, vec![leaf(2, "identifier", "alpha", (0, 5))], (0, 5));
        let b = block(3, vec![leaf(4, "identifier", "beta", (6, 10))], (6, 10));
        let a_hash = a.content_hash.clone();
        let b_hash = b.content_hash.clone();
        let root = module(vec![a, b]);
        let parsed = ParseResult {
            path: "demo.py".into(),
            language: Language::Python,
            node_count: count_ast_nodes(&root),
            root,
            source_hash: NodeHash::from_bytes(b"demo"),
            redactions: vec![],
        };
        master.upsert_parse(&parsed).unwrap();
        (1, 3, a_hash, b_hash)
    }

    #[test]
    fn second_writer_to_the_same_subtree_is_rejected_with_hashes() {
        let dir = tempfile::tempdir().unwrap();
        let master = SharedAstCache::open(dir.path().join("master.db")).unwrap();
        let (node_a, _, hash_a, _) = seed_two_blocks(&master);

        let mut agent1 = master.branch().unwrap();
        let mut agent2 = master.branch().unwrap();

        let edited = block(node_a, vec![leaf(2, "identifier", "ALPHA", (0, 5))], (0, 5));
        let other_edit = block(node_a, vec![leaf(2, "identifier", "alphA", (0, 5))], (0, 5));

        agent1.replace_subtree("demo.py", node_a, &edited).unwrap();
        agent2
            .replace_subtree("demo.py", node_a, &other_edit)
            .unwrap();

        let first = agent1.commit_subtree(&master, "demo.py", node_a).unwrap();
        let second = agent2.commit_subtree(&master, "demo.py", node_a).unwrap();

        assert!(first.is_committed(), "{first:?}");
        let conflict = second.conflict().expect("second commit must be rejected");
        assert_eq!(conflict.expected, hash_a);
        assert_eq!(conflict.actual, edited.content_hash);
        assert_eq!(conflict.node_id, node_a);
        assert_eq!(conflict.path, "demo.py");
    }

    #[test]
    fn distinct_subtree_commits_both_succeed() {
        let dir = tempfile::tempdir().unwrap();
        let master = SharedAstCache::open(dir.path().join("master.db")).unwrap();
        let (node_a, node_b, _, _) = seed_two_blocks(&master);

        let mut agent1 = master.branch().unwrap();
        let mut agent2 = master.branch().unwrap();
        let edited_a = block(node_a, vec![leaf(2, "identifier", "ALPHA", (0, 5))], (0, 5));
        let edited_b = block(
            node_b,
            vec![leaf(4, "identifier", "BETA", (6, 10))],
            (6, 10),
        );
        agent1
            .replace_subtree("demo.py", node_a, &edited_a)
            .unwrap();
        agent2
            .replace_subtree("demo.py", node_b, &edited_b)
            .unwrap();

        assert!(agent1
            .commit_subtree(&master, "demo.py", node_a)
            .unwrap()
            .is_committed());
        assert!(agent2
            .commit_subtree(&master, "demo.py", node_b)
            .unwrap()
            .is_committed());

        let tree = master
            .with_master(|m| m.cached_tree("demo.py"))
            .unwrap()
            .unwrap();
        assert_eq!(tree.children[0].content_hash, edited_a.content_hash);
        assert_eq!(tree.children[1].content_hash, edited_b.content_hash);
        master
            .with_master(|m| {
                m.verify_merkle("demo.py")
                    .map(|r| assert!(r.is_consistent(), "{r:?}"))
            })
            .unwrap();
    }
}
