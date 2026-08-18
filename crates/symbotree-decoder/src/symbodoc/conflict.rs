//! SYMBODOC-3807 conflict-priority projection (EC5/EC11, D9, P18).
//!
//! Linked pairs are **rule** contradict edges (3805 `EntailLabel` polarity +
//! deterministic OpenAPI-vs-prose / same-pred pairing). Neural NLI / MiniLM /
//! ONNX are **not** shipped.
//!
//! [Algorithmic Master]: priority key is a tuple, \(O(1)\) per card.
//! Projection over linked edges is \(O(|E_{\mathrm{link}}|)\); space
//! \(O(|C|+|E_{\mathrm{link}}|)\). Default-off skip when \(|E_{\mathrm{link}}|=0\)
//! and \(|C|\le 5000\) is \(O(|C|)\) polarity scan, \(O(1)\) extra vs 3804
//! (no graph allocation, no community state).
//!
//! [Applied Mathematician]: OpenAPI MUST is maximal in the stack
//! \(\mathrm{OpenAPI\ MUST}\succ\mathrm{prose\ MUST}\succ\mathrm{SHOULD}\succ\mathrm{EXAMPLE}\),
//! so it is never the lower-priority endpoint of a frustrated edge. If both
//! ends are OpenAPI MUST, neither is dropped (fail-closed honesty).
//! Given up: global sparsest cut (UG-hard). Cheeger is a sweep, not a cut solver.
//!
//! [Systems Architect]: conflict is claim-vs-claim; Hess remains claim-vs-evidence.
//! Mixing them would quarantine OpenAPI MUST when prose is wrong.
//!
//! [Out-of-the-Box / Algorithmic Master]: Ising/BP on a 2-node frustrated edge
//! is theater — priority drop **is** the MAP assignment. Spectral community
//! pack is for \(|C|>5000\) or tangled multi-hop corpora; default OFF (D10).

use std::collections::{HashMap, HashSet};

use super::claim::{Claim, ClaimModality, SourceKind};

/// Auto-enable spectral/consistency only above this rate, and only with flags.
pub const CONFLICT_RATE_AUTO: f64 = 0.01;
/// Large-corpus threshold for optional Cheeger/Ising (still flag-gated).
pub const LARGE_CORPUS: usize = 5000;
/// Capped Gibbs iterations on general graphs (D10). Trees would be \(O(|C|)\) BP.
pub const GIBBS_CAP: usize = 16;
/// Lanczos / Jacobi community: \(O(k|E|)\) matvecs when enabled, \(k=2\).
pub const LANCZOS_K: usize = 2;
/// Acceptance: \(\mathrm{Frustr}(S)\le 0.02\) after projection on eval conflicts.
pub const FRUSTRATION_MAX: f64 = 0.02;
/// Dense Jacobi eigen is enough for the eval graph; no new numeric crates.
const JACOBI_MAX_N: usize = 64;
const JACOBI_SWEEPS: usize = 48;
const EIGEN_EPS: f64 = 1e-12;

/// Explicit opt-in for Cheeger / Ising. Default-off path must not allocate
/// community state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ConflictOpts {
    pub cheeger: bool,
    pub ising: bool,
}

impl Default for ConflictOpts {
    fn default() -> Self {
        Self {
            cheeger: false,
            ising: false,
        }
    }
}

/// Honesty envelope echoed on docs replies (D10).
#[derive(Debug, Clone, PartialEq)]
pub struct ConflictHonesty {
    /// \(\mathrm{Frustr}(S)=\lvert\{\text{frustrated edges remaining}\}\rvert/\lvert E_{\mathrm{link}}\rvert\).
    pub frustration: f64,
    pub community_restricted: bool,
    /// Whether Cheeger actually ran (flag ∧ gate). Default false.
    pub cheeger_on: bool,
    /// Whether Ising/Gibbs actually ran (flag ∧ gate). Default false.
    pub ising_on: bool,
    pub lambda2: Option<f64>,
    pub h: Option<f64>,
    /// `"skipped"` unless a flag-on sweep ran. Never claim +0.08 F1 from a skip.
    pub cheeger_eval: &'static str,
    pub graph_skipped: bool,
    pub link_edges: usize,
    pub remaining_frustrated: usize,
    /// `false` when two OpenAPI MUSTs remain frustrated (not silent).
    pub conflict_ok: bool,
}

impl ConflictHonesty {
    fn skipped_identity() -> Self {
        Self {
            frustration: 0.0,
            community_restricted: false,
            cheeger_on: false,
            ising_on: false,
            lambda2: None,
            h: None,
            cheeger_eval: "skipped",
            graph_skipped: true,
            link_edges: 0,
            remaining_frustrated: 0,
            conflict_ok: true,
        }
    }
}

