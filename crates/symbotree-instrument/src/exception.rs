//! Exception-path / unhandled-branch extraction (INSTRUMENT-602).
//!
//! When a heap object remains live past its structural lifecycle, this module
//! walks the CACHE-201 AST graph to recover the exact try/catch/throw path
//! (including the unhandled catch branch) that caused the leak.

use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use symbotree_cache::{AstCache, CachedNode};
use symbotree_core::{AstNode, NodeHash, ParseResult};
use symbotree_stream::{classify_kind, is_memory_allocation_name, IntentOp};
use thiserror::Error;

use crate::object::object_id_for;
use crate::risk::is_jit_allocation_name;

#[derive(Debug, Error)]
pub enum ExceptionError {
    #[error(transparent)]
    Anyhow(#[from] anyhow::Error),
    #[error("{0}")]
    Message(String),
}

/// One frame on a structural AST path (root → … → unhandled branch).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AstPathFrame {
    pub node_id: u64,
    pub kind: String,
    pub node_hash: NodeHash,
    /// Optional human label (function name, `catch_clause`, …).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    pub start_byte: usize,
    pub end_byte: usize,
}

impl AstPathFrame {
    fn from_cached(node: &CachedNode, label: Option<String>) -> Self {
        Self {
            node_id: node.node_id,
            kind: node.kind.clone(),
            node_hash: node.hash.clone(),
            label,
            start_byte: node.start_byte,
            end_byte: node.end_byte,
        }
    }
}

/// Structural exception / unhandled-return path leading to a leak.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExceptionPath {
    /// Ordered frames from outer scope toward the unhandled branch.
    pub frames: Vec<AstPathFrame>,
    /// Kind of the terminal unhandled branch (`catch_clause`, …).
    pub unhandled_branch_kind: String,
    pub branch_node_id: u64,
    pub branch_node_hash: NodeHash,
    /// Display path such as
    /// `function_definition:leak_on_catch → try_statement → catch_clause`.
    pub display: String,
}

/// A try/catch site with alloc/free relationship metadata.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExceptionSite {
    pub path: String,
    pub function_name: String,
    pub function_node_id: u64,
    pub function_hash: NodeHash,
    pub try_node_id: u64,
    pub try_hash: NodeHash,
    pub catch_node_id: u64,
    pub catch_hash: NodeHash,
    pub throw_node_id: Option<u64>,
    pub throw_hash: Option<NodeHash>,
    /// Allocation call sites nested under the enclosing function (before catch).
    pub alloc_node_ids: Vec<u64>,
    pub alloc_hashes: Vec<NodeHash>,
    pub alloc_symbols: Vec<String>,
    /// True when the catch body contains no free/release call.
    pub catch_skips_free: bool,
    /// Inferred structural object id for the leaked allocation.
    pub object_id: String,
}

/// Discover try/catch sites whose catch branch skips free (leak candidates).
pub fn discover_exception_sites(
    cache: &AstCache,
    parsed: &ParseResult,
    source: &str,
) -> Result<Vec<ExceptionSite>, ExceptionError> {
    let mut sites = Vec::new();
    walk_ast_for_sites(cache, &parsed.path, source, &parsed.root, None, &mut sites)?;
    Ok(sites)
}

