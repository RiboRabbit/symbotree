//! Surgical AST vulnerability remediation (SECURITY-802).
//!
//! Links CI-1003 / SECURITY-801 SAST sink findings to Local AST Surgery
//! Decoder intents: each finding becomes a Protocol Buffer–shaped
//! [`SurgeryIntent`] against a [`NodeHash`] target (never raw LLM syntax).
//! Symbolic `replacement_kind` values (`parameterized_query`, `secure_copy`,
//! …) drive deterministic local codegen.

use crate::rules::{default_rules, match_rule};
use crate::scan::SastFinding;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::time::Instant;
use symbotree_core::{leaf_text, AstNode, ParseResult, SurgeryIntent, SurgeryOp};
use symbotree_stream::{classify_kind, IntentOp};
use tracing::info_span;

/// Map a CI-1003 / SECURITY-801 rule id onto a DECODER-501 symbolic
/// `replacement_kind`. Returns `None` when the rule is not auto-patchable.
pub fn remediation_kind_for_rule(rule_id: &str) -> Option<&'static str> {
    match rule_id {
        "raw-sql" => Some("parameterized_query"),
        "unsafe-strcpy" | "unsanitized-copy" | "unsafe-sprintf" => Some("secure_copy"),
        "cmd-injection" | "eval-exec" => Some("secure_node"),
        _ => None,
    }
}

/// One finding paired with the structural intent that remediates it.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RemediationPlan {
    pub finding: SastFinding,
    pub intent: SurgeryIntent,
    pub replacement_kind: String,
    /// True when the Call finding was lifted to an enclosing function_definition
    /// so Replace rewrites the wrapper rather than a bare callee token.
    pub lifted_to_enclosing_function: bool,
}

/// End-to-end surgical patch report for one source file.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VulnPatchPlan {
    pub path: String,
    pub findings_before: Vec<SastFinding>,
    pub plans: Vec<RemediationPlan>,
    pub intents: Vec<SurgeryIntent>,
    pub skipped_unmapped: usize,
    pub elapsed_us: u64,
}

/// Full-file vulnerability scan using CI-1003 [`default_rules`].
///
/// Unlike differential [`crate::scan_changed_subtrees`], this walks the entire
/// AST so SECURITY-802 can remediate a known-vulnerable fixture without a
/// baseline. When `content_aware` is set, name-only raw-SQL helpers that already
/// use parameterized/`execute_sql_bound` patterns are treated as cleared.
pub fn scan_all_vulnerabilities(
    parsed: &ParseResult,
    source: &str,
    content_aware: bool,
) -> Vec<SastFinding> {
    let mut findings = Vec::new();
    walk_emit(
        parsed,
        source,
        &parsed.root,
        content_aware,
        &mut findings,
        &mut HashSet::new(),
    );
    findings
}

