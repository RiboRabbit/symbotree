//! WORLD-4012 community tint + builtin-noise-filtered god-degree.
//!
//! Leiden/graspologic is **not** vendored. Partition reuses the SYMBODOC-3807
//! Cheeger / Lanczos sweep *shape* (`O(k|E|)`, Jacobi for `n≤64`) over a
//! file-collapsed [`StructuralGraph`] of CACHE-201 nodes + WORLD-4011
//! EXTRACTED (INFERRED after land) ASG edges. Continents stay crate atlas
//! units; community is a hub-row tint / quest tie-break only.
//!
//! SYMBODOC-3807 Cheeger stays default-OFF on the docs/claim pack path.
//! UNIFY-2401 `pagerank` stays unwired (not a STREAM keep-set).

use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::cell::RefCell;
use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::thread::LocalKey;
use symbotree_cache::{AstCache, CachedAsgEdge};
use symbotree_core::EdgeConfidence;
use symbotree_stream::StructuralGraph;

/// Graphify Leiden used seed 42. In-tree Fiedler power uses this as a
/// deterministic bias — not numpy / graspologic.
const FIEDLER_SEED: u64 = 42;
const JACOBI_MAX_N: usize = 64;
const JACOBI_SWEEPS: usize = 48;
const EIGEN_EPS: f64 = 1e-12;
const POWER_ITERS: usize = 32;
/// Weak cuts (`h` above this) are reported as one community, not invented continents.
const WEAK_CUT_H: f64 = 0.5;

thread_local! {
    static CURRENT: RefCell<Option<CommunityIndex>> = const { RefCell::new(None) };
}

/// Graphify `_BUILTIN_NOISE_LABELS` idea as a small in-tree STREAM deny-list.
/// Highest-degree Mock/str/Path labels must not win god-degree.
pub const BUILTIN_NOISE_LABELS: &[&str] = &[
    "str",
    "int",
    "float",
    "bool",
    "bytes",
    "list",
    "dict",
    "tuple",
    "set",
    "None",
    "True",
    "False",
    "object",
    "type",
    "Any",
    "Optional",
    "Union",
    "List",
    "Dict",
    "Tuple",
    "Set",
    "Callable",
    "Type",
    "ClassVar",
    "Path",
    "PathLike",
    "PurePath",
    "PosixPath",
    "WindowsPath",
    "Mock",
    "MagicMock",
    "AsyncMock",
    "PropertyMock",
    "self",
    "cls",
    "args",
    "kwargs",
];

/// Guard that clears the thread-local tint index on drop.
pub struct CommunityScope {
    key: &'static LocalKey<RefCell<Option<CommunityIndex>>>,
}

impl Drop for CommunityScope {
    fn drop(&mut self) {
        self.key.with(|slot| {
            *slot.borrow_mut() = None;
        });
    }
}

/// Per-hub tint stamped on land/roam/quest locus JSON.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CommunityTint {
    pub community_id: Option<String>,
    pub cohesion: Option<f64>,
    pub god_degree: u32,
    pub god_degree_in_community: u32,
}

/// Deterministic file → community / god-degree map.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CommunityIndex {
    by_path: BTreeMap<String, CommunityTint>,
}

impl CommunityIndex {
    /// Open `cache_path`, resolve WORLD-4011 edges, partition.
    ///
    /// Fail-closed: missing cache → empty index (omit theater).
    pub fn load(
        cache_path: Option<&str>,
        include_inferred: bool,
        paths: impl IntoIterator<Item = impl AsRef<str>>,
    ) -> Self {
        let Some(cache_path) = cache_path else {
            return Self::default();
        };
        let mut cache = match crate::platform::open_cache(Some(cache_path)) {
            Ok(c) => c,
            Err(_) => return Self::default(),
        };
        let _ = cache.resolve_cross_file_edges();
        Self::from_open_cache(&cache, include_inferred, paths)
    }

