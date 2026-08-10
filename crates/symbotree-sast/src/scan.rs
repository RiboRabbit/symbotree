//! Pattern-query the modified AST subtrees isolated by CACHE-202.

use crate::rules::{default_rules, match_rule, Severity};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::time::Instant;
use symbotree_cache::{CacheDiff, ChangeKind, ChangedSubtree};
use symbotree_core::{leaf_text, AstNode, NodeHash, ParseResult};
use symbotree_stream::{classify_kind, IntentOp};
use tracing::info_span;

/// One SAST finding anchored to an AST node inside a changed subtree.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SastFinding {
    pub rule_id: String,
    pub severity: Severity,
    pub message: String,
    pub path: String,
    pub matched_name: String,
    pub node_id: u64,
    pub node_hash: NodeHash,
    pub start_byte: usize,
    pub end_byte: usize,
    pub start_row: usize,
    pub start_column: usize,
    pub end_row: usize,
    pub end_column: usize,
    pub change_kind: String,
    pub changed_subtree_root_id: Option<u64>,
}

/// Counters proving unmodified siblings were skipped.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SastScanStats {
    /// Nodes walked while pattern-querying changed subtrees only.
    pub scanned_node_count: usize,
    /// Nodes belonging to hash-equal sibling roots that were never entered.
    pub skipped_unchanged_node_estimate: usize,
    /// Number of CACHE-202 changed subtree roots considered.
    pub changed_subtree_roots: usize,
    /// Number of unchanged sibling roots reported by the differential scan.
    pub unchanged_subtree_roots: usize,
    /// Wall time of the pattern pass in microseconds (OBS-1301 correlation).
    pub elapsed_us: u64,
}

/// Full differential + SAST report for one file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SastScanReport {
    pub path: String,
    pub findings: Vec<SastFinding>,
    pub stats: SastScanStats,
    pub unchanged: bool,
    pub was_cached: bool,
    /// HEAL-sast-first-parse-delta: true iff prior cache existed and hashes differ.
    pub content_change: bool,
    /// HEAL-sast-first-parse-delta: true iff no prior cache entry (first touch).
    pub cold_cache: bool,
}

/// Run SAST pattern queries over `diff.changes` only.
///
/// `source` is the *current* (PR) source text used to recover identifier
/// spellings. Removals are ignored — there is no current vulnerable code to
/// annotate.
pub fn scan_changed_subtrees(
    parsed: &ParseResult,
    source: &str,
    diff: &CacheDiff,
) -> SastScanReport {
    let span = info_span!(
        "sast_pattern_scan",
        path = parsed.path.as_str(),
        findings_count = tracing::field::Empty,
        changed_node_count = tracing::field::Empty,
        skipped_unchanged_roots = diff.unchanged_subtree_roots.len(),
        elapsed_us = tracing::field::Empty,
        span_id = tracing::field::Empty,
    );
    let _guard = span.enter();
    let started = Instant::now();

    let mut findings = Vec::new();
    let mut scanned = 0usize;
    let mut roots_considered = 0usize;
    let mut scanned_roots: HashSet<u64> = HashSet::new();

    for change in &diff.changes {
        if matches!(change.change, ChangeKind::Removed) {
            continue;
        }
        let Some(node_id) = change.node_id else {
            continue;
        };
        let Some(subtree) = find_node_by_id(&parsed.root, node_id) else {
            continue;
        };
        // CACHE-202 reports minimal changed roots. A callee rename
        // (`helper_safe` → `system`) surfaces as an identifier leaf, so lift
        // to the enclosing call/func before pattern-querying.
        let scan_root = enclosing_sink_node(&parsed.root, subtree).unwrap_or(subtree);
        if !scanned_roots.insert(scan_root.id) {
            continue;
        }
        roots_considered += 1;
        scanned += collect_findings(parsed, source, scan_root, change, &mut findings);
    }

    let skipped_estimate = estimate_skipped_unchanged(&parsed.root, &diff.unchanged_subtree_roots);
    let elapsed_us = started.elapsed().as_micros() as u64;
    span.record("findings_count", findings.len());
    span.record("changed_node_count", scanned);
    span.record("elapsed_us", elapsed_us);
    if let Some(id) = span.id() {
        span.record("span_id", tracing::field::display(format_args!("{id:?}")));
    }

    SastScanReport {
        path: parsed.path.clone(),
        findings,
        stats: SastScanStats {
            scanned_node_count: scanned,
            skipped_unchanged_node_estimate: skipped_estimate,
            changed_subtree_roots: roots_considered,
            unchanged_subtree_roots: diff.unchanged_subtree_roots.len(),
            elapsed_us,
        },
        unchanged: diff.is_unchanged(),
        was_cached: diff.was_cached,
        content_change: diff.is_content_change(),
        cold_cache: diff.is_cold_cache(),
    }
}

