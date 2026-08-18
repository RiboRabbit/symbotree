//! SYMBODOC-3802/3803/3804/3805/3806/3807/3811 — Claim IR, cache, ingress, pack,
//! Hess, freshness, conflict-priority projection, adaptive iso-vocab / PPR / Δ.
//!
//! Dual of AstCache for documentation claims. Library has no MCP surface
//! (3808 wires pack_context in the daemon). No STREAM prefix edits, no
//! land/quest/travel. 3806 webhook/sweep live here — not a new MCP tool.
//! 3807 conflict projection is library-first (Cheeger/Ising default OFF).

pub mod budget;
pub mod cache;
pub mod claim;
pub mod conflict;
pub mod freshness;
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
pub use conflict::{
    apply_conflict_projection, conflict_priority, is_openapi_must, project_conflicts,
    ConflictHonesty, ConflictOpts, ConflictProjection, CONFLICT_RATE_AUTO, FRUSTRATION_MAX,
    GIBBS_CAP, LANCZOS_K, LARGE_CORPUS,
};
pub use freshness::{
    classify_version_pin, decay_rate, eligible_to_serve, freshness_honesty, poisson_stale,
    thinned_poisson_stale, trust, webhook_soak, PinStore, VersionPinKind, K_EXAMPLE_PER_DAY,
    K_MUST_PER_DAY, K_SHOULD_PER_DAY, LAMBDA_EDITS_PER_DAY, SOAK_SEED, SOAK_TRIALS, TAU,
    WEBHOOK_MISS_P,
};
pub use hess::{
    admit_claims, docs_pack_gated, docs_pack_gated_with, entails, EntailLabel, Entailment,
    GatedPack, QuarantineRecord, HESS_SMT_ENVELOPE,
};
pub use ingress::{extract_markdown_claims, extract_openapi_claims, ExtractReport, IngressError};
pub use pack::{
    apply_docs_rank_truncation, approx_ppr_neighborhood, claim_attention_weight,
    doc_r1b_prefer_raw, docs_pack, docs_pack_with, docs_working_set_digest, ex05_keep_markers,
    iso_vocab_marker, must_id_card, query_neighborhood, resolve_docs_since, ClaimPack,
    DocsPackOpts, PackCascade, ATTENTION_ANCHOR_BONUS, ATTENTION_MODIFIED_BONUS, BUDGET_ERROR_MAX,
    DELTA_FRAC_MAX, DOCS_ENVELOPE_TOKENS, DOCS_PPR_ALPHA, DOCS_PPR_DAMPING, DOCS_PREFIX_S_MAX,
    DOCS_PREFIX_S_V0, DOCS_PREFIX_S_V1, DOCS_THRESHOLD_FLOOR, EX05_EXTRA_TOKENS_P95,
    MUST_ANCHOR_PATH_OSMOTIC, MUST_ANCHOR_PATH_PAGERANK, NEIGHBORHOOD_KIND_LEXICAL,
    NEIGHBORHOOD_KIND_PPR, QUERY_NEIGHBORHOOD_CAP, TV_RESEED,
};
