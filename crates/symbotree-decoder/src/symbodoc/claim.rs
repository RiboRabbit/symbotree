//! Claim IR + \(H_{claim}\) (SYMBODOC-3802).
//!
//! [Algorithmic Master]: hash of a claim is \(O(|\text{text}|)\) via the same
//! CACHE-202 SHA-256 `digest` family (`structural_hash` / `content_hash`).
//! Space: claim metadata \(O(1)\) plus evidence as byte offsets (no corpus copy).

use serde::{Deserialize, Serialize};
use symbotree_core::{content_hash, structural_hash, NodeHash};
use symbotree_stream::ApproxCl100kTokenizer;

use super::budget::P95_CARD_T;

/// Claim modality for osmotic rank (MUST ≻ SHOULD ≻ EXAMPLE).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ClaimModality {
    Must,
    Should,
    Example,
}

impl ClaimModality {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Must => "MUST",
            Self::Should => "SHOULD",
            Self::Example => "EXAMPLE",
        }
    }

    pub fn marker_prefix(self) -> &'static str {
        match self {
            Self::Must => "must",
            Self::Should => "should",
            Self::Example => "example",
        }
    }
}

/// Provenance of the claim extract.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SourceKind {
    Openapi,
    Md,
    Html,
}

impl SourceKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Openapi => "openapi",
            Self::Md => "md",
            Self::Html => "html",
        }
    }
}

/// Evidence as byte offsets into the source corpus (never a copied body).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EvidenceSpan {
    pub path: String,
    pub start_byte: usize,
    pub end_byte: usize,
    /// Content hash of the evidence slice (CACHE content-hash domain).
    pub content_hash: String,
}

/// Durable claim card (Landauer codec substrate).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Claim {
    /// Unique selector (`node_id` dual). Always disambiguates \(H_{claim}\) collisions.
    pub id: u64,
    pub modality: ClaimModality,
    pub source_kind: SourceKind,
    /// Normalized predicate (e.g. `POST /orders`).
    pub pred: String,
    /// Predicate arguments (required fields, security schemes, …).
    pub args: Vec<String>,
    /// Compact STREAM-like marker (`must[POST /orders] #42`).
    pub compact: String,
    pub version_pin: String,
    pub evidence: EvidenceSpan,
    /// Structural \(H_{claim}\) (CACHE-202 `structural_hash` family).
    pub h_claim: String,
    /// Token cost of `compact` under `approx_cl100k_offline`.
    pub token_cost: usize,
}

impl Claim {
    /// Build a claim, computing hashes and compact marker.
    pub fn new(
        id: u64,
        modality: ClaimModality,
        source_kind: SourceKind,
        pred: impl Into<String>,
        args: Vec<String>,
        version_pin: impl Into<String>,
        evidence: EvidenceSpan,
    ) -> Self {
        let pred = pred.into();
        let compact = compact_marker(modality, &pred, id);
        let h_claim = compute_h_claim(modality, source_kind, &pred, &args);
        let token_cost = claim_token_cost(&compact);
        Self {
            id,
            modality,
            source_kind,
            pred,
            args,
            compact,
            version_pin: version_pin.into(),
            evidence,
            h_claim: h_claim.0,
            token_cost,
        }
    }

    /// Resolve evidence bytes from a full source buffer (cite involution).
    pub fn cite_bytes<'a>(&self, source: &'a [u8]) -> Result<&'a [u8], CiteSpanError> {
        if self.evidence.end_byte > source.len()
            || self.evidence.start_byte > self.evidence.end_byte
        {
            return Err(CiteSpanError::OutOfBounds {
                start: self.evidence.start_byte,
                end: self.evidence.end_byte,
                len: source.len(),
            });
        }
        Ok(&source[self.evidence.start_byte..self.evidence.end_byte])
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CiteSpanError {
    #[error("evidence span [{start},{end}) out of bounds for source len {len}")]
    OutOfBounds {
        start: usize,
        end: usize,
        len: usize,
    },
}

/// Compact marker encoding (D13): `must[pred] #id`.
pub fn compact_marker(modality: ClaimModality, pred: &str, id: u64) -> String {
    format!("{}[{}] #{}", modality.marker_prefix(), pred, id)
}

/// Token estimate via STREAM-304 `ApproxCl100kTokenizer` (same offline model).
pub fn claim_token_cost(compact: &str) -> usize {
    ApproxCl100kTokenizer.count(compact)
}