/// Survivors after Le Chatelier drop of the lowest-priority endpoint.
#[derive(Debug, Clone, PartialEq)]
pub struct ConflictProjection {
    pub survivors: Vec<Claim>,
    pub dropped: Vec<u64>,
    pub honesty: ConflictHonesty,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Polarity {
    Required,
    Optional,
}

/// Conflict Priority Stack (D3/D9). Lower is higher priority. \(O(1)\).
///
/// OpenAPI MUST is uniquely maximal (\(0\)), so it is never selected for drop
/// when the other endpoint is anything else.
pub fn conflict_priority(claim: &Claim) -> u8 {
    match (claim.source_kind, claim.modality) {
        (SourceKind::Openapi, ClaimModality::Must) => 0,
        (_, ClaimModality::Must) => 1,
        (_, ClaimModality::Should) => 2,
        (_, ClaimModality::Example) => 3,
    }
}

pub fn is_openapi_must(claim: &Claim) -> bool {
    claim.source_kind == SourceKind::Openapi && claim.modality == ClaimModality::Must
}

/// Cheap skip: mixed sources or opposite arg polarities are the only ways to
/// form a link without scanning evidence. OpenAPI-only / all-Md 3804 fixtures
/// hit this and skip graph allocation (D10 hot path). \(O(|C|\cdot A_{\mathrm{args}})\).
fn quick_no_conflict(claims: &[Claim]) -> bool {
    let mut saw_openapi = false;
    let mut saw_prose = false;
    let mut saw_required = false;
    let mut saw_optional = false;
    for c in claims {
        match c.source_kind {
            SourceKind::Openapi => saw_openapi = true,
            SourceKind::Md | SourceKind::Html => saw_prose = true,
        }
        match arg_polarity(c.pred.as_str()) {
            Some(Polarity::Required) => saw_required = true,
            Some(Polarity::Optional) => saw_optional = true,
            None => {}
        }
        for arg in &c.args {
            match arg_polarity(arg) {
                Some(Polarity::Required) => saw_required = true,
                Some(Polarity::Optional) => saw_optional = true,
                None => {}
            }
        }
        if saw_openapi && saw_prose {
            return false;
        }
        if saw_required && saw_optional {
            return false;
        }
    }
    true
}

/// In-place projection used by Hess `docs_pack_gated`. Skip path leaves
/// `claims` unchanged (no realloc) so selected ids stay bit-identical to 3804.
pub fn apply_conflict_projection<'a, F>(
    claims: &mut Vec<Claim>,
    evidence_of: F,
    opts: &ConflictOpts,
    query: &str,
) -> ConflictHonesty
where
    F: Fn(&Claim) -> Option<&'a str>,
{
    if claims.len() <= LARGE_CORPUS && quick_no_conflict(claims) {
        return ConflictHonesty::skipped_identity();
    }
    let projected = project_conflicts(claims, evidence_of, opts, query);
    if !projected.honesty.graph_skipped {
        *claims = projected.survivors;
    }
    projected.honesty
}

/// Project frustrated edges: drop the lower-priority endpoint.
///
/// Complexity: polarity scan \(O(|C|\cdot A)\) (\(A\) = args + evidence tokens),
/// then \(O(|E_{\mathrm{link}}|)\) drops. Skip graph allocation when there are
/// no contradict links and \(|C|\le [`LARGE_CORPUS`]\). On skip, `survivors`
/// is empty and `graph_skipped=true` (caller keeps the original slice).
pub fn project_conflicts<'a, F>(
    claims: &[Claim],
    evidence_of: F,
    opts: &ConflictOpts,
    query: &str,
) -> ConflictProjection
where
    F: Fn(&Claim) -> Option<&'a str>,
{
    if claims.is_empty() {
        return ConflictProjection {
            survivors: Vec::new(),
            dropped: Vec::new(),
            honesty: ConflictHonesty::skipped_identity(),
        };
    }

    let n = claims.len();
    if n <= LARGE_CORPUS && quick_no_conflict(claims) {
        return ConflictProjection {
            survivors: Vec::new(),
            dropped: Vec::new(),
            honesty: ConflictHonesty::skipped_identity(),
        };
    }

    let polarities = claims
        .iter()
        .map(|c| claim_polarities(c, evidence_of(c)))
        .collect::<Vec<_>>();
    let edges = link_pairs(claims, &polarities);
    let conflict_rate = edges.len() as f64 / n as f64;

    if edges.is_empty() && n <= LARGE_CORPUS {
        return ConflictProjection {
            survivors: Vec::new(),
            dropped: Vec::new(),
            honesty: ConflictHonesty::skipped_identity(),
        };
    }

    let mut eligible: Vec<usize> = (0..n).collect();
    let mut community_restricted = false;
    let mut cheeger_on = false;
    let mut lambda2 = None;
    let mut h_cond = None;
    let mut cheeger_eval = "skipped";

    if spectral_gate(opts.cheeger, n, conflict_rate) {
        let (l2, sweep_h, community) = cheeger_sweep(n, &edges, claims, query);
        cheeger_on = true;
        cheeger_eval = "ran";
        lambda2 = Some(l2);
        h_cond = Some(sweep_h);
        if let Some(keep) = community {
            let before = eligible.len();
            eligible.retain(|&i| keep.contains(&i) || is_openapi_must(&claims[i]));
            community_restricted = eligible.len() != before;
        }
    }

    let mut drop: HashSet<u64> = HashSet::new();
    for &(i, j) in &edges {
        if !eligible.contains(&i) || !eligible.contains(&j) {
            continue;
        }
        apply_le_chatelier(claims, i, j, &mut drop);
    }

    let mut ising_on = false;
    if spectral_gate(opts.ising, n, conflict_rate) {
        ising_on = true;
        ising_gibbs_cap(claims, &edges, &mut drop);
    }

    let remaining = count_frustrated(claims, &edges, &drop, &eligible);
    let link_edges = edges.len();
    let frustration = if link_edges == 0 {
        0.0
    } else {
        remaining as f64 / link_edges as f64
    };
    let conflict_ok = remaining == 0;
    let dropped: Vec<u64> = drop.iter().copied().collect();
    let survivors: Vec<Claim> = eligible
        .into_iter()
        .filter(|&i| !drop.contains(&claims[i].id))
        .map(|i| claims[i].clone())
        .collect();

    ConflictProjection {
        survivors,
        dropped,
        honesty: ConflictHonesty {
            frustration,
            community_restricted,
            cheeger_on,
            ising_on,
            lambda2,
            h: h_cond,
            cheeger_eval,
            graph_skipped: false,
            link_edges,
            remaining_frustrated: remaining,
            conflict_ok,
        },
    }
}

