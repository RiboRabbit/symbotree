//! Automated USDT NOP injection for JIT runtimes (INSTRUMENT-603).
//!
//! bpftime's physical-address attachments break under JIT / GC languages
//! (Java, Node.js) where instruction pointers shift. This module extends
//! Local AST Surgery to:
//!
//! 1. Identify high-risk AST nodes inside JIT-targeted sources.
//! 2. Inject User Statically-Defined Tracing (USDT) **NOP** statements into
//!    those nodes *before* local compilation — markers add zero structural
//!    logic (empty helper / short-circuit no-op).
//! 3. Emit stable `provider:name` anchors that bpftime attaches to instead of
//!    shifting VAs.

use crate::surgery::SurgeryError;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use symbotree_cache::AstCache;
use symbotree_core::{AstNode, Language, NodeHash, ParseResult};
use symbotree_instrument::{
    classify_risk_name, discover_high_risk_targets, HighRiskKind, ProbeTarget,
};
use symbotree_parser::parse_source;

/// USDT provider registered for Symbotree instrumentation.
pub const USDT_PROVIDER: &str = "symbotree";

/// Prefix embedded in injected source so markers remain recoverable after
/// formatting-preserving splices.
pub const USDT_MARKER_PREFIX: &str = "SYMBOTREE_USDT";

/// Languages whose runtimes JIT-compile / GC-move code such that physical
/// probe addresses are unstable.
pub fn is_jit_language(language: Language) -> bool {
    matches!(language, Language::Java | Language::Javascript)
}

/// One static USDT anchor linked to an AST \(H_{node}\).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UsdtMarker {
    pub provider: String,
    pub name: String,
    /// Canonical `provider:name` attach key (stable across GC / JIT moves).
    pub attach_key: String,
    pub node_hash: NodeHash,
    pub path: String,
    pub node_id: u64,
    pub risk_kind: String,
    pub language: String,
    /// Byte offset where the NOP was inserted in the modified source.
    pub insert_byte: usize,
}

/// Report from an automated USDT NOP injection pass.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UsdtInjectReport {
    pub path: String,
    pub language: String,
    pub original_source: String,
    pub modified_source: String,
    pub markers: Vec<UsdtMarker>,
    pub targets_considered: usize,
    pub reparsed_ok: bool,
    /// True when the injection only added USDT NOP anchors (no control-flow /
    /// return-value / data-flow logic changes beyond the empty NOP helper).
    pub zero_logic_change: bool,
    pub node_count_before: usize,
    pub node_count_after: usize,
}

/// Build a stable USDT probe name from risk kind + node hash.
pub fn usdt_probe_name(risk_kind: &str, node_hash: &NodeHash) -> String {
    let short = node_hash.0.get(..12).unwrap_or(node_hash.0.as_str());
    format!("{risk_kind}_{short}")
}

/// Canonical attach key used by bpftime instead of a physical IP.
pub fn usdt_attach_key(provider: &str, name: &str) -> String {
    format!("{provider}:{name}")
}

/// Emit a language-specific USDT NOP fragment.
///
/// The fragment is a semantic no-op: Java calls an empty static helper; JS
/// evaluates a short-circuiting no-op that records the marker string for the
/// userspace attach agent.
pub fn emit_usdt_nop(
    language: Language,
    provider: &str,
    name: &str,
) -> Result<String, SurgeryError> {
    let key = usdt_attach_key(provider, name);
    match language {
        Language::Java => Ok(format!(
            "SymbotreeUsdt.nop(\"{provider}\", \"{name}\"); /* {USDT_MARKER_PREFIX}:{key} */"
        )),
        Language::Javascript => Ok(format!(
            "(typeof globalThis.__symbotree_usdt_nop===\"function\"?globalThis.__symbotree_usdt_nop(\"{provider}\",\"{name}\"):void 0); /* {USDT_MARKER_PREFIX}:{key} */"
        )),
        other => Err(SurgeryError::Codegen(format!(
            "USDT NOP injection is only defined for JIT languages (java/javascript); got {}",
            other.as_str()
        ))),
    }
}

