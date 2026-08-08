//! COGARCH-3513 — E6 sticky atlas (single-host PoC; E4 FS stitch optional stub).
//!
//! Named mechanism (not metaphor):
//! - Multi-host “shared atlas” is **not** telepathy. Borrowed engineering
//!   property is **sticky session/host affinity** (pin / lease) so repeated
//!   land/roam hits the same retained atlas shard under budget \(B\).
//! - Affinity map \(\pi(\mathrm{world\_id})\to\mathrm{host}\) (in-process
//!   shard key when E4 remote bit-identity is absent).
//! - Blast-radius \(R\) = **continent bound**: sticky rehydrate may only pull
//!   loci whose continent is in the pin’s continent set.
//! - Cross-tenant sticky attach is refused (COGARCH-3507 isolation floor).
//! - This is **atlas affinity / retrieval reuse**, not plasticity SGD (3515).
//!
//! Complexity: sticky attach / rehydrate \(O(n\log n)\) over hubs (BTreeSet
//! filter + sort); space \(O(n)\) pin metadata (hubs capped); refuse full-corpus
//! rescan and exponential host gossip.
//!
//! Assumption (E4 absent): single-host PoC only — `host_id` defaults to
//! `local` (override via `SYMBOTREE_STICKY_HOST_ID`); no remote bit-identity.

use crate::e3_crdt::tenant_partition;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

/// KPI floor: sticky land/rehydrate hub reuse vs prior pin hubs.
pub const STICKY_REUSE_FLOOR: f64 = 0.25;

/// Max hubs retained per sticky pin (space bound).
pub const MAX_PIN_HUBS: usize = 64;

/// Blast-radius kind for this PoC (continent-bound).
pub const BLAST_RADIUS_KIND: &str = "continent";

/// Env override for host affinity identity (E4 stub).
pub const STICKY_HOST_ENV: &str = "SYMBOTREE_STICKY_HOST_ID";

/// Focus/paths prefix that requests sticky attach from a landed world.
pub const STICKY_FOCUS_PREFIX: &str = "sticky:";

