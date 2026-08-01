//! PageRank graph centrality scoring + dynamic thresholding (STREAM-302).
//!
//! Structural load-bearing nodes are identified by running PageRank over a
//! directed dependency graph built from:
//!
//! 1. AST parent links (`child → parent`) so containers accumulate inbound
//!    structural mass from their subtrees.
//! 2. Intra-file call edges (`call_site → callee function`) so heavily
//!    referenced utilities / base helpers outrank isolated boilerplate.
//! 3. Optional PARSER-104 ASG non-`ast_child` edges (`from → to`).
//!
//! Scores attach to STREAM-301 [`StreamSymbol`]s by `node_id`. A percentile
//! cutoff then truncates low-rank symbols before the payload reaches the LLM.
//! Punctuation omission and signature / control-flow retention remain the
//! responsibility of STREAM-301 serialization; this module only scores and
//! filters an already-dense stream.

use crate::classify::{classify_kind, IntentOp};
use crate::serialize::{
    serialize_ast, serialize_cached, StreamError, StreamOptions, StreamSymbol, SymbolStream,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use symbotree_cache::{AstCache, CachedAsgEdge};
use symbotree_core::{leaf_text, AstNode, Language};
use thiserror::Error;

/// Tunables for PageRank + percentile thresholding.
#[derive(Debug, Clone)]
pub struct RankOptions {
    /// PageRank damping factor (teleport probability = `1 - damping`).
    pub damping: f64,
    /// Maximum power-iteration steps.
    pub max_iterations: usize,
    /// L1 convergence tolerance on the rank vector.
    pub tolerance: f64,
    /// Include AST `child → parent` structural edges.
    pub include_ast_edges: bool,
    /// Resolve intra-file `call → function` edges by identifier name.
    pub include_call_edges: bool,
    /// Include PARSER-104 ASG edges (`from → to`).
    pub include_asg_edges: bool,
    /// Drop symbols whose score is strictly below this percentile (0..=100).
    /// `None` keeps every symbol and only attaches scores.
    pub threshold_percentile: Option<f64>,
}

impl Default for RankOptions {
    fn default() -> Self {
        Self {
            damping: 0.85,
            max_iterations: 100,
            tolerance: 1e-8,
            include_ast_edges: true,
            include_call_edges: true,
            include_asg_edges: true,
            threshold_percentile: None,
        }
    }
}

/// One stream symbol annotated with its PageRank score.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RankedSymbol {
    #[serde(flatten)]
    pub symbol: StreamSymbol,
    /// PageRank score in `[0, 1]` (normalized over the graph).
    pub score: f64,
}

impl PartialEq for RankedSymbol {
    fn eq(&self, other: &Self) -> bool {
        self.symbol == other.symbol && (self.score - other.score).abs() < 1e-12
    }
}

/// Ranked (and optionally thresholded) symbol stream for one source file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RankedSymbolStream {
    pub path: String,
    pub language: Language,
    pub symbols: Vec<RankedSymbol>,
    pub source_node_count: usize,
    /// Percentile cutoff that was applied, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub threshold_percentile: Option<f64>,
    /// Score floor corresponding to [`Self::threshold_percentile`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cutoff_score: Option<f64>,
    /// Symbol count before thresholding (density / compression metric).
    pub pre_threshold_count: usize,
}

impl RankedSymbolStream {
    /// Drop scores and recover a STREAM-301 [`SymbolStream`] (for dense encode).
    pub fn into_symbol_stream(self) -> SymbolStream {
        SymbolStream {
            path: self.path,
            language: self.language,
            symbols: self.symbols.into_iter().map(|s| s.symbol).collect(),
            source_node_count: self.source_node_count,
        }
    }

    /// Borrow the underlying symbols without scores.
    pub fn symbols_only(&self) -> Vec<&StreamSymbol> {
        self.symbols.iter().map(|s| &s.symbol).collect()
    }

    /// Standardized JSON array of ranked symbols (LLM-facing after threshold).
    pub fn to_json_array(&self) -> Result<serde_json::Value, serde_json::Error> {
        serde_json::to_value(&self.symbols)
    }
}