    /// Partition from an already-open cache (land already upserted hubs).
    pub fn from_open_cache(
        cache: &AstCache,
        include_inferred: bool,
        paths: impl IntoIterator<Item = impl AsRef<str>>,
    ) -> Self {
        let mut files: BTreeSet<String> = BTreeSet::new();
        for p in paths {
            let s = p.as_ref();
            if !s.is_empty() {
                files.insert(s.to_string());
            }
        }
        let edges = cache.asg_edges().unwrap_or_default();
        Self::from_asg(cache, &files, &edges, include_inferred)
    }

    fn from_asg(
        cache: &AstCache,
        files: &BTreeSet<String>,
        edges: &[CachedAsgEdge],
        include_inferred: bool,
    ) -> Self {
        if files.is_empty() {
            return Self::default();
        }
        let file_index: HashMap<&str, usize> = files
            .iter()
            .enumerate()
            .map(|(i, p)| (p.as_str(), i))
            .collect();
        let n = files.len();
        // CACHE-201 nodes + EXTRACTED (INFERRED after land) as StructuralGraph.
        // pagerank is not called (UNIFY-2401 unwired).
        let mut graph = StructuralGraph::new();
        for i in 0..n {
            graph.add_node(i as u64);
        }
        let mut file_adj: Vec<Vec<usize>> = vec![Vec::new(); n];
        let mut file_undirected: Vec<(usize, usize)> = Vec::new();
        let mut symbol_degree: HashMap<(String, u64), u32> = HashMap::new();
        let mut symbol_nbr_files: HashMap<(String, u64), Vec<String>> = HashMap::new();

        for edge in edges {
            if !asg_counts_for_partition(edge, include_inferred) {
                continue;
            }
            bump_symbol_degree(
                &mut symbol_degree,
                &mut symbol_nbr_files,
                &edge.from_path,
                edge.from_node_id,
                &edge.to_path,
            );
            bump_symbol_degree(
                &mut symbol_degree,
                &mut symbol_nbr_files,
                &edge.to_path,
                edge.to_node_id,
                &edge.from_path,
            );
            let Some(&i) = file_index.get(edge.from_path.as_str()) else {
                continue;
            };
            let Some(&j) = file_index.get(edge.to_path.as_str()) else {
                continue;
            };
            if i == j {
                continue;
            }
            graph.add_edge(i as u64, j as u64);
            graph.add_edge(j as u64, i as u64);
            if !file_adj[i].contains(&j) {
                file_adj[i].push(j);
                file_adj[j].push(i);
                file_undirected.push((i, j));
            }
        }
        let _graph_edges = graph.edge_count();

        let file_vec: Vec<String> = files.iter().cloned().collect();
        let assignment = partition_file_graph(&file_vec, &file_undirected, &file_adj);

        let mut by_path = BTreeMap::new();
        for (i, path) in file_vec.iter().enumerate() {
            let community_id = assignment.ids.get(&i).cloned();
            let cohesion = community_id
                .as_ref()
                .and_then(|cid| assignment.cohesion.get(cid).copied());
            let (god_degree, god_degree_in_community) = god_degrees_for_file(
                cache,
                path,
                community_id.as_deref(),
                &assignment.ids,
                &file_index,
                &symbol_degree,
                &symbol_nbr_files,
            );
            by_path.insert(
                path.clone(),
                CommunityTint {
                    community_id,
                    cohesion,
                    god_degree,
                    god_degree_in_community,
                },
            );
        }
        Self { by_path }
    }

    /// Install this index for enrich/quest sort until the guard drops.
    pub fn enter(&self) -> CommunityScope {
        CURRENT.with(|slot| {
            *slot.borrow_mut() = Some(self.clone());
        });
        CommunityScope { key: &CURRENT }
    }

    pub fn get(&self, path: &str) -> Option<&CommunityTint> {
        self.by_path.get(path)
    }

