//! Localize surgery targets via SQLite \(H_{node}\) lookups (DECODER-501).

use symbotree_cache::{AstCache, CachedNode};
use symbotree_core::{AstNode, NodeHash, SurgeryIntent};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum LocalizationError {
    #[error("no cached node for path `{path}` with H_node `{hash}`")]
    NotFound { path: String, hash: String },
    #[error("cache query failed: {0}")]
    Cache(#[from] anyhow::Error),
}

/// Resolve a single intent's target through the AstCache hash index.
pub fn localize_intent(
    cache: &AstCache,
    path: &str,
    intent: &SurgeryIntent,
) -> Result<CachedNode, LocalizationError> {
    let matches = cache.nodes_by_hash(path, &intent.target_hash)?;
    matches
        .into_iter()
        .next()
        .ok_or_else(|| LocalizationError::NotFound {
            path: path.to_string(),
            hash: intent.target_hash.0.clone(),
        })
}

/// Localize every intent; fails if any hash is missing from the cache.
pub fn localize_intents(
    cache: &AstCache,
    path: &str,
    intents: &[SurgeryIntent],
) -> Result<Vec<(SurgeryIntent, CachedNode)>, LocalizationError> {
    let mut out = Vec::with_capacity(intents.len());
    for intent in intents {
        let node = localize_intent(cache, path, intent)?;
        out.push((intent.clone(), node));
    }
    Ok(out)
}

/// Walk an in-memory AST to find a named function / call subtree.
/// Used by fixtures that construct intents before the engine routes them.
pub fn find_named_subtree<'a>(root: &'a AstNode, source: &str, name: &str) -> Option<&'a AstNode> {
    // Prefer whole function/method spans so Replace surgery rewrites the
    // definition rather than a bare identifier. Include Go's
    // `function_declaration` (QA-1202 polyglot benchmarks).
    find_named_preferring_kind(
        root,
        source,
        name,
        &[
            "function_definition",
            "function_declaration",
            "function_item",
            "method_declaration",
            "method_definition",
            // Fluency Job A: catalogs like `const PLAYBOOKS` must beat call sites.
            "const_item",
            "static_item",
            "struct_item",
            "enum_item",
            "type_item",
            "trait_item",
            "mod_item",
            "macro_definition",
            "union_item",
            "class_definition",
            "class_declaration",
            "class_specifier",
            "interface_declaration",
            "type_alias_declaration",
            "enum_declaration",
            "type_declaration",
            "object_declaration",
        ],
    )
    .or_else(|| {
        find_named_preferring_kind(
            root,
            source,
            name,
            &["call_expression", "method_invocation"],
        )
    })
    .or_else(|| find_by_identifier(root, source, name))
}

fn find_named_preferring_kind<'a>(
    node: &'a AstNode,
    source: &str,
    name: &str,
    kinds: &[&str],
) -> Option<&'a AstNode> {
    if kinds.iter().any(|k| node.kind == *k)
        && primary_identifier(node, source).as_deref() == Some(name)
    {
        return Some(node);
    }
    for child in &node.children {
        if let Some(hit) = find_named_preferring_kind(child, source, name, kinds) {
            return Some(hit);
        }
    }
    None
}

fn find_by_identifier<'a>(node: &'a AstNode, source: &str, name: &str) -> Option<&'a AstNode> {
    if matches!(
        node.kind.as_str(),
        "identifier" | "type_identifier" | "name" | "field_identifier"
    ) && source.get(node.start_byte..node.end_byte) == Some(name)
    {
        return Some(node);
    }
    for child in &node.children {
        if let Some(hit) = find_by_identifier(child, source, name) {
            return Some(hit);
        }
    }
    None
}

fn primary_identifier(node: &AstNode, source: &str) -> Option<String> {
    // For function_definition, Tree-sitter C puts the name under a declarator.
    for child in &node.children {
        if matches!(
            child.kind.as_str(),
            "identifier" | "type_identifier" | "name" | "field_identifier"
        ) {
            return source
                .get(child.start_byte..child.end_byte)
                .map(str::to_string);
        }
        if let Some(name) = primary_identifier(child, source) {
            return Some(name);
        }
        // Don't dive into the body compound_statement for the "primary" name.
        if child.kind == "compound_statement" || child.kind == "block" {
            break;
        }
    }
    None
}

/// Locate a node in an in-memory tree by structural hash.
pub fn find_by_hash<'a>(root: &'a AstNode, hash: &NodeHash) -> Option<&'a AstNode> {
    find_all_by_hash(root, hash).into_iter().next()
}

/// Collect every node whose structural \(H_{node}\) equals `hash` (DFS order).
///
/// Identically-shaped subtrees (e.g. multiple `const char *x` parameters) share
/// a structural hash; callers that need a specific occurrence must disambiguate
/// by span or ancestor (see DECODER-503 topo locking).
pub fn find_all_by_hash<'a>(root: &'a AstNode, hash: &NodeHash) -> Vec<&'a AstNode> {
    let mut out = Vec::new();
    fn walk<'a>(node: &'a AstNode, hash: &NodeHash, out: &mut Vec<&'a AstNode>) {
        if &node.hash == hash {
            out.push(node);
        }
        for child in &node.children {
            walk(child, hash, out);
        }
    }
    walk(root, hash, &mut out);
    out
}

/// Prefer a hash match nested under one of `ancestor_hashes` when structural
/// hashes collide across identically-shaped nodes.
pub fn find_by_hash_under_any<'a>(
    root: &'a AstNode,
    hash: &NodeHash,
    ancestor_hashes: &[NodeHash],
) -> Option<&'a AstNode> {
    let matches = find_all_by_hash(root, hash);
    if matches.is_empty() {
        return None;
    }
    if matches.len() == 1 || ancestor_hashes.is_empty() {
        return matches.into_iter().next();
    }
    for ancestor_hash in ancestor_hashes {
        if let Some(ancestor) = find_by_hash(root, ancestor_hash) {
            for candidate in &matches {
                if candidate.start_byte >= ancestor.start_byte
                    && candidate.end_byte <= ancestor.end_byte
                    && candidate.hash != ancestor.hash
                {
                    return Some(*candidate);
                }
            }
        }
    }
    matches.into_iter().next()
}

#[cfg(test)]
mod tests {
    use super::*;
    use symbotree_core::Language;
    use symbotree_parser::parse_source;

    #[test]
    fn finds_raw_sql_execution_function() {
        let source = include_str!("../../../samples/intent/raw_sql.c");
        let parsed = parse_source("samples/intent/raw_sql.c", source, Language::Cpp).unwrap();
        let node = find_named_subtree(&parsed.root, source, "RawSQLExecution").unwrap();
        assert_eq!(node.kind, "function_definition");
        assert!(
            source[node.start_byte..node.end_byte].contains("snprintf")
        );
    }

    #[test]
    fn prefers_const_item_catalog_over_call_expression() {
        let source = "const PLAYBOOKS: i32 = 1;\nfn use_it() { let _ = PLAYBOOKS; }\n";
        let parsed = parse_source("catalog.rs", source, Language::Rust).unwrap();
        let node = find_named_subtree(&parsed.root, source, "PLAYBOOKS").unwrap();
        assert_eq!(node.kind, "const_item");
    }
}