/// Convenience wrapper used by unit tests that already hold a [`CacheDiff`].
pub fn scan_parse_diff(parsed: &ParseResult, source: &str, diff: &CacheDiff) -> SastScanReport {
    scan_changed_subtrees(parsed, source, diff)
}

fn collect_findings(
    parsed: &ParseResult,
    source: &str,
    node: &AstNode,
    change: &ChangedSubtree,
    out: &mut Vec<SastFinding>,
) -> usize {
    let mut walked = 1usize;
    maybe_emit(parsed, source, node, change, out);
    for child in &node.children {
        walked += collect_findings(parsed, source, child, change, out);
    }
    walked
}

fn maybe_emit(
    parsed: &ParseResult,
    source: &str,
    node: &AstNode,
    change: &ChangedSubtree,
    out: &mut Vec<SastFinding>,
) {
    let op = classify_kind(&node.kind);
    // Prefer call sites for classic sink APIs; function/decl names are only
    // consulted for raw-SQL helper identities (e.g. RawSQLExecution).
    if !matches!(op, Some(IntentOp::Call | IntentOp::Func | IntentOp::Decl)) {
        return;
    }
    let Some(name) = first_identifier_name(node, source) else {
        return;
    };
    let Some(rule) = match_rule(&name, default_rules()) else {
        return;
    };
    if matches!(op, Some(IntentOp::Func | IntentOp::Decl)) && rule.id != "raw-sql" {
        return;
    }

    if out
        .iter()
        .any(|f| f.node_id == node.id && f.rule_id == rule.id)
    {
        return;
    }

    out.push(SastFinding {
        rule_id: rule.id.to_string(),
        severity: rule.severity,
        message: format!("{}: {} (`{}`)", rule.name, rule.short_description, name),
        path: parsed.path.clone(),
        matched_name: name,
        node_id: node.id,
        node_hash: node.hash.clone(),
        start_byte: node.start_byte,
        end_byte: node.end_byte,
        start_row: node.start_row,
        start_column: node.start_column,
        end_row: node.end_row,
        end_column: node.end_column,
        change_kind: change_kind_str(change.change).to_string(),
        changed_subtree_root_id: change.node_id,
    });
}

fn change_kind_str(kind: ChangeKind) -> &'static str {
    match kind {
        ChangeKind::Modified => "modified",
        ChangeKind::Added => "added",
        ChangeKind::Removed => "removed",
    }
}

fn find_node_by_id(node: &AstNode, id: u64) -> Option<&AstNode> {
    if node.id == id {
        return Some(node);
    }
    for child in &node.children {
        if let Some(found) = find_node_by_id(child, id) {
            return Some(found);
        }
    }
    None
}

/// Climb from `node` to the nearest enclosing call / function / decl sink.
fn enclosing_sink_node<'a>(root: &'a AstNode, node: &AstNode) -> Option<&'a AstNode> {
    let mut best: Option<&AstNode> = None;
    let mut stack: Vec<&AstNode> = vec![root];
    while let Some(current) = stack.pop() {
        if current.start_byte <= node.start_byte
            && current.end_byte >= node.end_byte
            && matches!(
                classify_kind(&current.kind),
                Some(IntentOp::Call | IntentOp::Func | IntentOp::Decl)
            )
        {
            // Prefer the innermost enclosing sink.
            let tighter = match best {
                None => true,
                Some(prev) => {
                    (current.end_byte - current.start_byte) < (prev.end_byte - prev.start_byte)
                }
            };
            if tighter {
                best = Some(current);
            }
        }
        for child in &current.children {
            stack.push(child);
        }
    }
    best
}