/// \(H_{claim}\): structural hash over modality/source/pred/args content leaves.
///
/// Complexity: \(O(|\mathrm{pred}| + \sum |\mathrm{arg}_i|)\) SHA-256 work,
/// same hasher as CACHE-202 (`digest` + length-prefixed fields).
pub fn compute_h_claim(
    modality: ClaimModality,
    source_kind: SourceKind,
    pred: &str,
    args: &[String],
) -> NodeHash {
    let mod_h = content_hash("modality", Some(modality.as_str()), &[]);
    let sk_h = content_hash("source_kind", Some(source_kind.as_str()), &[]);
    let pred_h = content_hash("pred", Some(pred), &[]);
    let arg_hashes: Vec<NodeHash> = args
        .iter()
        .map(|a| content_hash("arg", Some(a.as_str()), &[]))
        .collect();
    let arg_refs: Vec<&NodeHash> = arg_hashes.iter().collect();
    let args_h = structural_hash("args", &arg_refs);
    structural_hash("claim", &[&mod_h, &sk_h, &pred_h, &args_h])
}

/// Evidence content hash (CACHE content domain over the span text).
pub fn compute_evidence_content_hash(span_text: &str) -> NodeHash {
    content_hash("evidence", Some(span_text), &[])
}

/// Soft assert helper: card p95 target \(t \le 16\).
pub fn card_within_p95(token_cost: usize) -> bool {
    token_cost <= P95_CARD_T
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_claim(id: u64, pred: &str) -> Claim {
        let text = format!("required: {}", pred);
        let ch = compute_evidence_content_hash(&text);
        Claim::new(
            id,
            ClaimModality::Must,
            SourceKind::Openapi,
            pred,
            vec!["Authorization".into()],
            "v1",
            EvidenceSpan {
                path: "samples/symbodoc/openapi-only.json".into(),
                start_byte: 0,
                end_byte: text.len(),
                content_hash: ch.0,
            },
        )
    }

    #[test]
    fn h_claim_stable_across_rebuilds() {
        let a = sample_claim(1, "POST /orders");
        let b = sample_claim(1, "POST /orders");
        assert_eq!(a.h_claim, b.h_claim);
        assert_eq!(a.compact, b.compact);
    }

    #[test]
    fn h_claim_changes_with_pred() {
        let a = sample_claim(1, "POST /orders");
        let b = sample_claim(1, "GET /orders");
        assert_ne!(a.h_claim, b.h_claim);
    }

    #[test]
    fn compact_marker_p95_le_16_on_fixtures() {
        let preds = [
            "POST /orders",
            "GET /health",
            "PUT /items/{id}",
            "DELETE /cart",
            "security:bearerAuth",
        ];
        let mut costs = Vec::new();
        for (i, p) in preds.iter().enumerate() {
            let c = sample_claim(i as u64 + 1, p);
            costs.push(c.token_cost);
            assert!(
                card_within_p95(c.token_cost),
                "card {} cost {} exceeds p95 {}",
                c.compact,
                c.token_cost,
                P95_CARD_T
            );
        }
        costs.sort_unstable();
        let p95_idx = ((costs.len() as f64) * 0.95).ceil() as usize - 1;
        assert!(costs[p95_idx] <= P95_CARD_T);
    }

    #[test]
    fn cite_bytes_involution_matches_content_hash() {
        let body = b"## Auth\nBearer token required on /orders\n";
        let start = 8usize;
        let end = body.len();
        let span = std::str::from_utf8(&body[start..end]).unwrap();
        let ch = compute_evidence_content_hash(span);
        let claim = Claim::new(
            7,
            ClaimModality::Should,
            SourceKind::Md,
            "auth.bearer",
            vec![],
            "v1",
            EvidenceSpan {
                path: "doc.md".into(),
                start_byte: start,
                end_byte: end,
                content_hash: ch.0.clone(),
            },
        );
        let cited = claim.cite_bytes(body).unwrap();
        assert_eq!(cited, span.as_bytes());
        assert_eq!(compute_evidence_content_hash(span).0, ch.0);
    }

    #[test]
    fn hash_stability_flake_guard_n20() {
        // Flake budget ≤ 1% over N=20 — binary equality ⇒ 0% flake.
        let mut first = None;
        for _ in 0..20 {
            let c = sample_claim(3, "POST /orders");
            match &first {
                None => first = Some(c.h_claim.clone()),
                Some(h) => assert_eq!(&c.h_claim, h),
            }
        }
    }
}