    /// Quest hub tie-break: higher cohesion, then higher in-community god-degree.
    pub fn hub_tie_break(&self, left: &str, right: &str) -> Ordering {
        let ta = self.by_path.get(left);
        let tb = self.by_path.get(right);
        let ca = ta.and_then(|t| t.cohesion).unwrap_or(0.0);
        let cb = tb.and_then(|t| t.cohesion).unwrap_or(0.0);
        cb.partial_cmp(&ca)
            .unwrap_or(Ordering::Equal)
            .then_with(|| {
                let ga = ta.map(|t| t.god_degree_in_community).unwrap_or(0);
                let gb = tb.map(|t| t.god_degree_in_community).unwrap_or(0);
                gb.cmp(&ga)
            })
    }

    /// Mean cohesion + max in-community god-degree of hubs in a continent.
    pub fn continent_tie_break(&self, left_hubs: &[&str], right_hubs: &[&str]) -> Ordering {
        let rank = |hubs: &[&str]| -> (i64, u32) {
            if hubs.is_empty() {
                return (0, 0);
            }
            let mut sum = 0.0;
            let mut n = 0u32;
            let mut max_god = 0u32;
            for p in hubs {
                if let Some(t) = self.by_path.get(*p) {
                    if let Some(c) = t.cohesion {
                        sum += c;
                        n += 1;
                    }
                    max_god = max_god.max(t.god_degree_in_community);
                }
            }
            let mean = if n == 0 { 0.0 } else { sum / f64::from(n) };
            ((mean * 1000.0).round() as i64, max_god)
        };
        let ra = rank(left_hubs);
        let rb = rank(right_hubs);
        rb.0.cmp(&ra.0).then(rb.1.cmp(&ra.1))
    }

    fn stamp_path(&self, row: &mut Value, path: &str) {
        let Some(tint) = self.by_path.get(path) else {
            return;
        };
        let Some(obj) = row.as_object_mut() else {
            return;
        };
        if let Some(id) = tint.community_id.as_ref() {
            obj.insert("community_id".into(), json!(id));
            if let Some(c) = tint.cohesion {
                obj.insert("cohesion".into(), json!(c));
            }
        }
        // Omit zeros: empty/single-file worlds stay theater-free and Evict_B
        // does not pay for `god_degree: 0` on every hub.
        if tint.god_degree > 0 {
            obj.insert("god_degree".into(), json!(tint.god_degree));
        }
        if tint.god_degree_in_community > 0 {
            obj.insert(
                "god_degree_in_community".into(),
                json!(tint.god_degree_in_community),
            );
        }
    }
}

/// Stamp hub/locus JSON from the active land/roam/quest index.
pub fn stamp_locus_row(row: &mut Value, path: &str) {
    CURRENT.with(|slot| {
        if let Some(idx) = slot.borrow().as_ref() {
            idx.stamp_path(row, path);
        }
    });
}

/// Active index for quest ranking (None outside a [`CommunityScope`]).
pub fn current() -> Option<CommunityIndex> {
    CURRENT.with(|slot| slot.borrow().clone())
}

pub fn is_builtin_noise_label(label: &str) -> bool {
    BUILTIN_NOISE_LABELS
        .iter()
        .any(|n| label.eq_ignore_ascii_case(n))
}

fn asg_counts_for_partition(edge: &CachedAsgEdge, include_inferred: bool) -> bool {
    match edge.confidence_enum() {
        Some(EdgeConfidence::Extracted) => true,
        Some(EdgeConfidence::Inferred) => include_inferred,
        _ => false,
    }
}

fn bump_symbol_degree(
    degree: &mut HashMap<(String, u64), u32>,
    nbrs: &mut HashMap<(String, u64), Vec<String>>,
    path: &str,
    node_id: u64,
    other_path: &str,
) {
    let key = (path.to_string(), node_id);
    *degree.entry(key.clone()).or_insert(0) += 1;
    nbrs.entry(key).or_default().push(other_path.to_string());
}

struct Partition {
    ids: HashMap<usize, String>,
    cohesion: HashMap<String, f64>,
}

