//! SYMBODOC-3806 — webhook-first freshness pins + Arrhenius-style Trust.
//!
//! [Applied Mathematician]: Trust is first-order decay
//! \(\mathrm{Trust}(t)=\mathrm{Trust}_0 e^{-kt}\) with \(k\) in \(1/\mathrm{time}\)
//! (not \(k_B T\), not Landauer joules). Modality order
//! \(k_{\mathrm{EXAMPLE}}>k_{\mathrm{SHOULD}}>k_{\mathrm{MUST}}\) so EXAMPLE
//! drops out of serve first (zero precision, not a soft rank).
//!
//! Closed form at one day: \(\mathrm{Trust}_{\mathrm{MUST}}(1\,\mathrm{d})=e^{-k_{\mathrm{MUST}}}\).
//! Pick \(k_{\mathrm{MUST}}=1\,\mathrm{d}^{-1}\) and \(\tau=e^{-1}\) so MUST is
//! sweep-eligible at 24 h (\(\mathrm{Trust}\le\tau\)).
//!
//! Poisson edits at rate \(\lambda\): without webhook,
//! \(P(\mathrm{stale})=1-e^{-\lambda\Delta t}\). With webhook miss probability
//! \(p_m\) the residual is the thinned Poisson
//! \(P(\mathrm{stale})=1-e^{-\lambda t p_m}\). For \(\lambda=2/\mathrm{d}\),
//! \(t=1\,\mathrm{h}\), \(p_m=0.01\): \(P\approx 8.3\times 10^{-4}\le 0.01\).
//! Polling-only at 1 h is \(\approx 0.080>0.01\) — webhook is primary;
//! the daily sweep is the miss-path backstop. Q10=+10 doubles \(\lambda\)
//! only to size that sweeper (period \(\approx 0.12\,\mathrm{h}\) is not shipped).
//!
//! [Algorithmic Master]: pin upsert/invalidate \(O(1)\) expected (`HashMap` by
//! path); sweep \(O(n_{\mathrm{pins}})\); soak is \(O(1)\) closed form plus
//! \(O(n_{\mathrm{trials}})\) Monte Carlo (seeded LCG, no extra crate).
//! Pin identity reuses ClaimCache `(path, version_pin, content_hash)` —
//! no second hash family.

use std::collections::HashMap;

use serde::Serialize;
use serde_json::{json, Value};

use super::claim::{compute_evidence_content_hash, Claim, ClaimModality};

/// MUST decay rate \(k_{\mathrm{MUST}}=1\,\mathrm{day}^{-1}\).
pub const K_MUST_PER_DAY: f64 = 1.0;
/// SHOULD decays faster than MUST.
pub const K_SHOULD_PER_DAY: f64 = 2.0;
/// EXAMPLE decays fastest (\(k_{\mathrm{EXAMPLE}}>k_{\mathrm{MUST}}\)).
pub const K_EXAMPLE_PER_DAY: f64 = 4.0;
/// Sweep threshold \(\tau=e^{-k_{\mathrm{MUST}}}\) so MUST hits it at 24 h.
/// Documented decimal; runtime compares against [`tau`].
pub const TAU: f64 = 0.367_879_441_171_442_32;

/// \(\tau=e^{-k_{\mathrm{MUST}}}=\mathrm{Trust}_{\mathrm{MUST}}(1\,\mathrm{d})\).
pub fn tau() -> f64 {
    trust(1.0, K_MUST_PER_DAY)
}
/// Charter Poisson edit rate (edits/day).
pub const LAMBDA_EDITS_PER_DAY: f64 = 2.0;
/// Webhook miss probability used for residual stale bound.
pub const WEBHOOK_MISS_P: f64 = 0.01;
/// Daily sweep backstop (hours). Not the primary cadence.
pub const SWEEP_PERIOD_HOURS: f64 = 24.0;
/// Q10=+10 doubles \(\lambda\) for miss-path sweeper sizing only.
pub const Q10_LAMBDA_FACTOR: f64 = 2.0;
/// Soak Monte Carlo seed (ticket id).
pub const SOAK_SEED: u64 = 3806;
/// Monte Carlo trials for webhook soak.
pub const SOAK_TRIALS: u32 = 20_000;