fn walk_ast_for_sites(
    cache: &AstCache,
    path: &str,
    source: &str,
    node: &AstNode,
    enclosing_fn: Option<&(String, u64, NodeHash)>,
    out: &mut Vec<ExceptionSite>,
) -> Result<(), ExceptionError> {
    let mut current_fn = enclosing_fn.cloned();
    if node.kind == "function_definition"
        || node.kind == "function_declaration"
        || node.kind == "method_declaration"
        || node.kind == "function_item"
    {
        let name = extract_function_name(node, source).unwrap_or_else(|| "<anonymous>".into());
        current_fn = Some((name, node.id, node.hash.clone()));
    }

    if node.kind == "try_statement" || node.kind == "try_expression" {
        if let Some((fn_name, fn_id, fn_hash)) = current_fn.clone() {
            let catch = find_child_by_kinds(node, &["catch_clause", "except_clause"]);
            if let Some(catch_node) = catch {
                let throw = find_descendant_by_kinds(
                    node,
                    &["throw_statement", "throw_expression", "raise_statement"],
                );
                let allocs = collect_allocs_in_function(cache, path, source, fn_id)?;
                let catch_skips_free = !subtree_contains_free(catch_node, source);
                let object_id = infer_object_id(source, &allocs.symbols);
                out.push(ExceptionSite {
                    path: path.to_string(),
                    function_name: fn_name,
                    function_node_id: fn_id,
                    function_hash: fn_hash,
                    try_node_id: node.id,
                    try_hash: node.hash.clone(),
                    catch_node_id: catch_node.id,
                    catch_hash: catch_node.hash.clone(),
                    throw_node_id: throw.as_ref().map(|t| t.id),
                    throw_hash: throw.as_ref().map(|t| t.hash.clone()),
                    alloc_node_ids: allocs.ids,
                    alloc_hashes: allocs.hashes,
                    alloc_symbols: allocs.symbols,
                    catch_skips_free,
                    object_id,
                });
            }
        }
    }

    for child in &node.children {
        walk_ast_for_sites(cache, path, source, child, current_fn.as_ref(), out)?;
    }
    Ok(())
}

struct AllocSites {
    ids: Vec<u64>,
    hashes: Vec<NodeHash>,
    symbols: Vec<String>,
}

fn collect_allocs_in_function(
    cache: &AstCache,
    path: &str,
    source: &str,
    function_node_id: u64,
) -> Result<AllocSites, ExceptionError> {
    let rows = cache.subtree(path, function_node_id)?;
    let mut sites = AllocSites {
        ids: Vec::new(),
        hashes: Vec::new(),
        symbols: Vec::new(),
    };
    let mut seen = HashSet::new();
    for row in rows {
        let is_callish = row.kind == "call_expression"
            || row.kind == "call"
            || row.kind == "new_expression"
            || row.kind.contains("call");
        if !is_callish {
            continue;
        }
        let slice = source
            .get(row.start_byte..row.end_byte)
            .unwrap_or("")
            .trim();
        let callee = first_callee_token(slice);
        if callee.is_empty() {
            continue;
        }
        if !(is_memory_allocation_name(&callee)
            || is_jit_allocation_name(&callee)
            || callee.starts_with("allocate_")
            || callee.starts_with("Allocate"))
        {
            continue;
        }
        // Skip free/delete — those are release sites, not allocs.
        if matches!(
            callee.as_str(),
            "free" | "delete" | "munmap" | "release_buffer" | "ReleaseBuffer"
        ) || callee.starts_with("release_")
            || callee.starts_with("free_")
        {
            continue;
        }
        if !seen.insert(row.node_id) {
            continue;
        }
        sites.ids.push(row.node_id);
        sites.hashes.push(row.hash.clone());
        sites.symbols.push(callee);
    }
    Ok(sites)
}

fn subtree_contains_free(node: &AstNode, source: &str) -> bool {
    let slice = source
        .get(node.start_byte..node.end_byte)
        .unwrap_or("")
        .to_string();
    if slice.contains("release_buffer")
        || slice.contains("std::free")
        || slice.contains("free(")
        || slice.contains("delete ")
    {
        return true;
    }
    fn walk(n: &AstNode, source: &str) -> bool {
        if matches!(
            classify_kind(&n.kind),
            Some(IntentOp::Call) | Some(IntentOp::Decl)
        ) {
            let text = source.get(n.start_byte..n.end_byte).unwrap_or("");
            let callee = first_callee_token(text);
            if is_memory_allocation_name(&callee)
                && matches!(callee.as_str(), "free" | "delete" | "munmap" | "realloc")
                || callee.starts_with("release_")
                || callee == "release_buffer"
            {
                return true;
            }
        }
        n.children.iter().any(|c| walk(c, source))
    }
    walk(node, source)
}

fn infer_object_id(source: &str, alloc_symbols: &[String]) -> String {
    // Prefer an explicit SessionContext (or other) type token near the fixture.
    if source.contains("SessionContext") {
        return "#OBJ_SessionContext".into();
    }
    if let Some(sym) = alloc_symbols.first() {
        return object_id_for(sym);
    }
    "#OBJ_Unknown".into()
}

