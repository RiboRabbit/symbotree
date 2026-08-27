//! UNIFY-2400 Phase 1 — WORLD roam adapter onto [`symbotree_core::residual`].
//!
//! Converts a labeled hub list into a [`ResidualGraph`] whose edges stay
//! **inside** a continent (undirected clique, stored as a directed CSR). Cargo
//! / Dijkstra meta-graph edges are deliberately omitted: travel stays
//! shortest-path on \(n\le 20\) continents.
//!
//! Teleport \(t=\delta_S\) on the focus hub set. Absorb \(\alpha=0.15\)
//! matches [`crate::world::ROAM_TELEPORT_ALPHA`]. After any prefix of
//! Gauss–Southwell pushes, \(\|\pi^\star-\hat\pi\|_1\le\|r\|_1\).
//!
//! Complexity: \(O(\#\text{edges examined})\) ACL, not a second \(O(Im)\)
//! power iteration. Locality: a source in component A cannot mark B-side
//! nodes in `nodes_touched` when A and B are disconnected.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use serde_json::{json, Value};
use symbotree_core::residual::{
    ppr, PushOptions, PushStats, ResidualGraph, ResidualState, DEFAULT_ALPHA, DEFAULT_EPSILON,
};

/// Hub row the adapter understands. Paths are the stable ids; continents
/// are the disconnect cuts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LabeledHub {
    pub path: String,
    pub continent: String,
}

/// Falsifiable residual honesty stamped on roam `guidance` (not flavor).
#[derive(Clone, Debug)]
pub struct ResidualRoamHonesty {
    pub nodes_touched: usize,
    pub residual_l1: f64,
    pub source_hubs: Vec<String>,
    /// Hub count in the source continent(s) that contain at least one focus.
    pub continent_size: usize,
    pub graph_n: usize,
    pub edges_examined: usize,
    pub epsilon: f64,
    pub alpha: f64,
    pub skipped: bool,
}

impl ResidualRoamHonesty {
    fn skipped_empty() -> Self {
        Self {
            nodes_touched: 0,
            residual_l1: 0.0,
            source_hubs: Vec::new(),
            continent_size: 0,
            graph_n: 0,
            edges_examined: 0,
            epsilon: DEFAULT_EPSILON,
            alpha: DEFAULT_ALPHA,
            skipped: true,
        }
    }

    /// JSON object nested under roam `guidance.residual`.
    pub fn to_json(&self) -> Value {
        json!({
            "kernel": "forward_push",
            "nodes_touched": self.nodes_touched,
            "residual_l1": self.residual_l1,
            "source_hubs": self.source_hubs,
            "continent_size": self.continent_size,
            "graph_n": self.graph_n,
            "edges_examined": self.edges_examined,
            "epsilon": self.epsilon,
            "alpha": self.alpha,
            "skipped": self.skipped,
            "certificate": "l1_error_le_residual_l1",
        })
    }
}

/// Result of one residual push: \(\hat\pi\) keyed by hub path plus honesty.
///
/// Phase N keeps the [`ResidualState`] so roam top-\(k\) is a query against
/// the same type STREAM rank ingests into. Two graphs, one type.
#[derive(Clone, Debug)]
pub struct ResidualRoamPush {
    pub pi: HashMap<String, f64>,
    pub state: ResidualState,
    pub stats: PushStats,
    pub honesty: ResidualRoamHonesty,
}

fn skipped_push() -> ResidualRoamPush {
    ResidualRoamPush {
        pi: HashMap::new(),
        state: ResidualState::zeros(0),
        stats: PushStats::default(),
        honesty: ResidualRoamHonesty::skipped_empty(),
    }
}

