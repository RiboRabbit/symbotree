//! SYMBODOC-3805 Hess / NLI fail-closed gate (OpenAPI + hash equality).
//!
//! Default backend is exact evidence-hash equality and exact OpenAPI
//! method/path lookup. Neural NLI is **not** shipped and must not claim
//! ENGINE-403 `SMT_TIME_BUDGET` (50 ms).
//!
//! [Cognitive Neuroscientist]: predictive-processing precision weighting —
//! low-entailment claims get zero precision (quarantine), not a soft rank
//! boost. Engineering property: unsupported cards never enter `docs_pack`.
//!
//! [QA]: FPR/FNR on neural labels are skipped this turn (no neural weights).
//! Exact-hash FPR on negatives is 0 by construction (mismatch ⇒ unknown).

use std::time::Duration;

use serde_json::Value;

use super::claim::{compute_evidence_content_hash, Claim, SourceKind};
use super::conflict::{apply_conflict_projection, ConflictHonesty, ConflictOpts};
use super::pack::{ClaimPack, DocsPackOpts};

/// ENGINE-403 SMT wall copied as documentation of the envelope.
/// Neural NLI must not claim this clock.
pub const HESS_SMT_ENVELOPE: Duration = Duration::from_millis(50);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntailLabel {
    Support,
    Contradict,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Entailment {
    pub label: EntailLabel,
    pub score: f64,
}

impl Entailment {
    pub fn support() -> Self {
        Self {
            label: EntailLabel::Support,
            score: 1.0,
        }
    }

    pub fn contradict() -> Self {
        Self {
            label: EntailLabel::Contradict,
            score: 0.0,
        }
    }

    pub fn unknown() -> Self {
        Self {
            label: EntailLabel::Unknown,
            score: 0.0,
        }
    }

    pub fn admitted(self) -> bool {
        self.label == EntailLabel::Support
    }
}

/// One quarantined claim (unknown or contradict). Never served in a pack.
#[derive(Debug, Clone, PartialEq)]
pub struct QuarantineRecord {
    pub claim_id: u64,
    pub label: EntailLabel,
    pub score: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GatedPack {
    pub pack: ClaimPack,
    pub quarantined: Vec<QuarantineRecord>,
    /// SYMBODOC-3807 conflict-priority honesty (Cheeger/Ising default off).
    pub conflict: ConflictHonesty,
}

/// Fail-closed entailment: exact hash, then exact OpenAPI schema lookup.
///
/// Complexity: one SHA-256 of the evidence slice plus (OpenAPI only) a single
/// JSON parse + pointer lookup — \(O(|e|)\) per card, well inside 50 ms for
/// fixture-sized docs. Not a neural forward pass.
pub fn entails(claim: &Claim, evidence: &str) -> Entailment {
    let h = compute_evidence_content_hash(evidence);
    if h.0 == claim.evidence.content_hash {
        return Entailment::support();
    }
    if claim.source_kind == SourceKind::Openapi {
        return openapi_exact(claim, evidence);
    }
    Entailment::unknown()
}

fn json_pointer_escape(seg: &str) -> String {
    seg.replace('~', "~0").replace('/', "~1")
}

fn openapi_method_path(pred: &str) -> Option<(&str, &str)> {
    let (method, path) = pred.split_once(' ')?;
    let method = method.trim();
    let path = path.trim();
    if path.is_empty() || !path.starts_with('/') {
        return None;
    }
    match method {
        "GET" | "POST" | "PUT" | "PATCH" | "DELETE" | "HEAD" | "OPTIONS" | "TRACE" => {
            Some((method, path))
        }
        _ => None,
    }
}

fn openapi_exact(claim: &Claim, evidence: &str) -> Entailment {
    let Ok(doc) = serde_json::from_str::<Value>(evidence) else {
        return Entailment::unknown();
    };
    let Some((method, path)) = openapi_method_path(&claim.pred) else {
        return Entailment::unknown();
    };
    let pointer = format!("/paths/{}", json_pointer_escape(path));
    let Some(item) = doc.pointer(&pointer).and_then(Value::as_object) else {
        return Entailment::unknown();
    };
    let method_lc = method.to_ascii_lowercase();
    if item.contains_key(method_lc.as_str()) {
        // Bytes differ from the stored span: fail-closed unknown, not support.
        return Entailment::unknown();
    }
    // Path exists but this method does not — evidence entails ¬claim.
    if item.keys().any(|k| {
        matches!(
            k.to_ascii_uppercase().as_str(),
            "GET" | "POST" | "PUT" | "PATCH" | "DELETE" | "HEAD" | "OPTIONS" | "TRACE"
        )
    }) {
        return Entailment::contradict();
    }
    Entailment::unknown()
}

/// Split claims into admitted (support) vs quarantined (unknown/contradict).
pub fn admit_claims<'a>(
    claims: &'a [Claim],
    evidence_of: impl Fn(&Claim) -> Option<&'a str>,
) -> (Vec<&'a Claim>, Vec<QuarantineRecord>) {
    let mut admitted = Vec::new();
    let mut quarantined = Vec::new();
    for claim in claims {
        let verdict = match evidence_of(claim) {
            Some(ev) => entails(claim, ev),
            None => Entailment::unknown(),
        };
        if verdict.admitted() {
            admitted.push(claim);
        } else {
            quarantined.push(QuarantineRecord {
                claim_id: claim.id,
                label: verdict.label,
                score: verdict.score,
            });
        }
    }
    (admitted, quarantined)
}

/// Pack only Hess-admitted claims. Quarantined ids never appear in `selected`.
///
/// SYMBODOC-3807: conflict-priority projection runs **after** Hess admit and
/// **before** osmotic fill, so quarantined cards never re-enter via pairing.
pub fn docs_pack_gated<'a>(
    claims: &'a [Claim],
    evidence_of: impl Fn(&Claim) -> Option<&'a str>,
    opts: &DocsPackOpts<'_>,
) -> GatedPack {
    docs_pack_gated_with(claims, evidence_of, opts, &ConflictOpts::default())
}