/// Classify `Claim.version_pin` (semver / git sha / ETag / unpinned / opaque).
/// OpenAPI `info.version` such as `1.0.0` is Semver — not a new hash family.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum VersionPinKind {
    Semver,
    GitSha,
    Etag,
    Unpinned,
    Opaque,
}

impl VersionPinKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Semver => "semver",
            Self::GitSha => "git_sha",
            Self::Etag => "etag",
            Self::Unpinned => "unpinned",
            Self::Opaque => "opaque",
        }
    }
}

/// First-order Trust: \(\mathrm{Trust}_0 e^{-kt}\) with \(\mathrm{Trust}_0=1\).
///
/// \(O(1)\). `t_days` is age since last webhook/extract.
pub fn trust(t_days: f64, k_per_day: f64) -> f64 {
    (-k_per_day * t_days).exp()
}

/// Modality-dependent decay \(k\) (1/day).
pub fn decay_rate(modality: ClaimModality) -> f64 {
    match modality {
        ClaimModality::Must => K_MUST_PER_DAY,
        ClaimModality::Should => K_SHOULD_PER_DAY,
        ClaimModality::Example => K_EXAMPLE_PER_DAY,
    }
}

/// Serve iff \(\mathrm{Trust}(t)>\tau\). Fail-closed: low trust is excluded
/// (zero precision), never soft-ranked.
pub fn eligible_to_serve(modality: ClaimModality, t_days: f64) -> bool {
    trust(t_days, decay_rate(modality)) > tau()
}

/// Poisson stale without webhook: \(1-e^{-\lambda\Delta t}\).
pub fn poisson_stale(lambda_per_day: f64, hours: f64) -> f64 {
    1.0 - (-lambda_per_day * (hours / 24.0)).exp()
}

/// Thinned Poisson residual with webhook miss \(p_m\): \(1-e^{-\lambda t p_m}\).
pub fn thinned_poisson_stale(lambda_per_day: f64, hours: f64, p_miss: f64) -> f64 {
    1.0 - (-lambda_per_day * (hours / 24.0) * p_miss).exp()
}

/// Sweep period (hours) that would hit \(P\le\varepsilon\) by polling alone.
/// Charter: \(\approx 0.12\,\mathrm{h}\) at \(\lambda=2\), \(\varepsilon=0.01\)
/// — **not shipped** as primary cadence. Q10 sizes this miss-path only.
pub fn polling_sweep_hours_for(lambda_per_day: f64, epsilon: f64) -> f64 {
    if lambda_per_day <= 0.0 || !(0.0 < epsilon && epsilon < 1.0) {
        return f64::INFINITY;
    }
    -((1.0 - epsilon).ln()) / lambda_per_day * 24.0
}

/// Classify a version pin string. Does not invent a hash family.
pub fn classify_version_pin(pin: &str) -> VersionPinKind {
    let p = pin.trim();
    if p.is_empty() || p.eq_ignore_ascii_case("unpinned") {
        return VersionPinKind::Unpinned;
    }
    if looks_like_etag(p) {
        return VersionPinKind::Etag;
    }
    if looks_like_semver(p) {
        return VersionPinKind::Semver;
    }
    if looks_like_git_sha(p) {
        return VersionPinKind::GitSha;
    }
    VersionPinKind::Opaque
}

fn looks_like_etag(p: &str) -> bool {
    let s = p.strip_prefix("W/").unwrap_or(p);
    s.len() >= 2 && s.starts_with('"') && s.ends_with('"')
}