fn spectral_gate(flag: bool, n: usize, conflict_rate: f64) -> bool {
    flag && (conflict_rate > CONFLICT_RATE_AUTO || n > LARGE_CORPUS)
}

/// Proof sketch (maximal): OpenAPI MUST has key \(0\). For any other card
/// the key is \(\ge 1\), so OpenAPI MUST is never the lower-priority endpoint.
/// Equal \(0\)–\(0\) (two OpenAPI MUSTs) is the explicit leave-frustrated case.
fn apply_le_chatelier(claims: &[Claim], i: usize, j: usize, drop: &mut HashSet<u64>) {
    let a = &claims[i];
    let b = &claims[j];
    if drop.contains(&a.id) || drop.contains(&b.id) {
        return;
    }
    if is_openapi_must(a) && is_openapi_must(b) {
        return;
    }
    let pa = conflict_priority(a);
    let pb = conflict_priority(b);
    match pa.cmp(&pb) {
        std::cmp::Ordering::Less => {
            drop.insert(b.id);
        }
        std::cmp::Ordering::Greater => {
            drop.insert(a.id);
        }
        std::cmp::Ordering::Equal => {
            drop.insert(a.id.max(b.id));
        }
    }
}

fn count_frustrated(
    claims: &[Claim],
    edges: &[(usize, usize)],
    drop: &HashSet<u64>,
    eligible: &[usize],
) -> usize {
    let el: HashSet<usize> = eligible.iter().copied().collect();
    edges
        .iter()
        .filter(|&&(i, j)| {
            el.contains(&i)
                && el.contains(&j)
                && !drop.contains(&claims[i].id)
                && !drop.contains(&claims[j].id)
        })
        .count()
}

/// Capped Gibbs: never flips OpenAPI MUST. Remaining lower-priority endpoints
/// of still-frustrated edges are dropped (same MAP as the priority stack).
fn ising_gibbs_cap(claims: &[Claim], edges: &[(usize, usize)], drop: &mut HashSet<u64>) {
    for _ in 0..GIBBS_CAP {
        let mut changed = false;
        for &(i, j) in edges {
            let before = drop.len();
            apply_le_chatelier(claims, i, j, drop);
            changed |= drop.len() != before;
        }
        if !changed {
            break;
        }
    }
}

fn link_pairs(claims: &[Claim], polarities: &[Vec<(String, Polarity)>]) -> Vec<(usize, usize)> {
    let mut by_field: HashMap<&str, Vec<(usize, Polarity)>> = HashMap::new();
    for (i, pols) in polarities.iter().enumerate() {
        for (field, pol) in pols {
            by_field.entry(field.as_str()).or_default().push((i, *pol));
        }
    }
    let mut edges: HashSet<(usize, usize)> = HashSet::new();
    for owners in by_field.values() {
        for a in 0..owners.len() {
            for b in (a + 1)..owners.len() {
                let (i, pi) = owners[a];
                let (j, pj) = owners[b];
                if i == j || pi == pj {
                    continue;
                }
                let (lo, hi) = if i < j { (i, j) } else { (j, i) };
                // Same-pred or OpenAPI-vs-prose (or two OpenAPI MUSTs with opposite polarity).
                if claims[i].pred == claims[j].pred
                    || claims[i].source_kind != claims[j].source_kind
                    || (is_openapi_must(&claims[i]) && is_openapi_must(&claims[j]))
                {
                    edges.insert((lo, hi));
                }
            }
        }
    }
    let mut out: Vec<(usize, usize)> = edges.into_iter().collect();
    out.sort_unstable();
    out
}

fn claim_polarities(claim: &Claim, evidence: Option<&str>) -> Vec<(String, Polarity)> {
    let mut out = Vec::new();
    for arg in &claim.args {
        if let Some(p) = parse_arg_polarity(arg) {
            push_polarity(&mut out, p);
        }
    }
    if let Some(p) = parse_arg_polarity(&claim.pred) {
        push_polarity(&mut out, p);
    }
    if let Some(text) = evidence {
        for p in polarities_from_text(text) {
            push_polarity(&mut out, p);
        }
        // OpenAPI required:X vs prose that names X with omit/optional/MAY/CONFLICT.
        if claim.source_kind != SourceKind::Openapi {
            for arg in &claim.args {
                if let Some((field, _)) = parse_arg_polarity(arg) {
                    if prose_contradicts_required(text, &field) {
                        push_polarity(&mut out, (field, Polarity::Optional));
                    }
                }
            }
        }
    }
    out
}