/// Build structural SurgeryIntents from SAST findings (NodeHash targets only).
pub fn plan_remediations(parsed: &ParseResult, source: &str) -> VulnPatchPlan {
    let span = info_span!(
        "vuln_patch_plan",
        path = parsed.path.as_str(),
        findings = tracing::field::Empty,
        intents = tracing::field::Empty,
        elapsed_us = tracing::field::Empty,
    );
    let _guard = span.enter();
    let started = Instant::now();

    let findings = scan_all_vulnerabilities(parsed, source, false);
    let mut plans = Vec::new();
    let mut skipped_unmapped = 0usize;
    // Dedupe by concrete span (not structural H_node alone): identically-shaped
    // wrappers can collide on H_node; SECURITY-802 still needs one Replace each.
    let mut seen_spans: HashSet<(usize, usize)> = HashSet::new();
    let mut seen_structural: HashSet<String> = HashSet::new();

    for finding in &findings {
        let Some(kind) = remediation_kind_for_rule(&finding.rule_id) else {
            skipped_unmapped += 1;
            continue;
        };
        if !is_patchable_finding(parsed, source, finding) {
            skipped_unmapped += 1;
            continue;
        }
        let Some((target_node, lifted)) = resolve_surgery_target(parsed, source, finding) else {
            skipped_unmapped += 1;
            continue;
        };
        let span_key = (target_node.start_byte, target_node.end_byte);
        if !seen_spans.insert(span_key) {
            continue;
        }
        // Decoder localizes by structural H_node (first DFS win). When two
        // patchable wrappers still collide on H_node, keep the first and skip
        // the duplicate rather than double-applying the same span.
        if !seen_structural.insert(target_node.hash.as_str().to_string()) {
            skipped_unmapped += 1;
            continue;
        }
        let intent = SurgeryIntent {
            target_hash: target_node.hash.clone(),
            operation: SurgeryOp::Replace {
                replacement_kind: kind.to_string(),
            },
            rationale: format!(
                "SECURITY-802 remediate {} (`{}`) → {}",
                finding.rule_id, finding.matched_name, kind
            ),
        };
        plans.push(RemediationPlan {
            finding: finding.clone(),
            intent: intent.clone(),
            replacement_kind: kind.to_string(),
            lifted_to_enclosing_function: lifted,
        });
    }

    // Apply deepest (largest start_byte) first so earlier splices do not shift
    // later NodeHash localizations incorrectly when callers apply sequentially
    // without re-parse — decoder topo-sorts as well, but keep plan stable.
    plans.sort_by(|a, b| {
        b.finding
            .start_byte
            .cmp(&a.finding.start_byte)
            .then_with(|| a.finding.node_id.cmp(&b.finding.node_id))
    });

    let intents: Vec<SurgeryIntent> = plans.iter().map(|p| p.intent.clone()).collect();
    let elapsed_us = started.elapsed().as_micros() as u64;
    span.record("findings", findings.len());
    span.record("intents", intents.len());
    span.record("elapsed_us", elapsed_us);

    VulnPatchPlan {
        path: parsed.path.clone(),
        findings_before: findings,
        plans,
        intents,
        skipped_unmapped,
        elapsed_us,
    }
}

/// True when a content-aware re-scan of `source` reports zero patchable vulns.
pub fn vulnerability_scan_cleared(parsed: &ParseResult, source: &str) -> bool {
    scan_all_vulnerabilities(parsed, source, true).is_empty()
}

/// True when a finding still represents a vulnerable site worth patching.
fn is_patchable_finding(parsed: &ParseResult, source: &str, finding: &SastFinding) -> bool {
    let Some(node) = find_node_by_id(&parsed.root, finding.node_id) else {
        return false;
    };
    let op = classify_kind(&node.kind);
    // raw-sql: only patch function definitions that still embed vulnerable
    // concatenation. Skip forward declarations, safe stubs (execute_sql), and
    // call sites (the definition Replace is sufficient).
    if finding.rule_id == "raw-sql" {
        if !matches!(op, Some(IntentOp::Func | IntentOp::Decl)) {
            return false;
        }
        if !has_function_body(node) {
            return false;
        }
        return !is_already_remediated("raw-sql", node, source);
    }
    // Buffer / cmd sinks: call sites only (names on Func are ignored by scan).
    if matches!(op, Some(IntentOp::Call)) {
        return !is_already_remediated(&finding.rule_id, node, source);
    }
    false
}

/// Resolve the AST node that surgery should target for a finding.
///
/// Call-site sinks (strcpy, memcpy, …) lift to the enclosing
/// `function_definition` when present so Replace rewrites the wrapper with a
/// secure symbolic implementation while preserving its signature. Never lift
/// into `main` — that would replace the whole program entrypoint.
fn resolve_surgery_target<'a>(
    parsed: &'a ParseResult,
    source: &str,
    finding: &SastFinding,
) -> Option<(&'a AstNode, bool)> {
    let node = find_node_by_id(&parsed.root, finding.node_id)?;
    let op = classify_kind(&node.kind);
    if matches!(op, Some(IntentOp::Call)) {
        if let Some(enclosing) = enclosing_function(&parsed.root, node) {
            if enclosing.id != parsed.root.id && !is_main_function(enclosing, source) {
                return Some((enclosing, true));
            }
        }
        // Fall back to the call node itself when lifting is unsafe.
        return Some((node, false));
    }
    Some((node, false))
}