/// Intra-continent undirected clique as directed CSR edges.
///
/// Isolated hubs (continent size 1) have degree 0 and are handled as
/// dangling nodes by the kernel (re-inject along \(t\)).
pub fn intra_continent_edges(hubs: &[LabeledHub]) -> (ResidualGraph, Vec<String>) {
    let n = hubs.len();
    let mut by_continent: BTreeMap<&str, Vec<u32>> = BTreeMap::new();
    for (i, h) in hubs.iter().enumerate() {
        by_continent
            .entry(h.continent.as_str())
            .or_default()
            .push(i as u32);
    }
    let mut edges: Vec<(u32, u32)> = Vec::new();
    for idxs in by_continent.values() {
        if idxs.len() < 2 {
            continue;
        }
        for (a, &u) in idxs.iter().enumerate() {
            for &v in idxs.iter().skip(a + 1) {
                edges.push((u, v));
                edges.push((v, u));
            }
        }
    }
    let paths: Vec<String> = hubs.iter().map(|h| h.path.clone()).collect();
    (ResidualGraph::from_edges(n, &edges), paths)
}

/// Union of horizon then bank, keyed by path (horizon wins). Deterministic
/// order is sorted path so CSR layout is bit-stable across HashMap iteration.
pub fn union_hubs(horizon: &[LabeledHub], bank: &[LabeledHub]) -> Vec<LabeledHub> {
    let mut by_path: BTreeMap<String, LabeledHub> = BTreeMap::new();
    for h in bank.iter().chain(horizon.iter()) {
        by_path.insert(
            h.path.clone(),
            LabeledHub {
                path: h.path.clone(),
                continent: h.continent.clone(),
            },
        );
    }
    by_path.into_values().collect()
}

/// Gauss–Southwell PPR with \(t=\delta_S\) on focus hubs present in `hubs`.
///
/// Returns `skipped=true` (and empty \(\pi\)) when the graph is empty or no
/// focus hub is in the graph — never falls through to uniform teleport, which
/// would leak mass into a disconnected continent.
pub fn roam_forward_push(
    hubs: &[LabeledHub],
    focus_paths: &[String],
    alpha: f64,
) -> ResidualRoamPush {
    if hubs.is_empty() {
        return skipped_push();
    }
    let focus_set: BTreeSet<&str> = focus_paths.iter().map(String::as_str).collect();
    let mut sources: Vec<(u32, f64)> = Vec::new();
    let mut source_hubs: Vec<String> = Vec::new();
    let mut source_continents: BTreeSet<&str> = BTreeSet::new();
    for (i, h) in hubs.iter().enumerate() {
        if focus_set.contains(h.path.as_str()) {
            sources.push((i as u32, 1.0));
            source_hubs.push(h.path.clone());
            source_continents.insert(h.continent.as_str());
        }
    }
    if sources.is_empty() {
        return skipped_push();
    }
    let continent_size = hubs
        .iter()
        .filter(|h| source_continents.contains(h.continent.as_str()))
        .count();
    let (graph, paths) = intra_continent_edges(hubs);
    let opt = PushOptions {
        alpha,
        epsilon: DEFAULT_EPSILON,
        max_pushes: 1_000_000,
    };
    let (state, stats) = ppr(&graph, &sources, &opt);
    let residual_l1 = state.lyapunov();
    let nodes_touched = stats.nodes_touched;
    let edges_examined = stats.edges_examined;
    let mut pi = HashMap::with_capacity(paths.len());
    for (i, path) in paths.iter().enumerate() {
        pi.insert(path.clone(), state.reserve[i]);
    }
    ResidualRoamPush {
        pi,
        state,
        stats,
        honesty: ResidualRoamHonesty {
            nodes_touched,
            residual_l1,
            source_hubs,
            continent_size,
            graph_n: hubs.len(),
            edges_examined,
            epsilon: DEFAULT_EPSILON,
            alpha,
            skipped: false,
        },
    }
}