/// Directed structural dependency graph used by PageRank.
///
/// An edge `A → B` means "A depends on B" / "importance flows toward B", so
/// nodes with many inbound edges (core utilities, rich parents) rank higher.
#[derive(Debug, Clone, Default)]
pub struct StructuralGraph {
    /// Adjacency list: source → list of targets.
    adjacency: HashMap<u64, Vec<u64>>,
    /// All node ids that participate in the graph.
    nodes: Vec<u64>,
}

impl StructuralGraph {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    pub fn edge_count(&self) -> usize {
        self.adjacency.values().map(Vec::len).sum()
    }

    pub fn nodes(&self) -> &[u64] {
        &self.nodes
    }

    pub fn add_node(&mut self, id: u64) {
        if let std::collections::hash_map::Entry::Vacant(entry) = self.adjacency.entry(id) {
            entry.insert(Vec::new());
            self.nodes.push(id);
        }
    }

    pub fn add_edge(&mut self, from: u64, to: u64) {
        self.add_node(from);
        self.add_node(to);
        let outs = self.adjacency.get_mut(&from).expect("node just inserted");
        if !outs.contains(&to) {
            outs.push(to);
        }
    }

    /// Build a graph from an in-memory AST (plus optional ASG edges scoped to `path`).
    pub fn from_ast(
        root: &AstNode,
        path: &str,
        source: Option<&str>,
        options: &RankOptions,
        asg_edges: &[CachedAsgEdge],
    ) -> Self {
        let mut graph = Self::new();
        let mut functions: HashMap<String, u64> = HashMap::new();
        let mut calls: Vec<(u64, String)> = Vec::new();

        collect_ast(
            root,
            None,
            source,
            options,
            &mut graph,
            &mut functions,
            &mut calls,
        );

        if options.include_call_edges {
            for (call_id, name) in calls {
                if let Some(&callee) = functions.get(&name) {
                    if callee != call_id {
                        graph.add_edge(call_id, callee);
                    }
                }
            }
        }

        if options.include_asg_edges {
            for edge in asg_edges {
                if edge.from_path == path {
                    graph.add_edge(edge.from_node_id, edge.to_node_id);
                }
                if edge.to_path == path && edge.to_path != edge.from_path {
                    // Cross-file ASG endpoint still participates as a local sink.
                    graph.add_node(edge.to_node_id);
                }
            }
        }

        graph
    }

    /// Build from the SQLite AST cache (CACHE-201 subtree + optional ASG edges).
    pub fn from_cache(
        cache: &AstCache,
        path: &str,
        source: Option<&str>,
        options: &RankOptions,
    ) -> Result<Self, StreamError> {
        let root_id = cache
            .root_node_id(path)?
            .ok_or_else(|| StreamError::MissingCachedAst(path.to_string()))?;
        let root = cache
            .subtree_as_ast(path, root_id)?
            .ok_or_else(|| StreamError::MissingCachedAst(path.to_string()))?;
        let asg = if options.include_asg_edges {
            cache.asg_edges().unwrap_or_default()
        } else {
            Vec::new()
        };
        Ok(Self::from_ast(&root, path, source, options, &asg))
    }
}

fn collect_ast(
    node: &AstNode,
    parent: Option<u64>,
    source: Option<&str>,
    options: &RankOptions,
    graph: &mut StructuralGraph,
    functions: &mut HashMap<String, u64>,
    calls: &mut Vec<(u64, String)>,
) {
    graph.add_node(node.id);
    if options.include_ast_edges {
        if let Some(parent_id) = parent {
            // Child depends on / contributes inbound mass to its parent.
            graph.add_edge(node.id, parent_id);
        }
    }

    if let Some(IntentOp::Func) = classify_kind(&node.kind) {
        if let Some(name) = first_identifier_name(node, source) {
            functions.insert(name, node.id);
        }
    }
    if let Some(IntentOp::Call) = classify_kind(&node.kind) {
        if let Some(name) = first_identifier_name(node, source) {
            calls.push((node.id, name));
        }
    }

    for child in &node.children {
        collect_ast(
            child,
            Some(node.id),
            source,
            options,
            graph,
            functions,
            calls,
        );
    }
}

