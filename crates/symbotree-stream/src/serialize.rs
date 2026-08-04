//! Flatten nested AST / cached AST rows into a [`SymbolStream`].

use crate::classify::{classify_kind, IntentOp};
use crate::filter::is_syntactic_sugar;
use serde::{Deserialize, Serialize};
use symbotree_cache::{AstCache, CachedAsgEdge};
use symbotree_core::{leaf_text, AstNode, Language, NodeHash, ParseResult};
use thiserror::Error;

/// Tunables for STREAM-301 serialization.
#[derive(Debug, Clone)]
pub struct StreamOptions {
    /// Include `Ident` markers (function / parameter / callee names).
    pub include_identifiers: bool,
    /// Include `Lit` markers without echoing literal text.
    pub include_literals: bool,
    /// Attach PARSER-104 ASG edges as `Anchor` markers when available.
    pub include_asg_anchors: bool,
    /// Persist structural hashes on each symbol (useful for ENGINE/DECODER).
    pub include_hashes: bool,
}

impl Default for StreamOptions {
    fn default() -> Self {
        Self {
            include_identifiers: true,
            include_literals: false,
            include_asg_anchors: true,
            include_hashes: true,
        }
    }
}

/// One abstract symbolic command in the flattened stream.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StreamSymbol {
    /// Structural intent opcode (LLM-facing).
    pub op: IntentOp,
    /// Original Tree-sitter / `#MACRO` kind retained for debugging / surgery.
    pub kind: String,
    pub node_id: u64,
    pub depth: u32,
    pub named: bool,
    /// Optional identifier / function name when source text is available.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Structural \(H_{node}\) when [`StreamOptions::include_hashes`] is set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hash: Option<NodeHash>,
}

/// Flattened, LLM-readable symbol stream for one source file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SymbolStream {
    pub path: String,
    pub language: Language,
    /// Ordered structural intent markers (the JSON array contract).
    pub symbols: Vec<StreamSymbol>,
    /// Node count of the source AST before sugar filtering (density metric).
    pub source_node_count: usize,
}

impl SymbolStream {
    /// Standardized JSON array of symbols (STREAM-301 LLM-facing contract).
    pub fn to_json_array(&self) -> Result<serde_json::Value, serde_json::Error> {
        serde_json::to_value(&self.symbols)
    }

    /// Full JSON document including path / language metadata.
    pub fn to_json_document(&self) -> Result<serde_json::Value, serde_json::Error> {
        serde_json::to_value(self)
    }
}

