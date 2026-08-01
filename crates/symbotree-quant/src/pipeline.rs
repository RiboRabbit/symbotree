//! End-to-end QUANT-901 Python→C++ translation pipeline.

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use symbotree_cache::{AstCache, TranslationPair};
use symbotree_core::{
    AsgEdge, AsgEdgeType, AsgEndpoint, AsgMapping, AsgSymbol, AstNode, Language, LspSymbolKind,
    NodeHash, ParseResult,
};
use symbotree_parser::parse_source;
use tracing::info;

use crate::emit::emit_cpp_translation;
use crate::ops::{discover_quant_ops, QuantOp, QuantOpKind};
use crate::validate::{assert_black_scholes_math_match, MathMatchReport};

/// Options for [`translate_python_to_cpp`].
#[derive(Debug, Clone, Default)]
pub struct TranslateOptions {
    /// Persist Python + C++ ASTs, ASG `translates_to` edges, and
    /// \(H_{node\_py}\) / \(H_{node\_cpp}\) pairs into `cache`.
    pub cache_write: bool,
    /// Override the generated C++ path (defaults to `<stem>.translated.cpp`).
    pub cpp_path: Option<String>,
    /// When the source looks like Black-Scholes, run mathematical equivalence.
    pub validate_math: bool,
}

/// Result of translating one Python quant research script.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TranslateReport {
    pub py_path: String,
    pub cpp_path: String,
    pub py_root_hash: NodeHash,
    pub cpp_root_hash: NodeHash,
    pub py_node_count: usize,
    pub cpp_node_count: usize,
    pub ops: Vec<QuantOp>,
    pub mapped_op_kinds: Vec<String>,
    pub translation_pairs: Vec<TranslationPair>,
    pub asg: AsgMapping,
    pub cpp_source: String,
    pub math: Option<MathMatchReport>,
    pub ok: bool,
}

/// Parse a Python quant script into the unified AST/ASG, emit strictly typed
/// C++, cache both sides, and optionally validate Black-Scholes math.
pub fn translate_python_to_cpp(
    py_path: &str,
    python_source: &str,
    cache: &mut AstCache,
    options: &TranslateOptions,
) -> Result<TranslateReport> {
    let py_parsed = parse_source(py_path, python_source, Language::Python)
        .with_context(|| format!("parsing Python quant script {py_path}"))?;

    let ops = discover_quant_ops(&py_parsed, python_source);
    if ops.is_empty() {
        bail!("no quantitative structural operations discovered in {py_path}");
    }

    let cpp_path = options
        .cpp_path
        .clone()
        .unwrap_or_else(|| default_cpp_path(py_path));
    let cpp_source = emit_cpp_translation(python_source, &ops, &cpp_path);
    let cpp_parsed = parse_source(&cpp_path, &cpp_source, Language::Cpp)
        .with_context(|| format!("parsing generated C++ {cpp_path}"))?;

    let cpp_funcs = collect_cpp_functions(&cpp_parsed, &cpp_source);
    let pairs = build_translation_pairs(
        &py_parsed,
        &cpp_parsed,
        &ops,
        &cpp_funcs,
        py_path,
        &cpp_path,
    );
    let asg = build_translation_asg(&ops, &cpp_funcs, py_path, &cpp_path);

    if options.cache_write {
        cache
            .upsert_parse(&py_parsed)
            .context("caching Python AST")?;
        cache
            .upsert_parse(&cpp_parsed)
            .context("caching generated C++ AST")?;
        cache
            .replace_asg_edges(&[py_path.to_string(), cpp_path.clone()], &asg.edges)
            .context("persisting translates_to ASG edges")?;
        cache
            .replace_translations(&[py_path.to_string()], &pairs)
            .context("persisting H_node_py / H_node_cpp translation pairs")?;
    }

    let math =
        if options.validate_math && ops.iter().any(|o| o.kind == QuantOpKind::BlackScholesCall) {
            Some(assert_black_scholes_math_match(&cpp_source)?)
        } else {
            None
        };

    let mapped_op_kinds: Vec<String> = {
        let mut kinds: Vec<String> = ops.iter().map(|o| o.kind.as_str().to_string()).collect();
        kinds.sort();
        kinds.dedup();
        kinds
    };

    let ok = math.as_ref().map(|m| m.matched).unwrap_or(true)
        && !pairs.is_empty()
        && ops.iter().any(|o| {
            matches!(
                o.kind,
                QuantOpKind::MovingAverageCrossover
                    | QuantOpKind::BlackScholesCall
                    | QuantOpKind::RollingMean
                    | QuantOpKind::Function
            )
        });

    info!(
        py_path,
        cpp_path = %cpp_path,
        ops = ops.len(),
        pairs = pairs.len(),
        "QUANT-901 translation complete"
    );

    Ok(TranslateReport {
        py_path: py_path.to_string(),
        cpp_path,
        py_root_hash: py_parsed.root.hash.clone(),
        cpp_root_hash: cpp_parsed.root.hash.clone(),
        py_node_count: py_parsed.node_count,
        cpp_node_count: cpp_parsed.node_count,
        ops,
        mapped_op_kinds,
        translation_pairs: pairs,
        asg,
        cpp_source,
        math,
        ok,
    })
}

