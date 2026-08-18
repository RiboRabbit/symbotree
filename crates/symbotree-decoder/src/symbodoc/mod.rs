//! SYMBODOC-3802 — Claim IR, ClaimCache, budget helpers.
//!
//! Dual of AstCache for documentation claims. Library only: no MCP surface,
//! no STREAM prefix edits, no land/quest/travel.

pub mod budget;
pub mod cache;
pub mod claim;

pub use budget::{
    claim_to_budget_item, fits_after_must_split, needs_must_split, vant_hoff_pi, B_DOCS,
    CARD_T_DEFAULT, MUST_SPLIT_T, P95_CARD_T,
};
pub use cache::{CiteError, ClaimCache, ClaimCacheError};
pub use claim::{
    claim_token_cost, compact_marker, compute_evidence_content_hash, compute_h_claim, Claim,
    ClaimModality, EvidenceSpan, SourceKind,
};