fn looks_like_semver(p: &str) -> bool {
    // Major.minor.patch with optional pre-release / build — OpenAPI info.version.
    let core = p.split(['+', '-']).next().unwrap_or(p);
    let mut parts = core.split('.');
    let (Some(a), Some(b), Some(c), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return false;
    };
    !a.is_empty()
        && !b.is_empty()
        && !c.is_empty()
        && a.chars().all(|ch| ch.is_ascii_digit())
        && b.chars().all(|ch| ch.is_ascii_digit())
        && c.chars().all(|ch| ch.is_ascii_digit())
}

fn looks_like_git_sha(p: &str) -> bool {
    let n = p.len();
    (7..=40).contains(&n) && p.chars().all(|ch| ch.is_ascii_hexdigit())
}

/// Path-level pin. Keyed by `path`; stores Claim.version_pin + file content hash.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PathPin {
    pub path: String,
    pub version_pin: String,
    pub file_content_hash: String,
    /// Test clock: last webhook/extract time in hours.
    pub refreshed_at_hours: u64,
}

/// Claim-level pin. Identity is ClaimCache `(path, version_pin, content_hash)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClaimPin {
    pub claim_id: u64,
    pub path: String,
    pub version_pin: String,
    pub evidence_content_hash: String,
    pub modality: ClaimModality,
}

/// In-memory pin store. Webhook/sweep live here — not a new MCP tool.
#[derive(Debug, Default)]
pub struct PinStore {
    paths: HashMap<String, PathPin>,
    claims: HashMap<u64, ClaimPin>,
    claims_on_path: HashMap<String, Vec<u64>>,
}

/// Why a pin was flagged by the daily sweep.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SweepReason {
    ContentHashMismatch,
    TrustMustLeTau,
    Both,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SweepHit {
    pub path: String,
    pub version_pin: String,
    pub reason: SweepReason,
}

#[derive(Debug, Clone, Default)]
pub struct SweepReport {
    pub hits: Vec<SweepHit>,
    pub pins_scanned: usize,
}

impl SweepReport {
    pub fn detected(&self, path: &str) -> bool {
        self.hits.iter().any(|h| h.path == path)
    }
}