fn default_cpp_path(py_path: &str) -> String {
    if let Some(stem) = py_path.strip_suffix(".py") {
        format!("{stem}.translated.cpp")
    } else {
        format!("{py_path}.translated.cpp")
    }
}

fn build_translation_pairs(
    py_parsed: &ParseResult,
    cpp_parsed: &ParseResult,
    ops: &[QuantOp],
    cpp_funcs: &[(String, u64, NodeHash)],
    py_path: &str,
    cpp_path: &str,
) -> Vec<TranslationPair> {
    let mut pairs: Vec<TranslationPair> = Vec::new();

    for op in ops {
        if !matches!(
            op.kind,
            QuantOpKind::Function
                | QuantOpKind::MovingAverageCrossover
                | QuantOpKind::BlackScholesCall
                | QuantOpKind::BlackScholesPut
                | QuantOpKind::RollingMean
                | QuantOpKind::DataFrame
                | QuantOpKind::CrossoverSignal
        ) {
            continue;
        }

        let cpp_match = cpp_funcs
            .iter()
            .find(|(name, _, _)| {
                name == &op.symbol
                    || (op.kind == QuantOpKind::MovingAverageCrossover
                        && name == "moving_average_crossover")
                    || (op.kind == QuantOpKind::BlackScholesCall && name == "black_scholes_call")
                    || (op.kind == QuantOpKind::BlackScholesPut && name == "black_scholes_put")
                    || (op.kind == QuantOpKind::RollingMean && name == "rolling_mean_at")
                    || (op.kind == QuantOpKind::DataFrame && name == "moving_average_crossover")
                    || (op.kind == QuantOpKind::CrossoverSignal
                        && name == "moving_average_crossover")
            })
            .or_else(|| cpp_funcs.first());

        let Some((_, cpp_node_id, cpp_hash)) = cpp_match else {
            continue;
        };

        let (py_node_id, py_hash) = if matches!(
            op.kind,
            QuantOpKind::MovingAverageCrossover
                | QuantOpKind::BlackScholesCall
                | QuantOpKind::BlackScholesPut
                | QuantOpKind::Function
        ) {
            (op.node_id, op.h_node.clone())
        } else if let Some(func) = ops.iter().find(|o| {
            o.kind == QuantOpKind::Function
                && (o.symbol.contains("moving_average")
                    || o.symbol.contains("black_scholes")
                    || o.node_id == op.node_id)
        }) {
            (func.node_id, func.h_node.clone())
        } else {
            (op.node_id, op.h_node.clone())
        };

        if pairs.iter().any(|p| {
            p.py_node_id == py_node_id
                && p.cpp_node_id == *cpp_node_id
                && p.op_kind == op.kind.as_str()
        }) {
            continue;
        }

        pairs.push(TranslationPair {
            py_path: py_path.to_string(),
            py_node_id,
            h_node_py: py_hash,
            cpp_path: cpp_path.to_string(),
            cpp_node_id: *cpp_node_id,
            h_node_cpp: cpp_hash.clone(),
            op_kind: op.kind.as_str().to_string(),
        });
    }

    // Always record a root-level pair so H_node_py sits beside H_node_cpp.
    if !pairs.iter().any(|p| p.op_kind == "root") {
        pairs.push(TranslationPair {
            py_path: py_path.to_string(),
            py_node_id: py_parsed.root.id,
            h_node_py: py_parsed.root.hash.clone(),
            cpp_path: cpp_path.to_string(),
            cpp_node_id: cpp_parsed.root.id,
            h_node_cpp: cpp_parsed.root.hash.clone(),
            op_kind: "root".into(),
        });
    }

    pairs
}