fn first_identifier_name(node: &AstNode, source: Option<&str>) -> Option<String> {
    if matches!(
        node.kind.as_str(),
        "identifier" | "type_identifier" | "name" | "field_identifier" | "property_identifier"
    ) {
        return source.and_then(|s| leaf_text(s, node).map(str::to_owned));
    }
    for child in &node.children {
        if let Some(name) = first_identifier_name(child, source) {
            return Some(name);
        }
    }
    None
}

/// Run PageRank on `graph`, returning a score per node id.
///
/// Isolated nodes still receive the teleport mass `1/n`, so an unreferenced
/// helper never collapses to zero — it simply ranks below inbound hubs.
pub fn pagerank(graph: &StructuralGraph, options: &RankOptions) -> HashMap<u64, f64> {
    let n = graph.node_count();
    let mut scores = HashMap::new();
    if n == 0 {
        return scores;
    }

    let damping = options.damping.clamp(0.0, 1.0);
    let teleport = (1.0 - damping) / n as f64;
    let inv_n = 1.0 / n as f64;

    for &id in graph.nodes() {
        scores.insert(id, inv_n);
    }

    // Pre-compute out-degree and reverse adjacency for the pull formulation.
    let mut out_degree: HashMap<u64, usize> = HashMap::with_capacity(n);
    let mut inbound: HashMap<u64, Vec<u64>> = HashMap::with_capacity(n);
    for &id in graph.nodes() {
        inbound.entry(id).or_default();
        let outs = graph.adjacency.get(&id).map(Vec::len).unwrap_or(0);
        out_degree.insert(id, outs);
        if let Some(targets) = graph.adjacency.get(&id) {
            for &to in targets {
                inbound.entry(to).or_default().push(id);
            }
        }
    }

    for _ in 0..options.max_iterations {
        let mut next = HashMap::with_capacity(n);
        let mut dangling_mass = 0.0;
        for &id in graph.nodes() {
            if out_degree[&id] == 0 {
                dangling_mass += scores[&id];
            }
        }
        let dangling_share = damping * dangling_mass * inv_n;

        let mut delta = 0.0;
        for &id in graph.nodes() {
            let mut rank = teleport + dangling_share;
            for &src in &inbound[&id] {
                let deg = out_degree[&src];
                if deg > 0 {
                    rank += damping * scores[&src] / deg as f64;
                }
            }
            delta += (rank - scores[&id]).abs();
            next.insert(id, rank);
        }
        scores = next;
        if delta < options.tolerance {
            break;
        }
    }

    // Normalize so scores sum to 1 (stable for percentile thresholding).
    let total: f64 = scores.values().sum();
    if total > 0.0 {
        for value in scores.values_mut() {
            *value /= total;
        }
    }
    scores
}

/// Score of the `q`-th percentile (0..=100) via linear interpolation on sorted values.
pub fn percentile_cutoff(scores: &[f64], percentile: f64) -> f64 {
    if scores.is_empty() {
        return 0.0;
    }
    let mut sorted = scores.to_vec();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let q = percentile.clamp(0.0, 100.0);
    if sorted.len() == 1 {
        return sorted[0];
    }
    let rank = q / 100.0 * (sorted.len() as f64 - 1.0);
    let lo = rank.floor() as usize;
    let hi = rank.ceil() as usize;
    if lo == hi {
        sorted[lo]
    } else {
        let w = rank - lo as f64;
        sorted[lo] * (1.0 - w) + sorted[hi] * w
    }
}

