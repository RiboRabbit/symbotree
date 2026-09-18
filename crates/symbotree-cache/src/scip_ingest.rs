//! WORLD-4015 — SCIP-JSON as a CACHE-201 **extractor adapter**.
//!
//! WORLD-4010 §3.15: Graphify `scip_ingest.py` is an unwired skeleton
//! (SCIP-JSON → nodes/edges, stub externals so edges never dangle). Steal the
//! **job**, not the crate. Native second pass remains WORLD-4011
//! [`crate::cross_file`]. This adapter sits **beside** it.
//!
//! SCIP symbol wires are **not** `H_node` / `nodes.hash` / surgery addresses.
//! Opt-in / fail-closed: `SYMBOTREE_SCIP_INGEST=1`. Persist uses `scip_ref`
//! so 4011 re-resolve does not wipe the adapter rows. `mcp_tools_new=0`.

use anyhow::{Context, Result};
use rusqlite::params;
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeMap;
use symbotree_core::{AsgEdgeType, EdgeConfidence};

use crate::AstCache;

pub const TICKET: &str = "WORLD-4015";
pub const EPIC: &str = "WORLD-4010";
pub const ROLE_EXTRACTOR_ADAPTER: &str = "extractor_adapter";
pub const SYMBOL_PREFIX: &str = "scip_v1:";
pub const CLAIM_BOUND: &str = "scip_extractor_not_h_node_identity";
pub const INGEST_FLAG: &str = "SYMBOTREE_SCIP_INGEST";
pub const EXTERNAL_STUB_PATH: &str = "external:scip";
pub const FIXTURE_REL: &str = "docs/project-files/14-world/WORLD-4015-scip-ingest-fixture.json";
pub const SCHEMA_REL: &str = "docs/project-files/14-world/WORLD-4015-scip-ingest-schema.json";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScipNodeKind {
    InCorpus,
    ExternalStub,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScipNode {
    pub symbol_wire: String,
    pub scip_symbol: String,
    pub path: String,
    pub ident: String,
    pub kind: ScipNodeKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScipEdge {
    pub from_symbol: String,
    pub to_symbol: String,
    pub from_path: String,
    pub to_path: String,
    pub from_ident: String,
    pub to_ident: String,
    pub confidence: EdgeConfidence,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ScipGraph {
    pub nodes: Vec<ScipNode>,
    pub edges: Vec<ScipEdge>,
}

impl ScipGraph {
    pub fn never_dangles(&self) -> bool {
        let keys: std::collections::BTreeSet<&str> =
            self.nodes.iter().map(|n| n.scip_symbol.as_str()).collect();
        self.edges.iter().all(|edge| {
            keys.contains(edge.from_symbol.as_str()) && keys.contains(edge.to_symbol.as_str())
        })
    }

    pub fn stub_count(&self) -> usize {
        self.nodes
            .iter()
            .filter(|n| n.kind == ScipNodeKind::ExternalStub)
            .count()
    }

    pub fn extracted_count(&self) -> usize {
        self.edges
            .iter()
            .filter(|e| e.confidence == EdgeConfidence::Extracted)
            .count()
    }

    pub fn ambiguous_count(&self) -> usize {
        self.edges
            .iter()
            .filter(|e| e.confidence == EdgeConfidence::Ambiguous)
            .count()
    }
}

#[derive(Debug, Deserialize)]
struct FixtureIndex {
    ticket: String,
    role: String,
    not_h_node: bool,
    not_nodes_hash: bool,
    not_surgery_address: bool,
    documents: Vec<FixtureDocument>,
}

#[derive(Debug, Deserialize)]
struct FixtureDocument {
    relative_path: String,
    occurrences: Vec<FixtureOccurrence>,
}

#[derive(Debug, Deserialize)]
struct FixtureOccurrence {
    symbol: String,
    roles: Vec<String>,
    ident: Option<String>,
}

/// Wire form. Never a 64-char Merkle `H_node`.
pub fn encode_symbol(scip_symbol: &str) -> String {
    format!("{SYMBOL_PREFIX}{scip_symbol}")
}

pub fn is_scip_symbol_wire(hash: &str) -> bool {
    let trimmed = hash.trim();
    trimmed.starts_with(SYMBOL_PREFIX) || trimmed.starts_with(EXTERNAL_STUB_PATH)
}

pub fn ingest_enabled() -> bool {
    matches!(std::env::var(INGEST_FLAG), Ok(v) if v == "1")
}

pub fn ident_from_scip_symbol(symbol: &str) -> String {
    let tail = symbol.rsplit('/').next().unwrap_or(symbol).trim();
    let tail = tail.trim_end_matches('.').trim_end_matches("()");
    tail.split_whitespace()
        .last()
        .unwrap_or(tail)
        .trim()
        .to_string()
}

fn is_definition(roles: &[String]) -> bool {
    roles.iter().any(|role| {
        let folded = role.trim().to_ascii_lowercase();
        folded == "definition" || folded == "def" || folded == "1"
    })
}

fn is_reference(roles: &[String]) -> bool {
    roles.iter().any(|role| {
        let folded = role.trim().to_ascii_lowercase();
        folded == "reference" || folded == "ref" || folded == "8"
    })
}

/// Parse the committed SCIP-JSON fixture (or an equivalent index object).
pub fn parse_scip_index(index: &Value) -> Result<ScipGraph> {
    let parsed: FixtureIndex = serde_json::from_value(index.clone())
        .with_context(|| format!("{TICKET}: SCIP index JSON must match the committed schema"))?;
    if parsed.ticket != TICKET {
        anyhow::bail!("{TICKET}: ticket mismatch `{}`", parsed.ticket);
    }
    if parsed.role != ROLE_EXTRACTOR_ADAPTER {
        anyhow::bail!("{TICKET}: role must be {ROLE_EXTRACTOR_ADAPTER}");
    }
    if !parsed.not_h_node || !parsed.not_nodes_hash || !parsed.not_surgery_address {
        anyhow::bail!("{TICKET}: honesty flags must refuse identity");
    }
    Ok(graph_from_fixture(&parsed))
}

pub fn load_committed_fixture(repo_root: &std::path::Path) -> Result<ScipGraph> {
    let text = std::fs::read_to_string(repo_root.join(FIXTURE_REL))
        .with_context(|| format!("{TICKET}: missing fixture {FIXTURE_REL}"))?;
    let index: Value = serde_json::from_str(&text)?;
    parse_scip_index(&index)
}

fn graph_from_fixture(index: &FixtureIndex) -> ScipGraph {
    let mut defs: BTreeMap<String, (String, String)> = BTreeMap::new();
    for doc in &index.documents {
        for occ in &doc.occurrences {
            if !is_definition(&occ.roles) {
                continue;
            }
            let ident = occ
                .ident
                .clone()
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| ident_from_scip_symbol(&occ.symbol));
            defs.insert(occ.symbol.clone(), (doc.relative_path.clone(), ident));
        }
    }

    let mut nodes: BTreeMap<String, ScipNode> = BTreeMap::new();
    let mut edges: Vec<ScipEdge> = Vec::new();

    for (symbol, (path, ident)) in &defs {
        nodes.insert(
            symbol.clone(),
            ScipNode {
                symbol_wire: encode_symbol(symbol),
                scip_symbol: symbol.clone(),
                path: path.clone(),
                ident: ident.clone(),
                kind: ScipNodeKind::InCorpus,
            },
        );
    }

    for doc in &index.documents {
        for occ in &doc.occurrences {
            if !is_reference(&occ.roles) {
                continue;
            }
            let from_ident = occ
                .ident
                .clone()
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| ident_from_scip_symbol(&occ.symbol));
            let from_symbol = format!("{}#{}", doc.relative_path, occ.symbol);
            nodes.entry(from_symbol.clone()).or_insert(ScipNode {
                symbol_wire: encode_symbol(&from_symbol),
                scip_symbol: from_symbol.clone(),
                path: doc.relative_path.clone(),
                ident: from_ident.clone(),
                kind: ScipNodeKind::InCorpus,
            });

            let (to_path, to_ident, to_kind, to_key) = match defs.get(&occ.symbol) {
                Some((path, ident)) => (
                    path.clone(),
                    ident.clone(),
                    ScipNodeKind::InCorpus,
                    occ.symbol.clone(),
                ),
                None => {
                    let stub_ident = ident_from_scip_symbol(&occ.symbol);
                    (
                        EXTERNAL_STUB_PATH.to_string(),
                        stub_ident,
                        ScipNodeKind::ExternalStub,
                        occ.symbol.clone(),
                    )
                }
            };
            nodes.entry(to_key.clone()).or_insert(ScipNode {
                symbol_wire: encode_symbol(&occ.symbol),
                scip_symbol: to_key.clone(),
                path: to_path.clone(),
                ident: to_ident.clone(),
                kind: to_kind,
            });
            let confidence = match to_kind {
                ScipNodeKind::InCorpus => EdgeConfidence::Extracted,
                ScipNodeKind::ExternalStub => EdgeConfidence::Ambiguous,
            };
            edges.push(ScipEdge {
                from_symbol: from_symbol.clone(),
                to_symbol: to_key,
                from_path: doc.relative_path.clone(),
                to_path,
                from_ident,
                to_ident,
                confidence,
            });
        }
    }

    ScipGraph {
        nodes: nodes.into_values().collect(),
        edges,
    }
}

struct PlannedScipEdge {
    from_path: String,
    from_node_id: u64,
    to_path: String,
    to_node_id: u64,
    ordinal: i64,
    confidence: EdgeConfidence,
}

impl AstCache {
    /// Fail-closed persist. Empty unless `SYMBOTREE_SCIP_INGEST=1`.
    pub fn ingest_scip_graph(&mut self, graph: &ScipGraph) -> Result<usize> {
        if !ingest_enabled() {
            return Ok(0);
        }
        self.ingest_scip_graph_unchecked(graph)
    }

    /// Algorithm body (tests / lockstep). Does not write SCIP wires into `nodes.hash`.
    pub fn ingest_scip_graph_unchecked(&mut self, graph: &ScipGraph) -> Result<usize> {
        if !graph.never_dangles() {
            anyhow::bail!("{TICKET}: refusing to persist a dangling SCIP graph");
        }
        let mut planned: Vec<PlannedScipEdge> = Vec::new();
        let mut ordinal = 0i64;
        for edge in &graph.edges {
            if edge.confidence != EdgeConfidence::Extracted {
                continue;
            }
            if edge.to_path == EXTERNAL_STUB_PATH || edge.from_path == EXTERNAL_STUB_PATH {
                continue;
            }
            let Some(from_node) = self.node_by_ident(&edge.from_path, &edge.from_ident)? else {
                continue;
            };
            let Some(to_node) = self.node_by_ident(&edge.to_path, &edge.to_ident)? else {
                continue;
            };
            if is_scip_symbol_wire(&from_node.hash.0) || is_scip_symbol_wire(&to_node.hash.0) {
                anyhow::bail!("{TICKET}: refusing SCIP wire as nodes.hash identity");
            }
            planned.push(PlannedScipEdge {
                from_path: edge.from_path.clone(),
                from_node_id: from_node.node_id,
                to_path: edge.to_path.clone(),
                to_node_id: to_node.node_id,
                ordinal,
                confidence: EdgeConfidence::Extracted,
            });
            ordinal += 1;
        }
        self.persist_scip_ref_edges(&planned)?;
        Ok(planned.len())
    }

    fn persist_scip_ref_edges(&mut self, edges: &[PlannedScipEdge]) -> Result<()> {
        let tx = self.conn.transaction()?;
        tx.execute(
            "DELETE FROM edges WHERE edge_type = ?1",
            params![AsgEdgeType::ScipRef.as_str()],
        )?;
        {
            let mut insert = tx.prepare(
                "INSERT INTO edges (path, parent_id, child_id, ordinal, edge_type, confidence)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            )?;
            for edge in edges {
                let parent_id: i64 = tx
                    .query_row(
                        "SELECT id FROM nodes INDEXED BY idx_nodes_path_node_id
                         WHERE path = ?1 AND node_id = ?2",
                        params![edge.from_path, edge.from_node_id as i64],
                        |row| row.get(0),
                    )
                    .with_context(|| {
                        format!(
                            "SCIP edge from {}.{} missing from cache",
                            edge.from_path, edge.from_node_id
                        )
                    })?;
                let child_id: i64 = tx
                    .query_row(
                        "SELECT id FROM nodes INDEXED BY idx_nodes_path_node_id
                         WHERE path = ?1 AND node_id = ?2",
                        params![edge.to_path, edge.to_node_id as i64],
                        |row| row.get(0),
                    )
                    .with_context(|| {
                        format!(
                            "SCIP edge to {}.{} missing from cache",
                            edge.to_path, edge.to_node_id
                        )
                    })?;
                insert.execute(params![
                    edge.from_path,
                    parent_id,
                    child_id,
                    edge.ordinal,
                    AsgEdgeType::ScipRef.as_str(),
                    edge.confidence.as_str()
                ])?;
            }
        }
        tx.commit()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::AstCache;
    use std::sync::{Mutex, OnceLock};
    use symbotree_core::{Language, MaskPolicy};
    use symbotree_parser::parse_source_with;

    fn env_lock() -> &'static Mutex<()> {
        static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
        LOCK.get_or_init(|| Mutex::new(()))
    }

    struct IngestFlagGuard {
        prev: Option<String>,
    }

    impl IngestFlagGuard {
        fn set(value: Option<&str>) -> Self {
            let prev = std::env::var(INGEST_FLAG).ok();
            match value {
                Some(v) => std::env::set_var(INGEST_FLAG, v),
                None => std::env::remove_var(INGEST_FLAG),
            }
            Self { prev }
        }
    }

    impl Drop for IngestFlagGuard {
        fn drop(&mut self) {
            match self.prev.take() {
                Some(v) => std::env::set_var(INGEST_FLAG, v),
                None => std::env::remove_var(INGEST_FLAG),
            }
        }
    }

    fn repo_root() -> std::path::PathBuf {
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .canonicalize()
            .expect("workspace root")
    }

    fn fixture_graph() -> ScipGraph {
        load_committed_fixture(&repo_root()).expect("WORLD-4015 fixture")
    }

    fn load_4011(cache: &mut AstCache) {
        let root = repo_root();
        for rel in [
            "samples/world-4011/a.rs",
            "samples/world-4011/b.rs",
            "samples/world-4011/c.rs",
        ] {
            let source_text = std::fs::read_to_string(root.join(rel)).unwrap();
            let parsed =
                parse_source_with(rel, &source_text, Language::Rust, MaskPolicy::disabled())
                    .unwrap();
            cache
                .upsert_parse_with_ident_source(&parsed, &source_text)
                .unwrap();
        }
    }

    #[test]
    fn world_4015_symbol_wire_is_tagged_not_h_node() {
        let graph = fixture_graph();
        assert!(graph.never_dangles());
        assert!(graph.stub_count() >= 1);
        assert!(graph.extracted_count() >= 1);
        assert!(graph.ambiguous_count() >= 1);
        for node in &graph.nodes {
            assert!(node.symbol_wire.starts_with(SYMBOL_PREFIX));
            assert_ne!(node.symbol_wire.len(), 64);
            assert!(is_scip_symbol_wire(&node.symbol_wire));
            assert!(!is_scip_symbol_wire("cafebabe"));
        }
        assert!(is_scip_symbol_wire(EXTERNAL_STUB_PATH));
    }

    #[test]
    fn world_4015_schema_honesty_flags() {
        let schema_text = std::fs::read_to_string(repo_root().join(SCHEMA_REL)).unwrap();
        let schema: Value = serde_json::from_str(&schema_text).unwrap();
        assert_eq!(
            schema["properties"]["role"]["const"],
            ROLE_EXTRACTOR_ADAPTER
        );
        assert_eq!(schema["properties"]["not_h_node"]["const"], true);
        assert_eq!(schema["properties"]["not_nodes_hash"]["const"], true);
        assert_eq!(schema["properties"]["not_surgery_address"]["const"], true);
    }

    #[test]
    fn world_4015_default_ingest_is_fail_closed() {
        let _lock = env_lock().lock().unwrap_or_else(|p| p.into_inner());
        let _guard = IngestFlagGuard::set(None);
        assert!(!ingest_enabled());
        let graph = fixture_graph();
        let mut cache = AstCache::open_in_memory().unwrap();
        load_4011(&mut cache);
        let inserted = cache.ingest_scip_graph(&graph).unwrap();
        assert_eq!(inserted, 0);
        let scip_n = cache
            .asg_edges()
            .unwrap()
            .iter()
            .filter(|e| e.edge_type == AsgEdgeType::ScipRef.as_str())
            .count();
        assert_eq!(scip_n, 0);
    }

    #[test]
    fn world_4015_opt_in_persists_extracted_beside_4011() {
        let _lock = env_lock().lock().unwrap_or_else(|p| p.into_inner());
        let _guard = IngestFlagGuard::set(Some("1"));
        assert!(ingest_enabled());
        let graph = fixture_graph();
        let mut cache = AstCache::open_in_memory().unwrap();
        load_4011(&mut cache);
        let honesty_before = cache.resolve_cross_file_edges().unwrap();
        assert!(honesty_before.extracted_n >= 1);
        let inserted = cache.ingest_scip_graph(&graph).unwrap();
        assert!(inserted >= 1, "in-corpus foo reference must persist");
        let honesty_after = cache.resolve_cross_file_edges().unwrap();
        let asg = cache.asg_edges().unwrap();
        let scip: Vec<_> = asg
            .iter()
            .filter(|e| e.edge_type == AsgEdgeType::ScipRef.as_str())
            .collect();
        assert_eq!(scip.len(), inserted);
        assert!(scip.iter().all(|e| e.confidence == "EXTRACTED"));
        assert!(scip.iter().all(|e| e.to_path != EXTERNAL_STUB_PATH));
        assert!(scip.iter().all(|e| e.allows_surgery_bind()));
        assert!(scip
            .iter()
            .all(|e| !is_scip_symbol_wire(&e.from_hash) && !is_scip_symbol_wire(&e.to_hash)));
        let calls = asg
            .iter()
            .filter(|e| e.edge_type == AsgEdgeType::Calls.as_str())
            .count();
        assert!(
            calls >= 1,
            "4011 calls must survive scip_ref persist: {asg:?}"
        );
        assert!(honesty_after.extracted_n >= honesty_before.extracted_n);
        cache.validate_schema().unwrap();
        let merkle = cache.verify_merkle("samples/world-4011/a.rs").unwrap();
        assert!(merkle.is_consistent());
    }

    #[test]
    fn world_4015_stubs_are_not_sqlite_nodes() {
        let graph = fixture_graph();
        assert!(graph
            .nodes
            .iter()
            .any(|n| n.kind == ScipNodeKind::ExternalStub && n.path == EXTERNAL_STUB_PATH));
        let mut cache = AstCache::open_in_memory().unwrap();
        load_4011(&mut cache);
        cache.ingest_scip_graph_unchecked(&graph).unwrap();
        let paths = cache.cached_file_paths().unwrap();
        assert!(!paths.iter().any(|p| p == EXTERNAL_STUB_PATH));
        assert!(!paths.iter().any(|p| p.starts_with(SYMBOL_PREFIX)));
    }
}
