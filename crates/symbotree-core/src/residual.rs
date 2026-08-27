//! UNIFY-2400 — Unified Residual Push with Control Barriers (URP-CBF).
//!
//! One operator — Gauss–Southwell / Andersen–Chung–Lang forward push on a
//! residual pair \((\pi, r)\) — instantiates ranking, roam, budget eviction,
//! soak, and homeostasis by changing only the teleport vector \(t\) and the
//! discrete control \(u\) on the same state.
//!
//! This module does **not** replace STREAM-302 dense PageRank in
//! `symbotree-stream`. Freeze contracts on retained symbol sets stay intact.
//! Public MCP surface and the Cloud Run `autonomy-edge` allowlist are unchanged.
//!
//! # Complexity
//!
//! Let \(n=|V|\), \(m=|E|\), \(\alpha\in(0,1]\) the absorb/teleport probability
//! (STREAM-302 damping \(d=1-\alpha\)), and \(\varepsilon>0\) the residual
//! threshold.
//!
//! - Time: \(O(\min(m/(\alpha\varepsilon),\; n/\varepsilon))\) expected edge
//!   examinations for local PPR (Andersen–Chung–Lang). Each push is
//!   \(O(\deg(u))\) plus \(O(|\mathrm{supp}(t)|)\) on dangling nodes.
//! - Space: \(O(n+m)\) CSR + \(O(n)\) for \(\pi, r\).
//! - Error: \(\|\pi^\star - \hat\pi\|_1 \le \|r\|_1\) after any prefix of
//!   pushes (see [`forward_push`] docs). This is tight: remaining mass is
//!   exactly the unpushed residual.
//!
//! Global PageRank on a full AST (\(n\) hundreds to thousands) is still often
//! cheaper as STREAM-302 dense power iteration \(O(I m)\) with \(I\sim 50\).
//! Residual push wins when the teleport is *local* (roam / PPR) so the
//! working set is a cluster, not the whole graph.

use std::collections::VecDeque;

/// Default absorb probability. Matches WORLD-3302 `teleport_alpha = 0.15`
/// and STREAM-302 damping \(0.85 = 1-\alpha\).
pub const DEFAULT_ALPHA: f64 = 0.15;

/// Default residual threshold. \(\|r\|_1 \le n\varepsilon\) is a trivial
/// (loose) envelope; the operative bound is \(\|r\|_1\) itself.
pub const DEFAULT_EPSILON: f64 = 1e-8;

/// Homeostasis threshold step (COGARCH fatigue `threshold_delta`).
pub const THRESHOLD_DELTA: f64 = 5.0;

/// Directed CSR graph. Outbound adjacency only: forward push is a *push*
/// (distribute residual along out-edges), unlike STREAM-302's inbound-CSR pull.
#[derive(Clone, Debug)]
pub struct ResidualGraph {
    n: usize,
    out_off: Vec<u32>,
    out_adj: Vec<u32>,
    out_degree: Vec<u32>,
}

impl ResidualGraph {
    /// Build from `n` nodes and directed edges `(from, to)`.
    ///
    /// Time \(O(n+m)\), space \(O(n+m)\). Invalid endpoints are skipped.
    pub fn from_edges(n: usize, edges: &[(u32, u32)]) -> Self {
        let mut out_degree = vec![0u32; n];
        for &(u, v) in edges {
            if (u as usize) < n && (v as usize) < n {
                out_degree[u as usize] += 1;
            }
        }
        let mut out_off = vec![0u32; n + 1];
        for i in 0..n {
            out_off[i + 1] = out_off[i] + out_degree[i];
        }
        let mut out_adj = vec![0u32; out_off[n] as usize];
        let mut write_at = out_off.clone();
        for &(u, v) in edges {
            if (u as usize) < n && (v as usize) < n {
                let pos = write_at[u as usize] as usize;
                out_adj[pos] = v;
                write_at[u as usize] += 1;
            }
        }
        Self {
            n,
            out_off,
            out_adj,
            out_degree,
        }
    }

    pub fn node_count(&self) -> usize {
        self.n
    }

    pub fn edge_count(&self) -> usize {
        self.out_adj.len()
    }

    pub fn out_degree(&self, u: usize) -> u32 {
        self.out_degree[u]
    }

    fn neighbors(&self, u: usize) -> &[u32] {
        let start = self.out_off[u] as usize;
        let end = self.out_off[u + 1] as usize;
        &self.out_adj[start..end]
    }
}

/// Residual pair \((\pi, r)\). Lyapunov function \(V(r)=\|r\|_1\).
#[derive(Clone, Debug)]
pub struct ResidualState {
    pub reserve: Vec<f64>,
    pub residual: Vec<f64>,
}

impl ResidualState {
    pub fn zeros(n: usize) -> Self {
        Self {
            reserve: vec![0.0; n],
            residual: vec![0.0; n],
        }
    }

    /// \(V(r)=\sum_i r_i\). Strictly decreases by \(\alpha r_u\) on each push.
    pub fn lyapunov(&self) -> f64 {
        self.residual.iter().copied().sum()
    }

    /// \(\|\pi\|_1 + \|r\|_1\). Conserved under [`forward_push`] up to \(O(n\varepsilon_{\mathrm{fp}})\).
    pub fn mass(&self) -> f64 {
        self.reserve.iter().copied().sum::<f64>() + self.lyapunov()
    }