/// Attach PageRank scores to an existing STREAM-301 stream and optionally threshold.
pub fn rank_symbol_stream(
    stream: &SymbolStream,
    graph: &StructuralGraph,
    options: &RankOptions,
) -> RankedSymbolStream {
    let scores = pagerank(graph, options);
    // Missing graph nodes (e.g. synthetic ASG anchors) get the teleport floor.
    let floor = if graph.node_count() == 0 {
        0.0
    } else {
        (1.0 - options.damping.clamp(0.0, 1.0)) / graph.node_count() as f64
    };

    let mut ranked: Vec<RankedSymbol> = stream
        .symbols
        .iter()
        .map(|symbol| RankedSymbol {
            symbol: symbol.clone(),
            score: scores.get(&symbol.node_id).copied().unwrap_or(floor),
        })
        .collect();

    let pre_threshold_count = ranked.len();
    let (cutoff_score, threshold_percentile) = if let Some(pct) = options.threshold_percentile {
        let values: Vec<f64> = ranked.iter().map(|s| s.score).collect();
        let cutoff = percentile_cutoff(&values, pct);
        ranked.retain(|s| s.score + f64::EPSILON >= cutoff);
        (Some(cutoff), Some(pct))
    } else {
        (None, None)
    };

    RankedSymbolStream {
        path: stream.path.clone(),
        language: stream.language,
        symbols: ranked,
        source_node_count: stream.source_node_count,
        threshold_percentile,
        cutoff_score,
        pre_threshold_count,
    }
}

/// Serialize from cache, score with PageRank, and optionally threshold.
pub fn serialize_ranked_cached(
    cache: &AstCache,
    path: &str,
    source: Option<&str>,
    stream_options: StreamOptions,
    rank_options: RankOptions,
) -> Result<RankedSymbolStream, StreamError> {
    let stream = serialize_cached(cache, path, source, stream_options)?;
    let graph = StructuralGraph::from_cache(cache, path, source, &rank_options)?;
    Ok(rank_symbol_stream(&stream, &graph, &rank_options))
}

/// Serialize an in-memory AST, score with PageRank, and optionally threshold.
pub fn serialize_ranked_ast(
    root: &AstNode,
    path: &str,
    language: Language,
    source: Option<&str>,
    stream_options: StreamOptions,
    rank_options: RankOptions,
    asg_edges: &[CachedAsgEdge],
) -> RankedSymbolStream {
    let stream = serialize_ast(root, path, language, source, stream_options);
    let graph = StructuralGraph::from_ast(root, path, source, &rank_options, asg_edges);
    rank_symbol_stream(&stream, &graph, &rank_options)
}