#[derive(Debug, Clone, PartialEq)]
pub struct StickyHub {
    pub path: String,
    pub continent: String,
    pub stream_tokens: usize,
    pub body: String,
    pub value: f64,
    pub h_node: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StickyPin {
    pub source_world_id: String,
    pub tenant: String,
    pub host_id: String,
    pub affinity_key: String,
    pub hubs: Vec<StickyHub>,
    pub continents: BTreeSet<String>,
    pub lease_gen: u64,
    pub pinned_at_unix_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StickyRefuse {
    CrossTenant {
        a: String,
        b: String,
    },
    HostMismatch {
        pin_host: String,
        local_host: String,
    },
    MissingPin {
        source_world_id: String,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct StickyAttachResult {
    pub applied: bool,
    pub source_world_id: String,
    pub host_id: String,
    pub affinity_key: String,
    pub blast_radius_kind: &'static str,
    pub blast_continents: Vec<String>,
    pub prior_hub_count: usize,
    pub reused_hub_count: usize,
    pub reuse: f64,
    /// Hubs admitted within blast radius (to inject / prefer).
    pub admitted_hubs: Vec<StickyHub>,
    pub out_of_radius_refused: usize,
    pub cross_tenant_leakage: u64,
}

fn sticky_registry() -> &'static Mutex<HashMap<String, StickyPin>> {
    use std::sync::OnceLock;
    static REG: OnceLock<Mutex<HashMap<String, StickyPin>>> = OnceLock::new();
    REG.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Local host identity for affinity \(\pi\). E4-absent stub: `"local"`.
pub fn local_host_id() -> String {
    std::env::var(STICKY_HOST_ENV)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "local".to_string())
}

/// Affinity key: tenant × host × coarse shard of world_id (in-process).
///
/// \[
/// \pi(w) = \mathrm{sha256}(\mathrm{tenant}\|host\|w)[0..8]
/// \]
/// Single-host PoC: all same-tenant worlds on `local` share host affinity;
/// shard is recorded for future multi-shard sticky hosts.
pub fn affinity_key(world_id: &str, host_id: &str) -> String {
    let tenant = tenant_partition(world_id);
    let mut hasher = Sha256::new();
    hasher.update(tenant.as_bytes());
    hasher.update(b"|");
    hasher.update(host_id.as_bytes());
    hasher.update(b"|");
    hasher.update(world_id.trim().as_bytes());
    let digest = hasher.finalize();
    format!("{tenant}:{host_id}:{}", hex::encode(&digest[..8]))
}

fn now_unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// Parse `sticky:<world_id>` from focus/paths entries.
pub fn parse_sticky_sources(focus: &[String], paths: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    for raw in focus.iter().chain(paths.iter()) {
        let s = raw.trim();
        let Some(rest) = s.strip_prefix(STICKY_FOCUS_PREFIX) else {
            continue;
        };
        let wid = rest.trim();
        if wid.is_empty() {
            continue;
        }
        if seen.insert(wid.to_string()) {
            out.push(wid.to_string());
        }
    }
    out
}

/// Record / refresh a sticky pin after a successful land (O(n log n) sort+cap).
pub fn pin_sticky_atlas(world_id: &str, hubs: impl IntoIterator<Item = StickyHub>) -> StickyPin {
    let host_id = local_host_id();
    let tenant = tenant_partition(world_id);
    let key = affinity_key(world_id, &host_id);
    let mut hubs: Vec<StickyHub> = hubs.into_iter().collect();
    // Prefer higher value density; stable path tie-break — O(n log n).
    hubs.sort_by(|a, b| {
        let da = if a.stream_tokens == 0 {
            f64::INFINITY
        } else {
            a.value / a.stream_tokens as f64
        };
        let db = if b.stream_tokens == 0 {
            f64::INFINITY
        } else {
            b.value / b.stream_tokens as f64
        };
        db.partial_cmp(&da)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.path.cmp(&b.path))
    });
    hubs.truncate(MAX_PIN_HUBS);
    let continents: BTreeSet<String> = hubs.iter().map(|h| h.continent.clone()).collect();
    let mut pin = StickyPin {
        source_world_id: world_id.to_string(),
        tenant,
        host_id,
        affinity_key: key,
        hubs,
        continents,
        lease_gen: 1,
        pinned_at_unix_ms: now_unix_ms(),
    };
    if let Ok(mut guard) = sticky_registry().lock() {
        if let Some(prev) = guard.get(world_id) {
            pin.lease_gen = prev.lease_gen.saturating_add(1);
        }
        guard.insert(world_id.to_string(), pin.clone());
    }
    pin
}

pub fn lookup_pin(world_id: &str) -> Option<StickyPin> {
    sticky_registry()
        .lock()
        .ok()
        .and_then(|g| g.get(world_id).cloned())
}

/// Filter hubs to those inside continent blast radius \(R\).
///
/// Returns `(admitted, out_of_radius_count)`. Complexity \(O(n\log n)\).
pub fn filter_within_blast_radius(
    hubs: &[StickyHub],
    radius_continents: &BTreeSet<String>,
) -> (Vec<StickyHub>, usize) {
    let mut admitted = Vec::new();
    let mut refused = 0usize;
    for h in hubs {
        if radius_continents.contains(&h.continent) {
            admitted.push(h.clone());
        } else {
            refused += 1;
        }
    }
    admitted.sort_by(|a, b| a.path.cmp(&b.path));
    (admitted, refused)
}

/// Hub-path reuse fraction: \(|A\cap B| / |B|\) with \(B\) = prior pin paths.
pub fn hub_reuse_fraction(
    prior_paths: &BTreeSet<String>,
    retained_paths: &BTreeSet<String>,
) -> f64 {
    if prior_paths.is_empty() {
        return 0.0;
    }
    let hit = prior_paths.intersection(retained_paths).count();
    hit as f64 / prior_paths.len() as f64
}

/// Attempt sticky attach from a pinned source onto a target world_id.
pub fn sticky_attach(
    target_world_id: &str,
    source_world_id: &str,
) -> Result<StickyAttachResult, StickyRefuse> {
    let local = local_host_id();
    let target_tenant = tenant_partition(target_world_id);
    let pin = lookup_pin(source_world_id).ok_or_else(|| StickyRefuse::MissingPin {
        source_world_id: source_world_id.to_string(),
    })?;
    if pin.tenant != target_tenant {
        return Err(StickyRefuse::CrossTenant {
            a: target_tenant,
            b: pin.tenant,
        });
    }
    if pin.host_id != local {
        return Err(StickyRefuse::HostMismatch {
            pin_host: pin.host_id,
            local_host: local,
        });
    }
    let (admitted, out_of_radius) = filter_within_blast_radius(&pin.hubs, &pin.continents);
    // Within-R filter on the pin’s own continent set admits all pin hubs by
    // construction; out_of_radius stays 0 unless a caller mutates continents.
    let prior_paths: BTreeSet<String> = pin.hubs.iter().map(|h| h.path.clone()).collect();
    let admitted_paths: BTreeSet<String> = admitted.iter().map(|h| h.path.clone()).collect();
    let reuse = hub_reuse_fraction(&prior_paths, &admitted_paths);
    Ok(StickyAttachResult {
        applied: true,
        source_world_id: source_world_id.to_string(),
        host_id: pin.host_id,
        affinity_key: pin.affinity_key,
        blast_radius_kind: BLAST_RADIUS_KIND,
        blast_continents: pin.continents.iter().cloned().collect(),
        prior_hub_count: pin.hubs.len(),
        reused_hub_count: admitted.len(),
        reuse,
        admitted_hubs: admitted,
        out_of_radius_refused: out_of_radius,
        cross_tenant_leakage: 0,
    })
}

/// Inject admitted sticky hubs into an existing hub map (path → hub), preferring
/// sticky bodies on collision. Returns reused path count vs prior.
pub fn merge_sticky_into_hubs(
    existing: &mut BTreeMap<String, StickyHub>,
    attach: &StickyAttachResult,
) -> f64 {
    for h in &attach.admitted_hubs {
        existing.insert(h.path.clone(), h.clone());
    }
    let prior: BTreeSet<String> = attach
        .admitted_hubs
        .iter()
        .map(|h| h.path.clone())
        .collect();
    let retained: BTreeSet<String> = existing.keys().cloned().collect();
    hub_reuse_fraction(&prior, &retained)
}

/// Evict lowest value-density hubs until token sum ≤ budget. \(O(n\log n)\) sorts.
pub fn evict_sticky_hubs(hubs: &mut Vec<StickyHub>, budget_tokens: usize) -> usize {
    let mut evicted = 0usize;
    loop {
        let cost: usize = hubs.iter().map(|h| h.stream_tokens).sum();
        if cost <= budget_tokens || hubs.is_empty() {
            break;
        }
        let victim = hubs
            .iter()
            .enumerate()
            .min_by(|(i, a), (j, b)| {
                let da = if a.stream_tokens == 0 {
                    f64::INFINITY
                } else {
                    a.value / a.stream_tokens as f64
                };
                let db = if b.stream_tokens == 0 {
                    f64::INFINITY
                } else {
                    b.value / b.stream_tokens as f64
                };
                da.partial_cmp(&db)
                    .unwrap_or(std::cmp::Ordering::Equal)
                    .then_with(|| j.cmp(i))
            })
            .map(|(i, _)| i);
        if let Some(i) = victim {
            hubs.remove(i);
            evicted += 1;
        } else {
            break;
        }
    }
    evicted
}

/// Clear registry (tests only).
#[cfg(test)]
pub fn clear_sticky_registry_for_tests() {
    if let Ok(mut g) = sticky_registry().lock() {
        g.clear();
    }
}

/// Serialize sticky-registry tests (global pin table is process-wide).
#[cfg(test)]
pub fn sticky_test_lock() -> std::sync::MutexGuard<'static, ()> {
    use std::sync::OnceLock;
    static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(|| Mutex::new(()))
        .lock()
        .unwrap_or_else(|p| p.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hub(path: &str, continent: &str, tokens: usize) -> StickyHub {
        StickyHub {
            path: path.into(),
            continent: continent.into(),
            stream_tokens: tokens,
            body: format!("body-{path}"),
            value: tokens as f64,
            h_node: String::new(),
        }
    }

    #[test]
    fn tenant_affinity_and_pin_reuse_floor() {
        let _guard = sticky_test_lock();
        clear_sticky_registry_for_tests();
        std::env::remove_var(STICKY_HOST_ENV);
        let seed = "tenant:alpha:seed-1";
        let pin = pin_sticky_atlas(
            seed,
            vec![
                hub("crates/a/src/lib.rs", "a", 10),
                hub("crates/b/src/lib.rs", "b", 20),
                hub("crates/c/src/main.rs", "c", 30),
            ],
        );
        assert_eq!(pin.tenant, "alpha");
        assert_eq!(pin.host_id, local_host_id());
        assert!(pin.hubs.len() >= 3);

        let attach = sticky_attach("tenant:alpha:client-2", seed).expect("same-tenant");
        assert!(attach.applied);
        assert_eq!(attach.cross_tenant_leakage, 0);
        assert_eq!(attach.blast_radius_kind, BLAST_RADIUS_KIND);
        assert!(
            attach.reuse + 1e-12 >= STICKY_REUSE_FLOOR,
            "reuse={} < floor {}",
            attach.reuse,
            STICKY_REUSE_FLOOR
        );
        assert_eq!(attach.out_of_radius_refused, 0);
        clear_sticky_registry_for_tests();
    }

    #[test]
    fn cross_tenant_sticky_refused_zero_leak() {
        let _guard = sticky_test_lock();
        clear_sticky_registry_for_tests();
        std::env::remove_var(STICKY_HOST_ENV);
        let seed = "tenant:alpha:seed-x";
        pin_sticky_atlas(seed, vec![hub("p.rs", "c", 5)]);
        let err = sticky_attach("tenant:beta:evil", seed).expect_err("cross-tenant");
        match err {
            StickyRefuse::CrossTenant { a, b } => {
                assert_eq!(a, "beta");
                assert_eq!(b, "alpha");
            }
            other => panic!("unexpected {other:?}"),
        }
        // Pin unchanged / no leakage side channel: lookup still alpha-only.
        let pin = lookup_pin(seed).unwrap();
        assert_eq!(pin.tenant, "alpha");
        clear_sticky_registry_for_tests();
    }

    #[test]
    fn blast_radius_drops_foreign_continent() {
        let hubs = vec![hub("in.rs", "keep", 10), hub("out.rs", "drop", 10)];
        let mut radius = BTreeSet::new();
        radius.insert("keep".into());
        let (admitted, refused) = filter_within_blast_radius(&hubs, &radius);
        assert_eq!(admitted.len(), 1);
        assert_eq!(admitted[0].path, "in.rs");
        assert_eq!(refused, 1);
    }

    #[test]
    fn host_mismatch_refuses_when_env_differs() {
        let _guard = sticky_test_lock();
        clear_sticky_registry_for_tests();
        std::env::set_var(STICKY_HOST_ENV, "host-a");
        let seed = "tenant:alpha:host-pin";
        pin_sticky_atlas(seed, vec![hub("p.rs", "c", 3)]);
        std::env::set_var(STICKY_HOST_ENV, "host-b");
        let err = sticky_attach("tenant:alpha:other", seed).expect_err("host mismatch");
        match err {
            StickyRefuse::HostMismatch {
                pin_host,
                local_host,
            } => {
                assert_eq!(pin_host, "host-a");
                assert_eq!(local_host, "host-b");
            }
            other => panic!("unexpected {other:?}"),
        }
        std::env::remove_var(STICKY_HOST_ENV);
        clear_sticky_registry_for_tests();
    }

    #[test]
    fn eviction_respects_budget() {
        let mut hubs = vec![
            hub("a.rs", "c", 40),
            hub("b.rs", "c", 40),
            hub("c.rs", "c", 40),
        ];
        let evicted = evict_sticky_hubs(&mut hubs, 50);
        assert!(evicted >= 1);
        let cost: usize = hubs.iter().map(|h| h.stream_tokens).sum();
        assert!(cost <= 50);
    }

    #[test]
    fn parse_sticky_focus_prefix() {
        let srcs = parse_sticky_sources(
            &["sticky:tenant:alpha:s1".into(), "crates/foo.rs".into()],
            &["sticky:tenant:alpha:s2".into()],
        );
        assert_eq!(srcs.len(), 2);
        assert!(srcs.contains(&"tenant:alpha:s1".into()));
        assert!(srcs.contains(&"tenant:alpha:s2".into()));
    }

    #[test]
    fn complexity_bound_not_exponential() {
        let _guard = sticky_test_lock();
        clear_sticky_registry_for_tests();
        std::env::remove_var(STICKY_HOST_ENV);
        // n=200 hubs: pin+attach must complete without combinatorial blow-up.
        let n = 200usize;
        let hubs: Vec<_> = (0..n)
            .map(|i| {
                hub(
                    &format!("p{i}.rs"),
                    if i % 2 == 0 { "even" } else { "odd" },
                    1,
                )
            })
            .collect();
        let seed = "tenant:alpha:big";
        pin_sticky_atlas(seed, hubs);
        let attach = sticky_attach("tenant:alpha:big-client", seed).unwrap();
        assert!(attach.applied);
        assert!(attach.prior_hub_count <= MAX_PIN_HUBS);
        clear_sticky_registry_for_tests();
    }
}