fn has_function_body(node: &AstNode) -> bool {
    node.children
        .iter()
        .any(|c| matches!(c.kind.as_str(), "compound_statement" | "block" | "body"))
}

fn is_main_function(node: &AstNode, source: &str) -> bool {
    first_identifier_name(node, source).as_deref() == Some("main")
}

fn walk_emit(
    parsed: &ParseResult,
    source: &str,
    node: &AstNode,
    content_aware: bool,
    out: &mut Vec<SastFinding>,
    seen: &mut HashSet<(u64, String)>,
) {
    maybe_emit_finding(parsed, source, node, content_aware, out, seen);
    for child in &node.children {
        walk_emit(parsed, source, child, content_aware, out, seen);
    }
}

fn maybe_emit_finding(
    parsed: &ParseResult,
    source: &str,
    node: &AstNode,
    content_aware: bool,
    out: &mut Vec<SastFinding>,
    seen: &mut HashSet<(u64, String)>,
) {
    let op = classify_kind(&node.kind);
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
    if !seen.insert((node.id, rule.id.to_string())) {
        return;
    }
    if content_aware {
        // Post-patch clear check: only residual *vulnerable* sites count.
        // Name-stable wrappers (RawSQLExecution call sites, execute_sql stubs,
        // forward declarations) are ignored once concatenation / overflow
        // callees are gone.
        if rule.id == "raw-sql" {
            if !matches!(op, Some(IntentOp::Func | IntentOp::Decl)) || !has_function_body(node) {
                return;
            }
            if !is_vulnerable_raw_sql(node, source) {
                return;
            }
        } else if is_already_remediated(rule.id, node, source) {
            return;
        }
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
        change_kind: "present".into(),
        changed_subtree_root_id: Some(node.id),
    });
}

/// Content-aware clear check: name-stable wrappers that already embed the
/// secure symbolic pattern are not re-flagged after surgery.
fn is_already_remediated(rule_id: &str, node: &AstNode, source: &str) -> bool {
    let span = match source.get(node.start_byte..node.end_byte) {
        Some(s) => s,
        None => return false,
    };
    match rule_id {
        "raw-sql" => !is_vulnerable_raw_sql(node, source),
        "unsafe-strcpy" | "unsanitized-copy" | "unsafe-sprintf" => {
            !span.contains("strcpy(")
                && !span.contains("strcat(")
                && !span.contains("gets(")
                && !span.contains("sprintf(")
                && !span.contains("memcpy(")
        }
        "cmd-injection" | "eval-exec" => {
            !span.contains("system(")
                && !span.contains("popen(")
                && !span.contains("exec(")
                && !span.contains("eval(")
        }
        _ => false,
    }
}

/// True when a raw-sql function body still performs unsanitized concatenation.
fn is_vulnerable_raw_sql(node: &AstNode, source: &str) -> bool {
    let Some(span) = source.get(node.start_byte..node.end_byte) else {
        return false;
    };
    if !has_function_body(node) {
        return false;
    }
    let has_concat = span.contains("snprintf")
        || span.contains("sprintf")
        || span.contains("%s")
        || span.contains("\"SELECT") && span.contains("+");
    let parameterized = (span.contains("id=?") || span.contains("prepareStatement"))
        && (span.contains("execute_sql_bound")
            || span.contains("PreparedStatement")
            || span.contains("executeSQLBound"));
    has_concat && !parameterized
}