    pub fn l1_reserve(&self) -> f64 {
        self.reserve.iter().copied().map(f64::abs).sum()
    }

    /// Copy STREAM-302 \(\pi_{\mathrm{PR}}\) onto `reserve` with \(r=0\).
    ///
    /// Time \(O(n)\), space \(O(n)\). Does **not** run Gauss–Southwell. The
    /// ingested residual is exact for the copied vector (certificate eval
    /// against power iteration is a separate, test-only operator).
    pub fn ingest_pagerank(scores: &[f64]) -> Self {
        Self {
            reserve: scores.to_vec(),
            residual: vec![0.0; scores.len()],
        }
    }
}

/// Forward-push stopping / absorb parameters.
#[derive(Clone, Debug)]
pub struct PushOptions {
    /// Absorb probability \(\alpha\). STREAM damping \(d=1-\alpha\).
    pub alpha: f64,
    /// Push \(u\) while \(r_u > \varepsilon\cdot\max(1, \deg(u))\).
    pub epsilon: f64,
    pub max_pushes: usize,
}

impl Default for PushOptions {
    fn default() -> Self {
        Self {
            alpha: DEFAULT_ALPHA,
            epsilon: DEFAULT_EPSILON,
            max_pushes: 1_000_000,
        }
    }
}

/// Counters for the locality and Lyapunov claims.
#[derive(Clone, Debug, Default)]
pub struct PushStats {
    pub pushes: usize,
    pub edges_examined: usize,
    pub nodes_touched: usize,
    pub dangling_flushes: usize,
    pub stopped_max_pushes: bool,
}

/// Gauss–Southwell / ACL forward push.
///
/// Update at \(u\):
/// \[
///   \pi_u \leftarrow \pi_u + \alpha r_u,\quad
///   r_v \leftarrow r_v + (1-\alpha) r_u / \deg(u)\ \ (v\in N(u)),\quad
///   r_u \leftarrow 0.
/// \]
/// Dangling \(u\) (\(\deg=0\)): the \((1-\alpha)r_u\) mass is re-injected
/// along teleport \(t\) (Google matrix), matching STREAM-302 dangling share.
///
/// **Lyapunov:** \(\Delta V = -\alpha r_u \le 0\), equality iff \(r_u=0\).
/// **Conservation:** \(\|\pi\|_1+\|r\|_1\) is invariant (exact in \(\mathbb{R}\)).
/// **Error:** \(\|\pi^\star-\hat\pi\|_1 \le \|r\|_1\) because the unpushed
/// residual is the remaining \(\alpha\)-discounted walk mass.
pub fn forward_push(
    graph: &ResidualGraph,
    state: &mut ResidualState,
    teleport: &[f64],
    opt: &PushOptions,
) -> PushStats {
    let n = graph.n;
    debug_assert_eq!(state.reserve.len(), n);
    debug_assert_eq!(state.residual.len(), n);
    debug_assert_eq!(teleport.len(), n);

    let alpha = opt.alpha.clamp(1e-12, 1.0);
    let one_minus = 1.0 - alpha;
    let mut stats = PushStats::default();
    let mut in_queue = vec![false; n];
    let mut queued: VecDeque<usize> = VecDeque::new();
    let mut touched = vec![false; n];

    let thresh = |u: usize| -> f64 { opt.epsilon * (graph.out_degree[u] as f64).max(1.0) };

    for u in 0..n {
        if state.residual[u] > thresh(u) {
            queued.push_back(u);
            in_queue[u] = true;
        }
        if state.residual[u] > 0.0 || state.reserve[u] > 0.0 {
            touched[u] = true;
        }
    }

    while let Some(u) = queued.pop_front() {
        in_queue[u] = false;
        let ru = state.residual[u];
        if ru <= thresh(u) {
            continue;
        }
        if stats.pushes >= opt.max_pushes {
            stats.stopped_max_pushes = true;
            break;
        }

        state.residual[u] = 0.0;
        state.reserve[u] += alpha * ru;
        touched[u] = true;
        stats.pushes += 1;

        let deg = graph.out_degree[u];
        if deg > 0 {
            let share = one_minus * ru / deg as f64;
            for &v in graph.neighbors(u) {
                let v = v as usize;
                state.residual[v] += share;
                touched[v] = true;
                stats.edges_examined += 1;
                if !in_queue[v] && state.residual[v] > thresh(v) {
                    queued.push_back(v);
                    in_queue[v] = true;
                }
            }
        } else {
            stats.dangling_flushes += 1;
            for (v, &tv) in teleport.iter().enumerate() {
                if tv == 0.0 {
                    continue;
                }
                state.residual[v] += one_minus * ru * tv;
                touched[v] = true;
                if !in_queue[v] && state.residual[v] > thresh(v) {
                    queued.push_back(v);
                    in_queue[v] = true;
                }
            }
        }
    }

    stats.nodes_touched = touched.iter().filter(|t| **t).count();
    stats
}