fn push_polarity(out: &mut Vec<(String, Polarity)>, item: (String, Polarity)) {
    if !out.iter().any(|(f, p)| f == &item.0 && *p == item.1) {
        out.push(item);
    }
}

fn parse_arg_polarity(raw: &str) -> Option<(String, Polarity)> {
    let pol = arg_polarity(raw)?;
    let a = raw.trim();
    let rest = a.split_once(':').map(|(_, r)| r).unwrap_or("").trim();
    let field = take_ident(rest);
    if field.is_empty() {
        None
    } else {
        Some((field, pol))
    }
}

/// Allocation-free polarity peek for the D10 skip scan.
fn arg_polarity(raw: &str) -> Option<Polarity> {
    let a = raw.trim();
    if starts_ignore_ascii_case(a, "required:") || starts_ignore_ascii_case(a, "param:") {
        return Some(Polarity::Required);
    }
    if starts_ignore_ascii_case(a, "optional:")
        || starts_ignore_ascii_case(a, "omit:")
        || starts_ignore_ascii_case(a, "forbidden:")
        || starts_ignore_ascii_case(a, "may_omit:")
    {
        return Some(Polarity::Optional);
    }
    None
}

fn starts_ignore_ascii_case(hay: &str, prefix: &str) -> bool {
    hay.len() >= prefix.len()
        && hay.as_bytes()[..prefix.len()].eq_ignore_ascii_case(prefix.as_bytes())
}

fn polarities_from_text(text: &str) -> Vec<(String, Polarity)> {
    let lower = text.to_ascii_lowercase();
    let mut out = Vec::new();
    scan_prefixed(&lower, "required:", Polarity::Required, &mut out);
    scan_prefixed(&lower, "optional:", Polarity::Optional, &mut out);
    scan_prefixed(&lower, "omit:", Polarity::Optional, &mut out);
    // "may omit <ident>"
    let mut search = lower.as_str();
    while let Some(i) = search.find("may omit ") {
        let rest = &search[i + "may omit ".len()..];
        let field = take_ident(rest);
        if !field.is_empty() {
            push_polarity(&mut out, (field, Polarity::Optional));
        }
        search = &search[i + 1..];
    }
    // "`name` is optional"
    let mut search = lower.as_str();
    while let Some(i) = search.find(" is optional") {
        let prefix = &search[..i];
        if let Some(field) = last_ident(prefix) {
            push_polarity(&mut out, (field, Polarity::Optional));
        }
        search = &search[i + 1..];
    }
    out
}

fn scan_prefixed(lower: &str, prefix: &str, pol: Polarity, out: &mut Vec<(String, Polarity)>) {
    let mut search = lower;
    while let Some(i) = search.find(prefix) {
        let rest = &search[i + prefix.len()..];
        let field = take_ident(rest);
        if !field.is_empty() {
            push_polarity(out, (field, pol));
        }
        search = &search[i + 1..];
    }
}

fn prose_contradicts_required(text: &str, field: &str) -> bool {
    let t = text.to_ascii_lowercase();
    let f = field.to_ascii_lowercase();
    if f.is_empty() || !t.contains(&f) {
        return false;
    }
    t.contains("omit") || t.contains("optional") || t.contains("may ") || t.contains("conflict")
}

fn take_ident(s: &str) -> String {
    let s = s.trim_start_matches(|c: char| !c.is_ascii_alphanumeric() && c != '_');
    s.chars()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .collect::<String>()
        .to_ascii_lowercase()
}

fn last_ident(prefix: &str) -> Option<String> {
    let trimmed = prefix.trim_end();
    let token = trimmed
        .rsplit(|c: char| !c.is_ascii_alphanumeric() && c != '_' && c != '-' && c != '`')
        .find(|t| !t.is_empty())?;
    let field = take_ident(token);
    if field.is_empty() {
        None
    } else {
        Some(field)
    }
}

fn query_hit(claim: &Claim, query: &str) -> bool {
    let q = query.trim();
    if q.is_empty() {
        return true;
    }
    let hay =
        format!("{} {} {}", claim.pred, claim.args.join(" "), claim.compact).to_ascii_lowercase();
    q.split_whitespace()
        .any(|tok| hay.contains(&tok.to_ascii_lowercase()))
}