/// Convenience: union horizon+bank, push, return \(\pi\) + honesty.
pub fn roam_push_union(
    horizon: &[LabeledHub],
    bank: &[LabeledHub],
    focus_paths: &[String],
    alpha: f64,
) -> ResidualRoamPush {
    let hubs = union_hubs(horizon, bank);
    roam_forward_push(&hubs, focus_paths, alpha)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hub(path: &str, continent: &str) -> LabeledHub {
        LabeledHub {
            path: path.to_string(),
            continent: continent.to_string(),
        }
    }

    /// Two 8-hub continents, no cross edges. PPR from A must not touch B.
    ///
    /// [QA Engineer]: clique-A is the worst case for `nodes_touched` inside A
    /// (every neighbor of the source is examined). The locality claim is vs
    /// the *other* component, measured as B-side \(\pi=0\) and
    /// `nodes_touched / graph_n ≤ 0.5` when \(|A|=|B|\).
    #[test]
    fn locality_two_continents_nodes_touched_half_and_b_zero() {
        let mut hubs = Vec::new();
        for i in 0..8 {
            hubs.push(hub(&format!("crates/a/h{i}.rs"), "a"));
        }
        for i in 0..8 {
            hubs.push(hub(&format!("crates/b/h{i}.rs"), "b"));
        }
        let focus = vec!["crates/a/h0.rs".to_string()];
        let out = roam_forward_push(&hubs, &focus, DEFAULT_ALPHA);
        assert!(!out.honesty.skipped);
        assert_eq!(out.honesty.graph_n, 16);
        assert_eq!(out.honesty.continent_size, 8);
        assert_eq!(out.honesty.source_hubs, vec!["crates/a/h0.rs"]);
        assert_eq!(
            out.honesty.nodes_touched, 8,
            "ACL must exhaust A and skip B; got nodes_touched={}",
            out.honesty.nodes_touched
        );
        let ratio = out.honesty.nodes_touched as f64 / out.honesty.continent_size as f64;
        // Clique-A touches every A hub; the ticket's ≤0.5 is vs the two-side
        // fixture size (graph_n). Both are asserted.
        assert!(
            (out.honesty.nodes_touched as f64) / (out.honesty.graph_n as f64) <= 0.5,
            "nodes_touched/graph_n = {}/{} > 0.5",
            out.honesty.nodes_touched,
            out.honesty.graph_n
        );
        assert!(ratio <= 1.0, "nodes_touched exceeded source continent_size");
        for i in 0..8 {
            let b = format!("crates/b/h{i}.rs");
            let pi = *out.pi.get(&b).expect("B hub in pi map");
            assert!(pi == 0.0, "B-side hub {b} leaked pi={pi} (must stay 0)");
        }
        let a0 = *out.pi.get("crates/a/h0.rs").unwrap();
        assert!(a0 > 0.0, "source hub must absorb mass, got {a0}");
        assert!(
            out.honesty.edges_examined > 0,
            "ACL must examine at least the source's out-edges"
        );
        // Clique recirculation at ε=1e-8 can examine the same A-side edges
        // many times; the locality claim is nodes_touched=|A|, not m_A.
        assert_eq!(
            out.pi
                .iter()
                .filter(|(p, v)| p.starts_with("crates/b/") && **v != 0.0)
                .count(),
            0
        );
    }

    #[test]
    fn certificate_residual_l1_reported_and_at_most_epsilon_envelope() {
        let hubs: Vec<LabeledHub> = (0..8)
            .map(|i| hub(&format!("crates/a/h{i}.rs"), "a"))
            .collect();
        let focus = vec!["crates/a/h0.rs".to_string()];
        let out = roam_forward_push(&hubs, &focus, DEFAULT_ALPHA);
        assert!(out.honesty.residual_l1.is_finite());
        assert!(out.honesty.residual_l1 >= 0.0);
        // Operative bound is ||r||_1 itself. After ε-push, leftover mass sits
        // below the per-node threshold ε·max(1,deg). Clique deg=7 ⇒ envelope
        // n·ε·7 = 5.6e-7.
        let envelope = (hubs.len() as f64) * DEFAULT_EPSILON * 7.0;
        assert!(
            out.honesty.residual_l1 <= envelope,
            "residual_l1={} > envelope {}",
            out.honesty.residual_l1,
            envelope
        );
        assert_eq!(out.honesty.epsilon, DEFAULT_EPSILON);
        assert_eq!(out.honesty.alpha, DEFAULT_ALPHA);
        let j = out.honesty.to_json();
        assert_eq!(j["kernel"], "forward_push");
        assert_eq!(j["certificate"], "l1_error_le_residual_l1");
        assert!(j["residual_l1"].as_f64().is_some());
        assert!(j["nodes_touched"].as_u64().is_some());
        assert_eq!(j["source_hubs"][0], "crates/a/h0.rs");
    }

    #[test]
    fn empty_focus_does_not_uniform_teleport_into_other_continent() {
        let hubs = vec![hub("crates/a/h0.rs", "a"), hub("crates/b/h0.rs", "b")];
        let out = roam_forward_push(&hubs, &[], DEFAULT_ALPHA);
        assert!(out.honesty.skipped);
        assert!(out.pi.is_empty());
        assert_eq!(out.honesty.nodes_touched, 0);
    }

    #[test]
    fn union_horizon_wins_over_bank_same_path() {
        let horizon = vec![hub("crates/a/lib.rs", "a")];
        let bank = vec![
            hub("crates/a/lib.rs", "stale"),
            hub("crates/a/mod.rs", "a"),
            hub("crates/b/lib.rs", "b"),
        ];
        let u = union_hubs(&horizon, &bank);
        let lib = u.iter().find(|h| h.path == "crates/a/lib.rs").unwrap();
        assert_eq!(lib.continent, "a");
        assert_eq!(u.len(), 3);
    }

    /// UNIFY-2400 Phase 4: two-continent 8+8 clique is the Phase-1 roam graph
    /// shape. \(n=16\ll 10^5\); directed \(m=112\); \(\sqrt{m}/\varepsilon\) at
    /// \(\varepsilon=10^{-6}\) dwarfs the ACL scan of continent A. Honesty still
    /// advertises `kernel=forward_push` (FORA not shipped).
    #[test]
    fn unify_2400_phase4_two_continent_clique_n_below_fora_gate() {
        const EPS: f64 = 1e-6;
        let mut hubs = Vec::new();
        for i in 0..8 {
            hubs.push(hub(&format!("crates/a/h{i}.rs"), "a"));
        }
        for i in 0..8 {
            hubs.push(hub(&format!("crates/b/h{i}.rs"), "b"));
        }
        let (graph, _) = intra_continent_edges(&hubs);
        let n = hubs.len();
        let m: u32 = (0..n).map(|u| graph.out_degree(u)).sum();
        assert_eq!(n, 16);
        assert_eq!(m, 112, "two directed 8-cliques: 8*7*2=112");
        assert!(
            n < 100_000,
            "Phase-1 fixture n={n} reached the FORA production gate"
        );
        let fora = (m as f64).sqrt() / EPS;
        let push_a = 8 * 7; // source-continent directed clique scan
        assert!(fora > 1e6);
        assert!(
            fora > (push_a as f64) * 2.0,
            "√m/ε={fora} did not exceed 2× source-clique scan {push_a}"
        );
        let focus = vec!["crates/a/h0.rs".to_string()];
        let out = roam_forward_push(&hubs, &focus, DEFAULT_ALPHA);
        assert_eq!(out.honesty.graph_n, 16);
        assert_eq!(out.honesty.nodes_touched, 8);
        let j = out.honesty.to_json();
        assert_eq!(j["kernel"], "forward_push");
        assert_eq!(j["alpha"], DEFAULT_ALPHA);
        eprintln!(
            "UNIFY-2400 Phase 4 two-continent clique: n={n} m={m} continents=2 \
             nodes_touched={} √m/ε={fora:.3e} push_A={push_a} kernel={}",
            out.honesty.nodes_touched, j["kernel"]
        );
    }
}