fn build_translation_asg(
    ops: &[QuantOp],
    cpp_funcs: &[(String, u64, NodeHash)],
    py_path: &str,
    cpp_path: &str,
) -> AsgMapping {
    let mut symbols = Vec::new();
    let mut edges = Vec::new();
    let mut ordinal = 0i64;

    for op in ops.iter().filter(|o| o.kind == QuantOpKind::Function) {
        let mut anchors = op.anchors.clone();
        if !anchors.iter().any(|x| x == "QuantKernel") {
            anchors.push("QuantKernel".into());
        }
        symbols.push(AsgSymbol {
            name: op.symbol.clone(),
            language: Language::Python,
            kind: LspSymbolKind::Function,
            path: py_path.to_string(),
            node_id: op.node_id,
            anchors,
            export_name: Some(op.symbol.clone()),
        });
    }

    for (name, node_id, _) in cpp_funcs {
        symbols.push(AsgSymbol {
            name: name.clone(),
            language: Language::Cpp,
            kind: LspSymbolKind::Function,
            path: cpp_path.to_string(),
            node_id: *node_id,
            anchors: vec!["NativeKernel".into()],
            export_name: Some(name.clone()),
        });
    }

    let py_symbols: Vec<AsgSymbol> = symbols
        .iter()
        .filter(|s| s.language == Language::Python)
        .cloned()
        .collect();

    for py_sym in py_symbols {
        if let Some(cpp_sym) = symbols.iter().find(|s| {
            s.language == Language::Cpp
                && (s.name == py_sym.name
                    || (py_sym.name.contains("crossover") && s.name.contains("crossover"))
                    || (py_sym.name.contains("black_scholes_call")
                        && s.name == "black_scholes_call")
                    || (py_sym.name.contains("black_scholes_put") && s.name == "black_scholes_put"))
        }) {
            edges.push(AsgEdge {
                edge_type: AsgEdgeType::TranslatesTo,
                from: AsgEndpoint {
                    path: py_sym.path.clone(),
                    language: Language::Python,
                    node_id: py_sym.node_id,
                    symbol: py_sym.name.clone(),
                    anchors: py_sym.anchors.clone(),
                },
                to: AsgEndpoint {
                    path: cpp_sym.path.clone(),
                    language: Language::Cpp,
                    node_id: cpp_sym.node_id,
                    symbol: cpp_sym.name.clone(),
                    anchors: cpp_sym.anchors.clone(),
                },
                ordinal,
            });
            ordinal += 1;
        }
    }

    AsgMapping { symbols, edges }
}

fn collect_cpp_functions(parsed: &ParseResult, source: &str) -> Vec<(String, u64, NodeHash)> {
    let mut out = Vec::new();
    walk_cpp_functions(&parsed.root, source, &mut out);
    out
}

fn walk_cpp_functions(node: &AstNode, source: &str, out: &mut Vec<(String, u64, NodeHash)>) {
    if node.kind == "function_definition" {
        let end = node.end_byte.min(source.len());
        let start = node.start_byte.min(end);
        let span = &source[start..end];
        if let Some(name) = extract_cpp_fn_name(span) {
            out.push((name, node.id, node.hash.clone()));
        }
    }
    for child in &node.children {
        walk_cpp_functions(child, source, out);
    }
}

fn extract_cpp_fn_name(span: &str) -> Option<String> {
    let brace = span.find('{')?;
    let sig = span[..brace].trim();
    let open = sig.rfind('(')?;
    let before = sig[..open].trim_end();
    let name = before
        .split_whitespace()
        .last()
        .map(|s| s.trim_start_matches('*').trim_start_matches('&'))?;
    if name.is_empty()
        || matches!(
            name,
            "if" | "for" | "while" | "switch" | "return" | "sizeof"
        )
    {
        return None;
    }
    let clean: String = name
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
        .collect();
    if clean.is_empty() {
        None
    } else {
        Some(clean)
    }
}