impl PinStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn len(&self) -> usize {
        self.paths.len()
    }

    pub fn is_empty(&self) -> bool {
        self.paths.is_empty()
    }

    /// Upsert a path pin. \(O(1)\) expected.
    pub fn upsert_path(&mut self, pin: PathPin) {
        self.paths.insert(pin.path.clone(), pin);
    }

    /// Upsert a claim pin. \(O(1)\) expected.
    pub fn upsert_claim(&mut self, pin: ClaimPin) {
        let path = pin.path.clone();
        let id = pin.claim_id;
        if let Some(prev) = self.claims.insert(id, pin) {
            if prev.path != path {
                if let Some(ids) = self.claims_on_path.get_mut(&prev.path) {
                    ids.retain(|x| *x != id);
                }
            }
        }
        let ids = self.claims_on_path.entry(path).or_default();
        if !ids.contains(&id) {
            ids.push(id);
        }
    }

    /// Admit claims from an extract at `now_hours`. Reuses evidence content_hash.
    pub fn upsert_extract(
        &mut self,
        path: &str,
        source: &str,
        version_pin: &str,
        claims: &[Claim],
        now_hours: u64,
    ) {
        let file_content_hash = compute_evidence_content_hash(source).0;
        self.upsert_path(PathPin {
            path: path.to_string(),
            version_pin: version_pin.to_string(),
            file_content_hash,
            refreshed_at_hours: now_hours,
        });
        for c in claims {
            self.upsert_claim(ClaimPin {
                claim_id: c.id,
                path: c.evidence.path.clone(),
                version_pin: c.version_pin.clone(),
                evidence_content_hash: c.evidence.content_hash.clone(),
                modality: c.modality,
            });
        }
    }

    /// Webhook / FS-watch: drop pins for `path` so the caller re-extracts.
    /// \(O(1)\) expected for the path map + \(O(k)\) claim ids on that path.
    pub fn invalidate(&mut self, path: &str) -> usize {
        self.paths.remove(path);
        let ids = self.claims_on_path.remove(path).unwrap_or_default();
        let n = ids.len();
        for id in ids {
            self.claims.remove(&id);
        }
        n
    }

    pub fn path_pin(&self, path: &str) -> Option<&PathPin> {
        self.paths.get(path)
    }

    /// Daily backstop. Detects forced edits (live file hash ≠ pin) and/or
    /// \(\mathrm{Trust}_{\mathrm{MUST}}\le\tau\). \(O(n_{\mathrm{pins}})\).
    pub fn sweep(&self, now_hours: u64, live_file_hashes: &HashMap<String, String>) -> SweepReport {
        let mut report = SweepReport {
            pins_scanned: self.paths.len(),
            hits: Vec::new(),
        };
        for (path, pin) in &self.paths {
            let age_hours = now_hours.saturating_sub(pin.refreshed_at_hours) as f64;
            let t_days = age_hours / 24.0;
            let hash_mismatch = live_file_hashes
                .get(path)
                .map(|h| h != &pin.file_content_hash)
                .unwrap_or(false);
            let must_ids = self.claims_on_path.get(path).into_iter().flatten();
            let trust_must_le_tau = must_ids.filter_map(|id| self.claims.get(id)).any(|c| {
                c.modality == ClaimModality::Must && trust(t_days, K_MUST_PER_DAY) <= tau()
            });
            let reason = match (hash_mismatch, trust_must_le_tau) {
                (true, true) => Some(SweepReason::Both),
                (true, false) => Some(SweepReason::ContentHashMismatch),
                (false, true) => Some(SweepReason::TrustMustLeTau),
                (false, false) => None,
            };
            if let Some(reason) = reason {
                report.hits.push(SweepHit {
                    path: path.clone(),
                    version_pin: pin.version_pin.clone(),
                    reason,
                });
            }
        }
        report
    }

    /// Claims eligible to serve at age `t_days` (Trust filter only).
    pub fn eligible_claim_ids(&self, t_days: f64) -> Vec<u64> {
        let mut ids: Vec<u64> = self
            .claims
            .values()
            .filter(|c| eligible_to_serve(c.modality, t_days))
            .map(|c| c.claim_id)
            .collect();
        ids.sort_unstable();
        ids
    }
}

/// Derived freshness honesty for the 3808 docs reply. Not a measured docs \(\rho\).
pub fn freshness_honesty() -> Value {
    let trust_must_1d = trust(1.0, K_MUST_PER_DAY);
    let trust_example_1d = trust(1.0, K_EXAMPLE_PER_DAY);
    json!({
        "primary": "webhook",
        "sweep_backstop": true,
        "sweep_period_hours": SWEEP_PERIOD_HOURS,
        "tau": tau(),
        "k_must_per_day": K_MUST_PER_DAY,
        "k_should_per_day": K_SHOULD_PER_DAY,
        "k_example_per_day": K_EXAMPLE_PER_DAY,
        "trust_must_1d": trust_must_1d,
        "trust_example_1d": trust_example_1d,
        "webhook_first": true,
        "joules_reported": false,
        "lambda_edits_per_day": LAMBDA_EDITS_PER_DAY,
        "webhook_miss_p": WEBHOOK_MISS_P,
        "p_stale_1h_no_webhook": poisson_stale(LAMBDA_EDITS_PER_DAY, 1.0),
        "p_stale_1h_webhook": thinned_poisson_stale(LAMBDA_EDITS_PER_DAY, 1.0, WEBHOOK_MISS_P),
        "honesty": "derived/engine-model; not SYMBODOC-3809 measured docs rho",
    })
}

/// SplitMix-style LCG for soak Monte Carlo (no `rand` crate).
struct Lcg(u64);

impl Lcg {
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn next_f64(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / ((1u64 << 53) as f64)
    }