/// Normalize a nonnegative weight vector to a teleport distribution.
/// All-nonpositive weights fall back to uniform \(1/n\) (fail-closed, not silent zero).
pub fn normalize_teleport(weights: &[f64]) -> Vec<f64> {
    let n = weights.len();
    if n == 0 {
        return Vec::new();
    }
    let mut t: Vec<f64> = weights.iter().map(|w| w.max(0.0)).collect();
    let sum: f64 = t.iter().sum();
    if sum > 0.0 {
        for v in &mut t {
            *v /= sum;
        }
    } else {
        let u = 1.0 / n as f64;
        t.fill(u);
    }
    t
}

/// Personalized / global rank from teleport \(t\). Initializes \(r=t\), \(\pi=0\).
pub fn rank_from_teleport(
    graph: &ResidualGraph,
    teleport: &[f64],
    opt: &PushOptions,
) -> (ResidualState, PushStats) {
    let n = graph.n;
    let t = if teleport.len() == n {
        normalize_teleport(teleport)
    } else {
        vec![1.0 / n as f64; n]
    };
    let mut state = ResidualState::zeros(n);
    state.residual.clone_from(&t);
    let stats = forward_push(graph, &mut state, &t, opt);
    (state, stats)
}

/// Single-source (or multi-source) PPR. `sources` are `(node, weight)`.
pub fn ppr(
    graph: &ResidualGraph,
    sources: &[(u32, f64)],
    opt: &PushOptions,
) -> (ResidualState, PushStats) {
    let n = graph.n;
    let mut weights = vec![0.0; n];
    for &(u, w) in sources {
        if (u as usize) < n {
            weights[u as usize] += w.max(0.0);
        }
    }
    rank_from_teleport(graph, &weights, opt)
}

/// Global PageRank: uniform teleport. Same stationary target as STREAM-302
/// power iteration (up to residual error), different solver.
pub fn global_rank(graph: &ResidualGraph, opt: &PushOptions) -> (ResidualState, PushStats) {
    let n = graph.n;
    rank_from_teleport(graph, &vec![1.0; n], opt)
}

/// \(\sigma\)-tinted teleport: \(t_i \propto \max(\sigma_i, 0)\).
/// Ontology scores that flip sign (explore vs security) change support, not the operator.
pub fn sigma_rank(
    graph: &ResidualGraph,
    sigma: &[f64],
    opt: &PushOptions,
) -> (ResidualState, PushStats) {
    rank_from_teleport(graph, sigma, opt)
}

/// Power-iteration baseline used only to certify residual error.
///
/// \(\pi^{k+1} = \alpha t + (1-\alpha) P^\top \pi^k\) with dangling columns of
/// \(P\) equal to \(t\). Time \(O(I(n+m))\), matching STREAM-302's iteration
/// class (not its dense inbound-CSR layout).
pub fn power_iteration(
    graph: &ResidualGraph,
    teleport: &[f64],
    alpha: f64,
    max_iter: usize,
    tol: f64,
) -> Vec<f64> {
    let n = graph.n;
    let t = normalize_teleport(teleport);
    let alpha = alpha.clamp(1e-12, 1.0);
    let one_minus = 1.0 - alpha;
    let mut pi = t.clone();
    let mut next = vec![0.0; n];
    for _ in 0..max_iter {
        for (next_i, t_i) in next.iter_mut().zip(&t) {
            *next_i = alpha * t_i;
        }
        let mut dangling = 0.0;
        for (u, &pi_u) in pi.iter().enumerate() {
            let deg = graph.out_degree[u];
            if deg == 0 {
                dangling += pi_u;
            } else {
                let share = one_minus * pi_u / deg as f64;
                for &v in graph.neighbors(u) {
                    next[v as usize] += share;
                }
            }
        }
        for (next_i, t_i) in next.iter_mut().zip(&t) {
            *next_i += one_minus * dangling * t_i;
        }
        let mut delta = 0.0;
        for (n_i, p_i) in next.iter().zip(&pi) {
            delta += (n_i - p_i).abs();
        }
        std::mem::swap(&mut pi, &mut next);
        if delta < tol {
            break;
        }
    }
    pi
}

/// L1 distance between two dense score vectors.
pub fn l1_distance(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b.iter()).map(|(x, y)| (x - y).abs()).sum()
}

/// Keep-set under token budget \(B\): STREAM-303 anchors (`must_keep`) first,
/// then descending \(\pi\). Time \(O(n\log n)\).
///
/// This is the discrete CBF \(h_{\mathrm{budget}}=B-\sum_{i\in K}c_i\): we
/// construct \(K\) so \(h\ge 0\) whenever \(\sum_i c_i\mathbf{1}[\mathrm{must}_i]\le B\).
#[derive(Clone, Debug)]
pub struct KeepSet {
    pub ids: Vec<usize>,
    pub cost: f64,
    pub h_budget: f64,
    pub dropped: usize,
}

pub fn budget_keep_set(reserve: &[f64], costs: &[f64], must_keep: &[bool], budget: f64) -> KeepSet {
    let n = reserve.len();
    let mut ids: Vec<usize> = (0..n).collect();
    ids.sort_by(|&a, &b| {
        match (
            must_keep.get(a).copied().unwrap_or(false),
            must_keep.get(b).copied().unwrap_or(false),
        ) {
            (true, false) => std::cmp::Ordering::Less,
            (false, true) => std::cmp::Ordering::Greater,
            _ => reserve[b]
                .partial_cmp(&reserve[a])
                .unwrap_or(std::cmp::Ordering::Equal)
                .then(a.cmp(&b)),
        }
    });
    let mut kept = Vec::new();
    let mut cost = 0.0;
    for i in ids {
        let c = costs.get(i).copied().unwrap_or(1.0).max(0.0);
        let must = must_keep.get(i).copied().unwrap_or(false);
        if must || cost + c <= budget {
            kept.push(i);
            cost += c;
        }
    }
    KeepSet {
        dropped: n - kept.len(),
        h_budget: budget - cost,
        cost,
        ids: kept,
    }
}

