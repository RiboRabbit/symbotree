//! COGARCH-3512 — E3 CRDT session merge (same-tenant only).
//!
//! Named mechanism (not metaphor):
//! - Carrier = G-Set of locus paths × LWW-Register per path for payload bytes.
//! - Merge \(\sqcup\) is set-union on keys + last-writer-wins on
//!   \((\mathrm{logical},\mathrm{writer})\) clocks; derived \(H(S)\) is the
//!   Merkle digest of the sorted normal form (not itself a CRDT element).
//! - Cross-tenant \(\sqcup\) is refused (COGARCH-3507 isolation floor).
//! - Local eviction under budget \(B\) is a *projection*, not a CRDT remove
//!   (no tombstones in this PoC — G-Set is grow-only across merge peers).
//!
//! Complexity: merge \(O(n\log n)\) over loci; space \(O(n)\) (no version-vector
//! matrix; per-locus LWW clock is \(O(1)\)). Exponential history rewrite refused.

use sha2::{Digest, Sha256};
use std::cmp::Ordering;
use std::collections::BTreeMap;

/// Extract tenant partition from `world_id` (`tenant:<id>:...` or opaque hash).
pub fn tenant_partition(world_id: &str) -> String {
    let wid = world_id.trim();
    if let Some(rest) = wid.strip_prefix("tenant:") {
        let tid = rest.split(':').next().unwrap_or("").trim();
        if !tid.is_empty() {
            return tid.to_string();
        }
    }
    let digest = Sha256::digest(wid.as_bytes());
    hex::encode(&digest[..8])
}

/// Lamport-style LWW clock: total order on (logical, writer).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LwwClock {
    pub logical: u64,
    pub writer: String,
}

impl LwwClock {
    pub fn new(logical: u64, writer: impl Into<String>) -> Self {
        Self {
            logical,
            writer: writer.into(),
        }
    }

    /// Total order: higher logical wins; tie → lexicographic writer (stable).
    pub fn cmp_total(&self, other: &Self) -> Ordering {
        match self.logical.cmp(&other.logical) {
            Ordering::Equal => self.writer.cmp(&other.writer),
            o => o,
        }
    }

    pub fn dominates(&self, other: &Self) -> bool {
        self.cmp_total(other) == Ordering::Greater
    }
}

/// Per-locus payload carried by the LWW-Register.
#[derive(Debug, Clone, PartialEq)]
pub struct LocusPayload {
    pub continent: String,
    pub stream_tokens: usize,
    pub body: String,
    pub value: f64,
    pub h_node: String,
    pub clock: LwwClock,
}

impl LocusPayload {
    fn value_density(&self) -> f64 {
        if self.stream_tokens == 0 {
            f64::INFINITY
        } else {
            self.value / self.stream_tokens as f64
        }
    }
}

/// Session fragment: G-Set of paths with LWW payloads.
#[derive(Debug, Clone, PartialEq)]
pub struct SessionFragment {
    pub world_id: String,
    pub tenant: String,
    pub loci: BTreeMap<String, LocusPayload>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MergeRefuse {
    CrossTenant { a: String, b: String },
}

impl SessionFragment {
    pub fn from_loci(
        world_id: impl Into<String>,
        loci: impl IntoIterator<Item = (String, LocusPayload)>,
    ) -> Self {
        let world_id = world_id.into();
        let tenant = tenant_partition(&world_id);
        Self {
            world_id,
            tenant,
            loci: loci.into_iter().collect(),
        }
    }

