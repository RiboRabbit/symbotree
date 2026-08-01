//! Incremental differential AST SAST (CI-1003).
//!
//! Runs Static Application Security Testing pattern queries over the
//! subtrees isolated by CACHE-202 (`H_current ≠ H_cached`) and nowhere
//! else: unmodified sibling subtrees are never walked. Findings are
//! emitted as SARIF 2.1.0 for `github/codeql-action/upload-sarif`.

mod rules;
mod sarif;
mod scan;

pub use rules::{default_rules, match_rule, SastRule, Severity};
pub use sarif::{findings_to_sarif, SARIF_SCHEMA_URI, SARIF_VERSION};
pub use scan::{
    scan_changed_subtrees, scan_parse_diff, SastFinding, SastScanReport, SastScanStats,
};
