//! Discover quantitative structural operations in a Python AST (QUANT-901).
//!
//! Walks Tree-sitter Python nodes and maps Pandas / NumPy / math idioms onto
//! unified ASG semantic op kinds that drive C++ emission.

use serde::{Deserialize, Serialize};
use symbotree_core::{AstNode, NodeHash, ParseResult};

/// Semantic op kinds projected into the unified ASG for Python→C++ mapping.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QuantOpKind {
    DataFrame,
    RollingMean,
    VectorCompare,
    CrossoverSignal,
    Log,
    Exp,
    Sqrt,
    Erf,
    Mul,
    Div,
    Add,
    Sub,
    Function,
    BlackScholesCall,
    BlackScholesPut,
    MovingAverageCrossover,
}

impl QuantOpKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::DataFrame => "dataframe",
            Self::RollingMean => "rolling_mean",
            Self::VectorCompare => "vector_compare",
            Self::CrossoverSignal => "crossover_signal",
            Self::Log => "log",
            Self::Exp => "exp",
            Self::Sqrt => "sqrt",
            Self::Erf => "erf",
            Self::Mul => "mul",
            Self::Div => "div",
            Self::Add => "add",
            Self::Sub => "sub",
            Self::Function => "function",
            Self::BlackScholesCall => "black_scholes_call",
            Self::BlackScholesPut => "black_scholes_put",
            Self::MovingAverageCrossover => "moving_average_crossover",
        }
    }
}

/// One discovered Python structural operation tied to an AST node hash.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuantOp {
    pub kind: QuantOpKind,
    pub node_id: u64,
    pub h_node: NodeHash,
    pub symbol: String,
    /// Optional @Anchor tags (e.g. QuantKernel).
    #[serde(default)]
    pub anchors: Vec<String>,
    pub start_byte: usize,
    pub end_byte: usize,
}

/// Discover quant ops from a parsed Python research script.
pub fn discover_quant_ops(parsed: &ParseResult, source: &str) -> Vec<QuantOp> {
    let mut out = Vec::new();
    let anchors = collect_file_anchors(source);
    walk_ops(&parsed.root, source, &anchors, &mut out);
    // Promote well-known strategy kernels once their bodies are recognized.
    promote_kernels(&mut out);
    out
}

fn collect_file_anchors(source: &str) -> Vec<String> {
    let mut anchors = Vec::new();
    for line in source.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix('@') {
            let tag: String = rest
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                .collect();
            if !tag.is_empty() && !anchors.contains(&tag) {
                anchors.push(tag);
            }
        } else if let Some(idx) = trimmed.find("@") {
            let rest = &trimmed[idx + 1..];
            let tag: String = rest
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                .collect();
            if !tag.is_empty() && !anchors.contains(&tag) {
                anchors.push(tag);
            }
        }
    }
    anchors
}

fn walk_ops(node: &AstNode, source: &str, anchors: &[String], out: &mut Vec<QuantOp>) {
    let span = source_slice(source, node.start_byte, node.end_byte);

    if node.kind == "function_definition" {
        if let Some(name) = python_def_name(span) {
            out.push(QuantOp {
                kind: QuantOpKind::Function,
                node_id: node.id,
                h_node: node.hash.clone(),
                symbol: name,
                anchors: anchors.to_vec(),
                start_byte: node.start_byte,
                end_byte: node.end_byte,
            });
        }
    }

    if looks_like_call(span, &["pd.DataFrame", "DataFrame("]) {
        push_op(out, QuantOpKind::DataFrame, node, "DataFrame", anchors);
    }
    if span.contains(".rolling(") && span.contains(".mean(") {
        push_op(out, QuantOpKind::RollingMean, node, "rolling_mean", anchors);
    }
    if looks_like_call(span, &["np.where("]) {
        push_op(out, QuantOpKind::CrossoverSignal, node, "np.where", anchors);
    }
    if (span.contains('>') || span.contains('<'))
        && (span.contains("ma_short") || span.contains("ma_long") || span.contains(".values"))
    {
        push_op(
            out,
            QuantOpKind::VectorCompare,
            node,
            "vector_compare",
            anchors,
        );
    }

    // Math / NumPy vectorized kernels used by options pricing.
    if looks_like_call(span, &["math.log(", "np.log(", "log("]) && node.kind == "call" {
        push_op(out, QuantOpKind::Log, node, "log", anchors);
    }
    if looks_like_call(span, &["math.exp(", "np.exp(", "exp("]) && node.kind == "call" {
        push_op(out, QuantOpKind::Exp, node, "exp", anchors);
    }
    if looks_like_call(span, &["math.sqrt(", "np.sqrt(", "sqrt("]) && node.kind == "call" {
        push_op(out, QuantOpKind::Sqrt, node, "sqrt", anchors);
    }
    if looks_like_call(span, &["math.erf(", "erf("]) && node.kind == "call" {
        push_op(out, QuantOpKind::Erf, node, "erf", anchors);
    }

    if node.kind == "binary_operator" {
        let op_text = span.trim();
        if op_text.contains('*') {
            push_op(out, QuantOpKind::Mul, node, "mul", anchors);
        } else if op_text.contains('/') {
            push_op(out, QuantOpKind::Div, node, "div", anchors);
        } else if op_text.contains('+') {
            push_op(out, QuantOpKind::Add, node, "add", anchors);
        } else if op_text.contains('-') {
            push_op(out, QuantOpKind::Sub, node, "sub", anchors);
        }
    }

    for child in &node.children {
        walk_ops(child, source, anchors, out);
    }
}

