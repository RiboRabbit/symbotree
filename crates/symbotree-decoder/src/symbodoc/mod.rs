//! SYMBODOC-3802/3803 — Claim IR, ClaimCache, budget helpers, ingress.
//!
//! Dual of AstCache for documentation claims. Library only: no MCP surface,
//! no STREAM prefix edits, no land/quest/travel.

pub mod budget;
pub mod cache;
pub mod claim;
pub mod ingress;

pub use budget::{
    claim_to_budget_item, fits_after_must_split, needs_must_split, vant_hoff_pi, B_DOCS,
    CARD_T_DEFAULT, MUST_SPLIT_T, P95_CARD_T,
};
pub use cache::{CiteError, ClaimCache, ClaimCacheError};
pub use claim::{
    claim_token_cost, compact_marker, compute_evidence_content_hash, compute_h_claim, Claim,
    ClaimModality, EvidenceSpan, SourceKind,
};
pub use ingress::{
    extract_markdown_claims, extract_openapi_claims, ExtractReport, IngressError,
};