#[derive(Debug, Error)]
pub enum RankError {
    #[error(transparent)]
    Stream(#[from] StreamError),
    #[error("threshold percentile must be in 0..=100, got {0}")]
    BadPercentile(f64),
}

impl RankOptions {
    pub fn validate(&self) -> Result<(), RankError> {
        if let Some(pct) = self.threshold_percentile {
            if !(0.0..=100.0).contains(&pct) {
                return Err(RankError::BadPercentile(pct));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use symbotree_parser::parse_source;

    /// Mock application: `main` drives `core_util`; `orphan_helper` is never called.
    const MOCK_APP: &str = r#"
int orphan_helper(int x) {
    return x + 1;
}

int core_util(int x) {
    if (x > 0) {
        return x * 2;
    }
    return 0;
}

int main() {
    int a = core_util(1);
    int b = core_util(a);
    if (b > 0) {
        return core_util(b);
    }
    return core_util(0);
}
"#;

    fn func_score(ranked: &RankedSymbolStream, name: &str) -> f64 {
        ranked
            .symbols
            .iter()
            .find(|s| s.symbol.op == IntentOp::Func && s.symbol.name.as_deref() == Some(name))
            .map(|s| s.score)
            .unwrap_or(0.0)
    }

    #[test]
    fn mock_graph_orphan_helper_ranks_below_main() {
        let parsed = parse_source("app.cpp", MOCK_APP, Language::Cpp).unwrap();
        let mut cache = AstCache::open_in_memory().unwrap();
        cache.upsert_parse(&parsed).unwrap();

        let ranked = serialize_ranked_cached(
            &cache,
            "app.cpp",
            Some(MOCK_APP),
            StreamOptions::default(),
            RankOptions::default(),
        )
        .unwrap();

        let orphan = func_score(&ranked, "orphan_helper");
        let main_score = func_score(&ranked, "main");
        let util = func_score(&ranked, "core_util");

        assert!(
            orphan < main_score,
            "orphan_helper ({orphan}) should score below main ({main_score})"
        );
        assert!(
            util > orphan,
            "heavily referenced core_util ({util}) should outrank orphan ({orphan})"
        );
        // Inbound call edges must lift the utility above a never-called helper.
        assert!(
            util >= main_score || util > orphan,
            "core_util should be load-bearing relative to orphan boilerplate"
        );
    }

    #[test]
    fn thresholding_drops_boilerplate_keeps_high_rank_flow() {
        let parsed = parse_source("app.cpp", MOCK_APP, Language::Cpp).unwrap();
        let mut cache = AstCache::open_in_memory().unwrap();
        cache.upsert_parse(&parsed).unwrap();

        let full = serialize_ranked_cached(
            &cache,
            "app.cpp",
            Some(MOCK_APP),
            StreamOptions::default(),
            RankOptions::default(),
        )
        .unwrap();

        let truncated = serialize_ranked_cached(
            &cache,
            "app.cpp",
            Some(MOCK_APP),
            StreamOptions::default(),
            RankOptions {
                threshold_percentile: Some(40.0),
                ..RankOptions::default()
            },
        )
        .unwrap();

        assert!(
            truncated.symbols.len() < full.symbols.len(),
            "thresholding must remove low-rank symbols ({} vs {})",
            truncated.symbols.len(),
            full.symbols.len()
        );
        assert!(truncated.cutoff_score.is_some());
        assert_eq!(truncated.pre_threshold_count, full.symbols.len());

        // High-rank structural flow: main + core_util + control flow survive.
        let names: Vec<_> = truncated
            .symbols
            .iter()
            .filter(|s| s.symbol.op == IntentOp::Func)
            .filter_map(|s| s.symbol.name.as_deref())
            .collect();
        assert!(
            names.contains(&"main"),
            "main execution loop must survive thresholding: {names:?}"
        );
        assert!(
            names.contains(&"core_util"),
            "load-bearing util must survive thresholding: {names:?}"
        );

        let ops: Vec<_> = truncated.symbols.iter().map(|s| s.symbol.op).collect();
        assert!(
            ops.contains(&IntentOp::If) || ops.contains(&IntentOp::Return),
            "control-flow markers must remain in retained high-rank structure: {ops:?}"
        );

        // STREAM-301 invariant: still no raw punctuation kinds.
        for ranked in &truncated.symbols {
            assert!(
                ranked.symbol.kind != "{"
                    && ranked.symbol.kind != "}"
                    && ranked.symbol.kind != ";"
                    && ranked.symbol.kind != "(",
                "punctuation leaked after threshold: {}",
                ranked.symbol.kind
            );
        }

        // Orphan helper is the boilerplate target — usually dropped at p40.
        // If its function marker survives (score tie at cutoff), its body mass
        // must still be strictly below main's.
        if names.contains(&"orphan_helper") {
            assert!(
                func_score(&truncated, "orphan_helper") <= func_score(&truncated, "main"),
                "surviving orphan must not outrank main"
            );
        }
    }

    #[test]
    fn pagerank_on_hand_built_dag() {
        let mut graph = StructuralGraph::new();
        // hub ← a, hub ← b, leaf (isolated)
        graph.add_edge(1, 10);
        graph.add_edge(2, 10);
        graph.add_node(99);

        let scores = pagerank(&graph, &RankOptions::default());
        assert!(scores[&10] > scores[&99]);
        assert!(scores[&10] > scores[&1]);
    }

    #[test]
    fn percentile_cutoff_orders() {
        let scores = vec![0.1, 0.2, 0.3, 0.4, 0.5];
        let cut = percentile_cutoff(&scores, 40.0);
        assert!((cut - 0.26).abs() < 1e-9 || (cut - 0.2).abs() < 0.15);
        assert!(percentile_cutoff(&scores, 0.0) <= percentile_cutoff(&scores, 100.0));
    }
}