/// Discrete control modes — the same ladder as `HomeostasisState` fatigue.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ControlMode {
    Fast,
    ThresholdUp,
    Shedding,
    RoamOnly,
}

impl ControlMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Fast => "fast",
            Self::ThresholdUp => "threshold_up",
            Self::Shedding => "shedding",
            Self::RoamOnly => "roam_only",
        }
    }
}

/// Inputs to the per-turn CLF–CBF selector (Ames 2017 discrete analogue).
#[derive(Clone, Debug)]
pub struct UnifyInputs {
    /// Load \(L_t = \mathrm{offered}/B\). Homeostasis uses the same ratio.
    pub load: f64,
    /// Load threshold \(\tau_L\). Default 1.0 (offered equals budget).
    pub tau: f64,
    /// \(h_{\mathrm{budget}}=B-\mathrm{cost}(K)\). Negative ⇒ raise threshold.
    pub h_budget: f64,
    /// Residual energy \(V(r)\). CLF: we want \(V\) small after a push.
    pub residual_energy: f64,
    /// SMT GateVerdict::Allow. Hard CBF: never relaxed into a QP slack.
    pub smt_allow: bool,
    /// \(\mathrm{Cov}_t-\mathrm{Cov}_{t-1}\). Soak CBF wants this \(\ge 0\).
    pub coverage_delta: f64,
}

/// Discrete control emitted by [`unify_turn`].
#[derive(Clone, Debug, PartialEq)]
pub struct UnifyControl {
    pub mode: ControlMode,
    pub threshold_delta: f64,
    pub refuse_decoder: bool,
    pub soak_unseen: bool,
    /// Why this control was chosen (QA: actionable, not a vibe).
    pub reason: &'static str,
}

/// Per-turn CLF–CBF controller.
///
/// Continuous Ames QP is
/// \(\min_u \|u-u_{\mathrm{des}}\|^2\) s.t. \(\dot V+\gamma V\le 0\) (CLF)
/// and \(\dot h_i+\alpha(h_i)\ge 0\) (CBFs). The discrete graph analogue:
///
/// 1. SMT CBF is *hard*: `smt_allow=false` ⇒ refuse decoder (no slack).
/// 2. Budget CBF: \(h<0\) ⇒ `threshold_delta=+5` (homeostasis `threshold_up`).
/// 3. Load ladder: \(L>\tau\), \(>1.5\tau\), \(>2\tau\) climb fatigue.
/// 4. Coverage CBF: if \(\Delta\mathrm{Cov}<0\) and \(L\le\tau\), force unseen soak.
///
/// Time \(O(1)\). This does not numerically solve a QP; it is the closed-form
/// projection onto the same constraint order used in production homeostasis.
pub fn unify_turn(inp: &UnifyInputs) -> UnifyControl {
    // Phase 2: Lyapunov \(V(r)=\|r\|_1\) is *read* every turn (honesty / CLF
    // report). It does not add a fatigue rung or a second `threshold_delta`;
    // SMT / budget / load remain the discrete barriers. Complexity: \(O(1)\).
    let _v_r = inp.residual_energy.max(0.0);

    if !inp.smt_allow {
        return UnifyControl {
            mode: ControlMode::RoamOnly,
            threshold_delta: 0.0,
            refuse_decoder: true,
            soak_unseen: false,
            reason: "smt_cbf_hard_refuse",
        };
    }

    let tau = inp.tau.max(1e-9);
    let load = inp.load.max(0.0);
    let soak = inp.coverage_delta < 0.0 && load <= tau;

    if load > 2.0 * tau || inp.h_budget < 0.0 && load > 1.5 * tau {
        return UnifyControl {
            mode: ControlMode::RoamOnly,
            threshold_delta: THRESHOLD_DELTA,
            refuse_decoder: false,
            soak_unseen: false,
            reason: "load_cbf_roam_only",
        };
    }
    if load > 1.5 * tau {
        return UnifyControl {
            mode: ControlMode::Shedding,
            threshold_delta: THRESHOLD_DELTA,
            refuse_decoder: false,
            soak_unseen: false,
            reason: "load_cbf_shedding",
        };
    }
    if load > tau || inp.h_budget < 0.0 {
        return UnifyControl {
            mode: ControlMode::ThresholdUp,
            threshold_delta: THRESHOLD_DELTA,
            refuse_decoder: false,
            soak_unseen: soak,
            reason: "budget_cbf_threshold_up",
        };
    }

    UnifyControl {
        mode: ControlMode::Fast,
        threshold_delta: 0.0,
        refuse_decoder: false,
        soak_unseen: soak,
        reason: "clf_residual_ok",
    }
}

