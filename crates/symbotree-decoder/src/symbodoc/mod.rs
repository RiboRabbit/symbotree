//! SYMBODOC-3802/3803/3804/3805 — Claim IR, cache, ingress, pack, Hess gate.
//!
//! Dual of AstCache for documentation claims. Library has no MCP surface
//! (3808 wires pack_context in the daemon). No STREAM prefix edits, no
//! land/quest/travel.

pub mod budget;
pub mod cache;
pub mod claim;
pub mod hess;
pub mod ingress;
pub mod pack;

pub use budget::{
    claim_to_budget_item, fits_after_must_split, kraft, kraft_ok, needs_must_split, vant_hoff_pi,
    B_DOCS, CARD_T_DEFAULT, MUST_SPLIT_T, P95_CARD_T,
};
pub use cache::{CiteError, ClaimCache, ClaimCacheError};
pub use claim::{
    claim_token_cost, compact_marker, compute_evidence_content_hash, compute_h_claim, Claim,
    ClaimModality, EvidenceSpan, SourceKind,
};
pub use hess::{
    admit_claims, docs_pack_gated, entails, EntailLabel, Entailment, GatedPack, QuarantineRecord,
    HESS_SMT_ENVELOPE,
};
pub use ingress::{extract_markdown_claims, extract_openapi_claims, ExtractReport, IngressError};
pub use pack::{
    claim_attention_weight, doc_r1b_prefer_raw, docs_pack, docs_pack_with, must_id_card,
    query_neighborhood, ClaimPack, DocsPackOpts, PackCascade, ATTENTION_ANCHOR_BONUS,
    ATTENTION_MODIFIED_BONUS, BUDGET_ERROR_MAX, DELTA_FRAC_MAX, DOCS_PREFIX_S_MAX,
    DOCS_PREFIX_S_V0, DOCS_PREFIX_S_V1, QUERY_NEIGHBORHOOD_CAP, TV_RESEED,
};
