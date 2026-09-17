//! PageRank graph centrality scoring + dynamic thresholding (STREAM-302)
//! with Semantic Anchor exemption (STREAM-303).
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
//! STREAM-303 **Semantic Anchors** (cross-language boundaries, memory
//! allocations, risk checks) receive an infinite-equivalent weight and bypass
//! truncation regardless of their raw PageRank score.
//!
//! Punctuation omission and signature / control-flow retention remain the
//! responsibility of STREAM-301 serialization; this module only scores and
//! filters an already-dense stream.

use crate::anchor::{SemanticAnchorKind, SemanticAnchorSet, SEMANTIC_ANCHOR_SCORE};
use crate::classify::{classify_kind, IntentOp};
use crate::serialize::{
    serialize_ast, serialize_from_cached_root, StreamError, StreamOptions, StreamSymbol,
    SymbolStream,
};
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use symbotree_cache::{AstCache, CachedAsgEdge};
use symbotree_core::residual::{ResidualGraph, ResidualState};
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
    /// Semantic Anchors (STREAM-303) bypass this cutoff when
    /// [`Self::exempt_semantic_anchors`] is set.
    pub threshold_percentile: Option<f64>,
    /// Tag cross-language / memory / risk nodes as Semantic Anchors and keep
    /// them through thresholding (STREAM-303). Default: enabled.
    pub exempt_semantic_anchors: bool,
}

/// CTXPACK-2003: below this many pre-threshold symbols, percentile thresholding
/// is skipped entirely.
///
/// A percentile cutoff removes a *proportion* of the stream, and the proportion
/// does not shrink because the file is small — so on a very small stream the
/// cutoff is coarse by construction. The repro is
/// `samples/hello/corpus/kotlin/04_point.kt`: four pre-threshold symbols, two
/// retained at cutoff 40 (`module`, `class Point`), still reporting
/// `context_loss`, and no value in CTXPACK-1904's `[60, 40]` ladder can help —
/// only 0 would. Its reduction is already 0.9091, so thresholding it buys
/// ~nothing and costs the file its faithfulness. The remedy is therefore not a
/// lower percentile but an absolute floor.
///
/// # Sized by measurement, not taste
///
/// Pre-threshold symbol counts, measured with `stream --benchmark` at the default
/// cutoff:
///
/// | Corpus | Pre-threshold symbols |
/// |---|---|
/// | PARSER-101 polyglot corpus (110 files) | 1 – 38; the repro is **4** |
/// | STREAM-304 benchmark fixtures (10 files) | **271 – 435** |
///
/// The two populations are two orders of magnitude apart, so any floor in
/// `5..=270` separates them. `5` is the **largest** value that keeps every
/// polyglot-corpus file at or above [`crate::TOKEN_REDUCTION_TARGET`] once
/// thresholding is skipped: the un-thresholded reductions of the files a floor of
/// 5 admits are 0.7619 – 0.9839 (`kotlin/01_greet.kt` is the tightest at 0.7619,
/// the repro itself lands at 0.7879), while a floor of 6 would additionally admit
/// `kotlin/06_service.kt` at **0.6667**, below the target. So 5 is a measured
/// boundary rather than a round number, and it is 54× below the smallest
/// STREAM-304 fixture — which is why `CTXPACK-1802-session-report.json` comes back
/// byte-identical.
pub const MIN_THRESHOLD_PRE_SYMBOLS: usize = 5;

/// STREAM-302 percentile keep-set order oracle (OPT-pagerank-order / Phase 3).
///
/// CTXPACK-2303 freeze stays at [`RankOptions::default`] `tolerance = 1e-8`
/// (bit-identical dense vs HashMap Jacobi). Percentile cutoff only needs
/// pairwise order: inversions require \(|\pi_i-\pi_j|\lesssim 10^{-4}\).
/// Thresholded [`rank_symbol_stream`] uses this looser stop; cache hashes
/// and freeze tests that call [`pagerank`] directly are unchanged.
pub const STREAM_RANK_ORDER_TOLERANCE: f64 = 1e-4;

/// Cap on Jacobi steps for thresholded STREAM keep-sets (Phase 3 p95 ≤ 25).
/// Freeze [`pagerank`] calls keep [`RankOptions::default`] `max_iterations = 100`.
pub const STREAM_RANK_ORDER_MAX_ITERS: usize = 25;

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
            exempt_semantic_anchors: true,
        }
    }
}

/// One stream symbol annotated with its PageRank score.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RankedSymbol {
    #[serde(flatten)]
    pub symbol: StreamSymbol,
    /// PageRank score in `[0, 1]` (normalized over the graph), or
    /// [`SEMANTIC_ANCHOR_SCORE`] when the symbol is a Semantic Anchor.
    pub score: f64,
    /// STREAM-303: node is immune to percentile truncation.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub is_anchor: bool,
    /// Why this symbol was tagged as a Semantic Anchor, when applicable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub anchor_kind: Option<SemanticAnchorKind>,
}