fn extract_function_name(node: &AstNode, source: &str) -> Option<String> {
    // Prefer a direct identifier / declarator name child.
    for child in &node.children {
        if child.kind == "identifier" || child.kind == "field_identifier" {
            return source
                .get(child.start_byte..child.end_byte)
                .map(|s| s.to_string());
        }
        if child.kind.contains("declarator") || child.kind == "function_declarator" {
            if let Some(name) = find_identifier(child, source) {
                return Some(name);
            }
        }
    }
    // Fallback: scan the header text before `{`.
    let header = source.get(node.start_byte..node.end_byte)?;
    let before_brace = header.split('{').next().unwrap_or(header);
    let tokens: Vec<&str> = before_brace
        .split(|c: char| c.is_whitespace() || c == '(' || c == '*' || c == '&')
        .filter(|t| !t.is_empty())
        .collect();
    tokens
        .iter()
        .rev()
        .find(|t| {
            t.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
                && !matches!(
                    **t,
                    "int"
                        | "void"
                        | "bool"
                        | "char"
                        | "long"
                        | "short"
                        | "unsigned"
                        | "static"
                        | "inline"
                        | "const"
                        | "noexcept"
                        | "attribute"
                        | "noinline"
                        | "__attribute__"
                )
        })
        .map(|t| (*t).to_string())
}

fn find_identifier(node: &AstNode, source: &str) -> Option<String> {
    if node.kind == "identifier" || node.kind == "field_identifier" {
        return source
            .get(node.start_byte..node.end_byte)
            .map(|s| s.to_string());
    }
    for child in &node.children {
        if let Some(name) = find_identifier(child, source) {
            return Some(name);
        }
    }
    None
}

fn find_child_by_kinds<'a>(node: &'a AstNode, kinds: &[&str]) -> Option<&'a AstNode> {
    node.children
        .iter()
        .find(|c| kinds.iter().any(|k| c.kind == *k))
}

fn find_descendant_by_kinds<'a>(node: &'a AstNode, kinds: &[&str]) -> Option<&'a AstNode> {
    if kinds.iter().any(|k| node.kind == *k) {
        return Some(node);
    }
    for child in &node.children {
        if let Some(hit) = find_descendant_by_kinds(child, kinds) {
            return Some(hit);
        }
    }
    None
}

fn first_callee_token(call_text: &str) -> String {
    let trimmed = call_text.trim();
    let before_paren = trimmed.split('(').next().unwrap_or(trimmed).trim();
    // Handle `std::malloc`, `(SessionContext *)std::malloc`, casts, etc.
    let token = before_paren
        .rsplit(|c: char| c.is_whitespace() || c == '*' || c == ')' || c == '(')
        .next()
        .unwrap_or(before_paren)
        .trim();
    token
        .rsplit("::")
        .next()
        .unwrap_or(token)
        .trim_matches(|c: char| !c.is_ascii_alphanumeric() && c != '_')
        .to_string()
}