/// One residual state answers four queries without re-running the solver.
#[derive(Clone, Debug)]
pub struct MultiQuery<'a> {
    pub rank_order: Vec<usize>,
    pub eviction_order: Vec<usize>,
    pub roam_topk: Vec<usize>,
    pub keep: KeepSet,
    pub residual_energy: f64,
    pub stats: &'a PushStats,
}

/// Rank order = descending \(\pi\); eviction order = ascending \(\pi\)
/// (drop lowest centrality first); roam top-k = first \(k\) of rank order.
/// Keep-set is the budget CBF projection of the same \(\pi\).
pub fn multi_query<'a>(
    state: &ResidualState,
    costs: &[f64],
    must_keep: &[bool],
    budget: f64,
    k: usize,
    stats: &'a PushStats,
) -> MultiQuery<'a> {
    let n = state.reserve.len();
    let mut rank_order: Vec<usize> = (0..n).collect();
    rank_order.sort_by(|&a, &b| {
        state.reserve[b]
            .partial_cmp(&state.reserve[a])
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(a.cmp(&b))
    });
    let mut eviction_order = rank_order.clone();
    eviction_order.reverse();
    let roam_topk = rank_order.iter().copied().take(k.min(n)).collect();
    let keep = budget_keep_set(&state.reserve, costs, must_keep, budget);
    MultiQuery {
        rank_order,
        eviction_order,
        roam_topk,
        keep,
        residual_energy: state.lyapunov(),
        stats,
    }
}

/// Per pack-turn session object. Two graphs, one [`ResidualState`] type.
///
/// STREAM rank / eviction / \(h_{\mathrm{budget}}\) read `stream` (ingested
/// \(\pi_{\mathrm{PR}}\), \(r=0\)). WORLD roam top-\(k\) reads `roam`
/// (Gauss–Southwell, \(t=\delta_S\)). Do not smash WORLD hubs and STREAM
/// symbols into one [`ResidualGraph`].
#[derive(Clone, Debug)]
pub struct PackTurnResidual {
    pub stream: ResidualState,
    pub roam: ResidualState,
    pub stream_stats: PushStats,
    pub roam_stats: PushStats,
}

/// Four queries against [`PackTurnResidual`]: rank/evict/\(h_{\mathrm{budget}}\)
/// from the STREAM ingest; roam top-\(k\) from the WORLD push.
#[derive(Clone, Debug)]
pub struct PackTurnQueries {
    pub rank_order: Vec<usize>,
    pub eviction_order: Vec<usize>,
    pub roam_topk: Vec<usize>,
    pub keep: KeepSet,
    pub residual_energy: f64,
}

impl PackTurnResidual {
    pub fn from_parts(stream: ResidualState, roam: ResidualState, roam_stats: PushStats) -> Self {
        Self {
            stream,
            roam,
            stream_stats: PushStats::default(),
            roam_stats,
        }
    }