/// Java helper class source that ships beside JIT fixtures. The `nop` body is
/// intentionally empty so markers add zero structural logic.
pub fn java_usdt_helper_source() -> &'static str {
    r#"/** INSTRUMENT-603 USDT NOP helper — empty body, stable attach by name. */
final class SymbotreeUsdt {
    private SymbotreeUsdt() {}
    static void nop(String provider, String name) {
        // USDT / bpftime attaches to provider:name; no application logic.
    }
}
"#
}

/// Identify high-risk probe targets inside a JIT-language translation unit.
pub fn identify_jit_high_risk_targets(
    parsed: &ParseResult,
    cache: &AstCache,
    source: &str,
) -> Result<Vec<ProbeTarget>, SurgeryError> {
    if !is_jit_language(parsed.language) {
        return Err(SurgeryError::Codegen(format!(
            "USDT high-risk identification requires a JIT language; got {}",
            parsed.language.as_str()
        )));
    }
    let discovery = discover_high_risk_targets(parsed, cache, Some(source))
        .map_err(|err| SurgeryError::Cache(anyhow::anyhow!(err.to_string())))?;
    Ok(discovery.targets)
}

/// Parse + upsert + identify high-risk JIT targets from a source path.
pub fn identify_jit_high_risk_from_source(
    cache: &mut AstCache,
    path: &str,
    source: &str,
    language: Language,
) -> Result<(ParseResult, Vec<ProbeTarget>), SurgeryError> {
    if !is_jit_language(language) {
        return Err(SurgeryError::Codegen(format!(
            "USDT high-risk identification requires a JIT language; got {}",
            language.as_str()
        )));
    }
    let parsed = parse_source(path, source, language)
        .map_err(|err| SurgeryError::Reparse(err.to_string()))?;
    cache.upsert_parse(&parsed).map_err(SurgeryError::Cache)?;
    let targets = identify_jit_high_risk_targets(&parsed, cache, source)?;
    Ok((parsed, targets))
}