#[derive(Debug, Error)]
pub enum StreamError {
    #[error("no cached AST for path `{0}`")]
    MissingCachedAst(String),
    #[error(transparent)]
    Cache(#[from] anyhow::Error),
}

/// Serialize an in-memory AST into a symbol stream.
pub fn serialize_ast(
    root: &AstNode,
    path: &str,
    language: Language,
    source: Option<&str>,
    options: StreamOptions,
) -> SymbolStream {
    let mut symbols = Vec::new();
    let mut source_node_count = 0usize;
    walk_ast(
        root,
        0,
        source,
        &options,
        &mut symbols,
        &mut source_node_count,
    );
    SymbolStream {
        path: path.to_string(),
        language,
        symbols,
        source_node_count,
    }
}

/// Serialize a [`ParseResult`] (does not require the cache).
pub fn serialize_parse(
    parsed: &ParseResult,
    source: Option<&str>,
    options: StreamOptions,
) -> SymbolStream {
    serialize_ast(&parsed.root, &parsed.path, parsed.language, source, options)
}

/// Traverse the SQLite AST cache and emit a symbol stream.
///
/// Uses [`AstCache::subtree_as_ast`] (CACHE-201 recursive CTE) so the stream
/// path never re-parses unless the caller has not yet populated the cache.
pub fn serialize_cached(
    cache: &AstCache,
    path: &str,
    source: Option<&str>,
    options: StreamOptions,
) -> Result<SymbolStream, StreamError> {
    let root_id = cache
        .root_node_id(path)?
        .ok_or_else(|| StreamError::MissingCachedAst(path.to_string()))?;
    let root = cache
        .subtree_as_ast(path, root_id)?
        .ok_or_else(|| StreamError::MissingCachedAst(path.to_string()))?;
    let language = cache.file_language(path)?.unwrap_or(Language::Unknown);
    // Unranked path: fetch edges here only when stream anchors are requested.
    let asg = if options.include_asg_anchors {
        cache.asg_edges().unwrap_or_default()
    } else {
        Vec::new()
    };
    serialize_from_cached_root(&root, path, language, source, options, &asg)
}

/// Emit a STREAM-301 body from an already-materialized cache root.
///
/// CTXPACK-2201: [`serialize_ranked_cached`] loads the root once and shares it
/// with graph construction; this helper keeps stream emission (including ASG
/// anchor attach) aligned with [`serialize_cached`] without a second CTE.
///
/// CTXPACK-2202: never calls [`AstCache::asg_edges`] — callers pass an optional
/// edge slice (empty when ASG work is disabled) so the ranked path can fetch
/// once and thread the same rows into attach + graph + rank.
pub fn serialize_from_cached_root(
    root: &AstNode,
    path: &str,
    language: Language,
    source: Option<&str>,
    options: StreamOptions,
    asg_edges: &[CachedAsgEdge],
) -> Result<SymbolStream, StreamError> {
    let mut stream = serialize_ast(root, path, language, source, options.clone());

    if options.include_asg_anchors {
        attach_asg_anchors(&mut stream, asg_edges, path);
    }
    Ok(stream)
}

fn walk_ast(
    node: &AstNode,
    depth: u32,
    source: Option<&str>,
    options: &StreamOptions,
    out: &mut Vec<StreamSymbol>,
    node_count: &mut usize,
) {
    *node_count += 1;

    // Parameter lists are sugar wrappers, but their identifier children are
    // signature structure the LLM must see.
    if is_parameter_list_kind(&node.kind) {
        for child in &node.children {
            emit_parameter_child(
                child,
                depth.saturating_add(1),
                source,
                options,
                out,
                node_count,
            );
        }
        return;
    }

    if is_syntactic_sugar(&node.kind, node.named) {
        for child in &node.children {
            walk_ast(child, depth, source, options, out, node_count);
        }
        return;
    }

    if let Some(symbol) = emit_symbol(node, depth, source, options) {
        out.push(symbol);
    }

    // Function / call identifiers are emitted with the parent marker; skip
    // walking the bare identifier leaf again when it was already captured.
    let skip_direct_name_child = matches!(
        classify_kind(&node.kind),
        Some(IntentOp::Func | IntentOp::Call | IntentOp::Param | IntentOp::Class | IntentOp::Decl)
    );

    for child in &node.children {
        if skip_direct_name_child
            && is_name_kind(&child.kind)
            && options.include_identifiers
            && first_identifier_name(node, source).as_deref() == leaf_name(child, source).as_deref()
        {
            *node_count += 1;
            continue;
        }
        walk_ast(
            child,
            depth.saturating_add(1),
            source,
            options,
            out,
            node_count,
        );
    }
}

fn is_parameter_list_kind(kind: &str) -> bool {
    matches!(
        kind,
        "parameters" | "parameter_list" | "formal_parameters" | "lambda_parameters"
    )
}

fn is_name_kind(kind: &str) -> bool {
    matches!(
        kind,
        "identifier" | "type_identifier" | "name" | "field_identifier" | "property_identifier"
    )
}

fn emit_parameter_child(
    node: &AstNode,
    depth: u32,
    source: Option<&str>,
    options: &StreamOptions,
    out: &mut Vec<StreamSymbol>,
    node_count: &mut usize,
) {
    *node_count += 1;
    if is_syntactic_sugar(&node.kind, node.named) && !is_name_kind(&node.kind) {
        for child in &node.children {
            emit_parameter_child(child, depth, source, options, out, node_count);
        }
        return;
    }

    if let Some(op) = classify_kind(&node.kind) {
        if matches!(op, IntentOp::Param | IntentOp::Type | IntentOp::Ident)
            || is_name_kind(&node.kind)
        {
            let name = first_identifier_name(node, source).or_else(|| leaf_name(node, source));
            out.push(StreamSymbol {
                op: IntentOp::Param,
                kind: node.kind.clone(),
                node_id: node.id,
                depth,
                named: node.named,
                name,
                hash: if options.include_hashes {
                    Some(node.hash.clone())
                } else {
                    None
                },
            });
            // Walk nested type annotations etc. without re-emitting the name.
            for child in &node.children {
                if is_name_kind(&child.kind) {
                    *node_count += 1;
                    continue;
                }
                walk_ast(
                    child,
                    depth.saturating_add(1),
                    source,
                    options,
                    out,
                    node_count,
                );
            }
            return;
        }
    }

    // walk_ast increments node_count; undo the eager +1 above.
    *node_count = node_count.saturating_sub(1);
    walk_ast(node, depth, source, options, out, node_count);
}

fn emit_symbol(
    node: &AstNode,
    depth: u32,
    source: Option<&str>,
    options: &StreamOptions,
) -> Option<StreamSymbol> {
    let op = classify_kind(&node.kind)?;
    match op {
        IntentOp::Ident if !options.include_identifiers => return None,
        IntentOp::Lit if !options.include_literals => return None,
        // Bare identifiers are only kept when they contribute signature /
        // callee context; generic expression identifiers are omitted for
        // local-attention density. Signature names ride on Func/Param/Call.
        IntentOp::Ident => {
            // Keep type_identifier-style names via Type; plain idents under
            // expressions are dropped unless include_identifiers is used by
            // a future ranking pass. Default: drop free-standing idents.
            return None;
        }
        _ => {}
    }

    let name = match op {
        IntentOp::Func | IntentOp::Call | IntentOp::Param | IntentOp::Class | IntentOp::Decl => {
            first_identifier_name(node, source)
        }
        IntentOp::Type => leaf_name(node, source).or_else(|| first_identifier_name(node, source)),
        IntentOp::Macro => leaf_name(node, source),
        _ => None,
    };

    Some(StreamSymbol {
        op,
        kind: node.kind.clone(),
        node_id: node.id,
        depth,
        named: node.named,
        name,
        hash: if options.include_hashes {
            Some(node.hash.clone())
        } else {
            None
        },
    })
}

fn leaf_name(node: &AstNode, source: Option<&str>) -> Option<String> {
    let source = source?;
    leaf_text(source, node).map(str::to_owned)
}

fn first_identifier_name(node: &AstNode, source: Option<&str>) -> Option<String> {
    if node.kind == "identifier" || node.kind == "type_identifier" || node.kind == "name" {
        return leaf_name(node, source);
    }
    for child in &node.children {
        if is_syntactic_sugar(&child.kind, child.named) && child.children.is_empty() {
            continue;
        }
        if let Some(name) = first_identifier_name(child, source) {
            return Some(name);
        }
    }
    None
}

fn attach_asg_anchors(stream: &mut SymbolStream, edges: &[CachedAsgEdge], path: &str) {
    let mut extras = Vec::new();
    for edge in edges {
        if edge.from_path == path {
            extras.push(StreamSymbol {
                op: IntentOp::Anchor,
                kind: format!("asg:{}", edge.edge_type),
                node_id: edge.from_node_id,
                depth: 0,
                named: true,
                name: Some(format!(
                    "{}:{}->{}:{}",
                    edge.from_language.as_str(),
                    edge.from_node_id,
                    edge.to_language.as_str(),
                    edge.to_node_id
                )),
                hash: None,
            });
        }
        if edge.to_path == path && edge.to_path != edge.from_path {
            extras.push(StreamSymbol {
                op: IntentOp::Anchor,
                kind: format!("asg:{}", edge.edge_type),
                node_id: edge.to_node_id,
                depth: 0,
                named: true,
                name: Some(format!(
                    "{}:{}<-{}:{}",
                    edge.to_language.as_str(),
                    edge.to_node_id,
                    edge.from_language.as_str(),
                    edge.from_node_id
                )),
                hash: None,
            });
        }
    }
    stream.symbols.extend(extras);
}
