//! AST → symbol-stream serialization (STREAM-301).
//!
//! Converts the nested SQLite AST graph (CACHE-201) into a flattened,
//! LLM-readable sequence of **structural intent markers**. The stream
//! deliberately strips syntactic sugar — braces, semicolons, unnamed
//! keyword tokens — so ENGINE-401 can reason over structure without being
//! asked to regenerate raw syntax.
//!
//! # Pipeline
//!
//! 1. Prefer the cached tree (`AstCache::subtree` / `subtree_as_ast`); do not
//!    re-parse unless the caller has no cache entry yet.
//! 2. Pre-order walk, omitting punctuation / comment / string-delimiter noise.
//! 3. Emit a dense [`SymbolStream`] as a standardized JSON array (LLM-facing)
//!    or a compact length-delimited binary encoding (prefill-friendly).
//!
//! PageRank centrality + percentile thresholding live in [`rank`] (STREAM-302).
//! Semantic-anchor exemption lives in [`anchor`] / [`rank`] (STREAM-303).
//! Token-reduction / prompt-cache benchmarking lives in [`benchmark`] (STREAM-304).

mod anchor;
mod benchmark;
mod classify;
mod encode;
mod filter;
mod rank;
mod serialize;
mod session_account;

pub use anchor::{
    is_memory_allocation_name, is_risk_check_name, SemanticAnchorKind, SemanticAnchorSet,
    SEMANTIC_ANCHOR_SCORE,
};
pub use benchmark::{
    aggregate_suite, benchmark_cached_file, detect_context_loss, render_compact_stream_body,
    render_compact_symbol_body, render_llm_prompt, synthetic_enterprise_source,
    ApproxCl100kTokenizer, BenchmarkError, BenchmarkOptions, TokenReductionReport,
    TokenReductionSuiteReport, PROMPT_CACHE_TARGET, STATIC_STREAM_SCHEMA_PREFIX,
    TOKEN_REDUCTION_TARGET,
};
pub use classify::{classify_kind, IntentOp};
pub use encode::{decode_dense, encode_dense};
pub use filter::{is_punctuation_kind, is_syntactic_sugar};
pub use rank::{
    pagerank, percentile_cutoff, rank_symbol_stream, rank_symbol_stream_with_asg,
    serialize_ranked_ast, serialize_ranked_cached, RankError, RankOptions, RankedSymbol,
    RankedSymbolStream, StructuralGraph,
};
pub use serialize::{
    serialize_ast, serialize_cached, serialize_parse, StreamError, StreamOptions, StreamSymbol,
    SymbolStream,
};
pub use session_account::{
    account_session, account_session_with_options, repo_root_from_manifest_dir, BenchmarkTask,
    SessionAccountError, SessionAccountReport, TaskAccount, BENCHMARK_TASKS,
    PACK_SCHEMA_PREFIX_REF, SESSION_REDUCTION_TARGET, SESSION_SYSTEM_PROMPT, SESSION_TOOL_SCHEMAS,
};

#[cfg(test)]
mod tests {
    use super::*;
    use symbotree_cache::AstCache;
    use symbotree_core::Language;
    use symbotree_parser::parse_source;

    const CPP_FIXTURE: &str = r#"
#include <cstdio>

#define SCALE 2

int accumulate(int a, int b) {
    int total = a + b;
    return total * SCALE;
}

int describe(int value) {
    if (value > 0) {
        return 1;
    }
    return 0;
}

int main() {
    int result = accumulate(2, 3);
    return describe(result);
}
"#;

    #[test]
    fn cpp_stream_omits_punctuation_keeps_signatures_and_control_flow() {
        let parsed = parse_source("file_A.cpp", CPP_FIXTURE, Language::Cpp).unwrap();
        let mut cache = AstCache::open_in_memory().unwrap();
        cache.upsert_parse(&parsed).unwrap();

        let stream = serialize_cached(
            &cache,
            "file_A.cpp",
            Some(CPP_FIXTURE),
            StreamOptions::default(),
        )
        .unwrap();

        let json = stream.to_json_array().unwrap();
        assert!(json.is_array());

        // Raw punctuation / unnamed keyword sugar must never appear.
        for symbol in &stream.symbols {
            assert!(
                !is_punctuation_kind(&symbol.kind),
                "punctuation leaked into stream: {}",
                symbol.kind
            );
            assert!(
                !is_syntactic_sugar(&symbol.kind, symbol.named),
                "syntactic sugar leaked into stream: {} named={}",
                symbol.kind,
                symbol.named
            );
            assert!(
                symbol.kind != "{"
                    && symbol.kind != "}"
                    && symbol.kind != ";"
                    && symbol.kind != "("
                    && symbol.kind != ")"
                    && symbol.kind != ","
                    && symbol.kind != "if"
                    && symbol.kind != "return",
                "raw syntax token in stream: {}",
                symbol.kind
            );
        }

        let ops: Vec<IntentOp> = stream.symbols.iter().map(|s| s.op).collect();
        assert!(
            ops.iter().filter(|op| **op == IntentOp::Func).count() >= 3,
            "expected accumulate/describe/main function markers, got {ops:?}"
        );
        assert!(
            ops.contains(&IntentOp::If),
            "control-flow if_statement missing from {ops:?}"
        );
        assert!(
            ops.iter().filter(|op| **op == IntentOp::Return).count() >= 2,
            "return_statement markers missing from {ops:?}"
        );
        assert!(
            ops.contains(&IntentOp::Call),
            "call_expression markers missing from {ops:?}"
        );

        let func_names: Vec<&str> = stream
            .symbols
            .iter()
            .filter(|s| s.op == IntentOp::Func)
            .filter_map(|s| s.name.as_deref())
            .collect();
        for expected in ["accumulate", "describe", "main"] {
            assert!(
                func_names.contains(&expected),
                "missing function signature name {expected} in {func_names:?}"
            );
        }

        // Dense stream: far fewer symbols than raw AST nodes.
        assert!(
            stream.symbols.len() < parsed.node_count / 2,
            "stream not dense enough: {} symbols from {} nodes",
            stream.symbols.len(),
            parsed.node_count
        );

        // Round-trip dense binary encoding.
        let bytes = encode_dense(&stream);
        let decoded = decode_dense(&bytes).unwrap();
        assert_eq!(decoded.symbols.len(), stream.symbols.len());
        assert_eq!(decoded.symbols[0].op, stream.symbols[0].op);
    }