    /// Knuth Poisson. Fine for \(\lambda t p_m\sim 8\times 10^{-4}\).
    fn poisson(&mut self, lambda: f64) -> u32 {
        if lambda <= 0.0 {
            return 0;
        }
        let limit = (-lambda).exp();
        let mut k = 0u32;
        let mut p = 1.0;
        loop {
            k += 1;
            p *= self.next_f64().clamp(f64::MIN_POSITIVE, 1.0);
            if p <= limit {
                return k - 1;
            }
            if k > 100_000 {
                return k;
            }
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct SoakReport {
    pub closed_form: f64,
    pub monte_carlo: f64,
    pub trials: u32,
    pub seed: u64,
}

/// Webhook soak: closed-form thinned Poisson + seeded Monte Carlo.
///
/// A trial is stale iff \(\mathrm{Poisson}(\lambda t p_m)\ge 1\) (charter
/// residual: at least one missed-webhook edit in the window).
pub fn webhook_soak(hours: f64, trials: u32, seed: u64) -> SoakReport {
    let closed_form = thinned_poisson_stale(LAMBDA_EDITS_PER_DAY, hours, WEBHOOK_MISS_P);
    let lambda = LAMBDA_EDITS_PER_DAY * (hours / 24.0) * WEBHOOK_MISS_P;
    let mut rng = Lcg(seed);
    let mut stale = 0u32;
    for _ in 0..trials {
        if rng.poisson(lambda) >= 1 {
            stale += 1;
        }
    }
    SoakReport {
        closed_form,
        monte_carlo: f64::from(stale) / f64::from(trials.max(1)),
        trials,
        seed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::symbodoc::claim::{Claim, ClaimModality, EvidenceSpan, SourceKind};
    use crate::symbodoc::ingress::extract_openapi_claims;
    use std::fs;
    use std::path::PathBuf;

    fn approx(a: f64, b: f64, eps: f64) -> bool {
        (a - b).abs() <= eps
    }

    fn mk_must(id: u64, path: &str, pin: &str, span: &str) -> Claim {
        let ch = compute_evidence_content_hash(span);
        Claim::new(
            id,
            ClaimModality::Must,
            SourceKind::Openapi,
            "GET /health",
            vec![],
            pin,
            EvidenceSpan {
                path: path.into(),
                start_byte: 0,
                end_byte: span.len(),
                content_hash: ch.0,
            },
        )
    }

    fn fixture(name: &str) -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../samples/symbodoc")
            .join(name)
    }

    #[test]
    fn example_k_gt_must_k_so_example_trust_strictly_below_must_for_t_gt_0() {
        const {
            assert!(K_EXAMPLE_PER_DAY > K_MUST_PER_DAY);
            assert!(K_SHOULD_PER_DAY > K_MUST_PER_DAY);
            assert!(K_EXAMPLE_PER_DAY > K_SHOULD_PER_DAY);
        }
        for t in [0.01, 0.5, 1.0, 2.0, 24.0] {
            let tm = trust(t, K_MUST_PER_DAY);
            let te = trust(t, K_EXAMPLE_PER_DAY);
            assert!(
                te < tm,
                "EXAMPLE Trust({t}d)={te} must be < MUST Trust={tm}"
            );
        }
        assert_eq!(trust(0.0, K_MUST_PER_DAY), 1.0);
        assert_eq!(trust(0.0, K_EXAMPLE_PER_DAY), 1.0);
    }

    #[test]
    fn must_trust_1d_equals_tau_closed_form() {
        let t1 = trust(1.0, K_MUST_PER_DAY);
        assert!(
            approx(t1, TAU, 1e-12),
            "Trust_MUST(1d)=e^{{-k_MUST}}={t1} τ={TAU}"
        );
        assert_eq!(t1, tau());
        assert!(eligible_to_serve(ClaimModality::Must, 0.0));
        assert!(!eligible_to_serve(ClaimModality::Must, 1.0));
        // EXAMPLE drops out earlier: at 0.5 d, e^{-4*0.5}=e^{-2}<τ, MUST still above τ.
        assert!(!eligible_to_serve(ClaimModality::Example, 0.5));
        assert!(eligible_to_serve(ClaimModality::Must, 0.5));
    }

    #[test]
    fn poisson_stale_1h_without_webhook_matches_charter() {
        let p = poisson_stale(LAMBDA_EDITS_PER_DAY, 1.0);
        assert!(
            approx(p, 0.080_042_707_673_868_32, 1e-9) || approx(p, 0.080, 0.001),
            "P_stale(1h) without webhook={p} (charter ≈0.080)"
        );
        assert!(p > 0.01, "polling-only must miss the 0.01 target");
        let p24 = poisson_stale(LAMBDA_EDITS_PER_DAY, 24.0);
        assert!(p24 > 0.8);
        let period = polling_sweep_hours_for(LAMBDA_EDITS_PER_DAY, 0.01);
        assert!(
            (period - 0.12).abs() < 0.01,
            "polling sweep period={period} h (charter ≈0.12); do not ship as primary"
        );
        let hot = poisson_stale(LAMBDA_EDITS_PER_DAY * Q10_LAMBDA_FACTOR, 1.0);
        assert!(hot > p, "Q10=+10 doubles λ and only sizes the miss-path");
    }

    #[test]
    fn webhook_soak_stale_must_le_0_01() {
        let closed = thinned_poisson_stale(LAMBDA_EDITS_PER_DAY, 1.0, WEBHOOK_MISS_P);
        assert!(
            closed <= 0.01,
            "closed-form residual P_stale={closed} exceeds 0.01"
        );
        assert!(
            approx(closed, 8.33e-4, 2e-6),
            "charter ≈8.3e-4, got {closed}"
        );
        let soak = webhook_soak(1.0, SOAK_TRIALS, SOAK_SEED);
        assert!(
            soak.monte_carlo <= 0.01,
            "MC residual stale-MUST={} seed={} trials={}",
            soak.monte_carlo,
            soak.seed,
            soak.trials
        );
        // MC should be near the closed form (Hoeffding: n=20k, 1% band is ample).
        assert!(
            (soak.monte_carlo - soak.closed_form).abs() < 0.005,
            "MC={} vs closed={}",
            soak.monte_carlo,
            soak.closed_form
        );
    }

    #[test]
    fn forced_edit_without_webhook_detected_by_sweep_within_24h() {
        let path = "samples/symbodoc/openapi-only.json";
        let pin = "1.0.0";
        let src_a = "{\"openapi\":\"3.0.3\",\"info\":{\"version\":\"1.0.0\"},\"paths\":{}}";
        let src_b =
            "{\"openapi\":\"3.0.3\",\"info\":{\"version\":\"1.0.0\"},\"paths\":{\"/x\":{}}}";
        assert_ne!(
            compute_evidence_content_hash(src_a).0,
            compute_evidence_content_hash(src_b).0
        );
        let claim = mk_must(1, path, pin, "GET /health");
        let mut store = PinStore::new();
        store.upsert_extract(path, src_a, pin, &[claim], 0);

        // Forced edit: live hash changes, no invalidate() (webhook miss).
        let mut live = HashMap::new();
        live.insert(path.to_string(), compute_evidence_content_hash(src_b).0);

        let at_1h = store.sweep(1, &live);
        assert!(
            at_1h.detected(path),
            "hash mismatch must be visible before 24h"
        );

        let at_24h = store.sweep(24, &live);
        assert_eq!(at_24h.pins_scanned, 1);
        assert!(
            at_24h.detected(path),
            "forced edit without webhook must be detected by sweep within 24h (target 1.0)"
        );
        assert_eq!(at_24h.hits.len(), 1);
        assert!(matches!(
            at_24h.hits[0].reason,
            SweepReason::Both | SweepReason::ContentHashMismatch
        ));

        // Unchanged MUST still flags at 24h via Trust≤τ (backstop tax).
        let mut live_same = HashMap::new();
        live_same.insert(path.to_string(), compute_evidence_content_hash(src_a).0);
        let tax = store.sweep(24, &live_same);
        assert!(
            tax.detected(path),
            "unchanged MUST is false-stale at 24h — webhook is what avoids the tax on the hot path"
        );
        assert_eq!(tax.hits[0].reason, SweepReason::TrustMustLeTau);
    }

    #[test]
    fn webhook_invalidate_then_reextract_clears_stale() {
        let path = "samples/symbodoc/openapi-only.json";
        let src_a = fs::read_to_string(fixture("openapi-only.json")).unwrap();
        let report_a = extract_openapi_claims(&src_a, path, "1.0.0", 1).unwrap();
        let mut store = PinStore::new();
        store.upsert_extract(path, &src_a, "1.0.0", &report_a.claims, 0);
        assert!(!store.is_empty());

        let mut src_b = src_a.clone();
        src_b.push('\n');
        let n = store.invalidate(path);
        assert!(n >= 1);
        assert!(store.path_pin(path).is_none());

        let report_b = extract_openapi_claims(&src_b, path, "1.0.0", 1).unwrap();
        store.upsert_extract(path, &src_b, "1.0.0", &report_b.claims, 1);
        let live = HashMap::from([(path.to_string(), compute_evidence_content_hash(&src_b).0)]);
        let report = store.sweep(1, &live);
        assert!(
            !report.detected(path),
            "after webhook invalidate + re-extract the pin must match live hash"
        );
    }

    #[test]
    fn classify_reuses_claim_version_pin_not_a_second_hash() {
        assert_eq!(classify_version_pin("1.0.0"), VersionPinKind::Semver);
        assert_eq!(
            classify_version_pin("deadbeefcafebad"),
            VersionPinKind::GitSha
        );
        assert_eq!(classify_version_pin("\"abc123\""), VersionPinKind::Etag);
        assert_eq!(classify_version_pin("W/\"xyz\""), VersionPinKind::Etag);
        assert_eq!(classify_version_pin("unpinned"), VersionPinKind::Unpinned);
        assert_eq!(classify_version_pin(""), VersionPinKind::Unpinned);
        assert_eq!(
            classify_version_pin("release-train"),
            VersionPinKind::Opaque
        );
    }

    #[test]
    fn honesty_json_has_no_joules_and_does_not_claim_measured_rho() {
        let v = freshness_honesty();
        let s = v.to_string();
        assert!(!s.contains("Landauer"), "{s}");
        assert!(!s.contains("k_B"), "{s}");
        assert!(!s.contains("kT"), "{s}");
        let without_flag = s.replace("joules_reported", "");
        assert!(
            !without_flag.to_lowercase().contains("joule"),
            "{without_flag}"
        );
        assert_eq!(v["joules_reported"], false);
        assert_eq!(v["primary"], "webhook");
        assert_eq!(v["webhook_first"], true);
        assert_eq!(v["sweep_backstop"], true);
        let honesty = v["honesty"].as_str().unwrap();
        assert!(honesty.contains("derived"));
        assert!(
            !honesty.contains("measured docs rho") || honesty.contains("not SYMBODOC-3809"),
            "{honesty}"
        );
        assert!(honesty.contains("not SYMBODOC-3809 measured docs rho"));
    }

    #[test]
    fn pin_upsert_invalidate_are_hashmap_o1_and_sweep_scans_all() {
        let mut store = PinStore::new();
        for i in 0..32u64 {
            let path = format!("p{i}.json");
            let c = mk_must(i + 1, &path, "1.0.0", "span");
            store.upsert_extract(&path, "src", "1.0.0", &[c], 0);
        }
        assert_eq!(store.len(), 32);
        assert_eq!(store.invalidate("p7.json"), 1);
        assert_eq!(store.len(), 31);
        let report = store.sweep(0, &HashMap::new());
        assert_eq!(report.pins_scanned, 31);
        assert!(report.hits.is_empty());
    }
}