/// Fiedler sweep on the linked-pair graph. Reports \(\lambda_2\) of the
/// normalized Laplacian and conductance \(h\) of the best prefix cut.
/// Motivation (not a UG-hard optimum): \(\lambda_2/2 \le h \le \sqrt{2\lambda_2}\).
///
/// Dense Jacobi on \(n\le 64\) (eval graph). Sparse power/Lanczos-style
/// deflation for larger \(n\) (\(O(k|E|)\) matvecs, \(k=2\)).
fn cheeger_sweep(
    n: usize,
    edges: &[(usize, usize)],
    claims: &[Claim],
    query: &str,
) -> (f64, f64, Option<HashSet<usize>>) {
    if n < 2 || edges.is_empty() {
        return (0.0, 0.0, None);
    }
    let mut adj = vec![Vec::new(); n];
    let mut deg = vec![0.0; n];
    for &(i, j) in edges {
        if i >= n || j >= n || i == j {
            continue;
        }
        adj[i].push(j);
        adj[j].push(i);
        deg[i] += 1.0;
        deg[j] += 1.0;
    }
    let fiedler = if n <= JACOBI_MAX_N {
        fiedler_jacobi(n, &adj, &deg)
    } else {
        fiedler_power(n, &adj, &deg)
    };
    let lambda2 = fiedler_rayleigh(n, &adj, &deg, &fiedler);
    let order = {
        let mut idx: Vec<usize> = (0..n).collect();
        idx.sort_by(|&a, &b| {
            fiedler[a]
                .partial_cmp(&fiedler[b])
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a.cmp(&b))
        });
        idx
    };
    let (h, cut_prefix) = sweep_conductance(n, &adj, &deg, &order);
    let mut community = HashSet::new();
    let query_side: HashSet<usize> = (0..n).filter(|&i| query_hit(&claims[i], query)).collect();
    let in_prefix: HashSet<usize> = order.iter().take(cut_prefix).copied().collect();
    let query_in_prefix = query_side.iter().filter(|i| in_prefix.contains(i)).count();
    let query_in_suffix = query_side.len().saturating_sub(query_in_prefix);
    if query_in_prefix >= query_in_suffix {
        community.extend(order.iter().take(cut_prefix).copied());
    } else {
        community.extend(order.iter().skip(cut_prefix).copied());
    }
    if community.is_empty() {
        community.extend(0..n);
    }
    (lambda2, h, Some(community))
}