fn partition_file_graph(
    files: &[String],
    edges: &[(usize, usize)],
    adj: &[Vec<usize>],
) -> Partition {
    let n = files.len();
    let mut ids = HashMap::new();
    let mut cohesion = HashMap::new();
    if n == 0 {
        return Partition { ids, cohesion };
    }
    let mut seen = vec![false; n];
    for start in 0..n {
        if seen[start] {
            continue;
        }
        let mut comp = Vec::new();
        let mut stack = vec![start];
        seen[start] = true;
        while let Some(u) = stack.pop() {
            comp.push(u);
            for &v in &adj[u] {
                if !seen[v] {
                    seen[v] = true;
                    stack.push(v);
                }
            }
        }
        comp.sort_unstable();
        assign_component(&comp, files, edges, adj, &mut ids, &mut cohesion);
    }
    Partition { ids, cohesion }
}

fn assign_component(
    comp: &[usize],
    files: &[String],
    edges: &[(usize, usize)],
    adj: &[Vec<usize>],
    ids: &mut HashMap<usize, String>,
    cohesion: &mut HashMap<String, f64>,
) {
    // Too small to partition: omit community_id (no theater).
    if comp.len() < 2 {
        return;
    }
    let local_edges: Vec<(usize, usize)> = edges
        .iter()
        .copied()
        .filter(|(i, j)| {
            let a = comp.binary_search(i).is_ok();
            let b = comp.binary_search(j).is_ok();
            a && b
        })
        .collect();
    if local_edges.is_empty() {
        return;
    }
    let (h, cut) = cheeger_cut(comp, adj);
    let cohesion_v = round3((1.0 - h.min(1.0)).max(0.0));
    if cut.is_empty() || cut.len() == comp.len() || h >= WEAK_CUT_H {
        let cid = community_id_for_files(files, comp);
        cohesion.insert(cid.clone(), cohesion_v);
        for &i in comp {
            ids.insert(i, cid.clone());
        }
        return;
    }
    let cut_set: HashSet<usize> = cut.iter().copied().collect();
    let mut other: Vec<usize> = comp
        .iter()
        .copied()
        .filter(|i| !cut_set.contains(i))
        .collect();
    let mut left = cut;
    left.sort_unstable();
    other.sort_unstable();
    if left.len() < 2 || other.len() < 2 {
        let cid = community_id_for_files(files, comp);
        cohesion.insert(cid.clone(), cohesion_v);
        for &i in comp {
            ids.insert(i, cid.clone());
        }
        return;
    }
    let id_l = community_id_for_files(files, &left);
    let id_r = community_id_for_files(files, &other);
    cohesion.insert(id_l.clone(), cohesion_v);
    cohesion.insert(id_r.clone(), cohesion_v);
    for &i in &left {
        ids.insert(i, id_l.clone());
    }
    for &i in &other {
        ids.insert(i, id_r.clone());
    }
}

fn community_id_for_files(files: &[String], members: &[usize]) -> String {
    let mut paths: Vec<&str> = members
        .iter()
        .filter_map(|&i| files.get(i).map(String::as_str))
        .collect();
    paths.sort_unstable();
    let mut hasher = Sha256::new();
    hasher.update(b"world-4012\0");
    for p in paths {
        hasher.update(p.as_bytes());
        hasher.update(b"\n");
    }
    let d = hasher.finalize();
    format!("c:{}", hex::encode(&d[..6]))
}

/// Cheeger sweep on a component. Returns `(h, prefix nodes in global ids)`.
fn cheeger_cut(comp: &[usize], adj: &[Vec<usize>]) -> (f64, Vec<usize>) {
    let m = comp.len();
    if m < 2 {
        return (0.0, Vec::new());
    }
    let to_local: HashMap<usize, usize> = comp.iter().enumerate().map(|(i, g)| (*g, i)).collect();
    let mut local_adj = vec![Vec::new(); m];
    let mut deg = vec![0.0; m];
    for (li, &g) in comp.iter().enumerate() {
        for &nb in &adj[g] {
            if let Some(&lj) = to_local.get(&nb) {
                if li != lj {
                    local_adj[li].push(lj);
                    deg[li] += 1.0;
                }
            }
        }
    }
    let fiedler = if m <= JACOBI_MAX_N {
        fiedler_jacobi(m, &local_adj, &deg)
    } else {
        fiedler_power(m, &local_adj, &deg)
    };
    let mut order: Vec<usize> = (0..m).collect();
    order.sort_by(|&a, &b| {
        fiedler[a]
            .partial_cmp(&fiedler[b])
            .unwrap_or(Ordering::Equal)
            .then_with(|| a.cmp(&b))
    });
    let (h, prefix) = sweep_conductance(m, &local_adj, &deg, &order);
    let cut: Vec<usize> = order.iter().take(prefix).map(|&i| comp[i]).collect();
    (h, cut)
}