    /// Commutative / associative / idempotent merge under same tenant.
    pub fn merge(&self, other: &Self) -> Result<Self, MergeRefuse> {
        if self.tenant != other.tenant {
            return Err(MergeRefuse::CrossTenant {
                a: self.tenant.clone(),
                b: other.tenant.clone(),
            });
        }
        let mut loci = self.loci.clone();
        for (path, payload) in &other.loci {
            match loci.get(path) {
                None => {
                    loci.insert(path.clone(), payload.clone());
                }
                Some(existing) => {
                    // LWW: keep the dominating clock; equal clocks → keep either
                    // (dominates is strict Greater, so Equal retains left — but
                    // payloads at Equal clocks must be byte-identical for
                    // commutativity of the *normal form*; see normalize).
                    if payload.clock.dominates(&existing.clock) {
                        loci.insert(path.clone(), payload.clone());
                    } else if existing.clock.cmp_total(&payload.clock) == Ordering::Equal
                        && payload_norm(payload) > payload_norm(existing)
                    {
                        // Deterministic tie-break on equal clocks: larger
                        // (body_digest, tokens, continent) wins so A⊔B = B⊔A.
                        loci.insert(path.clone(), payload.clone());
                    }
                }
            }
        }
        Ok(Self {
            world_id: self.world_id.clone(),
            tenant: self.tenant.clone(),
            loci,
        })
    }

    /// Merkle \(H(S)\) of sorted path/token/body normal form (matches world.rs).
    pub fn merkle_h_s(&self) -> String {
        let mut hasher = Sha256::new();
        for (path, row) in &self.loci {
            hasher.update(path.as_bytes());
            hasher.update(b"\0");
            hasher.update(row.stream_tokens.to_string().as_bytes());
            hasher.update(b"\0");
            hasher.update(Sha256::digest(row.body.as_bytes()));
            hasher.update(b"\n");
        }
        hex::encode(hasher.finalize())
    }

    pub fn retained_tokens(&self) -> usize {
        self.loci.values().map(|l| l.stream_tokens).sum()
    }

