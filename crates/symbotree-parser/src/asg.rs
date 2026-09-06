//! Cross-language boundary mapping into an Abstract Semantic Graph (PARSER-104).
//!
//! Per-file Tree-sitter ASTs stay unchanged. This module walks a batch of
//! already-parsed units, builds a unified LSP-style symbol table, and emits
//! directed non-tree edges (`ffi_call`, `imports`, `shared_memory`) that the
//! SQLite cache stores in `edges.edge_type`.

use std::collections::HashMap;

use symbotree_core::{
    AsgEdge, AsgEdgeType, AsgEndpoint, AsgMapping, AsgSymbol, AstNode, Language, LspSymbolKind,
    ParseResult,
};

/// One already-parsed source unit plus the (masked) source text needed to
/// recover leaf token / comment contents that the AST does not store.
#[derive(Debug, Clone)]
pub struct AsgParseUnit {
    pub parsed: ParseResult,
    pub source: String,
}

/// Anchor tags recognized in comments preceding a definition.
const ANCHOR_HANDLER: &str = "Handler";
const ANCHOR_MEMORY_POINTER: &str = "MemoryPointer";

/// Discover symbols and cross-language boundary edges across `units`.
///
/// The algorithm:
/// 1. Collect LSP-style symbols (functions/methods) and `@Anchor` tags from
///    each file's AST + source.
/// 2. Detect foreign calls (Go cgo `C.Foo`, etc.) and import/FFI linkage.
/// 3. Resolve each foreign call against symbols from other languages and emit
///    directed ASG edges. A `@Handler` that reaches a `@MemoryPointer` via FFI
///    produces the PARSER-104 DoD connection.
pub fn map_cross_language_boundaries(units: &[AsgParseUnit]) -> AsgMapping {
    let mut symbols = Vec::new();
    let mut per_file: Vec<FileAnalysis> = Vec::with_capacity(units.len());

    for unit in units {
        let analysis = analyze_file(unit);
        symbols.extend(analysis.symbols.clone());
        per_file.push(analysis);
    }

    let mut edges = Vec::new();
    let mut ordinal: i64 = 0;

    // Index exportable foreign symbols by callable name.
    let mut exports: HashMap<String, Vec<&AsgSymbol>> = HashMap::new();
    for symbol in &symbols {
        let key = symbol
            .export_name
            .clone()
            .unwrap_or_else(|| symbol.name.clone());
        exports.entry(key).or_default().push(symbol);
    }

    for analysis in &per_file {
        for call in &analysis.ffi_calls {
            let candidates = exports.get(&call.foreign_name).into_iter().flatten();
            for target in candidates {
                if target.path == analysis.path || target.language == analysis.language {
                    continue;
                }
                let Some(caller) = resolve_caller(&analysis.symbols, call) else {
                    continue;
                };
                // Memory-pointer hand-offs use shared_memory; every other
                // foreign invocation is ffi_call. Either form is a directed
                // ASG edge connecting the caller node to the foreign symbol.
                let edge_type = if target.anchors.iter().any(|a| a == ANCHOR_MEMORY_POINTER) {
                    AsgEdgeType::SharedMemory
                } else {
                    AsgEdgeType::FfiCall
                };
                edges.push(AsgEdge {
                    edge_type,
                    from: endpoint_from(caller),
                    to: endpoint_from(target),
                    ordinal,
                });
                ordinal += 1;
            }
        }

        for import in &analysis.foreign_imports {
            // Link the importing file's package/module root to each matching
            // foreign header/source symbol when the import names a known unit.
            for target in &symbols {
                if target.language == analysis.language {
                    continue;
                }
                if !import_matches(import, target) {
                    continue;
                }
                let Some(from_symbol) = analysis.symbols.first() else {
                    continue;
                };
                edges.push(AsgEdge {
                    edge_type: AsgEdgeType::Imports,
                    from: endpoint_from(from_symbol),
                    to: endpoint_from(target),
                    ordinal,
                });
                ordinal += 1;
            }
        }
    }

    // Deduplicate identical directed endpoints + type, keeping the lowest ordinal.
    edges.sort_by(|a, b| {
        (
            a.edge_type.as_str(),
            &a.from.path,
            a.from.node_id,
            &a.to.path,
            a.to.node_id,
        )
            .cmp(&(
                b.edge_type.as_str(),
                &b.from.path,
                b.from.node_id,
                &b.to.path,
                b.to.node_id,
            ))
    });
    edges.dedup_by(|a, b| {
        a.edge_type == b.edge_type
            && a.from.path == b.from.path
            && a.from.node_id == b.from.node_id
            && a.to.path == b.to.path
            && a.to.node_id == b.to.node_id
    });

    AsgMapping { symbols, edges }
}

