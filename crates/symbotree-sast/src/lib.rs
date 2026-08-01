//! Incremental differential AST SAST (CI-1003), supply-chain zero-trust
//! auditing (SECURITY-801), and surgical vulnerability remediation
//! (SECURITY-802).
//!
//! Runs Static Application Security Testing pattern queries over the
//! subtrees isolated by CACHE-202 (`H_current ≠ H_cached`) and nowhere
//! else: unmodified sibling subtrees are never walked. Findings are
//! emitted as SARIF 2.1.0 for `github/codeql-action/upload-sarif`.
//!
//! SECURITY-801 builds on the same differential + pattern surface to audit
//! third-party dependency version bumps against a known-safe baseline AST
//! hash cache, blocking install/merge when unexpected shell/network/disk/SQL
//! sinks appear without documented benign capability changes.
//!
//! SECURITY-802 maps those findings onto Protocol Buffer–shaped
//! [`symbotree_core::SurgeryIntent`] values (NodeHash targets only) so the
//! Local AST Surgery Decoder can excise vulnerable subtrees and inject
//! secure symbolic nodes (`parameterized_query`, `secure_copy`, …).

mod remediate;
mod rules;
mod sarif;
mod scan;
mod supply_chain;

pub use remediate::{
    plan_remediations, remediation_kind_for_rule, scan_all_vulnerabilities,
    vulnerability_scan_cleared, RemediationPlan, VulnPatchPlan,
};
pub use rules::{
    default_rules, is_supply_chain_rule, match_rule, supply_chain_rule_ids, supply_chain_rules,
    SastRule, Severity,
};
pub use sarif::{findings_to_sarif, SARIF_SCHEMA_URI, SARIF_VERSION};
pub use scan::{
    scan_changed_subtrees, scan_parse_diff, SastFinding, SastScanReport, SastScanStats,
};
pub use supply_chain::{
    audit_package_update, audit_source_maps, classify_differential_findings,
    collect_supply_chain_sinks, discover_documentation, discover_package_sources,
    documentation_covers, documented_rule_ids, ingest_baseline_package, load_documentation,
    read_package_meta, AdmissionDecision, SupplyChainAuditOptions, SupplyChainAuditReport,
    SupplyChainError, SupplyChainFileReport, SupplyChainFinding,
};