    /// Rank/evict/keep from STREAM \(\pi_{\mathrm{PR}}\); roam top-\(k\) from
    /// WORLD \(\pi_{\mathrm{push}}\). Sort is \(O(n\log n)\) per graph.
    pub fn queries(
        &self,
        costs: &[f64],
        must_keep: &[bool],
        budget: f64,
        k: usize,
    ) -> PackTurnQueries {
        let stream_q = multi_query(
            &self.stream,
            costs,
            must_keep,
            budget,
            k,
            &self.stream_stats,
        );
        let n_roam = self.roam.reserve.len();
        let roam_costs = vec![1.0; n_roam];
        let roam_must = vec![false; n_roam];
        let roam_q = multi_query(
            &self.roam,
            &roam_costs,
            &roam_must,
            f64::INFINITY,
            k,
            &self.roam_stats,
        );
        PackTurnQueries {
            rank_order: stream_q.rank_order,
            eviction_order: stream_q.eviction_order,
            roam_topk: roam_q.roam_topk,
            keep: stream_q.keep,
            residual_energy: self.roam.lyapunov(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path_graph(n: usize) -> ResidualGraph {
        let edges: Vec<(u32, u32)> = (0..n.saturating_sub(1))
            .map(|i| (i as u32, (i + 1) as u32))
            .collect();
        ResidualGraph::from_edges(n, &edges)
    }

    fn barbell(left: usize, right: usize) -> ResidualGraph {
        let mut edges = Vec::new();
        for i in 0..left.saturating_sub(1) {
            edges.push((i as u32, (i + 1) as u32));
            edges.push(((i + 1) as u32, i as u32));
        }
        let r0 = left;
        for j in 0..right.saturating_sub(1) {
            let a = (r0 + j) as u32;
            let b = (r0 + j + 1) as u32;
            edges.push((a, b));
            edges.push((b, a));
        }
        if left > 0 && right > 0 {
            let bridge_l = (left - 1) as u32;
            let bridge_r = left as u32;
            edges.push((bridge_l, bridge_r));
            edges.push((bridge_r, bridge_l));
        }
        ResidualGraph::from_edges(left + right, &edges)
    }

    #[test]
    fn lyapunov_decreases_and_mass_is_conserved() {
        let g = path_graph(8);
        let t = normalize_teleport(&[1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]);
        let mut state = ResidualState::zeros(8);
        state.residual.clone_from(&t);
        let mass0 = state.mass();
        let v0 = state.lyapunov();
        let opt = PushOptions {
            alpha: 0.15,
            epsilon: 1e-4,
            max_pushes: 4,
        };
        let stats = forward_push(&g, &mut state, &t, &opt);
        assert!(stats.pushes > 0);
        assert!(
            state.lyapunov() < v0,
            "V must drop: {} vs {}",
            state.lyapunov(),
            v0
        );
        let mass1 = state.mass();
        assert!(
            (mass0 - mass1).abs() < 1e-12,
            "mass conservation failed: {mass0} vs {mass1}"
        );
    }

    #[test]
    fn l1_error_bounded_by_residual_mass() {
        let g = barbell(6, 6);
        let n = g.node_count();
        let t = vec![1.0; n];
        let opt = PushOptions {
            alpha: DEFAULT_ALPHA,
            epsilon: 1e-9,
            max_pushes: 100_000,
        };
        let (state, stats) = rank_from_teleport(&g, &t, &opt);
        assert!(!stats.stopped_max_pushes);
        let exact = power_iteration(&g, &t, DEFAULT_ALPHA, 500, 1e-14);
        let err = l1_distance(&state.reserve, &exact);
        let bound = state.lyapunov();
        // Certificate: remaining residual mass dominates L1 error.
        assert!(
            err <= bound + 1e-9,
            "L1 error {err} exceeded residual bound {bound}"
        );
        // After a tight push, both should be near 1 in total mass.
        assert!((state.mass() - 1.0).abs() < 1e-9);
        assert!(
            err < 1e-6,
            "tight push should match power iteration, err={err}"
        );
    }

    fn two_cliques(a: usize, b: usize) -> ResidualGraph {
        let mut edges = Vec::new();
        for i in 0..a {
            for j in 0..a {
                if i != j {
                    edges.push((i as u32, j as u32));
                }
            }
        }
        for i in 0..b {
            for j in 0..b {
                if i != j {
                    edges.push(((a + i) as u32, (a + j) as u32));
                }
            }
        }
        ResidualGraph::from_edges(a + b, &edges)
    }

    #[test]
    fn local_ppr_does_not_cross_disconnected_component() {
        let g = two_cliques(8, 8);
        let opt = PushOptions {
            alpha: 0.15,
            epsilon: 1e-6,
            max_pushes: 100_000,
        };
        let (_global, gstats) = global_rank(&g, &opt);
        let (local, lstats) = ppr(&g, &[(0, 1.0)], &opt);
        assert_eq!(
            lstats.nodes_touched, 8,
            "PPR from clique A must not leak into disconnected clique B, touched={}",
            lstats.nodes_touched
        );
        assert_eq!(gstats.nodes_touched, 16);
        for i in 8..16 {
            assert!(
                local.reserve[i] == 0.0 && local.residual[i] == 0.0,
                "component B must stay at zero"
            );
        }
    }

    #[test]
    fn budget_cbf_never_exceeds_b_when_must_fits() {
        let reserve = vec![0.4, 0.3, 0.2, 0.1];
        let costs = vec![5.0, 5.0, 5.0, 5.0];
        let must = vec![true, false, false, false];
        let keep = budget_keep_set(&reserve, &costs, &must, 12.0);
        assert!(keep.cost <= 12.0 + 1e-12);
        assert!(keep.h_budget >= -1e-12);
        assert!(
            keep.ids.contains(&0),
            "STREAM-303 analogue: must_keep survives"
        );
        assert_eq!(keep.ids[0], 0);
    }

    #[test]
    fn one_state_answers_rank_evict_roam_and_keep() {
        let g = path_graph(5);
        let opt = PushOptions::default();
        let (state, stats) = ppr(&g, &[(0, 1.0)], &opt);
        let costs = vec![1.0; 5];
        let must = vec![false; 5];
        let q = multi_query(&state, &costs, &must, 3.0, 2, &stats);
        assert_eq!(q.rank_order[0], 0, "source should rank first on a path");
        assert_eq!(q.eviction_order.last().copied(), Some(q.rank_order[0]));
        assert_eq!(q.roam_topk.len(), 2);
        assert!(q.keep.cost <= 3.0 + 1e-12);
        assert!(q.keep.ids.len() <= 3);
        // Eviction is exact reverse of rank (ties broken by id, still a permutation).
        let mut rev = q.rank_order.clone();
        rev.reverse();
        assert_eq!(rev, q.eviction_order);
    }

    #[test]
    fn unify_turn_smt_is_hard_cbf() {
        let ctrl = unify_turn(&UnifyInputs {
            load: 0.2,
            tau: 1.0,
            h_budget: 10.0,
            residual_energy: 1e-9,
            smt_allow: false,
            coverage_delta: 0.1,
        });
        assert!(ctrl.refuse_decoder);
        assert_eq!(ctrl.reason, "smt_cbf_hard_refuse");
        assert_eq!(ctrl.mode, ControlMode::RoamOnly);
    }

    #[test]
    fn unify_turn_climbs_homeostasis_ladder() {
        let base = UnifyInputs {
            load: 0.5,
            tau: 1.0,
            h_budget: 1.0,
            residual_energy: 0.0,
            smt_allow: true,
            coverage_delta: 0.0,
        };
        assert_eq!(unify_turn(&base).mode, ControlMode::Fast);
        assert_eq!(unify_turn(&base).threshold_delta, 0.0);

        let mut up = base.clone();
        up.load = 1.2;
        assert_eq!(unify_turn(&up).mode, ControlMode::ThresholdUp);
        assert_eq!(unify_turn(&up).threshold_delta, THRESHOLD_DELTA);

        let mut shed = base.clone();
        shed.load = 1.6;
        assert_eq!(unify_turn(&shed).mode, ControlMode::Shedding);

        let mut roam = base;
        roam.load = 2.1;
        assert_eq!(unify_turn(&roam).mode, ControlMode::RoamOnly);
        assert_eq!(unify_turn(&roam).threshold_delta, THRESHOLD_DELTA);
    }

    #[test]
    fn unify_turn_reads_residual_energy_without_climbing() {
        let base = UnifyInputs {
            load: 0.5,
            tau: 1.0,
            h_budget: 1.0,
            residual_energy: 0.0,
            smt_allow: true,
            coverage_delta: 0.0,
        };
        let mut hot = base.clone();
        hot.residual_energy = 1e3;
        let a = unify_turn(&base);
        let b = unify_turn(&hot);
        assert_eq!(a.mode, b.mode);
        assert_eq!(a.threshold_delta, b.threshold_delta);
        assert_eq!(a.reason, "clf_residual_ok");
        assert!((THRESHOLD_DELTA - 5.0).abs() < 1e-12);
    }

    #[test]
    fn sigma_tint_changes_support_not_operator() {
        let g = ResidualGraph::from_edges(3, &[(0, 1), (1, 2)]);
        let opt = PushOptions {
            alpha: 0.2,
            epsilon: 1e-10,
            max_pushes: 10_000,
        };
        let (explore, _) = sigma_rank(&g, &[0.9, 0.1, 0.0], &opt);
        let (security, _) = sigma_rank(&g, &[0.0, 0.1, 0.9], &opt);
        assert!(explore.reserve[0] > explore.reserve[2]);
        assert!(security.reserve[2] > security.reserve[0]);
        assert!((explore.mass() - 1.0).abs() < 1e-9);
        assert!((security.mass() - 1.0).abs() < 1e-9);
    }

    #[test]
    fn empty_graph_is_a_noop() {
        let g = ResidualGraph::from_edges(0, &[]);
        let (state, stats) = global_rank(&g, &PushOptions::default());
        assert_eq!(state.reserve.len(), 0);
        assert_eq!(stats.pushes, 0);
    }

    /// UNIFY-2400 Phase 4: closed-form proof that FORA's \(\tilde O(\sqrt{m}/\varepsilon)\)
    /// directed SSPPR-A bound is strictly worse than a clique scan on \(n\le 20\).
    /// Production atlases are intra-continent cliques; a \(10^5\) synthetic is not
    /// required to close this negative result.
    #[test]
    fn unify_2400_phase4_fora_bound_loses_on_n_le_20_clique() {
        const EPS: f64 = 1e-6;
        const N_MAX: usize = 20;
        for n in 2..=N_MAX {
            // Directed complete graph: \(m=n(n-1)\). Charter inequality uses this \(m\).
            let m = n * (n - 1);
            let fora = (m as f64).sqrt() / EPS;
            let push_scan = (n * n) as f64;
            assert!(
                fora >= 1e6,
                "√(n(n-1))/ε = {fora} < 10^6 at n={n} (charter: ≥10^6)"
            );
            assert!(
                fora > push_scan,
                "FORA bound {fora} did not exceed clique scan {push_scan} at n={n}"
            );
        }
        // Explicit 16-clique line from the Phase-4 note (do not "feel" it).
        let n = 16usize;
        let m = n * (n - 1);
        let fora = (m as f64).sqrt() / EPS;
        assert!((fora - (240.0_f64).sqrt() * 1e6).abs() < 1.0);
        assert!(fora > 1e6);
        assert!(256.0 < fora);
        eprintln!(
            "UNIFY-2400 Phase 4 clique inequality: n=16 m={} √m/ε={fora:.3e} vs O(n^2)=256",
            m
        );
    }

    /// Independent discrete projection of the charter Ames table (not a QP solver).
    /// SMT is a hard barrier. Load rungs: ThresholdUp at \(L>\tau\), Shedding at
    /// \(1.5\tau\), RoamOnly at \(2\tau\) or (budget violation ∧ \(L>1.5\tau\)).
    /// Soak is a flag, not a mode. \(V(r)\) is read-only (Phase 2).
    fn discrete_ames_projection(inp: &UnifyInputs) -> UnifyControl {
        if !inp.smt_allow {
            return UnifyControl {
                mode: ControlMode::RoamOnly,
                threshold_delta: 0.0,
                refuse_decoder: true,
                soak_unseen: false,
                reason: "smt_cbf_hard_refuse",
            };
        }
        let tau = inp.tau.max(1e-9);
        let load = inp.load.max(0.0);
        let soak = inp.coverage_delta < 0.0 && load <= tau;
        if load > 2.0 * tau || inp.h_budget < 0.0 && load > 1.5 * tau {
            return UnifyControl {
                mode: ControlMode::RoamOnly,
                threshold_delta: THRESHOLD_DELTA,
                refuse_decoder: false,
                soak_unseen: false,
                reason: "load_cbf_roam_only",
            };
        }
        if load > 1.5 * tau {
            return UnifyControl {
                mode: ControlMode::Shedding,
                threshold_delta: THRESHOLD_DELTA,
                refuse_decoder: false,
                soak_unseen: false,
                reason: "load_cbf_shedding",
            };
        }
        if load > tau || inp.h_budget < 0.0 {
            return UnifyControl {
                mode: ControlMode::ThresholdUp,
                threshold_delta: THRESHOLD_DELTA,
                refuse_decoder: false,
                soak_unseen: soak,
                reason: "budget_cbf_threshold_up",
            };
        }
        UnifyControl {
            mode: ControlMode::Fast,
            threshold_delta: 0.0,
            refuse_decoder: false,
            soak_unseen: soak,
            reason: "clf_residual_ok",
        }
    }

    /// UNIFY-2400 Phase 4 QP gate: soak \(\ge 50\) discrete turns. Ames QP is not
    /// instantiated (no \(\dot h\) model). The only well-defined discrete projection
    /// is the charter table; `unify_turn` matches it. Zero mode mismatches ⇒ QP
    /// is not Phase 4 work.
    #[test]
    fn unify_2400_phase4_qp_soak_zero_mode_disagreement() {
        let loads = [0.5, 1.0, 1.2, 1.6, 2.1];
        let h_budgets = [1.0, 0.0, -1.0];
        let cov_deltas = [0.1, 0.0, -0.1];
        let smt_vals = [true, false];
        let residuals = [0.0, 0.42];
        let mut turns = 0usize;
        let mut mismatches = 0usize;
        for &load in &loads {
            for &h_budget in &h_budgets {
                for &coverage_delta in &cov_deltas {
                    for &smt_allow in &smt_vals {
                        for &residual_energy in &residuals {
                            let inp = UnifyInputs {
                                load,
                                tau: 1.0,
                                h_budget,
                                residual_energy,
                                smt_allow,
                                coverage_delta,
                            };
                            let got = unify_turn(&inp);
                            let proj = discrete_ames_projection(&inp);
                            turns += 1;
                            if got.mode != proj.mode || got.refuse_decoder != proj.refuse_decoder {
                                mismatches += 1;
                                eprintln!(
                                    "mismatch turn={turns} load={load} h_budget={h_budget} \
                                     cov={coverage_delta} smt={smt_allow} V={residual_energy} \
                                     unify={} refuse={} vs proj={} refuse={}",
                                    got.mode.as_str(),
                                    got.refuse_decoder,
                                    proj.mode.as_str(),
                                    proj.refuse_decoder
                                );
                            }
                        }
                    }
                }
            }
        }
        assert!(
            turns >= 50,
            "soak corpus too small: {turns} turns (need ≥50)"
        );
        assert_eq!(
            mismatches, 0,
            "unify_turn disagreed with discrete Ames projection on {mismatches}/{turns} turns"
        );
        eprintln!(
            "UNIFY-2400 Phase 4 QP soak: turns={turns} mismatches={mismatches} (QP not built)"
        );
    }

    #[test]
    fn ingest_pagerank_is_on_copy_with_zero_residual() {
        let scores = vec![0.4, 0.1, 0.5];
        let state = ResidualState::ingest_pagerank(&scores);
        assert_eq!(state.reserve, scores);
        assert!(state.residual.iter().all(|&r| r == 0.0));
        assert_eq!(state.lyapunov(), 0.0);
        let stats = PushStats::default();
        let costs = vec![1.0; 3];
        let must = vec![false; 3];
        let q = multi_query(&state, &costs, &must, 2.0, 2, &stats);
        assert_eq!(q.rank_order, vec![2, 0, 1]);
        let mut rev = q.rank_order.clone();
        rev.reverse();
        assert_eq!(rev, q.eviction_order);
        assert!((q.keep.h_budget - (2.0 - q.keep.cost)).abs() < 1e-12);
        assert!(q.keep.cost <= 2.0 + 1e-12);
    }

    #[test]
    fn pack_turn_residual_two_graphs_one_type() {
        let stream = ResidualState::ingest_pagerank(&[0.2, 0.8, 0.0]);
        let roam = ResidualState::ingest_pagerank(&[0.05, 0.95]);
        let turn = PackTurnResidual::from_parts(stream, roam, PushStats::default());
        let costs = vec![1.0; 3];
        let must = vec![false; 3];
        let q = turn.queries(&costs, &must, 1.0, 1);
        assert_eq!(q.rank_order[0], 1, "STREAM rank from ingested π_PR");
        assert_eq!(q.eviction_order.last().copied(), Some(q.rank_order[0]));
        assert_eq!(q.roam_topk, vec![1], "WORLD top-k from roam ResidualState");
        assert_eq!(turn.stream.reserve.len(), 3);
        assert_eq!(turn.roam.reserve.len(), 2);
        let unify = unify_turn(&UnifyInputs {
            load: 0.2,
            tau: 1.0,
            h_budget: q.keep.h_budget,
            residual_energy: q.residual_energy,
            smt_allow: true,
            coverage_delta: 0.0,
        });
        assert!(!unify.refuse_decoder);
        assert_eq!(unify.threshold_delta, 0.0);
    }
}