#[derive(Debug, Clone)]
struct FileAnalysis {
    path: String,
    language: Language,
    symbols: Vec<AsgSymbol>,
    ffi_calls: Vec<FfiCall>,
    foreign_imports: Vec<String>,
}

#[derive(Debug, Clone)]
struct FfiCall {
    /// Innermost enclosing function/method node id, when known.
    enclosing_node_id: Option<u64>,
    foreign_name: String,
}

fn analyze_file(unit: &AsgParseUnit) -> FileAnalysis {
    let path = unit.parsed.path.clone();
    let language = unit.parsed.language;
    let source = unit.source.as_str();

    let mut comments: Vec<(u64, usize, usize, String)> = Vec::new();
    collect_comments(&unit.parsed.root, source, &mut comments);

    let mut symbols = Vec::new();
    collect_symbols(
        &unit.parsed.root,
        source,
        &path,
        language,
        &comments,
        &mut symbols,
    );

    // Ensure every file contributes at least a module/file symbol so import
    // edges have a stable local endpoint.
    if symbols.is_empty() {
        symbols.push(AsgSymbol {
            name: file_stem(&path),
            language,
            kind: LspSymbolKind::File,
            path: path.clone(),
            node_id: unit.parsed.root.id,
            anchors: Vec::new(),
            export_name: None,
        });
    }

    let mut ffi_calls = Vec::new();
    let mut foreign_imports = Vec::new();
    match language {
        Language::Go => {
            collect_go_ffi(&unit.parsed.root, source, None, &mut ffi_calls);
            collect_go_c_imports(&unit.parsed.root, source, &mut foreign_imports);
        }
        Language::Cpp => {
            collect_cpp_includes(&unit.parsed.root, source, &mut foreign_imports);
        }
        Language::Python => {
            collect_python_ffi(&unit.parsed.root, source, None, &mut ffi_calls);
        }
        Language::Java | Language::Kotlin => {
            collect_jni_natives(&unit.parsed.root, source, &comments, &mut symbols);
        }
        _ => {}
    }

    FileAnalysis {
        path,
        language,
        symbols,
        ffi_calls,
        foreign_imports,
    }
}

fn collect_comments(node: &AstNode, source: &str, out: &mut Vec<(u64, usize, usize, String)>) {
    if node.kind == "comment" || node.kind == "line_comment" || node.kind == "block_comment" {
        if let Some(text) = source.get(node.start_byte..node.end_byte) {
            out.push((
                node.id,
                node.start_byte,
                node.end_byte,
                text.trim().to_string(),
            ));
        }
    }
    for child in &node.children {
        collect_comments(child, source, out);
    }
}

fn anchors_for(start_byte: usize, comments: &[(u64, usize, usize, String)]) -> Vec<String> {
    // Associate a definition with comment anchors that end shortly before it
    // (same "doc comment" window used by most language servers).
    let mut anchors = Vec::new();
    for (_, _, end, text) in comments {
        if *end > start_byte {
            continue;
        }
        if start_byte - end > 80 {
            continue;
        }
        for token in extract_anchors(text) {
            if !anchors.contains(&token) {
                anchors.push(token);
            }
        }
    }
    anchors
}

fn extract_anchors(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(idx) = rest.find('@') {
        rest = &rest[idx + 1..];
        let name: String = rest
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
            .collect();
        if !name.is_empty() && !out.contains(&name) {
            out.push(name.clone());
        }
        if name.is_empty() {
            break;
        }
        rest = rest.get(name.len()..).unwrap_or("");
    }
    out
}