fn promote_kernels(ops: &mut Vec<QuantOp>) {
    let has_rolling = ops.iter().any(|o| o.kind == QuantOpKind::RollingMean);
    let has_signal = ops
        .iter()
        .any(|o| o.kind == QuantOpKind::CrossoverSignal || o.kind == QuantOpKind::VectorCompare);
    let has_bs_math = ops.iter().any(|o| o.kind == QuantOpKind::Log)
        && ops.iter().any(|o| o.kind == QuantOpKind::Erf)
        && ops.iter().any(|o| o.kind == QuantOpKind::Exp);

    let mut extras = Vec::new();
    for op in ops.iter() {
        if op.kind != QuantOpKind::Function {
            continue;
        }
        if (op.symbol.contains("moving_average") || op.symbol.contains("crossover"))
            && has_rolling
            && has_signal
        {
            extras.push(QuantOp {
                kind: QuantOpKind::MovingAverageCrossover,
                node_id: op.node_id,
                h_node: op.h_node.clone(),
                symbol: op.symbol.clone(),
                anchors: op.anchors.clone(),
                start_byte: op.start_byte,
                end_byte: op.end_byte,
            });
        }
        if op.symbol.contains("black_scholes_call") && has_bs_math {
            extras.push(QuantOp {
                kind: QuantOpKind::BlackScholesCall,
                node_id: op.node_id,
                h_node: op.h_node.clone(),
                symbol: op.symbol.clone(),
                anchors: op.anchors.clone(),
                start_byte: op.start_byte,
                end_byte: op.end_byte,
            });
        }
        if op.symbol.contains("black_scholes_put") {
            extras.push(QuantOp {
                kind: QuantOpKind::BlackScholesPut,
                node_id: op.node_id,
                h_node: op.h_node.clone(),
                symbol: op.symbol.clone(),
                anchors: op.anchors.clone(),
                start_byte: op.start_byte,
                end_byte: op.end_byte,
            });
        }
    }
    ops.extend(extras);
}

fn push_op(
    out: &mut Vec<QuantOp>,
    kind: QuantOpKind,
    node: &AstNode,
    symbol: &str,
    anchors: &[String],
) {
    // Prefer the tightest (leaf-ish) node; skip duplicates of the same kind+id.
    if out.iter().any(|o| o.kind == kind && o.node_id == node.id) {
        return;
    }
    out.push(QuantOp {
        kind,
        node_id: node.id,
        h_node: node.hash.clone(),
        symbol: symbol.to_string(),
        anchors: anchors.to_vec(),
        start_byte: node.start_byte,
        end_byte: node.end_byte,
    });
}

fn looks_like_call(span: &str, needles: &[&str]) -> bool {
    needles.iter().any(|n| span.contains(n))
}

fn source_slice(source: &str, start: usize, end: usize) -> &str {
    let end = end.min(source.len());
    let start = start.min(end);
    &source[start..end]
}

fn python_def_name(span: &str) -> Option<String> {
    for line in span.lines() {
        let trimmed = line.trim_start();
        if let Some(rest) = trimmed.strip_prefix("def ") {
            let name: String = rest
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                .collect();
            if !name.is_empty() {
                return Some(name);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use symbotree_core::Language;
    use symbotree_parser::parse_source;

    #[test]
    fn discovers_ma_crossover_ops() {
        let source = include_str!("../../../samples/quant/ma_crossover.py");
        let parsed = parse_source("ma_crossover.py", source, Language::Python).unwrap();
        let ops = discover_quant_ops(&parsed, source);
        assert!(ops.iter().any(|o| o.kind == QuantOpKind::DataFrame));
        assert!(ops.iter().any(|o| o.kind == QuantOpKind::RollingMean));
        assert!(ops
            .iter()
            .any(|o| o.kind == QuantOpKind::MovingAverageCrossover));
        assert!(ops
            .iter()
            .any(|o| o.anchors.iter().any(|a| a == "QuantKernel")));
    }

    #[test]
    fn discovers_black_scholes_ops() {
        let source = include_str!("../../../samples/quant/black_scholes.py");
        let parsed = parse_source("black_scholes.py", source, Language::Python).unwrap();
        let ops = discover_quant_ops(&parsed, source);
        assert!(ops.iter().any(|o| o.kind == QuantOpKind::Log));
        assert!(ops.iter().any(|o| o.kind == QuantOpKind::Erf));
        assert!(ops.iter().any(|o| o.kind == QuantOpKind::BlackScholesCall));
    }
}