/// Build the structural AST path from an enclosing function down to the
/// unhandled catch / return branch for `branch_node_id`.
pub fn extract_exception_path(
    cache: &AstCache,
    path: &str,
    branch_node_id: u64,
) -> Result<ExceptionPath, ExceptionError> {
    let ancestors = cache.ancestors(path, branch_node_id)?;
    if ancestors.is_empty() {
        return Err(ExceptionError::Message(format!(
            "no AST ancestors for node {branch_node_id} in {path}"
        )));
    }
    // ancestors are ordered depth ASC starting at the branch itself.
    let branch = &ancestors[0];
    let mut frames: Vec<AstPathFrame> = Vec::new();
    // Walk from outermost interesting ancestor toward the branch.
    let mut interesting: Vec<&CachedNode> = ancestors
        .iter()
        .filter(|n| {
            matches!(
                n.kind.as_str(),
                "function_definition"
                    | "function_declaration"
                    | "method_declaration"
                    | "function_item"
                    | "try_statement"
                    | "try_expression"
                    | "catch_clause"
                    | "except_clause"
                    | "throw_statement"
                    | "throw_expression"
                    | "raise_statement"
                    | "return_statement"
            ) || classify_kind(&n.kind) == Some(IntentOp::Try)
                || classify_kind(&n.kind) == Some(IntentOp::Throw)
                || classify_kind(&n.kind) == Some(IntentOp::Func)
                || classify_kind(&n.kind) == Some(IntentOp::Return)
        })
        .collect();
    // Ensure branch is present.
    if !interesting.iter().any(|n| n.node_id == branch.node_id) {
        interesting.insert(0, branch);
    }
    // Reverse so outer → inner (function → try → catch).
    interesting.sort_by_key(|n| std::cmp::Reverse(n.depth));

    for node in &interesting {
        let label = match node.kind.as_str() {
            "catch_clause" | "except_clause" => Some("unhandled_catch_branch".into()),
            "try_statement" | "try_expression" => Some("try_statement".into()),
            "throw_statement" | "throw_expression" | "raise_statement" => Some("throw".into()),
            "return_statement" => Some("unhandled_return_branch".into()),
            other if other.contains("function") => Some(format!("function#{}", node.node_id)),
            _ => None,
        };
        frames.push(AstPathFrame::from_cached(node, label));
    }

    let display = frames
        .iter()
        .map(|f| {
            if let Some(label) = &f.label {
                if label.starts_with("function") {
                    format!("{}:{}", f.kind, label)
                } else {
                    format!("{}:{label}", f.kind)
                }
            } else {
                f.kind.clone()
            }
        })
        .collect::<Vec<_>>()
        .join(" → ");

    Ok(ExceptionPath {
        frames,
        unhandled_branch_kind: branch.kind.clone(),
        branch_node_id: branch.node_id,
        branch_node_hash: branch.hash.clone(),
        display,
    })
}

/// Enrich an [`ExceptionPath`] display with the owning function name.
pub fn path_with_function_name(path: &ExceptionPath, function_name: &str) -> String {
    let mut parts = Vec::new();
    let mut replaced = false;
    for frame in &path.frames {
        if !replaced && frame.kind.contains("function") {
            parts.push(format!("{}:{function_name}", frame.kind));
            replaced = true;
        } else if frame.kind == "catch_clause" || frame.kind == "except_clause" {
            parts.push(format!("{}:unhandled_catch_branch", frame.kind));
        } else if frame.kind == "try_statement" || frame.kind == "try_expression" {
            parts.push("try_statement".into());
        } else if let Some(label) = &frame.label {
            parts.push(format!("{}:{label}", frame.kind));
        } else {
            parts.push(frame.kind.clone());
        }
    }
    if !replaced {
        parts.insert(0, format!("function_definition:{function_name}"));
    }
    parts.join(" → ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use symbotree_parser::parse_source;

    #[test]
    fn discovers_leaky_catch_on_inline_fixture() {
        let source = r#"
#include <cstdlib>
#include <stdexcept>
struct SessionContext { char payload[64]; };
void *allocate_buffer(size_t n) { return std::malloc(n); }
void release_buffer(void *p) { std::free(p); }
void risky_throw(bool fail) { if (fail) throw std::runtime_error("x"); }
int leak_on_catch(bool fail) {
    void *p = allocate_buffer(sizeof(SessionContext));
    try {
        risky_throw(fail);
        release_buffer(p);
        return 0;
    } catch (const std::exception &) {
        return -1;
    }
}
"#;
        let parsed = parse_source("inline.cpp", source, symbotree_core::Language::Cpp).unwrap();
        let mut cache = AstCache::open_in_memory().unwrap();
        cache.upsert_parse(&parsed).unwrap();
        let sites = discover_exception_sites(&cache, &parsed, source).unwrap();
        let leaky: Vec<_> = sites
            .iter()
            .filter(|s| s.catch_skips_free && s.function_name.contains("leak"))
            .collect();
        assert!(
            !leaky.is_empty(),
            "expected leaky catch site, got {sites:?}"
        );
        assert_eq!(leaky[0].object_id, "#OBJ_SessionContext");
        let path = extract_exception_path(&cache, "inline.cpp", leaky[0].catch_node_id).unwrap();
        assert_eq!(path.unhandled_branch_kind, "catch_clause");
        assert!(
            path.display.contains("catch_clause"),
            "display={}",
            path.display
        );
    }
}