fn fiedler_jacobi(n: usize, adj: &[Vec<usize>], deg: &[f64]) -> Vec<f64> {
    let mut a = vec![vec![0.0; n]; n];
    for i in 0..n {
        a[i][i] = 1.0;
        if deg[i] <= 0.0 {
            continue;
        }
        let si = deg[i].sqrt();
        for &j in &adj[i] {
            if deg[j] <= 0.0 {
                continue;
            }
            let sj = deg[j].sqrt();
            a[i][j] -= 1.0 / (si * sj);
        }
    }
    let (evals, evecs) = jacobi_eigh(n, a);
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|&i, &j| {
        evals[i]
            .partial_cmp(&evals[j])
            .unwrap_or(Ordering::Equal)
            .then_with(|| i.cmp(&j))
    });
    let idx = order.get(1).copied().unwrap_or(0);
    evecs[idx].clone()
}

fn jacobi_eigh(n: usize, mut a: Vec<Vec<f64>>) -> (Vec<f64>, Vec<Vec<f64>>) {
    let mut v = vec![vec![0.0; n]; n];
    for (i, row) in v.iter_mut().enumerate() {
        row[i] = 1.0;
    }
    #[allow(clippy::needless_range_loop)]
    for _ in 0..JACOBI_SWEEPS {
        let mut max_off = 0.0;
        let mut p = 0usize;
        let mut q = 1usize;
        for i in 0..n {
            for j in (i + 1)..n {
                let x = a[i][j].abs();
                if x > max_off {
                    max_off = x;
                    p = i;
                    q = j;
                }
            }
        }
        if max_off < EIGEN_EPS {
            break;
        }
        let app = a[p][p];
        let aqq = a[q][q];
        let apq = a[p][q];
        let tau = (aqq - app) / (2.0 * apq);
        let t = if tau >= 0.0 {
            1.0 / (tau + (1.0 + tau * tau).sqrt())
        } else {
            -1.0 / (-tau + (1.0 + tau * tau).sqrt())
        };
        let c = 1.0 / (1.0 + t * t).sqrt();
        let s = t * c;
        a[p][p] = app - t * apq;
        a[q][q] = aqq + t * apq;
        a[p][q] = 0.0;
        a[q][p] = 0.0;
        #[allow(clippy::needless_range_loop)]
        for k in 0..n {
            if k == p || k == q {
                continue;
            }
            let aik = a[k][p];
            let aiq = a[k][q];
            let new_p = c * aik - s * aiq;
            let new_q = s * aik + c * aiq;
            a[k][p] = new_p;
            a[p][k] = new_p;
            a[k][q] = new_q;
            a[q][k] = new_q;
        }
        for row in v.iter_mut() {
            let vip = row[p];
            let viq = row[q];
            row[p] = c * vip - s * viq;
            row[q] = s * vip + c * viq;
        }
    }
    let evals: Vec<f64> = (0..n).map(|i| a[i][i]).collect();
    let mut evecs = vec![vec![0.0; n]; n];
    for (i, row) in v.iter().enumerate() {
        for (k, ev) in evecs.iter_mut().enumerate() {
            ev[i] = row[k];
        }
    }
    (evals, evecs)
}