fn enclosing_function<'a>(root: &'a AstNode, node: &AstNode) -> Option<&'a AstNode> {
    let mut best: Option<&AstNode> = None;
    let mut stack: Vec<&AstNode> = vec![root];
    while let Some(current) = stack.pop() {
        if current.start_byte <= node.start_byte
            && current.end_byte >= node.end_byte
            && is_function_kind(&current.kind)
        {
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

fn is_function_kind(kind: &str) -> bool {
    matches!(
        kind,
        "function_definition"
            | "function_declaration"
            | "method_declaration"
            | "method_definition"
            | "function_item"
    )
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

#[cfg(test)]
mod tests {
    use super::*;
    use symbotree_core::Language;
    use symbotree_parser::parse_source;

    const FIXTURE: &str = r#"
#include <stdio.h>
#include <string.h>
#include <stdlib.h>

/* keep-me: surrounding comment before SQL */
int execute_sql(const char *q);
int execute_sql_bound(const char *q, const char *param);

int RawSQLExecution(const char *user_id) {
    char query[256];
    snprintf(query, sizeof(query), "SELECT * FROM users WHERE id=%s", user_id);
    return execute_sql(query);
}

/* keep-me: surrounding comment before strcpy */
char* UnsafeStrCopy(char* dst, const char* src) {
    strcpy(dst, src);
    return dst;
}

char* UnsafeStrCat(char* dst, const char* src) {
    if (dst == 0) {
        return dst;
    }
    strcat(dst, src);
    return dst;
}

int UnsafeBufferSprintf(char* dst, const char* src) {
    sprintf(dst, "%s", src);
    return 0;
}

void* UnsafeUserCopy(void* dst, const void* src, size_t n) {
    if (n == 0) {
        return dst;
    }
    return memcpy(dst, src, n);
}

int execute_sql(const char *q) { (void)q; return 0; }
int execute_sql_bound(const char *q, const char *param) {
    (void)q; (void)param; return 0;
}

int main(void) {
    char buf[64];
    (void)UnsafeStrCopy(buf, "x");
    (void)UnsafeStrCat(buf, "y");
    (void)UnsafeBufferSprintf(buf, "z");
    (void)UnsafeUserCopy(buf, "w", 1);
    return RawSQLExecution("1");
}
"#;

    #[test]
    fn scans_five_injection_style_sites() {
        let parsed = parse_source("injection_suite.c", FIXTURE, Language::Cpp).unwrap();
        let findings = scan_all_vulnerabilities(&parsed, FIXTURE, false);
        assert!(
            findings.len() >= 5,
            "expected ≥5 vulns, got {}: {:?}",
            findings.len(),
            findings
                .iter()
                .map(|f| (&f.rule_id, &f.matched_name))
                .collect::<Vec<_>>()
        );
        assert!(findings.iter().any(|f| f.rule_id == "raw-sql"));
        assert!(findings.iter().any(|f| f.matched_name == "strcpy"));
        assert!(findings.iter().any(|f| f.matched_name == "memcpy"));
    }

    #[test]
    fn plans_sql_and_buffer_structural_intents() {
        let parsed = parse_source("injection_suite.c", FIXTURE, Language::Cpp).unwrap();
        let plan = plan_remediations(&parsed, FIXTURE);
        assert!(plan.intents.len() >= 2);
        assert!(plan
            .plans
            .iter()
            .any(|p| p.replacement_kind == "parameterized_query"));
        assert!(plan
            .plans
            .iter()
            .any(|p| p.replacement_kind == "secure_copy"));
        for intent in &plan.intents {
            assert_eq!(intent.target_hash.as_str().len(), 64);
            match &intent.operation {
                SurgeryOp::Replace { replacement_kind } => {
                    assert!(
                        replacement_kind == "parameterized_query"
                            || replacement_kind == "secure_copy"
                            || replacement_kind == "secure_node"
                    );
                }
                other => panic!("expected Replace, got {other:?}"),
            }
            // Never embed raw syntax in the structural contract.
            assert!(!intent.rationale.contains("strcpy("));
            assert!(!intent.rationale.contains("SELECT "));
        }
    }

    #[test]
    fn content_aware_clears_parameterized_raw_sql() {
        let secure = FIXTURE.replace(
            r#"int RawSQLExecution(const char *user_id) {
    char query[256];
    snprintf(query, sizeof(query), "SELECT * FROM users WHERE id=%s", user_id);
    return execute_sql(query);
}"#,
            r#"int RawSQLExecution(const char *user_id) {
    const char *query = "SELECT * FROM users WHERE id=?";
    return execute_sql_bound(query, user_id);
}"#,
        );
        let parsed = parse_source("injection_suite.c", &secure, Language::Cpp).unwrap();
        let findings = scan_all_vulnerabilities(&parsed, &secure, true);
        assert!(
            findings.iter().all(|f| f.rule_id != "raw-sql"),
            "parameterized RawSQLExecution must clear content-aware raw-sql: {:?}",
            findings
        );
    }
}