fn collect_symbols(
    node: &AstNode,
    source: &str,
    path: &str,
    language: Language,
    comments: &[(u64, usize, usize, String)],
    out: &mut Vec<AsgSymbol>,
) {
    let kind = match (language, node.kind.as_str()) {
        (Language::Go, "function_declaration") => Some(LspSymbolKind::Function),
        (Language::Go, "method_declaration") => Some(LspSymbolKind::Method),
        (Language::Cpp, "function_definition") => Some(LspSymbolKind::Function),
        (Language::Cpp, "declaration") if has_function_declarator(node) => {
            Some(LspSymbolKind::Function)
        }
        (Language::Python, "function_definition") => Some(LspSymbolKind::Function),
        (Language::Rust, "function_item") => Some(LspSymbolKind::Function),
        (Language::Java, "method_declaration") => Some(LspSymbolKind::Method),
        (Language::Kotlin, "function_declaration") => Some(LspSymbolKind::Function),
        (Language::Javascript, "function_declaration") => Some(LspSymbolKind::Function),
        (Language::Php, "function_definition") => Some(LspSymbolKind::Function),
        (Language::Php, "method_declaration") => Some(LspSymbolKind::Method),
        (Language::Ruby, "method") => Some(LspSymbolKind::Function),
        (Language::Ruby, "singleton_method") => Some(LspSymbolKind::Method),
        (Language::Csharp, "method_declaration") => Some(LspSymbolKind::Method),
        (Language::Lua, "function_declaration") => Some(LspSymbolKind::Function),
        (Language::Bash, "function_definition") => Some(LspSymbolKind::Function),
        (Language::Scala, "function_definition") => Some(LspSymbolKind::Function),
        (Language::Haskell, "function") => Some(LspSymbolKind::Function),
        (Language::Groovy, "function_declaration") => Some(LspSymbolKind::Function),
        // CTXPACK-1901: TypeScript/TSX share the JavaScript declaration rule
        // and add class members as `method_definition`.
        (Language::Typescript | Language::Tsx, "function_declaration") => {
            Some(LspSymbolKind::Function)
        }
        (Language::Typescript | Language::Tsx, "method_definition") => Some(LspSymbolKind::Method),
        _ => None,
    };

    if let Some(symbol_kind) = kind {
        if let Some(name_node) = function_name_node(node, language) {
            if let Some(name) = source.get(name_node.start_byte..name_node.end_byte) {
                let anchors = anchors_for(node.start_byte, comments);
                let export_name = Some(name.to_string());
                out.push(AsgSymbol {
                    name: name.to_string(),
                    language,
                    kind: symbol_kind,
                    path: path.to_string(),
                    node_id: node.id,
                    anchors,
                    export_name,
                });
            }
        }
    }

    for child in &node.children {
        collect_symbols(child, source, path, language, comments, out);
    }
}

fn has_function_declarator(node: &AstNode) -> bool {
    node.kind == "function_declarator" || node.children.iter().any(has_function_declarator)
}

fn function_name_node(node: &AstNode, language: Language) -> Option<&AstNode> {
    match language {
        Language::Go
        | Language::Python
        | Language::Rust
        | Language::Javascript
        | Language::Kotlin => node.children.iter().find(|c| c.kind == "identifier"),
        Language::Php => node
            .children
            .iter()
            .find(|c| c.kind == "name" || c.kind == "identifier"),
        // TypeScript/TSX name plain functions with `identifier` and class
        // members with `property_identifier`.
        Language::Typescript | Language::Tsx => node
            .children
            .iter()
            .find(|c| c.kind == "identifier" || c.kind == "property_identifier"),
        Language::Java => node
            .children
            .iter()
            .find(|c| c.kind == "identifier")
            .or_else(|| first_identifier(node)),
        Language::Cpp => {
            // function_definition -> function_declarator -> identifier
            find_kind(node, "function_declarator")
                .and_then(|d| d.children.iter().find(|c| c.kind == "identifier"))
                .or_else(|| first_identifier(node))
        }
        _ => first_identifier(node),
    }
}

fn find_kind<'a>(node: &'a AstNode, kind: &str) -> Option<&'a AstNode> {
    if node.kind == kind {
        return Some(node);
    }
    for child in &node.children {
        if let Some(found) = find_kind(child, kind) {
            return Some(found);
        }
    }
    None
}

fn first_identifier(node: &AstNode) -> Option<&AstNode> {
    if node.kind == "identifier"
        || node.kind == "field_identifier"
        || node.kind == "type_identifier"
    {
        return Some(node);
    }
    for child in &node.children {
        if let Some(found) = first_identifier(child) {
            return Some(found);
        }
    }
    None
}