/// Inject USDT NOP markers into high-risk AST nodes prior to local compilation.
pub fn inject_usdt_nops(
    path: &str,
    source: &str,
    language: Language,
    targets: &[ProbeTarget],
) -> Result<UsdtInjectReport, SurgeryError> {
    if !is_jit_language(language) {
        return Err(SurgeryError::Codegen(format!(
            "USDT NOP injection requires a JIT language; got {}",
            language.as_str()
        )));
    }
    let parsed = parse_source(path, source, language)
        .map_err(|err| SurgeryError::Reparse(err.to_string()))?;
    let node_count_before = parsed.node_count;

    // Prefer function / method definitions over nested call expressions so
    // each high-risk site gets a single body-level USDT NOP.
    let mut ordered: Vec<&ProbeTarget> = targets.iter().collect();
    ordered.sort_by_key(|t| {
        let is_def = t.kind.contains("declaration")
            || t.kind.contains("definition")
            || t.kind == "function"
            || t.kind == "method_definition";
        (!is_def, t.start_byte)
    });

    let mut chosen: Vec<&ProbeTarget> = Vec::new();
    let mut seen_hash = HashSet::new();
    let mut seen_symbol = HashSet::new();
    for target in ordered {
        if classify_risk_name(&target.symbol).is_none()
            && !matches!(
                target.risk_kind,
                HighRiskKind::MemoryAllocation
                    | HighRiskKind::DatabaseQuery
                    | HighRiskKind::CryptoOperation
            )
        {
            continue;
        }
        if !seen_hash.insert(target.node_hash.0.clone()) {
            continue;
        }
        // One marker per high-risk symbol name (definition wins via sort).
        if !target.symbol.is_empty() && !seen_symbol.insert(target.symbol.clone()) {
            continue;
        }
        chosen.push(target);
    }

    // Plan insertions at the start of each target's executable body (or just
    // before a call expression) so the NOP sits on the high-risk AST node.
    let mut insertions: Vec<(usize, UsdtMarker, String)> = Vec::new();
    for target in chosen {
        let Some(node) = find_node_by_id(&parsed.root, target.node_id)
            .or_else(|| find_node_by_hash(&parsed.root, &target.node_hash))
        else {
            continue;
        };
        let Some(insert_at) = nop_insert_byte(source, node) else {
            continue;
        };
        let name = usdt_probe_name(target.risk_kind.as_str(), &target.node_hash);
        let fragment = emit_usdt_nop(language, USDT_PROVIDER, &name)?;
        let marker = UsdtMarker {
            provider: USDT_PROVIDER.into(),
            name: name.clone(),
            attach_key: usdt_attach_key(USDT_PROVIDER, &name),
            node_hash: target.node_hash.clone(),
            path: path.to_string(),
            node_id: target.node_id,
            risk_kind: target.risk_kind.as_str().to_string(),
            language: language.as_str().to_string(),
            insert_byte: insert_at,
        };
        // Indent-aware: place NOP on its own line inside the body.
        let indented = indent_fragment(source, insert_at, &fragment, language);
        insertions.push((insert_at, marker, indented));
    }

    if insertions.is_empty() {
        return Err(SurgeryError::Codegen(
            "no high-risk JIT sites available for USDT NOP injection".into(),
        ));
    }

    insertions.sort_by_key(|b| std::cmp::Reverse(b.0));
    let mut bytes = source.as_bytes().to_vec();
    let mut markers = Vec::with_capacity(insertions.len());
    for (at, marker, text) in insertions {
        bytes.splice(at..at, text.as_bytes().iter().copied());
        markers.push(marker);
    }
    markers.reverse(); // restore source order
                       // Recompute insert_byte against final buffer is unnecessary for attach;
                       // keep planned offsets relative to the original for diagnostics.
    let mut modified = String::from_utf8(bytes).map_err(|err| {
        SurgeryError::Reparse(format!("USDT injection produced non-UTF8 source: {err}"))
    })?;

    // Ensure the Java helper class is present so the NOP call type-checks.
    if language == Language::Java && !modified.contains("class SymbotreeUsdt") {
        modified.push('\n');
        modified.push_str(java_usdt_helper_source());
    }

    let reparsed = parse_source(path, &modified, language)
        .map_err(|err| SurgeryError::Reparse(err.to_string()))?;

    // Zero-logic check: every injected marker is a USDT NOP comment/call and
    // no high-risk symbol was renamed or removed from the source text.
    let zero_logic_change = markers.iter().all(|m| {
        modified.contains(&format!("{USDT_MARKER_PREFIX}:{}", m.attach_key))
            && modified.contains(&m.name)
    }) && targets
        .iter()
        .all(|t| t.symbol.is_empty() || source.contains(&t.symbol) && modified.contains(&t.symbol));

    Ok(UsdtInjectReport {
        path: path.to_string(),
        language: language.as_str().to_string(),
        original_source: source.to_string(),
        modified_source: modified,
        markers,
        targets_considered: targets.len(),
        reparsed_ok: true,
        zero_logic_change,
        node_count_before,
        node_count_after: reparsed.node_count,
    })
}

/// End-to-end: identify high-risk JIT nodes and inject USDT NOPs.
pub fn inject_usdt_nops_for_jit_source(
    cache: &mut AstCache,
    path: &str,
    source: &str,
    language: Language,
) -> Result<UsdtInjectReport, SurgeryError> {
    let (_parsed, targets) = identify_jit_high_risk_from_source(cache, path, source, language)?;
    inject_usdt_nops(path, source, language, &targets)
}