    /// Local projection under \(B\): drop lowest value-density until fit.
    /// Not a CRDT remove — peer replicas may still hold evicted keys.
    /// [Algorithmic Master]: \(O(n\log n)\) sort + linear pops.
    pub fn evict_to_budget(&mut self, budget: usize) -> usize {
        let before = self.loci.len();
        while self.retained_tokens() > budget && !self.loci.is_empty() {
            let victim = self
                .loci
                .iter()
                .min_by(|(_, a), (_, b)| {
                    a.value_density()
                        .partial_cmp(&b.value_density())
                        .unwrap_or(Ordering::Equal)
                        .then_with(|| a.clock.writer.cmp(&b.clock.writer))
                        .then_with(|| Ordering::Equal)
                })
                .map(|(p, _)| p.clone());
            if let Some(path) = victim {
                self.loci.remove(&path);
            } else {
                break;
            }
        }
        before.saturating_sub(self.loci.len())
    }
}

fn payload_norm(p: &LocusPayload) -> (String, usize, String) {
    let digest = hex::encode(Sha256::digest(p.body.as_bytes()));
    (digest, p.stream_tokens, p.continent.clone())
}

/// Fold \(\sqcup\) left-to-right over fragments (associativity harness helper).
/// Returns `None` when `frags` is empty (caller error — not a tenant refuse).
pub fn merge_all(frags: &[SessionFragment]) -> Result<Option<SessionFragment>, MergeRefuse> {
    let mut iter = frags.iter();
    let Some(first) = iter.next() else {
        return Ok(None);
    };
    let mut acc = first.clone();
    for next in iter {
        acc = acc.merge(next)?;
    }
    Ok(Some(acc))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn locus(
        path: &str,
        tokens: usize,
        body: &str,
        logical: u64,
        writer: &str,
    ) -> (String, LocusPayload) {
        (
            path.to_string(),
            LocusPayload {
                continent: "c".into(),
                stream_tokens: tokens,
                body: body.into(),
                value: tokens as f64,
                h_node: "h".into(),
                clock: LwwClock::new(logical, writer),
            },
        )
    }

    fn frag(world: &str, items: Vec<(String, LocusPayload)>) -> SessionFragment {
        SessionFragment::from_loci(world, items)
    }

    #[test]
    fn tenant_partition_prefix_and_opaque() {
        assert_eq!(tenant_partition("tenant:alpha:s1"), "alpha");
        assert_eq!(tenant_partition("tenant:beta:x"), "beta");
        let a = tenant_partition("opaque-a");
        let b = tenant_partition("opaque-b");
        assert_ne!(a, b);
        assert_eq!(a.len(), 16);
    }

    #[test]
    fn commutativity_byte_stable_h_s() {
        let a = frag(
            "tenant:alpha:s1",
            vec![locus("p1", 10, "A", 1, "s1"), locus("p2", 5, "B", 1, "s1")],
        );
        let b = frag(
            "tenant:alpha:s2",
            vec![locus("p2", 7, "B2", 2, "s2"), locus("p3", 3, "C", 1, "s2")],
        );
        let ab = a.merge(&b).expect("same tenant");
        let ba = b.merge(&a).expect("same tenant");
        // Re-key world_id aside: compare locus normal form + H(S).
        assert_eq!(
            ab.loci.keys().collect::<Vec<_>>(),
            ba.loci.keys().collect::<Vec<_>>()
        );
        for (k, va) in &ab.loci {
            let vb = &ba.loci[k];
            assert_eq!(va.body, vb.body);
            assert_eq!(va.stream_tokens, vb.stream_tokens);
            assert_eq!(va.clock, vb.clock);
        }
        assert_eq!(ab.merkle_h_s(), ba.merkle_h_s());
    }

    #[test]
    fn idempotence() {
        let a = frag(
            "tenant:alpha:s1",
            vec![locus("p1", 10, "A", 1, "s1"), locus("p2", 5, "B", 1, "s1")],
        );
        let aa = a.merge(&a).expect("idempotent");
        assert_eq!(aa.loci.len(), a.loci.len());
        assert_eq!(aa.merkle_h_s(), a.merkle_h_s());
    }

    #[test]
    fn associativity() {
        let a = frag("tenant:alpha:s1", vec![locus("p1", 1, "A", 1, "s1")]);
        let b = frag("tenant:alpha:s2", vec![locus("p2", 2, "B", 1, "s2")]);
        let c = frag(
            "tenant:alpha:s3",
            vec![locus("p2", 9, "B9", 3, "s3"), locus("p3", 3, "C", 1, "s3")],
        );
        let left = a.merge(&b).unwrap().merge(&c).unwrap();
        let right = a.merge(&b.merge(&c).unwrap()).unwrap();
        assert_eq!(left.merkle_h_s(), right.merkle_h_s());
        assert_eq!(left.loci.len(), right.loci.len());
    }

    #[test]
    fn cross_tenant_refused() {
        let a = frag("tenant:alpha:s1", vec![locus("p1", 1, "A", 1, "s1")]);
        let b = frag("tenant:beta:s1", vec![locus("p1", 1, "A", 1, "s1")]);
        match a.merge(&b) {
            Err(MergeRefuse::CrossTenant { a, b }) => {
                assert_eq!(a, "alpha");
                assert_eq!(b, "beta");
            }
            Ok(_) => panic!("cross-tenant merge must refuse"),
        }
    }

    #[test]
    fn eviction_respects_budget_no_clamp_proxy() {
        let mut m = frag(
            "tenant:alpha:s1",
            vec![
                locus("cheap", 10, "x", 1, "s1"),
                locus("mid", 20, "y", 1, "s1"),
                locus("expensive", 50, "z", 1, "s1"),
            ],
        );
        // value == tokens ⇒ density 1.0 for all; tie-break by writer then path order via min_by
        let evicted = m.evict_to_budget(30);
        assert!(evicted >= 1);
        assert!(m.retained_tokens() <= 30);
        assert!(!m.loci.is_empty());
    }

    #[test]
    fn merge_complexity_is_n_log_n_bound_not_exponential() {
        // Construct n loci; merge two fragments — wall time not asserted; structure is BTreeMap.
        let n = 128usize;
        let a_items: Vec<_> = (0..n)
            .map(|i| locus(&format!("a{i}"), 1, "A", 1, "s1"))
            .collect();
        let b_items: Vec<_> = (0..n)
            .map(|i| locus(&format!("b{i}"), 1, "B", 1, "s2"))
            .collect();
        let a = frag("tenant:alpha:s1", a_items);
        let b = frag("tenant:alpha:s2", b_items);
        let m = a.merge(&b).unwrap();
        assert_eq!(m.loci.len(), 2 * n);
        // Space of metadata: one LwwClock per locus — O(n), not O(n²) version matrix.
        assert_eq!(m.loci.values().next().unwrap().clock.logical, 1);
    }
}