fn fiedler_power(n: usize, adj: &[Vec<usize>], deg: &[f64]) -> Vec<f64> {
    let mut x = vec![0.0; n];
    let mut state = FIEDLER_SEED;
    for xi in x.iter_mut() {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
        *xi = ((state >> 33) as f64) / (f64::from(u32::MAX)) - 0.5;
    }
    orthogonal_ones(&mut x);
    normalize(&mut x);
    for _ in 0..POWER_ITERS {
        let mut y = vec![0.0; n];
        for i in 0..n {
            if deg[i] <= 0.0 {
                continue;
            }
            let si = deg[i].sqrt();
            for &j in &adj[i] {
                if deg[j] <= 0.0 {
                    continue;
                }
                y[i] += x[j] / (si * deg[j].sqrt());
            }
        }
        for i in 0..n {
            x[i] -= y[i];
        }
        orthogonal_ones(&mut x);
        normalize(&mut x);
    }
    x
}

fn orthogonal_ones(x: &mut [f64]) {
    let n = x.len() as f64;
    if n <= 0.0 {
        return;
    }
    let mean = x.iter().sum::<f64>() / n;
    for xi in x.iter_mut() {
        *xi -= mean;
    }
}

fn normalize(x: &mut [f64]) {
    let nrm = x.iter().map(|v| v * v).sum::<f64>().sqrt();
    if nrm <= EIGEN_EPS {
        return;
    }
    for xi in x.iter_mut() {
        *xi /= nrm;
    }
}

fn sweep_conductance(n: usize, adj: &[Vec<usize>], deg: &[f64], order: &[usize]) -> (f64, usize) {
    let vol_all: f64 = deg.iter().sum();
    let mut in_s = vec![false; n];
    let mut vol_s = 0.0;
    let mut cut = 0.0;
    let mut best_h = f64::INFINITY;
    let mut best_prefix = n / 2;
    for (t, &u) in order.iter().enumerate() {
        let prefix = t + 1;
        if prefix == n {
            break;
        }
        in_s[u] = true;
        vol_s += deg[u];
        for &v in &adj[u] {
            if in_s[v] {
                cut -= 1.0;
            } else {
                cut += 1.0;
            }
        }
        let vol_t = vol_all - vol_s;
        let denom = vol_s.min(vol_t).max(1.0);
        let h = cut / denom;
        if h < best_h || ((h - best_h).abs() < EIGEN_EPS && prefix < best_prefix) {
            best_h = h;
            best_prefix = prefix;
        }
    }
    if !best_h.is_finite() {
        best_h = 1.0;
        best_prefix = 1.min(n.saturating_sub(1));
    }
    (best_h, best_prefix.max(1).min(n.saturating_sub(1)))
}

fn god_degrees_for_file(
    cache: &AstCache,
    path: &str,
    community_id: Option<&str>,
    file_community: &HashMap<usize, String>,
    file_index: &HashMap<&str, usize>,
    symbol_degree: &HashMap<(String, u64), u32>,
    symbol_nbr_files: &HashMap<(String, u64), Vec<String>>,
) -> (u32, u32) {
    let mut god = 0u32;
    let mut god_in = 0u32;
    for ((p, node_id), deg) in symbol_degree {
        if p != path {
            continue;
        }
        let label = cache.ident_of_node(p, *node_id).ok().flatten();
        if label.as_deref().is_some_and(is_builtin_noise_label) {
            continue;
        }
        god = god.max(*deg);
        let mut in_comm = 0u32;
        if let Some(cid) = community_id {
            if let Some(nbrs) = symbol_nbr_files.get(&(p.clone(), *node_id)) {
                for other in nbrs {
                    let Some(&j) = file_index.get(other.as_str()) else {
                        continue;
                    };
                    if file_community.get(&j).map(String::as_str) == Some(cid) {
                        in_comm += 1;
                    }
                }
            }
        }
        god_in = god_in.max(in_comm);
    }
    (god, god_in)
}