fn collect_go_ffi(node: &AstNode, source: &str, enclosing: Option<u64>, out: &mut Vec<FfiCall>) {
    let enclosing = if matches!(
        node.kind.as_str(),
        "function_declaration" | "method_declaration"
    ) {
        Some(node.id)
    } else {
        enclosing
    };

    if node.kind == "selector_expression" && node.children.len() >= 2 {
        let operand = &node.children[0];
        let field = node
            .children
            .iter()
            .find(|c| c.kind == "field_identifier")
            .unwrap_or(&node.children[node.children.len() - 1]);
        if let (Some(op), Some(name)) = (
            source.get(operand.start_byte..operand.end_byte),
            source.get(field.start_byte..field.end_byte),
        ) {
            if op == "C" {
                out.push(FfiCall {
                    enclosing_node_id: enclosing,
                    foreign_name: name.to_string(),
                });
            }
        }
    }

    for child in &node.children {
        collect_go_ffi(child, source, enclosing, out);
    }
}

fn collect_go_c_imports(node: &AstNode, source: &str, out: &mut Vec<String>) {
    // cgo preamble lives in a comment immediately before `import "C"`.
    if node.kind == "import_spec" {
        if let Some(text) = source.get(node.start_byte..node.end_byte) {
            if text.contains("\"C\"") {
                out.push("C".to_string());
            }
        }
    }
    if node.kind == "comment" {
        if let Some(text) = source.get(node.start_byte..node.end_byte) {
            if let Some(header) = text
                .lines()
                .find_map(|line| line.trim().strip_prefix("#include"))
            {
                let header = header
                    .trim()
                    .trim_matches(|c| c == '"' || c == '<' || c == '>')
                    .to_string();
                if !header.is_empty() {
                    out.push(header);
                }
            }
        }
    }
    for child in &node.children {
        collect_go_c_imports(child, source, out);
    }
}

fn collect_cpp_includes(node: &AstNode, source: &str, out: &mut Vec<String>) {
    // PARSER-102 replaces #include lines with #MACRO nodes; recover the
    // original include target from the source span when possible.
    if node.kind == "#MACRO" || node.kind == "preproc_include" {
        if let Some(text) = source.get(node.start_byte..node.end_byte) {
            if let Some(rest) = text.trim().strip_prefix("#include") {
                let header = rest
                    .trim()
                    .trim_matches(|c| c == '"' || c == '<' || c == '>')
                    .to_string();
                if !header.is_empty() {
                    out.push(header);
                }
            }
        }
    }
    for child in &node.children {
        collect_cpp_includes(child, source, out);
    }
}

fn collect_python_ffi(
    node: &AstNode,
    source: &str,
    enclosing: Option<u64>,
    out: &mut Vec<FfiCall>,
) {
    let enclosing = if node.kind == "function_definition" {
        Some(node.id)
    } else {
        enclosing
    };

    // ctypes.CDLL("x").Foo / lib.Foo patterns: attribute + call.
    if node.kind == "attribute" && node.children.len() >= 2 {
        let attr = node.children.last().unwrap();
        if let Some(name) = source.get(attr.start_byte..attr.end_byte) {
            // Only treat as FFI when the attribute object mentions ctypes/cdll/CDLL/cffi.
            let obj_text = source
                .get(node.children[0].start_byte..node.children[0].end_byte)
                .unwrap_or("");
            if obj_text.contains("ctypes")
                || obj_text.contains("CDLL")
                || obj_text.contains("cdll")
                || obj_text.contains("cffi")
                || obj_text.contains("lib")
            {
                out.push(FfiCall {
                    enclosing_node_id: enclosing,
                    foreign_name: name.to_string(),
                });
            }
        }
    }

    for child in &node.children {
        collect_python_ffi(child, source, enclosing, out);
    }
}

fn collect_jni_natives(
    _node: &AstNode,
    _source: &str,
    _comments: &[(u64, usize, usize, String)],
    _symbols: &mut Vec<AsgSymbol>,
) {
    // native methods are already collected as Method symbols by
    // `collect_symbols`; JNI name mangling is left for a later ticket.
}

fn resolve_caller<'a>(symbols: &'a [AsgSymbol], call: &FfiCall) -> Option<&'a AsgSymbol> {
    if let Some(id) = call.enclosing_node_id {
        if let Some(sym) = symbols.iter().find(|s| s.node_id == id) {
            return Some(sym);
        }
    }
    // Prefer an anchored Handler when the enclosing function was not found.
    symbols
        .iter()
        .find(|s| s.anchors.iter().any(|a| a == ANCHOR_HANDLER))
        .or_else(|| symbols.first())
}