    #[test]
    fn large_python_ast_flattens_to_structural_intent_only() {
        // ~5,000-line synthetic module: many functions with control flow.
        let mut source = String::from("# STREAM-301 large fixture\n");
        for i in 0..420 {
            source.push_str(&format!(
                r#"
def fn_{i}(x: int, y: int) -> int:
    total = x + y
    if total > 0:
        for k in range(3):
            total = total + k
            if k == 1:
                total = total + 1
        return total
    elif total < 0:
        return -1
    return 0

"#
            ));
        }
        let line_count = source.lines().count();
        assert!(
            line_count >= 4_500,
            "fixture too small: {line_count} lines (want ~5000)"
        );

        let parsed = parse_source("large_synth.py", &source, Language::Python).unwrap();
        let mut cache = AstCache::open_in_memory().unwrap();
        cache.upsert_parse(&parsed).unwrap();

        let stream = serialize_cached(
            &cache,
            "large_synth.py",
            Some(&source),
            StreamOptions::default(),
        )
        .unwrap();

        assert!(!stream.symbols.is_empty());
        assert!(
            stream.symbols.len() < parsed.node_count,
            "flattened stream should be shorter than nested node count"
        );

        let mut func_count = 0usize;
        let mut if_count = 0usize;
        let mut loop_count = 0usize;
        let mut return_count = 0usize;
        for symbol in &stream.symbols {
            assert!(
                !is_syntactic_sugar(&symbol.kind, symbol.named),
                "sugar in large stream: {}",
                symbol.kind
            );
            assert!(
                matches!(
                    symbol.op,
                    IntentOp::Module
                        | IntentOp::Func
                        | IntentOp::Param
                        | IntentOp::Block
                        | IntentOp::If
                        | IntentOp::Else
                        | IntentOp::Loop
                        | IntentOp::Return
                        | IntentOp::Call
                        | IntentOp::Decl
                        | IntentOp::Type
                        | IntentOp::Ident
                        | IntentOp::Lit
                        | IntentOp::Macro
                        | IntentOp::Class
                        | IntentOp::Match
                        | IntentOp::Try
                        | IntentOp::Throw
                        | IntentOp::Anchor
                ),
                "non-intent opcode {:?}",
                symbol.op
            );
            match symbol.op {
                IntentOp::Func => func_count += 1,
                IntentOp::If => if_count += 1,
                IntentOp::Loop => loop_count += 1,
                IntentOp::Return => return_count += 1,
                _ => {}
            }
        }

        assert!(
            func_count >= 420,
            "expected 420 function markers, got {func_count}"
        );
        assert!(if_count >= 420, "expected if markers, got {if_count}");
        assert!(loop_count >= 420, "expected loop markers, got {loop_count}");
        assert!(
            return_count >= 800,
            "expected return markers across branches, got {return_count}"
        );

        // JSON array is the LLM-facing contract.
        let array = stream.to_json_array().unwrap();
        assert_eq!(array.as_array().unwrap().len(), stream.symbols.len());
    }

    #[test]
    fn serialize_parse_matches_cache_path() {
        let parsed =
            parse_source("hello.cpp", "int main() { return 0; }\n", Language::Cpp).unwrap();
        let from_parse = serialize_parse(
            &parsed,
            Some("int main() { return 0; }\n"),
            StreamOptions::default(),
        );

        let mut cache = AstCache::open_in_memory().unwrap();
        cache.upsert_parse(&parsed).unwrap();
        let from_cache = serialize_cached(
            &cache,
            "hello.cpp",
            Some("int main() { return 0; }\n"),
            StreamOptions::default(),
        )
        .unwrap();

        let ops_parse: Vec<_> = from_parse.symbols.iter().map(|s| s.op).collect();
        let ops_cache: Vec<_> = from_cache.symbols.iter().map(|s| s.op).collect();
        assert_eq!(ops_parse, ops_cache);
    }
}