fn first_identifier_name(node: &AstNode, source: &str) -> Option<String> {
    if is_identifier_kind(&node.kind) {
        return leaf_text(source, node).map(str::to_owned);
    }
    for child in &node.children {
        if let Some(name) = first_identifier_name(child, source) {
            return Some(name);
        }
    }
    None
}

fn is_identifier_kind(kind: &str) -> bool {
    matches!(
        kind,
        "identifier"
            | "type_identifier"
            | "name"
            | "field_identifier"
            | "property_identifier"
            | "scoped_identifier"
    )
}

fn estimate_skipped_unchanged(root: &AstNode, unchanged_roots: &[u64]) -> usize {
    let set: HashSet<u64> = unchanged_roots.iter().copied().collect();
    let mut total = 0usize;
    for id in set {
        if let Some(node) = find_node_by_id(root, id) {
            total += count_nodes(node);
        }
    }
    total
}

fn count_nodes(node: &AstNode) -> usize {
    1 + node.children.iter().map(count_nodes).sum::<usize>()
}

#[cfg(test)]
mod tests {
    use super::*;
    use symbotree_cache::{diff_parse_results, AstCache, HashMode};
    use symbotree_core::Language;
    use symbotree_parser::parse_source;

    const BASELINE: &str = r#"
#include <stdlib.h>

int helper_safe(int x) {
    return x + 1;
}

int run_job(const char *cmd) {
    (void)cmd;
    return helper_safe(0);
}
"#;

    const VULN: &str = r#"
#include <stdlib.h>

int helper_safe(int x) {
    return x + 1;
}

int run_job(const char *cmd) {
    return system(cmd);
}
"#;

    #[test]
    fn flags_system_only_inside_changed_function() {
        let base = parse_source("unsafe_exec.c", BASELINE, Language::Cpp).unwrap();
        let current = parse_source("unsafe_exec.c", VULN, Language::Cpp).unwrap();
        let mut cache = AstCache::open_in_memory().unwrap();
        cache.upsert_parse(&base).unwrap();
        let diff = cache.diff_parse_with(&current, HashMode::Content).unwrap();

        assert!(!diff.is_unchanged());
        assert!(
            !diff.unchanged_subtree_roots.is_empty(),
            "helper_safe sibling must remain cached"
        );

        let report = scan_changed_subtrees(&current, VULN, &diff);
        assert!(
            report.findings.iter().any(|f| f.matched_name == "system"),
            "expected system() finding, got {:?}",
            report.findings
        );
        assert!(
            report.stats.skipped_unchanged_node_estimate > 0,
            "unmodified siblings must be skipped"
        );
        assert!(
            report.stats.scanned_node_count < current.node_count,
            "must not walk the whole file when siblings are cached"
        );
        // Finding line should land on the system() call (0-based row).
        let finding = report
            .findings
            .iter()
            .find(|f| f.matched_name == "system")
            .unwrap();
        let line = VULN.lines().nth(finding.start_row).unwrap_or("");
        assert!(
            line.contains("system"),
            "annotation line `{}` should contain system()",
            line
        );
    }

    #[test]
    fn formatting_only_change_yields_no_findings_under_structural_mode() {
        let a = parse_source("file.c", BASELINE, Language::Cpp).unwrap();
        let spaced = BASELINE.replace("return x + 1;", "return x  +  1;");
        let b = parse_source("file.c", &spaced, Language::Cpp).unwrap();
        let diff = diff_parse_results(&a, &b, HashMode::Structural);
        let report = scan_changed_subtrees(&b, &spaced, &diff);
        assert!(diff.is_unchanged() || report.findings.is_empty());
    }
}