fn round3(x: f64) -> f64 {
    (x * 1000.0).round() / 1000.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use symbotree_core::Language;
    use symbotree_parser::parse_source;
    use tempfile::tempdir;

    fn seed(cache: &mut AstCache, files: &[(&str, &str)]) {
        for (path, src) in files {
            let parsed = parse_source(path, src, Language::Rust).unwrap();
            cache.upsert_parse_with_ident_source(&parsed, src).unwrap();
        }
        cache.resolve_cross_file_edges().unwrap();
    }

    #[test]
    fn builtin_noise_is_small_in_tree_set() {
        assert!(is_builtin_noise_label("Mock"));
        assert!(is_builtin_noise_label("str"));
        assert!(is_builtin_noise_label("Path"));
        assert!(is_builtin_noise_label("Any"));
        assert!(!is_builtin_noise_label("foo"));
        assert!(!is_builtin_noise_label("caller"));
    }

    #[test]
    fn empty_graph_omits_community_theater() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("empty.db");
        let cache = AstCache::open(path.to_str().unwrap()).unwrap();
        let idx = CommunityIndex::from_open_cache(&cache, false, ["samples/world-4011/a.rs"]);
        let t = idx
            .get("samples/world-4011/a.rs")
            .expect("row for requested path");
        assert!(t.community_id.is_none(), "no invented community: {t:?}");
        assert_eq!(t.god_degree, 0);
        assert_eq!(t.cohesion, None);
    }

    #[test]
    fn extracted_pair_is_honest_and_deterministic() {
        let dir = tempdir().unwrap();
        let db = dir.path().join("pair.db");
        let mut cache = AstCache::open(db.to_str().unwrap()).unwrap();
        seed(
            &mut cache,
            &[
                (
                    "samples/world-4011/a.rs",
                    include_str!("../../../samples/world-4011/a.rs"),
                ),
                (
                    "samples/world-4011/b.rs",
                    include_str!("../../../samples/world-4011/b.rs"),
                ),
                (
                    "samples/world-4011/c.rs",
                    include_str!("../../../samples/world-4011/c.rs"),
                ),
            ],
        );
        let files = [
            "samples/world-4011/a.rs",
            "samples/world-4011/b.rs",
            "samples/world-4011/c.rs",
        ];
        let i1 = CommunityIndex::from_open_cache(&cache, false, files);
        let i2 = CommunityIndex::from_open_cache(&cache, false, files);
        assert_eq!(i1, i2, "two lands of the same tree must match");
        let ta = i1.get("samples/world-4011/a.rs").expect("a");
        let tb = i1.get("samples/world-4011/b.rs").expect("b");
        assert_eq!(ta.community_id.is_some(), tb.community_id.is_some());
        if let (Some(ca), Some(cb)) = (&ta.community_id, &tb.community_id) {
            assert!(ca.starts_with("c:"), "{ca}");
            assert!(cb.starts_with("c:"), "{cb}");
        }
        assert!(ta.god_degree >= 1, "A EXTRACTED degree: {ta:?}");
        assert!(tb.god_degree >= 1, "B EXTRACTED degree: {tb:?}");
        let tc = i1.get("samples/world-4011/c.rs").expect("c");
        assert!(
            tc.community_id.is_none(),
            "C collision must not invent a community: {tc:?}"
        );
        assert_eq!(tc.god_degree, 0, "AMBIGUOUS is not a god-node identity");
    }

    #[test]
    fn builtin_mock_does_not_win_god_degree() {
        let dir = tempdir().unwrap();
        let db = dir.path().join("noise.db");
        let mut cache = AstCache::open(db.to_str().unwrap()).unwrap();
        seed(
            &mut cache,
            &[
                (
                    "a.rs",
                    "use crate::b::Mock;\nuse crate::b::foo;\npub fn caller() { Mock(); Mock(); Mock(); foo(); }\n",
                ),
                ("b.rs", "pub fn Mock() {}\npub fn foo() {}\n"),
            ],
        );
        let idx = CommunityIndex::from_open_cache(&cache, false, ["a.rs", "b.rs"]);
        let tb = idx.get("b.rs").expect("b");
        assert!(
            tb.god_degree >= 1 && tb.god_degree <= 2,
            "Mock (3 calls + import) must not win god_degree after noise filter: {tb:?}"
        );
        assert!(is_builtin_noise_label("Mock"));
    }

    #[test]
    fn fiedler_seed_is_graphify_42() {
        assert_eq!(FIEDLER_SEED, 42);
    }
}