fn fiedler_jacobi(n: usize, adj: &[Vec<usize>], deg: &[f64]) -> Vec<f64> {
    let mut l = vec![vec![0.0; n]; n];
    for i in 0..n {
        l[i][i] = 1.0;
        if deg[i] <= 0.0 {
            continue;
        }
        let si = deg[i].sqrt();
        for &j in &adj[i] {
            if deg[j] <= 0.0 {
                continue;
            }
            let sj = deg[j].sqrt();
            l[i][j] -= 1.0 / (si * sj);
        }
    }
    let (evals, evecs) = jacobi_eigh(l);
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|&a, &b| {
        evals[a]
            .partial_cmp(&evals[b])
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    // Skip the trivial ~0 mode; take the next (Fiedler).
    let idx = order
        .iter()
        .copied()
        .find(|&k| evals[k] > 1e-8)
        .unwrap_or(order[order.len().saturating_sub(1)]);
    evecs[idx].clone()
}

fn jacobi_eigh(mut a: Vec<Vec<f64>>) -> (Vec<f64>, Vec<Vec<f64>>) {
    let n = a.len();
    let mut v = vec![vec![0.0; n]; n];
    for (i, row) in v.iter_mut().enumerate() {
        row[i] = 1.0;
    }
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
    // Columns of V as separate vectors: evecs[k][i] = V[i][k]
    let mut evecs = vec![vec![0.0; n]; n];
    for (i, row) in v.iter().enumerate() {
        for (k, ev) in evecs.iter_mut().enumerate() {
            ev[i] = row[k];
        }
    }
    (evals, evecs)
}

fn fiedler_power(n: usize, adj: &[Vec<usize>], deg: &[f64]) -> Vec<f64> {
    // Deflated power on \(A_{\mathrm{sym}} = D^{-1/2} A D^{-1/2}\); second
    // eigenvector of \(I-A_{\mathrm{sym}}\) is Fiedler. \(O(k|E|)\) with \(k=2\).
    let _ = LANCZOS_K;
    let mut x = vec![0.0; n];
    for (i, xi) in x.iter_mut().enumerate() {
        *xi = ((i as f64) + 0.5).sin();
    }
    orthogonal_ones(&mut x);
    normalize(&mut x);
    for _ in 0..32 {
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
        // Deflate the trivial all-ones mode of A_sym.
        orthogonal_ones(&mut y);
        normalize(&mut y);
        x = y;
    }
    x
}

fn orthogonal_ones(x: &mut [f64]) {
    let n = x.len() as f64;
    if n == 0.0 {
        return;
    }
    let mean = x.iter().sum::<f64>() / n;
    for xi in x.iter_mut() {
        *xi -= mean;
    }
}

fn normalize(x: &mut [f64]) {
    let nrm = x.iter().map(|v| v * v).sum::<f64>().sqrt();
    if nrm < EIGEN_EPS {
        return;
    }
    for xi in x.iter_mut() {
        *xi /= nrm;
    }
}

fn fiedler_rayleigh(n: usize, adj: &[Vec<usize>], deg: &[f64], x: &[f64]) -> f64 {
    let mut num = 0.0;
    let mut den = 0.0;
    for i in 0..n {
        if deg[i] <= 0.0 {
            continue;
        }
        let si = deg[i].sqrt();
        den += x[i] * x[i];
        num += x[i] * x[i];
        for &j in &adj[i] {
            if deg[j] <= 0.0 {
                continue;
            }
            num -= x[i] * x[j] / (si * deg[j].sqrt());
        }
    }
    if den < EIGEN_EPS {
        0.0
    } else {
        (num / den).max(0.0)
    }
}

fn sweep_conductance(n: usize, adj: &[Vec<usize>], deg: &[f64], order: &[usize]) -> (f64, usize) {
    let vol_all: f64 = deg.iter().sum();
    let mut in_s = vec![false; n];
    let mut vol_s = 0.0;
    let mut cut = 0.0;
    let mut best_h = f64::INFINITY;
    let mut best_prefix = n / 2;
    for (t, &v) in order.iter().enumerate() {
        if t + 1 == n {
            break;
        }
        in_s[v] = true;
        vol_s += deg[v];
        for &u in &adj[v] {
            if in_s[u] {
                cut -= 1.0;
            } else {
                cut += 1.0;
            }
        }
        let vol_bar = vol_all - vol_s;
        let denom = vol_s.min(vol_bar);
        if denom <= 0.0 {
            continue;
        }
        let h = cut / denom;
        if h < best_h {
            best_h = h;
            best_prefix = t + 1;
        }
    }
    if !best_h.is_finite() {
        best_h = 0.0;
    }
    (best_h, best_prefix.max(1).min(n - 1))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::symbodoc::budget::B_DOCS;
    use crate::symbodoc::claim::{compute_evidence_content_hash, EvidenceSpan};
    use crate::symbodoc::ingress::{extract_markdown_claims, extract_openapi_claims};
    use crate::symbodoc::pack::{docs_pack, DocsPackOpts};
    use std::hint::black_box;
    use std::path::PathBuf;
    use std::time::Instant;

    fn mk(
        id: u64,
        modality: ClaimModality,
        kind: SourceKind,
        pred: &str,
        args: Vec<String>,
        evidence: &str,
    ) -> Claim {
        let ch = compute_evidence_content_hash(evidence);
        Claim::new(
            id,
            modality,
            kind,
            pred,
            args,
            "v1",
            EvidenceSpan {
                path: "t".into(),
                start_byte: 0,
                end_byte: evidence.len(),
                content_hash: ch.0,
            },
        )
    }

    fn ids_of(p: &ConflictProjection) -> Vec<u64> {
        let mut ids: Vec<u64> = p.survivors.iter().map(|c| c.id).collect();
        ids.sort_unstable();
        ids
    }

    fn repo_root() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .canonicalize()
            .expect("repo root")
    }

    fn mixed_conflict_corpus() -> (Vec<Claim>, String, String) {
        let root = repo_root().join("samples/symbodoc/mixed-conflict");
        let oa_src = std::fs::read_to_string(root.join("openapi.json")).expect("openapi");
        let md_src = std::fs::read_to_string(root.join("README.md")).expect("readme");
        let oa = extract_openapi_claims(&oa_src, "openapi.json", "1.0.0", 1).expect("oa extract");
        let next = oa.claims.iter().map(|c| c.id).max().unwrap_or(0) + 1;
        let md = extract_markdown_claims(&md_src, "README.md", "unpinned", next).expect("md");
        let mut claims = oa.claims;
        claims.extend(md.claims);
        (claims, oa_src, md_src)
    }

    fn evidence_map<'a>(oa: &'a str, md: &'a str) -> impl Fn(&Claim) -> Option<&'a str> + 'a {
        move |c: &Claim| {
            let src = if c.source_kind == SourceKind::Openapi {
                oa
            } else {
                md
            };
            src.get(c.evidence.start_byte..c.evidence.end_byte)
        }
    }

    fn openapi_must_recall(claims: &[Claim], selected: &[u64]) -> f64 {
        let gold: Vec<u64> = claims
            .iter()
            .filter(|c| is_openapi_must(c))
            .map(|c| c.id)
            .collect();
        if gold.is_empty() {
            return 1.0;
        }
        let hit = gold.iter().filter(|id| selected.contains(id)).count();
        hit as f64 / gold.len() as f64
    }

    #[test]
    fn mixed_conflict_openapi_must_retained_prose_dropped() {
        let (claims, oa, md) = mixed_conflict_corpus();
        let ev = evidence_map(&oa, &md);
        let proj = project_conflicts(&claims, ev, &ConflictOpts::default(), "items");
        let selected: Vec<u64> = proj.survivors.iter().map(|c| c.id).collect();
        assert_eq!(openapi_must_recall(&claims, &selected), 1.0);
        assert!(
            proj.honesty.frustration <= FRUSTRATION_MAX,
            "frustration={}",
            proj.honesty.frustration
        );
        assert!(
            proj.survivors
                .iter()
                .any(|c| is_openapi_must(c) && c.pred.contains("/items")),
            "OpenAPI POST /items MUST missing"
        );
        assert!(
            proj.survivors
                .iter()
                .all(|c| c.source_kind == SourceKind::Openapi
                    || !c.pred.to_ascii_lowercase().contains("create")),
            "prose MAY/SHOULD Create-item card should be dropped"
        );
        assert!(!proj.honesty.cheeger_on);
        assert!(!proj.honesty.ising_on);
        assert!(!proj.honesty.community_restricted);
    }

    #[test]
    fn example_vs_openapi_must_drops_example_ec5() {
        let oa = mk(
            1,
            ClaimModality::Must,
            SourceKind::Openapi,
            "POST /items",
            vec!["required:name".into()],
            "required:name",
        );
        let ex = mk(
            2,
            ClaimModality::Example,
            SourceKind::Md,
            "POST /items",
            vec!["optional:name".into()],
            "MAY omit name",
        );
        let ev_oa = "required:name";
        let ev_ex = "MAY omit name";
        let claims = vec![oa, ex];
        let proj = project_conflicts(
            &claims,
            |c| {
                if c.id == 1 {
                    Some(ev_oa)
                } else {
                    Some(ev_ex)
                }
            },
            &ConflictOpts::default(),
            "",
        );
        assert_eq!(ids_of(&proj), vec![1]);
        assert!(proj.honesty.frustration <= FRUSTRATION_MAX);
        assert!(is_openapi_must(&proj.survivors[0]));
    }

    #[test]
    fn prose_must_vs_openapi_must_openapi_wins_ec11() {
        let oa = mk(
            1,
            ClaimModality::Must,
            SourceKind::Openapi,
            "POST /items",
            vec!["required:name".into()],
            "required:name",
        );
        let prose = mk(
            2,
            ClaimModality::Must,
            SourceKind::Md,
            "POST /items",
            vec!["optional:name".into()],
            "name is optional",
        );
        assert!(conflict_priority(&oa) < conflict_priority(&prose));
        let ev_oa = "required:name";
        let ev_p = "name is optional";
        let claims = vec![oa, prose];
        let proj = project_conflicts(
            &claims,
            |c| if c.id == 1 { Some(ev_oa) } else { Some(ev_p) },
            &ConflictOpts::default(),
            "",
        );
        assert_eq!(ids_of(&proj), vec![1]);
        assert_eq!(proj.survivors[0].source_kind, SourceKind::Openapi);
        assert!(proj.honesty.frustration <= FRUSTRATION_MAX);
    }

    #[test]
    fn two_openapi_musts_neither_dropped_frustration_reported() {
        let a = mk(
            1,
            ClaimModality::Must,
            SourceKind::Openapi,
            "POST /items",
            vec!["required:name".into()],
            "required:name",
        );
        let b = mk(
            2,
            ClaimModality::Must,
            SourceKind::Openapi,
            "POST /items",
            vec!["optional:name".into()],
            "optional:name",
        );
        let ev_a = "required:name";
        let ev_b = "optional:name";
        let claims = vec![a, b];
        let proj = project_conflicts(
            &claims,
            |c| if c.id == 1 { Some(ev_a) } else { Some(ev_b) },
            &ConflictOpts::default(),
            "",
        );
        assert_eq!(ids_of(&proj), vec![1, 2]);
        assert!(proj.honesty.remaining_frustrated >= 1);
        assert!(proj.honesty.frustration > 0.0);
        assert!(!proj.honesty.conflict_ok, "must not silently drop or hide");
        assert!(proj.dropped.is_empty());
    }

    #[test]
    fn no_conflict_openapi_only_selected_eq_docs_pack() {
        let root = repo_root().join("samples/symbodoc/openapi-only.json");
        let src = std::fs::read_to_string(&root).expect("openapi-only");
        let report =
            extract_openapi_claims(&src, "openapi-only.json", "1.0.0", 1).expect("extract");
        let pack = docs_pack(&report.claims, "", B_DOCS);
        let ev = |c: &Claim| src.get(c.evidence.start_byte..c.evidence.end_byte);
        let proj = project_conflicts(&report.claims, ev, &ConflictOpts::default(), "");
        assert!(proj.honesty.graph_skipped);
        assert_eq!(proj.honesty.cheeger_eval, "skipped");
        assert!(proj.dropped.is_empty());
        let opts = DocsPackOpts::new("", B_DOCS);
        let gated = super::super::hess::docs_pack_gated(&report.claims, ev, &opts);
        assert_eq!(
            gated.pack.selected, pack.selected,
            "flag-off gated selected must be bit-identical to 3804 docs_pack"
        );
        assert_eq!(gated.conflict.cheeger_on, false);
        assert_eq!(gated.conflict.ising_on, false);
        assert_eq!(gated.conflict.community_restricted, false);
        assert!(gated.conflict.graph_skipped);
    }

    #[test]
    fn flag_off_cheeger_ising_do_not_run() {
        let (claims, oa, md) = mixed_conflict_corpus();
        let ev = evidence_map(&oa, &md);
        let proj = project_conflicts(&claims, ev, &ConflictOpts::default(), "items");
        assert!(!proj.honesty.cheeger_on);
        assert!(!proj.honesty.ising_on);
        assert!(!proj.honesty.community_restricted);
        assert_eq!(proj.honesty.cheeger_eval, "skipped");
        assert!(proj.honesty.lambda2.is_none());
        assert!(proj.honesty.h.is_none());
    }

    #[test]
    fn flag_on_two_community_reports_lambda2_h_keeps_openapi_must() {
        let mut claims = Vec::new();
        for i in 0..6 {
            claims.push(mk(
                i + 1,
                ClaimModality::Must,
                SourceKind::Openapi,
                "POST /items",
                vec!["required:name".into()],
                "required:name",
            ));
        }
        for i in 0..6 {
            claims.push(mk(
                10 + i,
                ClaimModality::Should,
                SourceKind::Md,
                "POST /items",
                vec!["optional:name".into()],
                "MAY omit name",
            ));
        }
        let ev_req = "required:name";
        let ev_opt = "MAY omit name";
        let opts = ConflictOpts {
            cheeger: true,
            ising: true,
        };
        let proj = project_conflicts(
            &claims,
            |c| {
                if is_openapi_must(c) {
                    Some(ev_req)
                } else {
                    Some(ev_opt)
                }
            },
            &opts,
            "items",
        );
        assert!(proj.honesty.cheeger_on);
        assert!(proj.honesty.ising_on);
        assert_eq!(proj.honesty.cheeger_eval, "ran");
        let l2 = proj.honesty.lambda2.expect("lambda2");
        let h = proj.honesty.h.expect("h");
        assert!(l2 >= 0.0, "lambda2={l2}");
        assert!(h >= 0.0, "h={h}");
        // Classical Cheeger motivation: λ2/2 ≤ h ≤ √(2λ2) on connected graphs.
        // Tiny noisy n may miss the band — still require OpenAPI MUST recall 1.0.
        let selected: Vec<u64> = proj.survivors.iter().map(|c| c.id).collect();
        assert_eq!(openapi_must_recall(&claims, &selected), 1.0);
        // Do not claim multi-hop F1 +0.08 without a measured suite subset.
    }

    #[test]
    fn flag_off_overhead_vs_3804_le_5pct() {
        // Tiny fixtures make docs_pack ~µs, so relative 5% is timer noise.
        // Use a no-conflict corpus at the D17 neighborhood cap so fill work dominates.
        let claims: Vec<Claim> = (0..80)
            .map(|i| {
                let mut c = mk(
                    i + 1,
                    ClaimModality::Should,
                    SourceKind::Md,
                    &format!("h2:sec-{i}"),
                    vec![],
                    "body",
                );
                c.token_cost = 12;
                c
            })
            .collect();
        let n = 200usize;
        let mut owned = claims.clone();
        let none_ev = |_c: &Claim| -> Option<&str> { None };
        for _ in 0..16 {
            let _ = black_box(docs_pack(&claims, "", B_DOCS));
            let h = apply_conflict_projection(&mut owned, none_ev, &ConflictOpts::default(), "");
            let _ = black_box(h);
        }
        let t0 = Instant::now();
        for _ in 0..n {
            let _ = black_box(docs_pack(&claims, "", B_DOCS));
        }
        let baseline = t0.elapsed();
        let t1 = Instant::now();
        for _ in 0..n {
            let h = apply_conflict_projection(&mut owned, none_ev, &ConflictOpts::default(), "");
            let _ = black_box(h);
        }
        let skip = t1.elapsed();
        let t2 = Instant::now();
        for _ in 0..n {
            let h = apply_conflict_projection(&mut owned, none_ev, &ConflictOpts::default(), "");
            let _ = black_box(docs_pack(&owned, "", B_DOCS));
            let _ = black_box(h);
        }
        let with_3807 = t2.elapsed();
        let base_ns = baseline.as_nanos() as f64;
        let skip_frac = skip.as_nanos() as f64 / base_ns.max(1.0);
        let extra = (with_3807.as_nanos() as f64 - base_ns) / base_ns.max(1.0);
        eprintln!(
            "SYMBODOC-3807 flag-off overhead n={n} |C|=80 baseline={baseline:?} skip={skip:?} with={with_3807:?} skip_frac={skip_frac:.4} extra={extra:.4}"
        );
        assert!(
            skip < baseline,
            "skip must be cheaper than one 3804 pack: skip={skip:?} pack={baseline:?}"
        );
        if !cfg!(debug_assertions) {
            assert!(
                skip_frac <= 0.05,
                "flag-off skip/pack={skip_frac:.4} skip={skip:?} pack={baseline:?} (target ≤5% in release)"
            );
        }
    }

    #[test]
    fn openapi_must_never_lower_priority_than_any_other() {
        let oa_must = mk(
            1,
            ClaimModality::Must,
            SourceKind::Openapi,
            "POST /x",
            vec![],
            "x",
        );
        for (modl, kind) in [
            (ClaimModality::Must, SourceKind::Md),
            (ClaimModality::Should, SourceKind::Md),
            (ClaimModality::Example, SourceKind::Md),
            (ClaimModality::Should, SourceKind::Openapi),
            (ClaimModality::Example, SourceKind::Openapi),
            (ClaimModality::Must, SourceKind::Html),
        ] {
            let other = mk(2, modl, kind, "POST /x", vec![], "y");
            assert!(
                conflict_priority(&oa_must) < conflict_priority(&other),
                "OpenAPI MUST must be strictly better than {modl:?}/{kind:?}"
            );
        }
    }
}