/// [`docs_pack_gated`] with explicit Cheeger/Ising flags (D10, default off).
pub fn docs_pack_gated_with<'a>(
    claims: &'a [Claim],
    evidence_of: impl Fn(&Claim) -> Option<&'a str>,
    opts: &DocsPackOpts<'_>,
    conflict_opts: &ConflictOpts,
) -> GatedPack {
    let (admitted, quarantined) = admit_claims(claims, &evidence_of);
    let mut owned: Vec<Claim> = admitted.into_iter().cloned().collect();
    let honesty = apply_conflict_projection(&mut owned, &evidence_of, conflict_opts, opts.query);
    let pack = super::pack::docs_pack_with(&owned, opts);
    debug_assert!(quarantined
        .iter()
        .all(|q| !pack.selected.contains(&q.claim_id)));
    GatedPack {
        pack,
        quarantined,
        conflict: honesty,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::symbodoc::budget::B_DOCS;
    use crate::symbodoc::claim::{
        compute_evidence_content_hash, Claim, ClaimModality, EvidenceSpan, SourceKind,
    };
    use crate::symbodoc::pack::DocsPackOpts;
    use std::time::Instant;

    fn mk_hashed(
        id: u64,
        modality: ClaimModality,
        kind: SourceKind,
        pred: &str,
        evidence: &str,
    ) -> Claim {
        let ch = compute_evidence_content_hash(evidence);
        Claim::new(
            id,
            modality,
            kind,
            pred,
            vec![],
            "v1",
            EvidenceSpan {
                path: "spec.json".into(),
                start_byte: 0,
                end_byte: evidence.len(),
                content_hash: ch.0,
            },
        )
    }

    #[test]
    fn exact_hash_match_is_support() {
        let ev = "required: POST /orders";
        let claim = mk_hashed(
            1,
            ClaimModality::Must,
            SourceKind::Openapi,
            "POST /orders",
            ev,
        );
        let v = entails(&claim, ev);
        assert_eq!(v.label, EntailLabel::Support);
        assert_eq!(v.score, 1.0);
    }

    #[test]
    fn hash_mismatch_is_unknown_fail_closed() {
        let claim = mk_hashed(
            1,
            ClaimModality::Must,
            SourceKind::Md,
            "h2:Auth",
            "original span",
        );
        let v = entails(&claim, "different span");
        assert_eq!(v.label, EntailLabel::Unknown);
        assert_eq!(v.score, 0.0);
        assert!(!v.admitted());
    }

    #[test]
    fn openapi_wrong_method_is_contradict() {
        let stored = "POST /orders";
        let claim = mk_hashed(
            7,
            ClaimModality::Must,
            SourceKind::Openapi,
            "POST /orders",
            stored,
        );
        let spec = r#"{
            "openapi":"3.0.0",
            "info":{"title":"t","version":"1"},
            "paths":{"/orders":{"get":{"responses":{"200":{"description":"ok"}}}}}
        }"#;
        let v = entails(&claim, spec);
        assert_eq!(v.label, EntailLabel::Contradict);
        assert!(!v.admitted());
    }

    #[test]
    fn quarantine_never_served_in_pack() {
        let ev_ok = "POST /orders body";
        let ok = mk_hashed(
            1,
            ClaimModality::Must,
            SourceKind::Openapi,
            "POST /orders",
            ev_ok,
        );
        let bad = mk_hashed(2, ClaimModality::Must, SourceKind::Md, "h2:stale", "old");
        let claims = vec![ok, bad];
        let gated = docs_pack_gated(
            &claims,
            |c| {
                if c.id == 1 {
                    Some(ev_ok)
                } else {
                    Some("not the stored span")
                }
            },
            &DocsPackOpts::new("", B_DOCS),
        );
        assert!(gated.pack.selected.contains(&1));
        assert!(!gated.pack.selected.contains(&2));
        assert_eq!(gated.quarantined.len(), 1);
        assert_eq!(gated.quarantined[0].claim_id, 2);
        assert_eq!(gated.quarantined[0].label, EntailLabel::Unknown);
        assert!(!gated.conflict.cheeger_on);
        assert!(!gated.conflict.ising_on);
        assert!(!gated.conflict.community_restricted);
    }

    #[test]
    fn hash_equality_inside_smt_50ms_envelope() {
        let ev = "required: POST /orders";
        let claim = mk_hashed(
            1,
            ClaimModality::Must,
            SourceKind::Openapi,
            "POST /orders",
            ev,
        );
        let start = Instant::now();
        for _ in 0..256 {
            let _ = entails(&claim, ev);
        }
        let elapsed = start.elapsed();
        assert!(
            elapsed < HESS_SMT_ENVELOPE,
            "exact Hess {elapsed:?} exceeded SMT envelope {:?}",
            HESS_SMT_ENVELOPE
        );
    }
}