/// Scan modified source for embedded USDT marker comments (attach recovery).
pub fn extract_usdt_markers_from_source(path: &str, source: &str) -> Vec<(String, String)> {
    let needle = format!("{USDT_MARKER_PREFIX}:");
    let mut out = Vec::new();
    for (idx, _) in source.match_indices(&needle) {
        let rest = &source[idx + needle.len()..];
        let key: String = rest
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == ':' || *c == '_')
            .collect();
        if let Some((provider, name)) = key.split_once(':') {
            if !provider.is_empty() && !name.is_empty() {
                out.push((path.to_string(), usdt_attach_key(provider, name)));
            }
        }
    }
    out
}

fn find_node_by_id(node: &AstNode, node_id: u64) -> Option<&AstNode> {
    if node.id == node_id {
        return Some(node);
    }
    for child in &node.children {
        if let Some(hit) = find_node_by_id(child, node_id) {
            return Some(hit);
        }
    }
    None
}

fn find_node_by_hash<'a>(node: &'a AstNode, hash: &NodeHash) -> Option<&'a AstNode> {
    if &node.hash == hash {
        return Some(node);
    }
    for child in &node.children {
        if let Some(hit) = find_node_by_hash(child, hash) {
            return Some(hit);
        }
    }
    None
}

/// Prefer inserting after the opening `{` of a method/function body; fall back
/// to the start of a call expression's statement line.
fn nop_insert_byte(source: &str, node: &AstNode) -> Option<usize> {
    if let Some(block) = find_child_kind(node, &["block", "statement_block", "compound_statement"])
    {
        let start = block.start_byte;
        if start < source.len() && source.as_bytes()[start] == b'{' {
            return Some(next_content_offset(source, start + 1));
        }
        return Some(next_content_offset(source, start));
    }
    // Call / invocation: insert at the beginning of the line containing the call.
    Some(line_start(source, node.start_byte))
}

fn find_child_kind<'a>(node: &'a AstNode, kinds: &[&str]) -> Option<&'a AstNode> {
    for child in &node.children {
        if kinds.iter().any(|k| child.kind == *k) {
            return Some(child);
        }
        if let Some(hit) = find_child_kind(child, kinds) {
            return Some(hit);
        }
    }
    None
}

fn next_content_offset(source: &str, mut idx: usize) -> usize {
    let bytes = source.as_bytes();
    while idx < bytes.len() && (bytes[idx] == b' ' || bytes[idx] == b'\t' || bytes[idx] == b'\r') {
        idx += 1;
    }
    if idx < bytes.len() && bytes[idx] == b'\n' {
        idx += 1;
    }
    idx
}

fn line_start(source: &str, byte: usize) -> usize {
    match source[..byte.min(source.len())].rfind('\n') {
        Some(pos) => pos + 1,
        None => 0,
    }
}

fn indent_fragment(source: &str, insert_at: usize, fragment: &str, language: Language) -> String {
    let line_begin = line_start(source, insert_at);
    let indent: String = source[line_begin..insert_at]
        .chars()
        .take_while(|c| *c == ' ' || *c == '\t')
        .collect();
    // When inserting mid-line (rare), still prefix a newline for statement form.
    let needs_leading_newline = insert_at > 0
        && !source[..insert_at].ends_with('\n')
        && matches!(language, Language::Java | Language::Javascript);
    if needs_leading_newline {
        format!("\n{indent}{fragment}\n{indent}")
    } else {
        format!("{indent}{fragment}\n")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn emit_java_and_js_nops_embed_marker() {
        let java = emit_usdt_nop(Language::Java, "symbotree", "memory_allocation_abc").unwrap();
        assert!(java.contains("SymbotreeUsdt.nop"));
        assert!(java.contains(USDT_MARKER_PREFIX));
        let js = emit_usdt_nop(Language::Javascript, "symbotree", "memory_allocation_abc").unwrap();
        assert!(js.contains("__symbotree_usdt_nop"));
        assert!(js.contains(USDT_MARKER_PREFIX));
    }

    #[test]
    fn rejects_non_jit_language() {
        let err = emit_usdt_nop(Language::Cpp, "symbotree", "x").unwrap_err();
        assert!(err.to_string().contains("JIT"));
    }
}