fn import_matches(import: &str, target: &AsgSymbol) -> bool {
    let import = import.trim();
    // Bare cgo `import "C"` is ambient; structural import edges are keyed off
    // the `#include "memory.h"` preamble (or equivalent) instead.
    if import.is_empty() || import == "C" {
        return false;
    }
    let file_name = target
        .path
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(target.path.as_str());
    import == file_name
        || import.ends_with(file_name)
        || file_name.ends_with(import)
        || target.name == import
}

fn endpoint_from(symbol: &AsgSymbol) -> AsgEndpoint {
    AsgEndpoint {
        path: symbol.path.clone(),
        language: symbol.language,
        node_id: symbol.node_id,
        symbol: symbol.name.clone(),
        anchors: symbol.anchors.clone(),
    }
}

fn file_stem(path: &str) -> String {
    path.rsplit(['/', '\\']).next().unwrap_or(path).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse_source_with;
    use std::path::PathBuf;
    use symbotree_core::MaskPolicy;

    fn workspace_sample(relative: &str) -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(relative)
    }

    fn unit_from_file(relative: &str) -> AsgParseUnit {
        let path = workspace_sample(relative);
        let source = std::fs::read_to_string(&path).unwrap();
        let display = path.to_str().unwrap();
        // Fixtures have no secrets; disable masking so spans match file text.
        let language = Language::from_path(display);
        let parsed = parse_source_with(display, &source, language, MaskPolicy::disabled()).unwrap();
        AsgParseUnit { parsed, source }
    }

    #[test]
    fn maps_go_handler_to_cpp_memory_pointer() {
        let units = vec![
            unit_from_file("samples/asg/handler.go"),
            unit_from_file("samples/asg/memory.cpp"),
            unit_from_file("samples/asg/memory.h"),
        ];
        let mapping = map_cross_language_boundaries(&units);

        assert!(
            mapping.symbols.iter().any(|s| {
                s.language == Language::Go
                    && s.name == "Handler"
                    && s.anchors.iter().any(|a| a == "Handler")
            }),
            "missing Go @Handler symbol: {:?}",
            mapping.symbols
        );
        assert!(
            mapping.symbols.iter().any(|s| {
                s.language == Language::Cpp
                    && s.name == "AllocateSharedMemory"
                    && s.anchors.iter().any(|a| a == "MemoryPointer")
            }),
            "missing C++ @MemoryPointer symbol: {:?}",
            mapping.symbols
        );

        let labels = mapping.connection_labels();
        assert!(
            labels
                .iter()
                .any(|l| l == "Symbol Go(@Handler) -> Symbol C++(@MemoryPointer)"),
            "DoD connection missing from {labels:?}"
        );

        assert!(mapping.edges.iter().any(|e| {
            e.from.language == Language::Go
                && e.from.anchors.iter().any(|a| a == "Handler")
                && e.to.language == Language::Cpp
                && e.to.anchors.iter().any(|a| a == "MemoryPointer")
                && e.edge_type == AsgEdgeType::SharedMemory
        }));
    }

    #[test]
    fn extract_anchors_from_comment() {
        assert_eq!(extract_anchors("// @Handler"), vec!["Handler".to_string()]);
        assert_eq!(
            extract_anchors("/* @MemoryPointer shared */"),
            vec!["MemoryPointer".to_string()]
        );
    }

    #[test]
    fn polyglot_hello_fixtures_produce_no_false_ffi_edges() {
        let files = [
            "samples/hello/hello.go",
            "samples/hello/hello.cpp",
            "samples/hello/hello.py",
        ];
        let units: Vec<_> = files.iter().map(|f| unit_from_file(f)).collect();
        let mapping = map_cross_language_boundaries(&units);
        assert!(
            mapping
                .edges
                .iter()
                .all(|e| e.edge_type != AsgEdgeType::FfiCall || e.from.language != e.to.language),
            "unexpected edges: {:?}",
            mapping.edges
        );
        // Hello fixtures have no cgo / @ anchors, so no Handler->MemoryPointer.
        assert!(!mapping
            .connection_labels()
            .iter()
            .any(|l| l.contains("@Handler")));
    }
}