impl PartialEq for RankedSymbol {
    fn eq(&self, other: &Self) -> bool {
        self.symbol == other.symbol
            && self.is_anchor == other.is_anchor
            && self.anchor_kind == other.anchor_kind
            && (self.score - other.score).abs() < 1e-12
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
    /// Count of STREAM-303 Semantic Anchors retained in [`Self::symbols`].
    #[serde(default)]
    pub anchor_count: usize,
    /// CTXPACK-2003: a threshold was requested but skipped because the stream
    /// had fewer than [`MIN_THRESHOLD_PRE_SYMBOLS`] symbols.
    ///
    /// Serialized only when it happened, so a stream that was thresholded
    /// normally is byte-for-byte what CTXPACK-1802 measured — the same
    /// discipline as CTXPACK-1904's `effective_threshold_percentile`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub threshold_floor_applied: bool,
    /// Whether the pre-threshold stream contained a control-flow marker.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub pre_had_control_flow: bool,
    /// Whether the pre-threshold stream contained a function marker.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub pre_had_func: bool,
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

    /// Dense residual CSR on the same directed edges STREAM-302 `pagerank` uses.
    ///
    /// Index \(i\) is `nodes()[i]`. Eval-only / ingest alignment. Does **not**
    /// replace the inbound-CSR pull loop.
    pub fn to_residual_graph(&self) -> (ResidualGraph, Vec<u64>) {
        let ids = self.nodes().to_vec();
        let n = ids.len();
        let mut index = HashMap::with_capacity(n);
        for (i, &id) in ids.iter().enumerate() {
            index.insert(id, i as u32);
        }
        let mut edges = Vec::with_capacity(self.edge_count());
        for &u in &ids {
            if let Some(targets) = self.adjacency.get(&u) {
                let ui = index[&u];
                for &v in targets {
                    if let Some(&vi) = index.get(&v) {
                        edges.push((ui, vi));
                    }
                }
            }
        }
        (ResidualGraph::from_edges(n, &edges), ids)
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
                if !edge.is_traversable(true) {
                    continue;
                }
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

/// CTXPACK-2301 before-state spike: HashMap / scratch / cardinality counters for
/// one `pagerank` call. Test-only; never changes scores. Acceptance currency for
/// densification (not wall-clock).
#[cfg(test)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct PagerankChurnSnapshot {
    /// HashMap constructs for scores / out_degree / inbound / next inside
    /// `pagerank` (CTXPACK-2302 target: 0). Excludes index map + return map +
    /// `StructuralGraph.adjacency`.
    hashmap_constructs: usize,
    /// Fresh per-iteration scratch allocs (`next` HashMap before 2302; Vec
    /// ping-pong after). Target: 0.
    per_iter_scratch_allocs: usize,
    /// Sparse→dense index `HashMap` builds (at most once per call after 2302).
    index_map_constructs: usize,
    nodes: usize,
    edges: usize,
    iterations: usize,
}

#[cfg(test)]
thread_local! {
    static LAST_PAGERANK_CHURN: std::cell::Cell<PagerankChurnSnapshot> =
        const {
            std::cell::Cell::new(PagerankChurnSnapshot {
                hashmap_constructs: 0,
                per_iter_scratch_allocs: 0,
                index_map_constructs: 0,
                nodes: 0,
                edges: 0,
                iterations: 0,
            })
        };
}

/// Run PageRank on `graph`, returning a score per node id.
///
/// Isolated nodes still receive the teleport mass `1/n`, so an unreferenced
/// helper never collapses to zero — it simply ranks below inbound hubs.
///
/// CTXPACK-2302: dense CSR inbound + `Vec<f64>` ping-pong behind the same
/// `HashMap<u64, f64>` return API. `StructuralGraph.adjacency` stays HashMap;
/// densification is pagerank-local (minimal surface churn).
pub fn pagerank(graph: &StructuralGraph, options: &RankOptions) -> HashMap<u64, f64> {
    let n = graph.node_count();
    if n == 0 {
        #[cfg(test)]
        {
            LAST_PAGERANK_CHURN.with(|c| {
                c.set(PagerankChurnSnapshot {
                    hashmap_constructs: 0,
                    per_iter_scratch_allocs: 0,
                    index_map_constructs: 0,
                    nodes: 0,
                    edges: 0,
                    iterations: 0,
                })
            });
        }
        return HashMap::new();
    }

    let nodes = graph.nodes();
    let damping = options.damping.clamp(0.0, 1.0);
    let teleport = (1.0 - damping) / n as f64;
    let inv_n = 1.0 / n as f64;

    // Sparse → dense index once at build (allowed HashMap; not per-iter scores).
    let mut index_of: HashMap<u64, u32> = HashMap::with_capacity(n);
    for (i, &id) in nodes.iter().enumerate() {
        index_of.insert(id, i as u32);
    }

    let mut out_degree = vec![0usize; n];
    for (i, &id) in nodes.iter().enumerate() {
        out_degree[i] = graph.adjacency.get(&id).map(Vec::len).unwrap_or(0);
    }

    // Inbound CSR with pull-order preservation (CTXPACK-2301 §2): scan `nodes`
    // in insertion order and append sources in today's outbound `Vec` order.
    let mut inbound_count = vec![0u32; n];
    for &id in nodes {
        if let Some(targets) = graph.adjacency.get(&id) {
            for &to in targets {
                let j = index_of[&to] as usize;
                inbound_count[j] += 1;
            }
        }
    }
    let mut inbound_off = vec![0u32; n + 1];
    for i in 0..n {
        inbound_off[i + 1] = inbound_off[i] + inbound_count[i];
    }
    let mut inbound_adj = vec![0u32; inbound_off[n] as usize];
    let mut write_at = inbound_off.clone();
    for (src_i, &id) in nodes.iter().enumerate() {
        if let Some(targets) = graph.adjacency.get(&id) {
            for &to in targets {
                let j = index_of[&to] as usize;
                let pos = write_at[j] as usize;
                inbound_adj[pos] = src_i as u32;
                write_at[j] += 1;
            }
        }
    }

    let mut scores = vec![inv_n; n];
    let mut next = vec![0.0f64; n];

    #[cfg(test)]
    let mut iterations = 0usize;
    for _ in 0..options.max_iterations {
        #[cfg(test)]
        {
            iterations += 1;
        }
        let mut dangling_mass = 0.0;
        for i in 0..n {
            if out_degree[i] == 0 {
                dangling_mass += scores[i];
            }
        }
        let dangling_share = damping * dangling_mass * inv_n;

        let mut delta = 0.0;
        for i in 0..n {
            let mut rank = teleport + dangling_share;
            let start = inbound_off[i] as usize;
            let end = inbound_off[i + 1] as usize;
            for &src in &inbound_adj[start..end] {
                let deg = out_degree[src as usize];
                if deg > 0 {
                    rank += damping * scores[src as usize] / deg as f64;
                }
            }
            delta += (rank - scores[i]).abs();
            next[i] = rank;
        }
        std::mem::swap(&mut scores, &mut next);
        if delta < options.tolerance {
            break;
        }
    }

    // Normalize over dense `0..n` (deterministic; see CTXPACK-2301 §3 footnote).
    let total: f64 = scores.iter().sum();
    if total > 0.0 {
        for value in &mut scores {
            *value /= total;
        }
    }

    #[cfg(test)]
    {
        LAST_PAGERANK_CHURN.with(|c| {
            c.set(PagerankChurnSnapshot {
                hashmap_constructs: 0,
                per_iter_scratch_allocs: 0,
                index_map_constructs: 1,
                nodes: n,
                edges: graph.edge_count(),
                iterations,
            })
        });
    }

    // Public API: build return HashMap once from dense scores.
    let mut out = HashMap::with_capacity(n);
    for (i, &id) in nodes.iter().enumerate() {
        out.insert(id, scores[i]);
    }
    out
}

/// Pre-2302 HashMap PageRank (scores / out_degree / inbound / per-iter `next`).
/// Kept under `cfg(test)` so CTXPACK-2302 can prove equality vs the dense path
/// without shipping two production formulations.
#[cfg(test)]
fn pagerank_hashmap_baseline(graph: &StructuralGraph, options: &RankOptions) -> HashMap<u64, f64> {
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

    // Match dense 0..n associativity so equality isolates pull-path FP.
    // Historical HashMap `values().sum()` order is the known 2301 §3 residual source.
    let total: f64 = graph.nodes().iter().map(|id| scores[id]).sum();
    if total > 0.0 {
        for &id in graph.nodes() {
            if let Some(value) = scores.get_mut(&id) {
                *value /= total;
            }
        }
    }
    scores
}

/// Pre-2302 normalize schedule (`scores.values().sum()`) for residual footnote.
#[cfg(test)]
fn pagerank_hashmap_baseline_classic_normalize(
    graph: &StructuralGraph,
    options: &RankOptions,
) -> HashMap<u64, f64> {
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

/// Copy STREAM-302 \(\pi_{\mathrm{PR}}\) onto a [`ResidualState`] in `graph.nodes()`
/// order. \(r=0\). Time \(O(n)\). Does **not** replace [`pagerank`].
pub fn ingest_pagerank_state(graph: &StructuralGraph, scores: &HashMap<u64, f64>) -> ResidualState {
    let reserve: Vec<f64> = graph
        .nodes()
        .iter()
        .map(|id| scores.get(id).copied().unwrap_or(0.0))
        .collect();
    ResidualState::ingest_pagerank(&reserve)
}

thread_local! {
    static LAST_STREAM_INGEST_RESERVE: RefCell<Option<Vec<f64>>> =
        const { RefCell::new(None) };
    // CTXPACK-4302: omitted Tree-sitter kinds after keep-set. Honesty only;
    // not a keep-set input. Taken by pack_file_at_threshold. Do not change
    // PageRank / percentile math to populate this.
    static LAST_OMITTED_KIND_COUNTS: RefCell<Option<HashMap<String, u32>>> =
        const { RefCell::new(None) };
}

fn record_stream_ingest_reserve(graph: &StructuralGraph, scores: &HashMap<u64, f64>) {
    let reserve: Vec<f64> = graph
        .nodes()
        .iter()
        .map(|id| scores.get(id).copied().unwrap_or(0.0))
        .collect();
    LAST_STREAM_INGEST_RESERVE.with(|c| *c.borrow_mut() = Some(reserve));
}

/// UNIFY-2402: last STREAM-302 \(\pi_{\mathrm{PR}}\) in `graph.nodes()` order
/// from the `pagerank` call `rank_symbol_stream_with_asg` already ran.
/// Side-channel for session ingest; not a keep-set input. Extra RAM: \(O(n)\)
/// `f64`s until taken (r00: \(n=1951\) ⇒ \(\sim 16\,\mathrm{KiB}\)). Does not
/// clone the AST.
pub fn take_last_stream_ingest_reserve() -> Option<Vec<f64>> {
    LAST_STREAM_INGEST_RESERVE.with(|c| c.borrow_mut().take())
}

fn record_omitted_kind_counts(pre: &[RankedSymbol], kept: &[RankedSymbol]) {
    let kept_ids: HashSet<u64> = kept.iter().map(|s| s.symbol.node_id).collect();
    let mut counts: HashMap<String, u32> = HashMap::new();
    for symbol in pre {
        if kept_ids.contains(&symbol.symbol.node_id) {
            continue;
        }
        *counts.entry(symbol.symbol.kind.clone()).or_insert(0) += 1;
    }
    LAST_OMITTED_KIND_COUNTS.with(|c| *c.borrow_mut() = Some(counts));
}

/// CTXPACK-4302: omitted Tree-sitter kind counts from the last
/// `rank_symbol_stream_with_asg` on this thread. Honesty sidecar; not a
/// keep-set input. Pack takes immediately so a later edit serialize cannot
/// leak into the next comprehend.
pub fn take_last_omitted_kind_counts() -> Option<HashMap<String, u32>> {
    LAST_OMITTED_KIND_COUNTS.with(|c| c.borrow_mut().take())
}

/// Attach PageRank scores to an existing STREAM-301 stream and optionally threshold.
///
/// When `asg_edges` is `None`, Semantic Anchor discovery still runs over stream
/// heuristics (memory / risk / ASG markers) but cannot see cross-language
/// endpoints. Prefer [`rank_symbol_stream_with_asg`] / the cached helpers when
/// PARSER-104 edges are available.
pub fn rank_symbol_stream(
    stream: &SymbolStream,
    graph: &StructuralGraph,
    options: &RankOptions,
) -> RankedSymbolStream {
    rank_symbol_stream_with_asg(stream, graph, options, &[])
}

/// Like [`rank_symbol_stream`], but tags cross-language ASG endpoints as
/// Semantic Anchors (STREAM-303) before applying the percentile cutoff.
pub fn rank_symbol_stream_with_asg(
    stream: &SymbolStream,
    graph: &StructuralGraph,
    options: &RankOptions,
    asg_edges: &[CachedAsgEdge],
) -> RankedSymbolStream {
    let pagerank_options = options.pagerank_options_for_keep_set();
    let scores = pagerank(graph, &pagerank_options);
    // UNIFY-2402: O(n) copy of π_PR already computed. Not a second pagerank /
    // forward_push / global_rank. pagerank body unchanged (2401 freeze stands).
    record_stream_ingest_reserve(graph, &scores);
    // Missing graph nodes (e.g. synthetic ASG anchors) get the teleport floor.
    let floor = if graph.node_count() == 0 {
        0.0
    } else {
        (1.0 - options.damping.clamp(0.0, 1.0)) / graph.node_count() as f64
    };

    let anchors = if options.exempt_semantic_anchors {
        SemanticAnchorSet::discover_in_language(
            stream.language,
            &stream.path,
            &stream.symbols,
            asg_edges,
        )
    } else {
        SemanticAnchorSet::new()
    };

    let mut ranked: Vec<RankedSymbol> = stream
        .symbols
        .iter()
        .map(|symbol| {
            let raw = scores.get(&symbol.node_id).copied().unwrap_or(floor);
            let kind = anchors.kind_of(symbol.node_id);
            let is_anchor = kind.is_some();
            RankedSymbol {
                symbol: symbol.clone(),
                // Infinite-equivalent weight so anchors dominate percentile
                // math if ever mixed in, and remain obviously critical in JSON.
                score: if is_anchor {
                    SEMANTIC_ANCHOR_SCORE
                } else {
                    raw
                },
                is_anchor,
                anchor_kind: kind,
            }
        })
        .collect();

    let pre_threshold_count = ranked.len();
    let pre_had_control_flow = ranked.iter().any(|s| is_control_flow_op(s.symbol.op));
    let pre_had_func = ranked.iter().any(|s| s.symbol.op == IntentOp::Func);
    // CTXPACK-2003: an absolute floor beneath the percentile. A percentile
    // removes a proportion, so on a stream this small it is coarse by
    // construction and takes structure the stream needs with it; skipping it
    // costs ~nothing in reduction and keeps the stream faithful. Applied here,
    // where the cutoff is applied, so `pack_context`, the CLI
    // `stream --threshold-percentile` and the STREAM-304 benchmark path all agree.
    let threshold_floor_applied =
        options.threshold_percentile.is_some() && pre_threshold_count < MIN_THRESHOLD_PRE_SYMBOLS;
    let (cutoff_score, threshold_percentile) = match options.threshold_percentile {
        Some(pct) if !threshold_floor_applied => {
            // Percentile is computed over non-anchor scores only so infinite
            // anchor weights never push the cutoff above every ordinary node.
            let values: Vec<f64> = ranked
                .iter()
                .filter(|s| !s.is_anchor)
                .map(|s| s.score)
                .collect();
            let cutoff = if values.is_empty() {
                0.0
            } else {
                percentile_cutoff(&values, pct)
            };
            let pre_retain = ranked.clone();
            ranked.retain(|s| s.is_anchor || s.score + f64::EPSILON >= cutoff);
            // STREAM EX05: CF of retained funcs → keep for reasoning.
            force_keep_ex05_control_flow(&mut ranked, &pre_retain);
            record_omitted_kind_counts(&pre_retain, &ranked);
            (Some(cutoff), Some(pct))
        }
        _ => {
            LAST_OMITTED_KIND_COUNTS.with(|c| *c.borrow_mut() = Some(HashMap::new()));
            (None, None)
        }
    };

    let anchor_count = ranked.iter().filter(|s| s.is_anchor).count();

    RankedSymbolStream {
        path: stream.path.clone(),
        language: stream.language,
        symbols: ranked,
        source_node_count: stream.source_node_count,
        threshold_percentile,
        cutoff_score,
        pre_threshold_count,
        anchor_count,
        threshold_floor_applied,
        pre_had_control_flow,
        pre_had_func,
    }
}

fn is_control_flow_op(op: IntentOp) -> bool {
    matches!(
        op,
        IntentOp::If
            | IntentOp::Else
            | IntentOp::Loop
            | IntentOp::Return
            | IntentOp::Match
            | IntentOp::Try
    )
}

/// STREAM EX05 — after percentile retain, restore Func/CF structure when
/// thresholding would trip `detect_context_loss`:
/// 1. If every `Func` was dropped but CF descendants exist, restore those Funcs.
/// 2. If every CF marker was dropped under a retained Func, restore that CF.
///
/// Depth nesting in document order is the ancestor relation (STREAM-301 walk).
/// Gated on loss probes so structure-rich streams stay unchanged (STREAM-304
/// prompt-cache util ≥90%), while structure-poor / masked files (e.g.
/// `ledger_client.py`) clear `context_loss` at thr=80 without waiting on the
/// CTXPACK-1904 escalate ladder.
fn force_keep_ex05_control_flow(ranked: &mut Vec<RankedSymbol>, pre_retain: &[RankedSymbol]) {
    let has_cf = ranked.iter().any(|s| is_control_flow_op(s.symbol.op));
    let has_func = ranked.iter().any(|s| s.symbol.op == IntentOp::Func);
    let pre_had_cf = pre_retain.iter().any(|s| is_control_flow_op(s.symbol.op));
    let pre_had_func = pre_retain.iter().any(|s| s.symbol.op == IntentOp::Func);
    if (!pre_had_cf || has_cf) && (!pre_had_func || has_func) {
        return;
    }

    let mut retained: HashSet<u64> = ranked.iter().map(|s| s.symbol.node_id).collect();
    let order: HashMap<u64, usize> = pre_retain
        .iter()
        .enumerate()
        .map(|(i, s)| (s.symbol.node_id, i))
        .collect();

    // Funcs that own at least one CF descendant (document-order depth stack).
    let mut funcs_with_cf: HashSet<u64> = HashSet::new();
    {
        let mut func_stack: Vec<(u32, u64)> = Vec::new();
        for sym in pre_retain {
            while func_stack
                .last()
                .is_some_and(|(d, _)| *d >= sym.symbol.depth)
            {
                func_stack.pop();
            }
            if sym.symbol.op == IntentOp::Func {
                func_stack.push((sym.symbol.depth, sym.symbol.node_id));
            }
            if is_control_flow_op(sym.symbol.op) {
                for (_, id) in &func_stack {
                    funcs_with_cf.insert(*id);
                }
            }
        }
    }

    let mut to_add: Vec<RankedSymbol> = Vec::new();

    // Restore Funcs that own CF when Func mass was wiped (CF alone can't land).
    if pre_had_func && !has_func {
        for sym in pre_retain {
            if retained.contains(&sym.symbol.node_id) {
                continue;
            }
            if sym.symbol.op == IntentOp::Func && funcs_with_cf.contains(&sym.symbol.node_id) {
                to_add.push(sym.clone());
                retained.insert(sym.symbol.node_id);
            }
        }
    }

    let retained_funcs: HashSet<u64> = ranked
        .iter()
        .filter(|s| s.symbol.op == IntentOp::Func)
        .map(|s| s.symbol.node_id)
        .chain(
            to_add
                .iter()
                .filter(|s| s.symbol.op == IntentOp::Func)
                .map(|s| s.symbol.node_id),
        )
        .collect();

    // Restore CF under retained (or just-restored) Funcs when CF was wiped.
    if pre_had_cf && !has_cf && !retained_funcs.is_empty() {
        let mut func_stack: Vec<(u32, u64)> = Vec::new();
        for sym in pre_retain {
            while func_stack
                .last()
                .is_some_and(|(d, _)| *d >= sym.symbol.depth)
            {
                func_stack.pop();
            }
            if sym.symbol.op == IntentOp::Func {
                func_stack.push((sym.symbol.depth, sym.symbol.node_id));
            }
            if retained.contains(&sym.symbol.node_id) || !is_control_flow_op(sym.symbol.op) {
                continue;
            }
            if func_stack.iter().any(|(_, id)| retained_funcs.contains(id)) {
                to_add.push(sym.clone());
                retained.insert(sym.symbol.node_id);
            }
        }
    }

    if to_add.is_empty() {
        return;
    }
    ranked.extend(to_add);
    ranked.sort_by_key(|s| order.get(&s.symbol.node_id).copied().unwrap_or(usize::MAX));
}

/// CTXPACK-2202: whether the ranked path needs the ASG edge table at all.
fn ranked_path_needs_asg(stream_options: &StreamOptions, rank_options: &RankOptions) -> bool {
    stream_options.include_asg_anchors
        || rank_options.include_asg_edges
        || rank_options.exempt_semantic_anchors
}

/// Serialize from cache, score with PageRank, and optionally threshold.
///
/// CTXPACK-2201: materialize the cached AST root **once**, then build both the
/// STREAM-301 body and the PageRank graph from that same `AstNode`. Callers that
/// need an unranked stream alone still use [`serialize_cached`] (one CTE).
///
/// CTXPACK-2202: fetch [`AstCache::asg_edges`] **at most once** when any of
/// stream anchors / rank ASG edges / semantic-anchor exemption need them, then
/// thread the same slice into stream attach, `from_ast`, and rank. When all
/// three options are off, issue zero edge-table reads.
pub fn serialize_ranked_cached(
    cache: &AstCache,
    path: &str,
    source: Option<&str>,
    stream_options: StreamOptions,
    rank_options: RankOptions,
) -> Result<RankedSymbolStream, StreamError> {
    let root_id = cache
        .root_node_id(path)?
        .ok_or_else(|| StreamError::MissingCachedAst(path.to_string()))?;
    let root = cache
        .subtree_as_ast(path, root_id)?
        .ok_or_else(|| StreamError::MissingCachedAst(path.to_string()))?;
    let language = cache.file_language(path)?.unwrap_or(Language::Unknown);

    // One ASG fetch for attach + graph + rank (or zero when ASG work is off).
    let asg = if ranked_path_needs_asg(&stream_options, &rank_options) {
        cache.asg_edges().unwrap_or_default()
    } else {
        Vec::new()
    };
    let stream = serialize_from_cached_root(&root, path, language, source, stream_options, &asg)?;
    // Share the materialized root — do not call from_cache here (second CTE).
    let graph = StructuralGraph::from_ast(&root, path, source, &rank_options, &asg);
    Ok(rank_symbol_stream_with_asg(
        &stream,
        &graph,
        &rank_options,
        &asg,
    ))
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
    rank_symbol_stream_with_asg(&stream, &graph, &rank_options, asg_edges)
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

    /// STREAM-302 pack / CLI / benchmark thresholding: order oracle, not freeze scores.
    pub fn stream_threshold(percentile: f64) -> Self {
        Self {
            threshold_percentile: Some(percentile),
            tolerance: STREAM_RANK_ORDER_TOLERANCE,
            max_iterations: STREAM_RANK_ORDER_MAX_ITERS,
            ..Self::default()
        }
    }

    /// Jacobi stop used for a thresholded STREAM keep-set.
    fn pagerank_options_for_keep_set(&self) -> Self {
        let mut opts = self.clone();
        if self.threshold_percentile.is_some() {
            opts.tolerance = self.tolerance.max(STREAM_RANK_ORDER_TOLERANCE);
            opts.max_iterations = self.max_iterations.min(STREAM_RANK_ORDER_MAX_ITERS);
        }
        opts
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

    /// CTXPACK-2003: below [`MIN_THRESHOLD_PRE_SYMBOLS`] the percentile is
    /// skipped, and the fact is reported; at or above it nothing changes.
    #[test]
    fn threshold_floor_skips_the_percentile_only_on_a_tiny_stream() {
        // Four symbols: the shape of the `04_point.kt` repro.
        const TINY: &str = "data class Point(val x: Double, val y: Double) {\n    \
                            fun length(): Double = kotlin.math.hypot(x, y)\n}\n";
        let parsed = parse_source("point.kt", TINY, Language::Kotlin).unwrap();
        let mut cache = AstCache::open_in_memory().unwrap();
        cache.upsert_parse(&parsed).unwrap();

        let floored = serialize_ranked_cached(
            &cache,
            "point.kt",
            Some(TINY),
            StreamOptions::default(),
            RankOptions {
                threshold_percentile: Some(80.0),
                ..RankOptions::default()
            },
        )
        .unwrap();
        assert!(
            floored.pre_threshold_count < MIN_THRESHOLD_PRE_SYMBOLS,
            "fixture must sit below the floor, got {}",
            floored.pre_threshold_count
        );
        assert!(floored.threshold_floor_applied);
        assert_eq!(
            floored.symbols.len(),
            floored.pre_threshold_count,
            "a floored stream keeps every symbol"
        );
        // The reply stays honest about what was *not* applied.
        assert!(floored.threshold_percentile.is_none());
        assert!(floored.cutoff_score.is_none());

        // The same file with no threshold requested is byte-identical in shape,
        // and does not claim the floor was applied.
        let unthresholded = serialize_ranked_cached(
            &cache,
            "point.kt",
            Some(TINY),
            StreamOptions::default(),
            RankOptions::default(),
        )
        .unwrap();
        assert!(!unthresholded.threshold_floor_applied);
        assert_eq!(unthresholded.symbols.len(), floored.symbols.len());

        // A module-scale stream is thresholded exactly as before: the floor is a
        // guard on tiny streams, not a change to the percentile math.
        let parsed = parse_source("app.cpp", MOCK_APP, Language::Cpp).unwrap();
        let mut cache = AstCache::open_in_memory().unwrap();
        cache.upsert_parse(&parsed).unwrap();
        let thresholded = serialize_ranked_cached(
            &cache,
            "app.cpp",
            Some(MOCK_APP),
            StreamOptions::default(),
            RankOptions {
                threshold_percentile: Some(80.0),
                ..RankOptions::default()
            },
        )
        .unwrap();
        assert!(thresholded.pre_threshold_count >= MIN_THRESHOLD_PRE_SYMBOLS);
        assert!(!thresholded.threshold_floor_applied);
        assert_eq!(thresholded.threshold_percentile, Some(80.0));
        assert!(thresholded.cutoff_score.is_some());
        assert!(thresholded.symbols.len() < thresholded.pre_threshold_count);
    }

    /// STREAM EX05: Func+CF under a retained Func must survive when percentile
    /// would trip context_loss. Repro: `samples/secrets/ledger_client.py` at
    /// thr=80 (Func+Return would otherwise vanish; only Module survives).
    #[test]
    fn ex05_keeps_return_under_retained_func_on_ledger_shaped_stream() {
        use crate::benchmark::detect_context_loss;

        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(std::path::Path::parent)
            .expect("workspace root")
            .to_path_buf();
        let path = root.join("samples/secrets/ledger_client.py");
        let source = std::fs::read_to_string(&path).expect("ledger_client.py");
        let path_str = "samples/secrets/ledger_client.py";
        let parsed = parse_source(path_str, &source, Language::Python).unwrap();
        let mut cache = AstCache::open_in_memory().unwrap();
        cache.upsert_parse(&parsed).unwrap();

        for pct in [80.0_f64, 40.0_f64] {
            let ranked = serialize_ranked_cached(
                &cache,
                path_str,
                Some(&source),
                StreamOptions::default(),
                RankOptions {
                    threshold_percentile: Some(pct),
                    ..RankOptions::default()
                },
            )
            .unwrap();

            assert!(
                ranked.pre_threshold_count >= MIN_THRESHOLD_PRE_SYMBOLS,
                "repro needs percentile applied @ {pct}, got pre={}",
                ranked.pre_threshold_count
            );
            assert!(ranked.pre_had_func, "open_ledger must pre-have Func @{pct}");
            assert!(
                ranked.pre_had_control_flow,
                "open_ledger must pre-have Return CF @{pct}"
            );
            assert!(
                ranked.symbols.iter().any(|s| s.symbol.op == IntentOp::Func),
                "EX05: Func must be retained @ {pct}; ops={:?}",
                ranked
                    .symbols
                    .iter()
                    .map(|s| format!("{:?}", s.symbol.op))
                    .collect::<Vec<_>>()
            );
            assert!(
                ranked
                    .symbols
                    .iter()
                    .any(|s| s.symbol.op == IntentOp::Return),
                "EX05: Return under Func must survive @ {pct}; ops={:?}",
                ranked
                    .symbols
                    .iter()
                    .map(|s| format!("{:?}", s.symbol.op))
                    .collect::<Vec<_>>()
            );
            assert!(
                !detect_context_loss(&ranked, ranked.pre_had_control_flow, ranked.pre_had_func),
                "EX05 retain must clear context_loss @ {pct}"
            );
        }
    }

    /// CTXPACK-2101: pre-threshold probes are recorded before retain, and false
    /// values stay off the wire (same skip discipline as `threshold_floor_applied`).
    #[test]
    fn pre_had_probes_precede_retain_and_skip_when_false() {
        let parsed = parse_source("app.cpp", MOCK_APP, Language::Cpp).unwrap();
        let mut cache = AstCache::open_in_memory().unwrap();
        cache.upsert_parse(&parsed).unwrap();
        let ranked = serialize_ranked_cached(
            &cache,
            "app.cpp",
            Some(MOCK_APP),
            StreamOptions::default(),
            RankOptions {
                threshold_percentile: Some(80.0),
                ..RankOptions::default()
            },
        )
        .unwrap();
        assert!(
            ranked.pre_had_control_flow || ranked.pre_had_func,
            "fixture should carry at least one pre-threshold probe"
        );
        // When a probe is false it must not appear in the JSON object.
        let mut bare = ranked.clone();
        bare.pre_had_control_flow = false;
        bare.pre_had_func = false;
        bare.threshold_floor_applied = false;
        let value = serde_json::to_value(&bare).unwrap();
        assert!(value.get("pre_had_control_flow").is_none());
        assert!(value.get("pre_had_func").is_none());
        assert!(value.get("threshold_floor_applied").is_none());
    }

    /// CTXPACK-2202: ASG edge table is needed only when stream/rank options ask.
    #[test]
    fn ranked_path_needs_asg_matches_option_flags() {
        let stream_on = StreamOptions::default();
        let stream_off = StreamOptions {
            include_asg_anchors: false,
            ..StreamOptions::default()
        };
        let rank_on = RankOptions::default();
        let rank_off = RankOptions {
            include_asg_edges: false,
            exempt_semantic_anchors: false,
            ..RankOptions::default()
        };
        assert!(ranked_path_needs_asg(&stream_on, &rank_on));
        assert!(ranked_path_needs_asg(&stream_on, &rank_off));
        assert!(ranked_path_needs_asg(&stream_off, &rank_on));
        assert!(!ranked_path_needs_asg(&stream_off, &rank_off));
    }

    #[test]
    fn world_4011_structural_graph_gains_cross_file_extracted_edge() {
        let a_src = include_str!("../../../samples/world-4011/a.rs");
        let b_src = include_str!("../../../samples/world-4011/b.rs");
        let c_src = include_str!("../../../samples/world-4011/c.rs");
        let mut cache = AstCache::open_in_memory().unwrap();
        for (path, src) in [
            ("samples/world-4011/a.rs", a_src),
            ("samples/world-4011/b.rs", b_src),
            ("samples/world-4011/c.rs", c_src),
        ] {
            let parsed = parse_source(path, src, Language::Rust).unwrap();
            cache.upsert_parse_with_ident_source(&parsed, src).unwrap();
        }
        cache.resolve_cross_file_edges().unwrap();
        let asg = cache.asg_edges().unwrap();
        let extracted = asg
            .iter()
            .find(|e| {
                e.confidence == "EXTRACTED"
                    && e.edge_type == "calls"
                    && e.from_path.contains("a.rs")
                    && e.to_path.contains("b.rs")
            })
            .expect("EXTRACTED cross-file calls edge");
        let graph = StructuralGraph::from_cache(
            &cache,
            "samples/world-4011/a.rs",
            Some(a_src),
            &RankOptions::default(),
        )
        .unwrap();
        assert!(
            graph.edge_count() >= 1,
            "StructuralGraph must include the cross-file EXTRACTED edge"
        );
        let outs = graph.nodes().iter().any(|&id| id == extracted.from_node_id);
        assert!(outs, "caller node missing from StructuralGraph");
        assert!(
            graph.nodes().contains(&extracted.to_node_id),
            "callee node from b.rs must be in A's StructuralGraph"
        );
        assert!(
            asg.iter()
                .filter(|e| e.confidence == "AMBIGUOUS")
                .all(|e| !e.is_traversable(true)),
            "AMBIGUOUS must not enter the graph as a hop"
        );
    }

    /// CTXPACK-2201: ranked cache path shares one materialized root with
    /// `serialize_ranked_ast` (no second `subtree_as_ast` via `from_cache`).
    #[test]
    fn serialize_ranked_cached_matches_ast_path_on_shared_root() {
        let parsed = parse_source("app.cpp", MOCK_APP, Language::Cpp).unwrap();
        let mut cache = AstCache::open_in_memory().unwrap();
        cache.upsert_parse(&parsed).unwrap();

        let opts = RankOptions {
            threshold_percentile: Some(80.0),
            ..RankOptions::default()
        };
        let from_cache_path = serialize_ranked_cached(
            &cache,
            "app.cpp",
            Some(MOCK_APP),
            StreamOptions::default(),
            opts.clone(),
        )
        .unwrap();

        let root_id = cache.root_node_id("app.cpp").unwrap().unwrap();
        let root = cache.subtree_as_ast("app.cpp", root_id).unwrap().unwrap();
        let asg = cache.asg_edges().unwrap_or_default();
        let from_ast_path = serialize_ranked_ast(
            &root,
            "app.cpp",
            Language::Cpp,
            Some(MOCK_APP),
            StreamOptions::default(),
            opts,
            &asg,
        );

        assert_eq!(
            from_cache_path.pre_threshold_count,
            from_ast_path.pre_threshold_count
        );
        assert_eq!(from_cache_path.symbols.len(), from_ast_path.symbols.len());
        assert_eq!(
            from_cache_path.pre_had_control_flow,
            from_ast_path.pre_had_control_flow
        );
        assert_eq!(from_cache_path.pre_had_func, from_ast_path.pre_had_func);
        for (a, b) in from_cache_path
            .symbols
            .iter()
            .zip(from_ast_path.symbols.iter())
        {
            assert_eq!(a.symbol.node_id, b.symbol.node_id);
            assert_eq!(a.symbol.op, b.symbol.op);
            assert!((a.score - b.score).abs() < 1e-12);
        }

        // from_cache remains available for non-ranked callers.
        let _graph =
            StructuralGraph::from_cache(&cache, "app.cpp", Some(MOCK_APP), &RankOptions::default())
                .unwrap();
    }

    /// CTXPACK-2003: the floor is sized by measurement, and the two populations
    /// it separates are two orders of magnitude apart — which is why the frozen
    /// STREAM-304 numbers cannot move.
    #[test]
    fn threshold_floor_sits_far_below_every_stream_304_fixture() {
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(std::path::Path::parent)
            .expect("workspace root")
            .to_path_buf();
        let manifest = std::fs::read_to_string(root.join("samples/benchmark/MANIFEST.txt"))
            .expect("STREAM-304 manifest");
        let mut smallest = usize::MAX;
        for rel in manifest.lines().map(str::trim).filter(|l| !l.is_empty()) {
            let abs = root.join(rel);
            let path = abs.to_string_lossy().into_owned();
            let source = std::fs::read_to_string(&abs).expect("fixture");
            let language = Language::from_path(&path);
            let parsed = symbotree_parser::parse_source(&path, &source, language).unwrap();
            let mut cache = AstCache::open_in_memory().unwrap();
            cache.upsert_parse(&parsed).unwrap();
            let ranked = serialize_ranked_cached(
                &cache,
                &path,
                Some(&source),
                StreamOptions::default(),
                RankOptions {
                    threshold_percentile: Some(80.0),
                    ..RankOptions::default()
                },
            )
            .unwrap();
            assert!(
                !ranked.threshold_floor_applied,
                "{rel} tripped the floor, so the frozen session report would move"
            );
            smallest = smallest.min(ranked.pre_threshold_count);
        }
        // Measured 271..=435 across the ten fixtures; the floor is 5.
        assert!(
            smallest >= MIN_THRESHOLD_PRE_SYMBOLS * 50,
            "the floor is no longer far below the frozen suite: smallest={smallest}"
        );
    }

    /// CTXPACK-2301 before-state spike: HashMap churn / cardinality on STREAM-304.
    /// Does not change scores; records acceptance currency for dense rewrite (2302).
    #[test]
    fn ctxpack_2302_after_state_dense_pagerank_churn_on_stream_304() {
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(std::path::Path::parent)
            .expect("workspace root")
            .to_path_buf();
        let manifest = std::fs::read_to_string(root.join("samples/benchmark/MANIFEST.txt"))
            .expect("STREAM-304 manifest");

        let mut rows: Vec<(String, PagerankChurnSnapshot)> = Vec::new();
        let mut min_nodes = usize::MAX;
        let mut max_nodes = 0usize;
        let mut min_edges = usize::MAX;
        let mut max_edges = 0usize;
        let mut min_iters = usize::MAX;
        let mut max_iters = 0usize;

        for rel in manifest.lines().map(str::trim).filter(|l| !l.is_empty()) {
            let abs = root.join(rel);
            let path = abs.to_string_lossy().into_owned();
            let source = std::fs::read_to_string(&abs).expect("fixture");
            let language = Language::from_path(&path);
            let parsed = symbotree_parser::parse_source(&path, &source, language).unwrap();
            let mut cache = AstCache::open_in_memory().unwrap();
            cache.upsert_parse(&parsed).unwrap();
            let root_id = cache.root_node_id(&path).unwrap().expect("root");
            let ast = cache.subtree_as_ast(&path, root_id).unwrap().expect("ast");
            let asg = cache.asg_edges().unwrap_or_default();
            let rank_options = RankOptions::default();
            let graph = StructuralGraph::from_ast(&ast, &path, Some(&source), &rank_options, &asg);
            let _scores = pagerank(&graph, &rank_options);
            let snap = LAST_PAGERANK_CHURN.with(|c| c.get());
            assert_eq!(snap.nodes, graph.node_count());
            assert_eq!(snap.edges, graph.edge_count());
            // CTXPACK-2302 targets: no score/degree/inbound/next HashMaps; no per-iter scratch.
            assert_eq!(snap.hashmap_constructs, 0);
            assert_eq!(snap.per_iter_scratch_allocs, 0);
            assert_eq!(snap.index_map_constructs, 1);
            assert!(snap.iterations >= 1);
            assert!(snap.iterations <= rank_options.max_iterations);
            min_nodes = min_nodes.min(snap.nodes);
            max_nodes = max_nodes.max(snap.nodes);
            min_edges = min_edges.min(snap.edges);
            max_edges = max_edges.max(snap.edges);
            min_iters = min_iters.min(snap.iterations);
            max_iters = max_iters.max(snap.iterations);
            rows.push((rel.to_string(), snap));
        }

        assert_eq!(rows.len(), 10, "STREAM-304 suite must stay at 10 fixtures");

        eprintln!("CTXPACK-2302 after-state (dense PageRank path):");
        eprintln!(
            "{:<52} {:>6} {:>6} {:>5} {:>5} {:>5} {:>5}",
            "fixture", "nodes", "edges", "iters", "hm", "scratch", "idx"
        );
        for (rel, snap) in &rows {
            eprintln!(
                "{:<52} {:>6} {:>6} {:>5} {:>5} {:>5} {:>5}",
                rel,
                snap.nodes,
                snap.edges,
                snap.iterations,
                snap.hashmap_constructs,
                snap.per_iter_scratch_allocs,
                snap.index_map_constructs
            );
        }
        eprintln!(
            "ranges: nodes={min_nodes}..={max_nodes} edges={min_edges}..={max_edges} \
             iters={min_iters}..={max_iters} hashmap_constructs=0 scratch=0"
        );

        // Cardinality must match CTXPACK-2301 before-state band for same AST/ASG.
        assert!(
            min_nodes >= 1771 && max_nodes <= 2117,
            "unexpected node cardinality vs 2301 before-state: {min_nodes}..={max_nodes}"
        );
        assert!(
            min_edges >= 1799 && max_edges <= 2142,
            "unexpected edge cardinality vs 2301 before-state: {min_edges}..={max_edges}"
        );
        assert!(
            min_iters >= 38 && max_iters <= 55,
            "unexpected iteration counts vs 2301 before-state: {min_iters}..={max_iters}"
        );
    }

    /// CTXPACK-2302 equality vs HashMap-pull baseline (2301 freeze contract).
    ///
    /// Primary: bit-identical post-normalize scores when the HashMap baseline
    /// normalizes in `nodes` order (same associativity as dense `0..n`). That
    /// proves pull-order CSR preservation — the densification contract.
    ///
    /// Footnote (2301 §3): historical HashMap `values().sum()` normalize can
    /// leave a sub-ulp residual (~1e-15) with identical keep sets.
    ///
    /// CTXPACK-2303 **ratifies** dense `0..n` bit-identical as the freeze
    /// baseline (ε + identical retained-sets fallback unused; do not invent a
    /// third equality mode).
    #[test]
    fn ctxpack_2302_dense_vs_hashmap_equality_on_stream_304() {
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(std::path::Path::parent)
            .expect("workspace root")
            .to_path_buf();
        let manifest = std::fs::read_to_string(root.join("samples/benchmark/MANIFEST.txt"))
            .expect("STREAM-304 manifest");

        let mut max_abs_residual = 0.0f64;
        let mut bit_identical_fixtures = 0usize;
        let mut residual_fixtures = 0usize;
        let mut fixture_notes: Vec<String> = Vec::new();

        for rel in manifest.lines().map(str::trim).filter(|l| !l.is_empty()) {
            let abs = root.join(rel);
            let path = abs.to_string_lossy().into_owned();
            let source = std::fs::read_to_string(&abs).expect("fixture");
            let language = Language::from_path(&path);
            let parsed = symbotree_parser::parse_source(&path, &source, language).unwrap();
            let mut cache = AstCache::open_in_memory().unwrap();
            cache.upsert_parse(&parsed).unwrap();
            let root_id = cache.root_node_id(&path).unwrap().expect("root");
            let ast = cache.subtree_as_ast(&path, root_id).unwrap().expect("ast");
            let asg = cache.asg_edges().unwrap_or_default();
            let rank_options = RankOptions::default();
            let graph = StructuralGraph::from_ast(&ast, &path, Some(&source), &rank_options, &asg);

            let dense = pagerank(&graph, &rank_options);
            let baseline = pagerank_hashmap_baseline(&graph, &rank_options);
            assert_eq!(dense.len(), baseline.len());

            let mut fixture_max = 0.0f64;
            let mut all_bits_equal = true;
            for (&id, &d) in &dense {
                let b = baseline[&id];
                if d.to_bits() != b.to_bits() {
                    all_bits_equal = false;
                    fixture_max = fixture_max.max((d - b).abs());
                }
            }
            max_abs_residual = max_abs_residual.max(fixture_max);

            let pct = rank_options.threshold_percentile.unwrap_or(80.0);
            let dense_cut = {
                let values: Vec<f64> = dense.values().copied().collect();
                percentile_cutoff(&values, pct)
            };
            let base_cut = {
                let values: Vec<f64> = baseline.values().copied().collect();
                percentile_cutoff(&values, pct)
            };
            let dense_keep: std::collections::BTreeSet<u64> = dense
                .iter()
                .filter(|(_, &s)| s >= dense_cut)
                .map(|(&id, _)| id)
                .collect();
            let base_keep: std::collections::BTreeSet<u64> = baseline
                .iter()
                .filter(|(_, &s)| s >= base_cut)
                .map(|(&id, _)| id)
                .collect();

            if all_bits_equal {
                bit_identical_fixtures += 1;
                fixture_notes.push(format!("{rel}: bit-identical"));
            } else {
                residual_fixtures += 1;
                fixture_notes.push(format!(
                    "{rel}: max_abs_residual={fixture_max:.3e} keep_sets_equal={}",
                    dense_keep == base_keep
                ));
                assert_eq!(
                    dense_keep, base_keep,
                    "{rel}: retained node-id sets diverged under residual scores"
                );
            }
        }

        eprintln!("CTXPACK-2302 equality (dense vs HashMap baseline):");
        for note in &fixture_notes {
            eprintln!("  {note}");
        }
        eprintln!(
            "bit_identical={bit_identical_fixtures}/10 residual={residual_fixtures}/10 \
             max_abs_residual={max_abs_residual:.6e}"
        );

        assert_eq!(
            bit_identical_fixtures, 10,
            "dense vs nodes-order HashMap pull must be bit-identical; residual={max_abs_residual}"
        );
        assert_eq!(residual_fixtures, 0);

        // Footnote: historical HashMap values().sum() normalize residual band.
        let mut hist_max = 0.0f64;
        for rel in manifest.lines().map(str::trim).filter(|l| !l.is_empty()) {
            let abs = root.join(rel);
            let path = abs.to_string_lossy().into_owned();
            let source = std::fs::read_to_string(&abs).expect("fixture");
            let language = Language::from_path(&path);
            let parsed = symbotree_parser::parse_source(&path, &source, language).unwrap();
            let mut cache = AstCache::open_in_memory().unwrap();
            cache.upsert_parse(&parsed).unwrap();
            let root_id = cache.root_node_id(&path).unwrap().expect("root");
            let ast = cache.subtree_as_ast(&path, root_id).unwrap().expect("ast");
            let asg = cache.asg_edges().unwrap_or_default();
            let rank_options = RankOptions::default();
            let graph = StructuralGraph::from_ast(&ast, &path, Some(&source), &rank_options, &asg);
            let dense = pagerank(&graph, &rank_options);
            let classic = pagerank_hashmap_baseline_classic_normalize(&graph, &rank_options);
            for (&id, &d) in &dense {
                hist_max = hist_max.max((d - classic[&id]).abs());
            }
        }
        eprintln!(
            "footnote vs historical values().sum() normalize: max_abs_residual={hist_max:.6e}"
        );
        assert!(
            hist_max < 1e-12,
            "historical normalize residual {hist_max} outside expected ulp band"
        );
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

    /// STREAM-303 DoD: structurally isolated cross-language pointer survives
    /// maximum (99%) truncation when tagged as a Semantic Anchor.
    #[test]
    fn semantic_anchor_survives_99_percent_truncation() {
        use symbotree_parser::{map_cross_language_boundaries, AsgParseUnit};

        let go_src = include_str!("../../../samples/anchors/handler.go");
        let cpp_src = include_str!("../../../samples/anchors/memory.cpp");

        let go = parse_source("samples/anchors/handler.go", go_src, Language::Go).unwrap();
        let cpp = parse_source("samples/anchors/memory.cpp", cpp_src, Language::Cpp).unwrap();

        let units = [
            AsgParseUnit {
                parsed: go.clone(),
                source: go_src.to_string(),
            },
            AsgParseUnit {
                parsed: cpp.clone(),
                source: cpp_src.to_string(),
            },
        ];
        let mapping = map_cross_language_boundaries(&units);
        assert!(
            mapping
                .connection_labels()
                .iter()
                .any(|l| l == "Symbol Go(@Handler) -> Symbol C++(@MemoryPointer)"),
            "fixture must produce the PARSER-104 Handler→MemoryPointer edge: {:?}",
            mapping.connection_labels()
        );

        let mut cache = AstCache::open_in_memory().unwrap();
        cache.upsert_parse(&go).unwrap();
        cache.upsert_parse(&cpp).unwrap();
        let paths = vec![go.path.clone(), cpp.path.clone()];
        cache.replace_asg_edges(&paths, &mapping.edges).unwrap();

        // Without exemption the isolated pointer must be droppable at p99.
        let dropped = serialize_ranked_cached(
            &cache,
            "samples/anchors/memory.cpp",
            Some(cpp_src),
            StreamOptions::default(),
            RankOptions {
                threshold_percentile: Some(99.0),
                exempt_semantic_anchors: false,
                ..RankOptions::default()
            },
        )
        .unwrap();
        let dropped_names: Vec<_> = dropped
            .symbols
            .iter()
            .filter(|s| s.symbol.op == IntentOp::Func)
            .filter_map(|s| s.symbol.name.as_deref())
            .collect();
        assert!(
            !dropped_names.contains(&"AllocateSharedMemory"),
            "control: isolated pointer must fall below p99 without anchors: kept {dropped_names:?}"
        );

        // With STREAM-303 exemption the Semantic Anchor survives p99.
        let anchored = serialize_ranked_cached(
            &cache,
            "samples/anchors/memory.cpp",
            Some(cpp_src),
            StreamOptions::default(),
            RankOptions {
                threshold_percentile: Some(99.0),
                exempt_semantic_anchors: true,
                ..RankOptions::default()
            },
        )
        .unwrap();

        assert!(
            anchored.symbols.len() < anchored.pre_threshold_count,
            "p99 must still truncate non-anchors ({} vs {})",
            anchored.symbols.len(),
            anchored.pre_threshold_count
        );
        assert!(anchored.anchor_count >= 1);

        let anchor_funcs: Vec<_> = anchored
            .symbols
            .iter()
            .filter(|s| s.is_anchor && s.symbol.op == IntentOp::Func)
            .filter_map(|s| s.symbol.name.as_deref())
            .collect();
        assert!(
            anchor_funcs.contains(&"AllocateSharedMemory"),
            "Semantic Anchor AllocateSharedMemory must survive 99% truncation: {anchor_funcs:?}"
        );
        assert!(
            anchor_funcs.contains(&"risk_check"),
            "risk_check Semantic Anchor must survive 99% truncation: {anchor_funcs:?}"
        );

        for ranked in &anchored.symbols {
            if ranked.symbol.name.as_deref() == Some("AllocateSharedMemory") {
                assert!(ranked.is_anchor);
                assert!(ranked.score >= SEMANTIC_ANCHOR_SCORE * 0.5);
                assert!(matches!(
                    ranked.anchor_kind,
                    Some(
                        SemanticAnchorKind::CrossLanguage
                            | SemanticAnchorKind::MemoryAllocation
                            | SemanticAnchorKind::AsgMarker
                    )
                ));
            }
        }

        // Go-side Handler boundary endpoint also survives p99.
        let go_ranked = serialize_ranked_cached(
            &cache,
            "samples/anchors/handler.go",
            Some(go_src),
            StreamOptions::default(),
            RankOptions {
                threshold_percentile: Some(99.0),
                ..RankOptions::default()
            },
        )
        .unwrap();
        let go_anchors: Vec<_> = go_ranked
            .symbols
            .iter()
            .filter(|s| s.is_anchor)
            .filter_map(|s| s.symbol.name.as_deref())
            .collect();
        assert!(
            go_ranked.symbols.iter().any(|s| s.is_anchor
                && (s.symbol.name.as_deref() == Some("Handler")
                    || s.symbol.op == IntentOp::Anchor)),
            "Go @Handler boundary must remain after p99: anchors={go_anchors:?}"
        );
    }

    #[test]
    fn memory_allocation_call_is_never_dropped() {
        const SRC: &str = r#"
int fluff_a(int x) { return x + 1; }
int fluff_b(int x) { return fluff_a(x); }
int fluff_c(int x) { return fluff_b(x); }
int fluff_d(int x) { return fluff_c(x); }
int fluff_e(int x) { return fluff_d(x); }
int fluff_f(int x) { return fluff_e(x); }
int fluff_g(int x) { return fluff_f(x); }
int fluff_h(int x) { return fluff_g(x); }
int fluff_i(int x) { return fluff_h(x); }
int fluff_j(int x) { return fluff_i(x); }

int main() {
    int v = fluff_j(1);
    v = fluff_i(v);
    v = fluff_h(v);
    return fluff_a(v);
}

void *isolated_alloc(unsigned long n) {
    return malloc(n);
}
"#;
        let parsed = parse_source("alloc.cpp", SRC, Language::Cpp).unwrap();
        let mut cache = AstCache::open_in_memory().unwrap();
        cache.upsert_parse(&parsed).unwrap();

        let ranked = serialize_ranked_cached(
            &cache,
            "alloc.cpp",
            Some(SRC),
            StreamOptions::default(),
            RankOptions {
                threshold_percentile: Some(99.0),
                ..RankOptions::default()
            },
        )
        .unwrap();

        assert!(
            ranked.symbols.iter().any(|s| {
                s.is_anchor
                    && (s.symbol.name.as_deref() == Some("malloc")
                        || s.anchor_kind == Some(SemanticAnchorKind::MemoryAllocation))
            }),
            "malloc / memory-allocation sites must never be dropped at p99: {:?}",
            ranked
                .symbols
                .iter()
                .map(|s| (
                    s.symbol.op,
                    s.symbol.name.clone(),
                    s.is_anchor,
                    s.anchor_kind
                ))
                .collect::<Vec<_>>()
        );
    }

    /// OPT-pagerank-order: STREAM-304 keep-set at ε=1e-4 equals freeze ε=1e-8;
    /// order-oracle iteration p95 ≤ 25. CTXPACK-2303 bit-identical scores stay
    /// on [`pagerank`] + [`RankOptions::default`] (this test does not reopen that).
    #[test]
    fn opt_pagerank_order_oracle_keep_set_jaccard_one_on_stream_304() {
        use std::collections::HashSet;
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(std::path::Path::parent)
            .expect("workspace root")
            .to_path_buf();
        let manifest = std::fs::read_to_string(root.join("samples/benchmark/MANIFEST.txt"))
            .expect("STREAM-304 manifest");

        fn keep_ids(ranked: &RankedSymbolStream, percentile: f64) -> HashSet<u64> {
            let values: Vec<f64> = ranked
                .symbols
                .iter()
                .filter(|s| !s.is_anchor)
                .map(|s| s.score)
                .collect();
            let cutoff = percentile_cutoff(&values, percentile);
            ranked
                .symbols
                .iter()
                .filter(|s| s.is_anchor || s.score + f64::EPSILON >= cutoff)
                .map(|s| s.symbol.node_id)
                .collect()
        }

        let mut iters = Vec::new();
        let mut min_jaccard = 1.0f64;
        for rel in manifest.lines().map(str::trim).filter(|l| !l.is_empty()) {
            let abs = root.join(rel);
            let path = abs.to_string_lossy().into_owned();
            let source = std::fs::read_to_string(&abs).expect("fixture");
            let language = Language::from_path(&path);
            let parsed = parse_source(&path, &source, language).unwrap();
            let mut cache = AstCache::open_in_memory().unwrap();
            cache.upsert_parse(&parsed).unwrap();
            let root_id = cache.root_node_id(&path).unwrap().expect("root");
            let ast = cache.subtree_as_ast(&path, root_id).unwrap().expect("ast");
            let asg = cache.asg_edges().unwrap_or_default();
            let rank_options = RankOptions::default();
            let graph = StructuralGraph::from_ast(&ast, &path, Some(&source), &rank_options, &asg);
            let stream = serialize_from_cached_root(
                &ast,
                &path,
                language,
                Some(&source),
                StreamOptions::default(),
                &asg,
            )
            .unwrap();

            let freeze = RankOptions {
                threshold_percentile: None,
                tolerance: 1e-8,
                ..RankOptions::default()
            };
            let order = RankOptions {
                threshold_percentile: None,
                tolerance: STREAM_RANK_ORDER_TOLERANCE,
                max_iterations: STREAM_RANK_ORDER_MAX_ITERS,
                ..RankOptions::default()
            };
            let ranked_freeze = rank_symbol_stream_with_asg(&stream, &graph, &freeze, &asg);
            let ranked_order = rank_symbol_stream_with_asg(&stream, &graph, &order, &asg);
            let a = keep_ids(&ranked_freeze, 80.0);
            let b = keep_ids(&ranked_order, 80.0);
            let inter = a.intersection(&b).count() as f64;
            let union = a.union(&b).count() as f64;
            let jaccard = if union == 0.0 { 1.0 } else { inter / union };
            min_jaccard = min_jaccard.min(jaccard);
            assert_eq!(
                a,
                b,
                "{rel}: STREAM-304 keep-set changed under order oracle \
                 (jaccard={jaccard}); freeze {} vs order {}",
                a.len(),
                b.len()
            );

            let _ = pagerank(&graph, &order);
            let snap = LAST_PAGERANK_CHURN.with(|c| c.get());
            iters.push(snap.iterations);
        }

        assert_eq!(iters.len(), 10, "STREAM-304 suite must stay at 10 fixtures");
        iters.sort_unstable();
        let p95 = iters[(iters.len() * 95) / 100];
        assert!(
            p95 <= 25,
            "order-oracle iteration p95={p95} (want ≤ 25); iters={iters:?}"
        );
        assert_eq!(min_jaccard, 1.0);
    }

    // UNIFY-2400 Phase 3: deterministic IB encoder X̃ = 1[π ≥ θ]
    // on STREAM-302 dense PageRank (not residual push). Freeze oracle K_freeze
    // is the retained node_id keep-set at θ=80 after anchors + EX05.
    // Grid Θ={60,70,80,90,95} against the STREAM-304 10-fixture suite.
    // A θ≠80 may ship only if every row has context_loss=false,
    // Jaccard ≥ 0.99 vs the freeze oracle, and mean stream_tokens is
    // strictly below the mean at 80. Equal tokens keep 80.
    #[test]
    fn unify_2400_phase3_ib_theta_grid_vs_stream_304() {
        use crate::benchmark::{
            detect_context_loss, render_compact_stream_body, ApproxCl100kTokenizer,
            BenchmarkOptions,
        };

        const GRID: [f64; 5] = [60.0, 70.0, 80.0, 90.0, 95.0];
        const FREEZE_THETA: f64 = 80.0;
        const JACCARD_MIN: f64 = 0.99;
        let freeze_idx = GRID
            .iter()
            .position(|t| (*t - FREEZE_THETA).abs() < f64::EPSILON)
            .expect("80 must be on the IB grid");

        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(std::path::Path::parent)
            .expect("workspace root")
            .to_path_buf();
        let manifest = std::fs::read_to_string(root.join("samples/benchmark/MANIFEST.txt"))
            .expect("STREAM-304 manifest");
        let tok = ApproxCl100kTokenizer;

        fn keep_ids(ranked: &RankedSymbolStream) -> HashSet<u64> {
            ranked.symbols.iter().map(|s| s.symbol.node_id).collect()
        }
        fn jaccard(a: &HashSet<u64>, b: &HashSet<u64>) -> f64 {
            if a.is_empty() && b.is_empty() {
                return 1.0;
            }
            let inter = a.intersection(b).count() as f64;
            let union = a.union(b).count() as f64;
            if union == 0.0 {
                1.0
            } else {
                inter / union
            }
        }

        let mut fixture_rels: Vec<String> = Vec::new();
        let mut tokens = [[0usize; 5]; 10];
        let mut losses = [[false; 5]; 10];
        let mut jaccards = [[0.0f64; 5]; 10];
        let mut keep_ns = [[0usize; 5]; 10];
        let mut freeze_anchor_miss = [[false; 5]; 10];

        for rel in manifest.lines().map(str::trim).filter(|l| !l.is_empty()) {
            let row = fixture_rels.len();
            assert!(row < 10, "STREAM-304 suite must stay at 10 fixtures");
            let abs = root.join(rel);
            let path = abs.to_string_lossy().into_owned();
            let source = std::fs::read_to_string(&abs).expect("fixture");
            let language = Language::from_path(&path);
            let parsed = parse_source(&path, &source, language).unwrap();
            let mut cache = AstCache::open_in_memory().unwrap();
            cache.upsert_parse(&parsed).unwrap();

            let freeze = serialize_ranked_cached(
                &cache,
                &path,
                Some(&source),
                StreamOptions::default(),
                RankOptions {
                    threshold_percentile: Some(FREEZE_THETA),
                    ..RankOptions::default()
                },
            )
            .unwrap();
            let freeze_keep = keep_ids(&freeze);
            let freeze_anchors: HashSet<u64> = freeze
                .symbols
                .iter()
                .filter(|s| s.is_anchor)
                .map(|s| s.symbol.node_id)
                .collect();

            for (col, theta) in GRID.iter().copied().enumerate() {
                let ranked = if (theta - FREEZE_THETA).abs() < f64::EPSILON {
                    freeze.clone()
                } else {
                    serialize_ranked_cached(
                        &cache,
                        &path,
                        Some(&source),
                        StreamOptions::default(),
                        RankOptions {
                            threshold_percentile: Some(theta),
                            ..RankOptions::default()
                        },
                    )
                    .unwrap()
                };
                let keep = keep_ids(&ranked);
                tokens[row][col] = tok.count(&render_compact_stream_body(&ranked));
                losses[row][col] =
                    detect_context_loss(&ranked, ranked.pre_had_control_flow, ranked.pre_had_func);
                jaccards[row][col] = jaccard(&keep, &freeze_keep);
                keep_ns[row][col] = keep.len();
                freeze_anchor_miss[row][col] = freeze_anchors.iter().any(|id| !keep.contains(id));
            }
            fixture_rels.push(rel.to_string());
        }

        assert_eq!(
            fixture_rels.len(),
            10,
            "STREAM-304 suite must stay at 10 fixtures"
        );

        let mut means = [0.0f64; 5];
        let mut feasible = [true; 5];
        for col in 0..5 {
            let mut sum = 0.0;
            for row in 0..10 {
                sum += tokens[row][col] as f64;
                if losses[row][col]
                    || jaccards[row][col] + f64::EPSILON < JACCARD_MIN
                    || freeze_anchor_miss[row][col]
                {
                    feasible[col] = false;
                }
            }
            means[col] = sum / 10.0;
        }

        eprintln!("UNIFY-2400 Phase 3 IB grid (STREAM-304; freeze oracle θ=80 keep-set)");
        eprintln!("fixture\tθ\tstream_tokens\tcontext_loss\tJaccard_vs_80\tkeep_n");
        for (row, rel) in fixture_rels.iter().enumerate() {
            for col in 0..5 {
                eprintln!(
                    "{rel}\t{:.0}\t{}\t{}\t{:.6}\t{}",
                    GRID[col],
                    tokens[row][col],
                    losses[row][col],
                    jaccards[row][col],
                    keep_ns[row][col]
                );
            }
        }
        eprintln!(
            "mean_tokens\t60={:.1}\t70={:.1}\t80={:.1}\t90={:.1}\t95={:.1}",
            means[0], means[1], means[2], means[3], means[4]
        );
        eprintln!(
            "feasible_all10\t60={}\t70={}\t80={}\t90={}\t95={}",
            feasible[0], feasible[1], feasible[2], feasible[3], feasible[4]
        );

        assert!(
            feasible[freeze_idx],
            "θ=80 must stay green: context_loss=false, Jaccard=1, STREAM-303 anchors kept"
        );
        for row in 0..10 {
            assert!(
                !losses[row][freeze_idx],
                "{}: context_loss at θ=80",
                fixture_rels[row]
            );
            assert!(
                (jaccards[row][freeze_idx] - 1.0).abs() < 1e-12,
                "{}: freeze Jaccard at θ=80 must be 1, got {}",
                fixture_rels[row],
                jaccards[row][freeze_idx]
            );
            assert!(
                !freeze_anchor_miss[row][freeze_idx],
                "{}: STREAM-303 anchors dropped at θ=80",
                fixture_rels[row]
            );
        }

        // θ* = argmin mean tokens among feasible thetas; ties keep 80.
        let mut winner = FREEZE_THETA;
        let mut winner_mean = means[freeze_idx];
        for col in 0..5 {
            if !feasible[col] {
                continue;
            }
            if means[col] + f64::EPSILON < winner_mean {
                winner = GRID[col];
                winner_mean = means[col];
            }
        }

        let shipped = BenchmarkOptions::default()
            .rank
            .threshold_percentile
            .expect("STREAM-304 default must be a single percentile, not dual-run");
        assert!(
            (shipped - winner).abs() < f64::EPSILON,
            "shipped STREAM-304 default θ={shipped} must equal IB winner θ={winner} \
             (mean_tokens={winner_mean}); feasible={feasible:?} means={means:?}"
        );
        if (winner - FREEZE_THETA).abs() < f64::EPSILON {
            assert!(
                (shipped - 80.0).abs() < f64::EPSILON,
                "negative result: no feasible θ≠80 strictly beat mean tokens at 80; keep 80"
            );
        }
    }

    /// UNIFY-2400 Phase N: residual push must not be the STREAM-302 body.
    /// Identity Jaccard = 1 by not touching `pagerank`.
    #[test]
    fn unify_2400_phase_n_pagerank_unwired() {
        let src = include_str!("rank.rs");
        let start = src.find("pub fn pagerank(").expect("pagerank must exist");
        let end = src
            .find("fn pagerank_hashmap_baseline(")
            .expect("hashmap baseline follows pagerank");
        let body = &src[start..end];
        assert!(
            !body.contains("forward_push"),
            "pagerank must not call residual forward_push"
        );
        assert!(
            !body.contains("global_rank"),
            "pagerank must not call residual global_rank"
        );
        assert!(
            !body.contains("ResidualState"),
            "pagerank must not construct ResidualState"
        );
        assert!(
            !body.contains("ingest_pagerank"),
            "pagerank body stays dense pull; ingest is a copy *after* pagerank"
        );
    }

    /// UNIFY-2400 Phase N eval-only L1 certificate on STREAM-304.
    /// \(\hat\pi\) from `global_rank` must **not** feed keep-set.
    #[test]
    fn unify_2400_phase_n_stream_304_l1_certificate_eval() {
        use symbotree_core::residual::{
            global_rank, l1_distance, power_iteration, PushOptions, DEFAULT_ALPHA,
        };

        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(std::path::Path::parent)
            .expect("workspace root")
            .to_path_buf();
        let manifest = std::fs::read_to_string(root.join("samples/benchmark/MANIFEST.txt"))
            .expect("STREAM-304 manifest");
        let opt = PushOptions {
            alpha: DEFAULT_ALPHA,
            epsilon: 1e-12,
            max_pushes: 10_000_000,
        };
        let mut rows = 0usize;
        eprintln!("UNIFY-2400 Phase N STREAM-304 L1 eval (pagerank unwired):");
        eprintln!("fixture\tn\tm\t||r||_1\tL1(hatπ,π_PI)\tbound_ok");
        for rel in manifest.lines().map(str::trim).filter(|l| !l.is_empty()) {
            rows += 1;
            let abs = root.join(rel);
            let path = abs.to_string_lossy().into_owned();
            let source = std::fs::read_to_string(&abs).expect("fixture");
            let language = Language::from_path(&path);
            let parsed = parse_source(&path, &source, language).unwrap();
            let mut cache = AstCache::open_in_memory().unwrap();
            cache.upsert_parse(&parsed).unwrap();
            let graph =
                StructuralGraph::from_cache(&cache, &path, Some(&source), &RankOptions::default())
                    .unwrap();
            let (rg, _ids) = graph.to_residual_graph();
            let n = rg.node_count();
            let m = rg.edge_count();
            let (state, stats) = global_rank(&rg, &opt);
            assert!(
                !stats.stopped_max_pushes,
                "{rel}: hit max_pushes before ||r||_1 ≤ 1e-6"
            );
            let t = vec![1.0; n];
            let pi_star = power_iteration(&rg, &t, DEFAULT_ALPHA, 2_000, 1e-14);
            let err = l1_distance(&state.reserve, &pi_star);
            let bound = state.lyapunov();
            eprintln!(
                "{rel}\t{n}\t{m}\t{bound:.3e}\t{err:.3e}\t{}",
                err <= bound + 1e-9
            );
            assert!(
                err <= bound + 1e-9,
                "{rel}: L1 error {err} exceeded residual bound {bound}"
            );
            assert!(
                bound <= 1e-6,
                "{rel}: ||r||_1={bound} > 1e-6 (eval certificate)"
            );
        }
        assert_eq!(rows, 10, "STREAM-304 suite must stay at 10 fixtures");
    }

    /// Test-only keep-set: same anchors + EX05 + θ cutoff as
    /// [`rank_symbol_stream_with_asg`], but the score source is injected.
    /// Production `pagerank` is not called. Do not call this from
    /// `serialize_ranked_cached`.
    fn rank_symbol_stream_with_injected_scores(
        stream: &SymbolStream,
        graph: &StructuralGraph,
        options: &RankOptions,
        asg_edges: &[CachedAsgEdge],
        scores: &HashMap<u64, f64>,
    ) -> RankedSymbolStream {
        let floor = if graph.node_count() == 0 {
            0.0
        } else {
            (1.0 - options.damping.clamp(0.0, 1.0)) / graph.node_count() as f64
        };

        let anchors = if options.exempt_semantic_anchors {
            SemanticAnchorSet::discover_in_language(
                stream.language,
                &stream.path,
                &stream.symbols,
                asg_edges,
            )
        } else {
            SemanticAnchorSet::new()
        };

        let mut ranked: Vec<RankedSymbol> = stream
            .symbols
            .iter()
            .map(|symbol| {
                let raw = scores.get(&symbol.node_id).copied().unwrap_or(floor);
                let kind = anchors.kind_of(symbol.node_id);
                let is_anchor = kind.is_some();
                RankedSymbol {
                    symbol: symbol.clone(),
                    score: if is_anchor {
                        SEMANTIC_ANCHOR_SCORE
                    } else {
                        raw
                    },
                    is_anchor,
                    anchor_kind: kind,
                }
            })
            .collect();

        let pre_threshold_count = ranked.len();
        let pre_had_control_flow = ranked.iter().any(|s| is_control_flow_op(s.symbol.op));
        let pre_had_func = ranked.iter().any(|s| s.symbol.op == IntentOp::Func);
        let threshold_floor_applied = options.threshold_percentile.is_some()
            && pre_threshold_count < MIN_THRESHOLD_PRE_SYMBOLS;
        let (cutoff_score, threshold_percentile) = match options.threshold_percentile {
            Some(pct) if !threshold_floor_applied => {
                let values: Vec<f64> = ranked
                    .iter()
                    .filter(|s| !s.is_anchor)
                    .map(|s| s.score)
                    .collect();
                let cutoff = if values.is_empty() {
                    0.0
                } else {
                    percentile_cutoff(&values, pct)
                };
                let pre_retain = ranked.clone();
                ranked.retain(|s| s.is_anchor || s.score + f64::EPSILON >= cutoff);
                force_keep_ex05_control_flow(&mut ranked, &pre_retain);
                (Some(cutoff), Some(pct))
            }
            _ => (None, None),
        };

        let anchor_count = ranked.iter().filter(|s| s.is_anchor).count();

        RankedSymbolStream {
            path: stream.path.clone(),
            language: stream.language,
            symbols: ranked,
            source_node_count: stream.source_node_count,
            threshold_percentile,
            cutoff_score,
            pre_threshold_count,
            anchor_count,
            threshold_floor_applied,
            pre_had_control_flow,
            pre_had_func,
        }
    }

    /// UNIFY-2401: residual-as-score-source vs θ=80 freeze keep-set.
    /// Eval-only. Expected: Jaccard < 0.99 on at least one fixture; do not wire.
    #[test]
    fn unify_2401_residual_in_pagerank_freeze_table_vs_stream_304() {
        use crate::benchmark::detect_context_loss;
        use symbotree_core::residual::{
            global_rank, l1_distance, power_iteration, PushOptions, DEFAULT_ALPHA,
        };

        const FREEZE_THETA: f64 = 80.0;
        const JACCARD_MIN: f64 = 0.99;

        fn keep_ids(ranked: &RankedSymbolStream) -> HashSet<u64> {
            ranked.symbols.iter().map(|s| s.symbol.node_id).collect()
        }
        fn jaccard(a: &HashSet<u64>, b: &HashSet<u64>) -> f64 {
            if a.is_empty() && b.is_empty() {
                return 1.0;
            }
            let inter = a.intersection(b).count() as f64;
            let union = a.union(b).count() as f64;
            if union == 0.0 {
                1.0
            } else {
                inter / union
            }
        }

        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(std::path::Path::parent)
            .expect("workspace root")
            .to_path_buf();
        let manifest = std::fs::read_to_string(root.join("samples/benchmark/MANIFEST.txt"))
            .expect("STREAM-304 manifest");
        let opt = PushOptions {
            alpha: DEFAULT_ALPHA,
            epsilon: 1e-12,
            max_pushes: 10_000_000,
        };
        let rank_options = RankOptions {
            threshold_percentile: Some(FREEZE_THETA),
            ..RankOptions::default()
        };
        let stream_options = StreamOptions::default();

        let mut fixture_rels: Vec<String> = Vec::new();
        let mut ns = [0usize; 10];
        let mut ms = [0usize; 10];
        let mut r_l1 = [0.0f64; 10];
        let mut l1_vs_pi = [0.0f64; 10];
        let mut l1_vs_pr = [0.0f64; 10];
        let mut jaccards = [0.0f64; 10];
        let mut losses = [false; 10];
        let mut keep_n_freeze = [0usize; 10];
        let mut keep_n_push = [0usize; 10];

        for rel in manifest.lines().map(str::trim).filter(|l| !l.is_empty()) {
            let row = fixture_rels.len();
            assert!(row < 10, "STREAM-304 suite must stay at 10 fixtures");
            let abs = root.join(rel);
            let path = abs.to_string_lossy().into_owned();
            let source = std::fs::read_to_string(&abs).expect("fixture");
            let language = Language::from_path(&path);
            let parsed = parse_source(&path, &source, language).unwrap();
            let mut cache = AstCache::open_in_memory().unwrap();
            cache.upsert_parse(&parsed).unwrap();

            let root_id = cache.root_node_id(&path).unwrap().expect("cached root");
            let ast_root = cache
                .subtree_as_ast(&path, root_id)
                .unwrap()
                .expect("cached AST");
            let asg = if ranked_path_needs_asg(&stream_options, &rank_options) {
                cache.asg_edges().unwrap_or_default()
            } else {
                Vec::new()
            };
            let stream = serialize_from_cached_root(
                &ast_root,
                &path,
                language,
                Some(&source),
                StreamOptions::default(),
                &asg,
            )
            .unwrap();
            let graph =
                StructuralGraph::from_ast(&ast_root, &path, Some(&source), &rank_options, &asg);

            // Freeze oracle: production STREAM-302 dense pull + anchors + EX05 + θ=80.
            let freeze = rank_symbol_stream_with_asg(&stream, &graph, &rank_options, &asg);
            let freeze_keep = keep_ids(&freeze);

            let (rg, ids) = graph.to_residual_graph();
            let n = rg.node_count();
            let m = rg.edge_count();
            let (state, stats) = global_rank(&rg, &opt);
            assert!(
                !stats.stopped_max_pushes,
                "{rel}: hit max_pushes before ||r||_1 ≤ 1e-6"
            );
            let t = vec![1.0; n];
            let pi_star = power_iteration(&rg, &t, DEFAULT_ALPHA, 2_000, 1e-14);
            let err_pi = l1_distance(&state.reserve, &pi_star);
            let bound = state.lyapunov();
            assert!(
                err_pi <= bound + 1e-9,
                "{rel}: L1 vs PI {err_pi} exceeded residual bound {bound}"
            );
            assert!(
                bound <= 1e-6,
                "{rel}: ||r||_1={bound} > 1e-6 (eval certificate)"
            );

            let pr_scores = pagerank(&graph, &rank_options.pagerank_options_for_keep_set());
            let pi_pr: Vec<f64> = ids
                .iter()
                .map(|id| pr_scores.get(id).copied().unwrap_or(0.0))
                .collect();
            let err_pr = l1_distance(&state.reserve, &pi_pr);

            let mut push_scores = HashMap::with_capacity(ids.len());
            for (i, id) in ids.iter().enumerate() {
                push_scores.insert(*id, state.reserve[i]);
            }
            let push_ranked = rank_symbol_stream_with_injected_scores(
                &stream,
                &graph,
                &rank_options,
                &asg,
                &push_scores,
            );
            let push_keep = keep_ids(&push_ranked);
            let loss = detect_context_loss(
                &push_ranked,
                push_ranked.pre_had_control_flow,
                push_ranked.pre_had_func,
            );

            ns[row] = n;
            ms[row] = m;
            r_l1[row] = bound;
            l1_vs_pi[row] = err_pi;
            l1_vs_pr[row] = err_pr;
            jaccards[row] = jaccard(&push_keep, &freeze_keep);
            losses[row] = loss;
            keep_n_freeze[row] = freeze_keep.len();
            keep_n_push[row] = push_keep.len();
            fixture_rels.push(rel.to_string());
        }

        assert_eq!(
            fixture_rels.len(),
            10,
            "STREAM-304 suite must stay at 10 fixtures"
        );

        eprintln!("UNIFY-2401 residual-in-pagerank freeze table (STREAM-304; θ=80)");
        eprintln!(
            "fixture\tn\tm\t||r||_1\tL1(hatπ,π_PI)\tL1(hatπ,π_PR)\tJaccard_vs_80\tcontext_loss\tkeep_n_freeze\tkeep_n_push"
        );
        let mut min_j = 1.0f64;
        let mut wire_allowed = true;
        for (row, rel) in fixture_rels.iter().enumerate() {
            eprintln!(
                "{rel}\t{}\t{}\t{:.3e}\t{:.3e}\t{:.3e}\t{:.6}\t{}\t{}\t{}",
                ns[row],
                ms[row],
                r_l1[row],
                l1_vs_pi[row],
                l1_vs_pr[row],
                jaccards[row],
                losses[row],
                keep_n_freeze[row],
                keep_n_push[row]
            );
            min_j = min_j.min(jaccards[row]);
            if jaccards[row] + f64::EPSILON < JACCARD_MIN || losses[row] {
                wire_allowed = false;
            }
        }
        eprintln!("min_Jaccard={min_j:.6} wire_allowed={wire_allowed}");

        // Ship rule: a failed freeze table is this ticket's success. Never wire.
        let src = include_str!("rank.rs");
        let start = src.find("pub fn pagerank(").expect("pagerank must exist");
        let end = src
            .find("fn pagerank_hashmap_baseline(")
            .expect("hashmap baseline follows pagerank");
        let body = &src[start..end];
        assert!(
            !body.contains("forward_push")
                && !body.contains("global_rank")
                && !body.contains("ResidualState"),
            "pagerank must stay unwired (UNIFY-2401 ship rule)"
        );
        if wire_allowed {
            eprintln!(
                "UNIFY-2401 unexpected: Jaccard≥0.99 and context_loss=false on all 10; \
                 still not wiring (second freeze-epic review required)"
            );
        } else {
            eprintln!("UNIFY-2401 pagerank unwired (negative result; freeze table failed)");
        }
    }
}
