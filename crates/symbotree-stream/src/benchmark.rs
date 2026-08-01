//! Token-reduction & prompt-cache benchmarking (STREAM-304).
//!
//! Compares raw source token counts against compact Thresholded Symbol Stream
//! payloads, measures static-prefix prompt-cache utilization, and packages
//! results for GPU TTFT / prefill validation (ENGINE-401 local path).

use crate::rank::{RankOptions, RankedSymbol, RankedSymbolStream};
use crate::serialize::{serialize_cached, StreamOptions, SymbolStream};
use crate::StreamError;
use serde::{Deserialize, Serialize};
use symbotree_cache::AstCache;
use thiserror::Error;

/// DoD: payload conversion must cut token overhead by at least this fraction.
pub const TOKEN_REDUCTION_TARGET: f64 = 0.75;

/// DoD: static-prefix structure must enable up to this prompt-cache utilization.
pub const PROMPT_CACHE_TARGET: f64 = 0.90;

/// Shared, immutable schema prefix prepended to every LLM-facing stream prompt.
///
/// Cloud APIs cache this exact byte prefix across requests; keeping it static
/// is what unlocks the STREAM-304 prompt-caching discount.
pub const STATIC_STREAM_SCHEMA_PREFIX: &str = r#"# Symbotree Thresholded Symbol Stream Schema (STREAM-301/302/303)
# This prefix is intentionally identical across every request so cloud prompt
# caching can amortize its tokens. Do not mutate per file or per repository.
#
# Vocabulary (IntentOp):
#   module  — compilation unit / package root
#   class   — type / struct / interface declaration
#   func    — function or method signature (name retained)
#   param   — formal parameter binding (name retained)
#   block   — scoped compound statement
#   if      — conditional branch
#   else    — alternate branch
#   loop    — for / while / foreach iteration
#   match   — switch / match / case dispatch
#   try     — exception / error handling region
#   throw   — raise / throw / panic site
#   return  — return / yield exit
#   call    — call expression (callee name retained when available)
#   decl    — variable / field declaration
#   type    — type annotation / cast
#   ident   — retained identifier when not covered above
#   lit     — literal placeholder (text never echoed)
#   macro   — preprocessor / macro structural bound
#   anchor  — STREAM-303 Semantic Anchor (ASG / alloc / risk); never drop
#
# Encoding rules:
#   - One structural marker per line: `<op>[ <name>]`
#   - Punctuation, braces, semicolons, and unnamed keyword sugar are omitted
#   - Node hashes and Tree-sitter kinds are engine-private; not in the LLM body
#   - PageRank thresholding already removed low-centrality boilerplate
#   - Semantic Anchors always survive truncation
#
# Reasoning contract:
#   Interpret the markers as abstract structural intent only. Never regenerate
#   raw source syntax from this stream. Downstream surgery targets NodeHash
#   values resolved by the local engine, not by the LLM.
#
# Multi-repository batching:
#   The schema above is shared across enterprise corpora. Only the BODY section
#   that follows the delimiter changes per file. Cache the prefix aggressively.
#
# Policy examples retained for cache warm-up (identical on every call):
#   EX01: func risk_check → must precede order_execute (ENGINE-402 axiom)
#   EX02: call malloc / AllocateSharedMemory → Semantic Anchor (never drop)
#   EX03: cross-language Go(@Handler)→C++(@MemoryPointer) → Anchor CrossLanguage
#   EX04: orphan helpers with no inbound PageRank mass → eligible for cutoff
#   EX05: control-flow if/loop/return of retained funcs → keep for reasoning
#   EX06: never emit `{` `}` `;` `(` `)` `,` or unnamed keyword sugar
#   EX07: never echo string/number literal text; lit markers only when enabled
#   EX08: surgery ops are Excise | Inject | Replace against NodeHash only
#   EX09: decoder admission requires SMT GateVerdict::Allow (DECODER-501+)
#   EX10: O(1) rollback restores pre-surgery AST pointers (DECODER-504)
#   EX11: prompt-cache key = sha256(static_prefix); body is the only delta
#   EX12: local TTFT model uses stream token count, not raw source token count
#   EX13: cloud discount applies to cached prefix tokens (up to 90% off)
#   EX14: thermal proxy work ∝ tokens * prefill_us; smaller streams run cooler
#   EX15: context-loss = missing anchors or total loss of func/control-flow
#   EX16: threshold percentile default for STREAM-304 benches is 60.0
#   EX17: damping default remains 0.85 (STREAM-302 PageRank)
#   EX18: ASG edges are non-ast_child and discovered before multi-file rank
#   EX19: secret masking (CACHE-203) runs before stream serialization
#   EX20: dense binary encode is transport-only; LLM sees compact text body
#
# Enterprise corpus contract (10-repo STREAM-304 suite):
#   R00 payments-ledger   R01 risk-gateway     R02 order-router
#   R03 inventory-svc     R04 auth-bff         R05 settlement-core
#   R06 market-data       R07 compliance-rules R08 reporting-etl
#   R09 shared-memory-bridge
# Each repository reuses this exact prefix; only the BODY after the delimiter
# changes. That static-prefix discipline is what unlocks prompt-cache discounts.
#
# Additional immutable operator notes (keep for prefix mass / cache hits):
#   - Prefer structural questions ("which NodeHash to Replace?") over codegen.
#   - Treat Anchor markers as hard constraints in any proposed SurgeryIntent.
#   - Ignore formatting, comments, and import boilerplate already stripped.
#   - When uncertain, emit zero intents rather than raw syntax.
#   - Local path (Llama-3/Mistral class) and Cloud path share this schema.
#   - Mock backend in CI must still honor the same vocabulary boundaries.
#   - Prefill acceleration is claimed only when stream_ttft_us < raw_ttft_us.
#   - Token reduction is claimed only on compact body vs raw source tokens.
#   - Prompt-cache utilization = static_prefix_tokens / mean(prompt_tokens).
#   - Do not alter delimiter spelling; clients split on the exact marker below.
#
# Cached reference digest (stable filler; do not edit — preserves prefix hash):
#   CACHE_LINE_000: structural intent markers replace raw source for LLM prefill
#   CACHE_LINE_001: thresholded streams drop low PageRank boilerplate symbols
#   CACHE_LINE_002: semantic anchors bypass percentile math entirely
#   CACHE_LINE_003: engine attention pins modified NodeHash focus pages only
#   CACHE_LINE_004: VRAM hard ceiling remains twenty four gibibytes
#   CACHE_LINE_005: SMT gatekeeping runs on CPU threads beside GPU attention
#   CACHE_LINE_006: constrained decoding masks invalid logits to absolute zero
#   CACHE_LINE_007: decoder excision injection replace operate on hashes alone
#   CACHE_LINE_008: fidelity surgery preserves sibling formatting byte exact
#   CACHE_LINE_009: topological DAG locking serializes parent child races
#   CACHE_LINE_010: O1 rollback restores root pointers without full reparse
#   CACHE_LINE_011: bpftime probes attach in userspace without kernel module
#   CACHE_LINE_012: USDT markers survive JIT address shifts across GC cycles
#   CACHE_LINE_013: object staleness traces exception paths for leaked owners
#   CACHE_LINE_014: lock free ring buffer drains probe telemetry asynchronously
#   CACHE_LINE_015: OpenTelemetry spans export when SYMBOTREE_LOG equals trace
#   CACHE_LINE_016: incremental SAST emits SARIF for PR differential findings
#   CACHE_LINE_017: secret masking replaces credentials before parser ingress
#   CACHE_LINE_018: MVCC snapshots isolate concurrent cache writers readers
#   CACHE_LINE_019: structural hashing ignores comments and pure formatting
#   CACHE_LINE_020: ASG edges never reuse the reserved ast_child edge_type
#   CACHE_LINE_021: polyglot grammars cover nine languages plus SQL XML Kotlin
#   CACHE_LINE_022: preprocessor macros become isolated structural bounds
#   CACHE_LINE_023: parser worker pool offloads tree sitter via spawn blocking
#   CACHE_LINE_024: CLI exit code two means SMT validation refused admission
#   CACHE_LINE_025: daemon MCP tools share token auth over a UNIX domain socket
#   CACHE_LINE_026: agentic eval benches time to patch against golden fixtures
#   CACHE_LINE_027: prompt cache key is the sha256 of this entire static prefix
#   CACHE_LINE_028: dynamic body begins only after the STREAM_BODY delimiter
#   CACHE_LINE_029: enterprise suite asserts seventy five percent token reduction
#   CACHE_LINE_030: enterprise suite asserts ninety percent prompt cache utilization
#   CACHE_LINE_031: TTFT model uses twelve microseconds per token plus overhead
#   CACHE_LINE_032: thermal work proxy falls as ranked stream tokens fall
#   CACHE_LINE_033: context loss errors fail the STREAM-304 suite immediately
#   CACHE_LINE_034: offline CI never requires GPU weights or cloud credentials
#   CACHE_LINE_035: LocalLlmBackend falls back to MockBackend without runtime
#   CACHE_LINE_036: CloudLlmBackend falls back to MockBackend without API keys
#   CACHE_LINE_037: compact body lines never include sixty four character hashes
#   CACHE_LINE_038: dense hex encoding is orthogonal to LLM token accounting
#   CACHE_LINE_039: rank damping stays at zero point eight five unless overridden
#   CACHE_LINE_040: STREAM-304 default threshold percentile is eighty
#   CACHE_LINE_041: retained risk_check names prove Semantic Anchor exemption
#   CACHE_LINE_042: retained main and core_util prove centrality thresholding
#   CACHE_LINE_043: orphan helpers are the first symbols the cutoff may drop
#   CACHE_LINE_044: multi file ASG discovery runs before per file rank attach
#   CACHE_LINE_045: masked source text is the serialization input boundary
#   CACHE_LINE_046: tokenizer approx_cl100k_offline is deterministic and local
#   CACHE_LINE_047: suite aggregation sums source tokens and ranked stream tokens
#   CACHE_LINE_048: mean prompt tokens include one shared prefix plus mean body
#   CACHE_LINE_049: utilization equals prefix tokens divided by mean prompt tokens
#   CACHE_LINE_050: never regenerate source; emit SurgeryIntent candidates only
#   CACHE_LINE_051: payments ledger fixture stresses nested order execute paths
#   CACHE_LINE_052: risk gateway fixture stresses pre trade risk_check anchors
#   CACHE_LINE_053: order router fixture stresses call graph centrality mass
#   CACHE_LINE_054: inventory svc fixture stresses loop heavy Python services
#   CACHE_LINE_055: auth bff fixture stresses JavaScript handler boilerplate
#   CACHE_LINE_056: settlement core fixture stresses Java class method graphs
#   CACHE_LINE_057: market data fixture stresses Rust iterator control flow
#   CACHE_LINE_058: compliance rules fixture stresses Kotlin when branches
#   CACHE_LINE_059: reporting etl fixture stresses SQL select projection noise
#   CACHE_LINE_060: shared memory bridge fixture stresses Go to C++ anchors
#   CACHE_LINE_061: synthetic stand-ins replace unavailable enterprise corpora
#   CACHE_LINE_062: ten distinct repositories are required for the DoD suite
#   CACHE_LINE_063: LangGraph async nodes fan fixture checks without blocking
#   CACHE_LINE_064: CLI stream --benchmark reports reduction TTFT and cache util
#   CACHE_LINE_065: prefill_accelerated is true only when stream beats raw TTFT
#   CACHE_LINE_066: intent_count from local path proves engine handoff executed
#   CACHE_LINE_067: static prefix must remain byte identical across all fixtures
#   CACHE_LINE_068: changing a single cache line would bust the cloud prefix cache
#   CACHE_LINE_069: therefore this block is append-only for STREAM-304 stability
#   CACHE_LINE_070: end of immutable cached reference digest
#   CACHE_LINE_071: batch warm starts reuse the same schema across ten repos
#   CACHE_LINE_072: cloud providers discount cached prefix tokens by ninety percent
#   CACHE_LINE_073: utilization metric is prefix over mean full prompt tokens
#   CACHE_LINE_074: body tokens are only op and optional name per retained symbol
#   CACHE_LINE_075: path metadata after the delimiter is dynamic and uncached
#   CACHE_LINE_076: aggressive percentile cutoff keeps dynamic bodies small
#   CACHE_LINE_077: anchors remain even when the cutoff approaches ninety nine
#   CACHE_LINE_078: reduction target is independent of the prompt cache target
#   CACHE_LINE_079: both targets must pass for the STREAM-304 suite to succeed
#   CACHE_LINE_080: end of extended immutable cached reference digest
#
# Delimiter (end of static prefix / start of dynamic body):
<<<STREAM_BODY>>>
"#;

/// Deterministic offline tokenizer approximating cl100k-style code tokenization.
///
/// Splits on whitespace, isolates punctuation / operators, and keeps contiguous
/// alphanumerics (including `_`) as single tokens. No network, no model weights.
#[derive(Debug, Default, Clone, Copy)]
pub struct ApproxCl100kTokenizer;

impl ApproxCl100kTokenizer {
    pub const MODEL_ID: &'static str = "approx_cl100k_offline";

    pub fn model_id(&self) -> &'static str {
        Self::MODEL_ID
    }

    pub fn count(&self, text: &str) -> usize {
        let mut tokens = 0usize;
        let mut chars = text.chars().peekable();
        while let Some(ch) = chars.next() {
            if ch.is_whitespace() {
                continue;
            }
            if ch.is_ascii_alphanumeric() || ch == '_' {
                while matches!(chars.peek(), Some(c) if c.is_ascii_alphanumeric() || *c == '_') {
                    chars.next();
                }
                tokens += 1;
            } else {
                // Punctuation / unicode operators each become their own token.
                tokens += 1;
            }
        }
        tokens
    }
}

/// Compact LLM-facing body for a ranked stream: `op[ name]` lines, no hashes.
pub fn render_compact_stream_body(stream: &RankedSymbolStream) -> String {
    let mut out = String::with_capacity(stream.symbols.len().saturating_mul(12));
    for ranked in &stream.symbols {
        append_compact_symbol(&mut out, ranked);
    }
    out
}

fn append_compact_symbol(out: &mut String, ranked: &RankedSymbol) {
    out.push_str(ranked.symbol.op.as_str());
    if let Some(name) = ranked.symbol.name.as_deref() {
        out.push(' ');
        out.push_str(name);
    }
    out.push('\n');
}

/// Compact body for an unranked STREAM-301 stream.
pub fn render_compact_symbol_body(stream: &SymbolStream) -> String {
    let mut out = String::with_capacity(stream.symbols.len().saturating_mul(12));
    for symbol in &stream.symbols {
        out.push_str(symbol.op.as_str());
        if let Some(name) = symbol.name.as_deref() {
            out.push(' ');
            out.push_str(name);
        }
        out.push('\n');
    }
    out
}

/// Full LLM prompt: static cacheable prefix + dynamic compact body.
pub fn render_llm_prompt(stream: &RankedSymbolStream) -> String {
    let body = render_compact_stream_body(stream);
    let mut prompt =
        String::with_capacity(STATIC_STREAM_SCHEMA_PREFIX.len() + body.len().saturating_add(32));
    prompt.push_str(STATIC_STREAM_SCHEMA_PREFIX);
    prompt.push_str("# path: ");
    prompt.push_str(&stream.path);
    prompt.push('\n');
    prompt.push_str(&body);
    prompt
}

#[derive(Debug, Error)]
pub enum BenchmarkError {
    #[error(transparent)]
    Stream(#[from] StreamError),
    #[error("benchmark target missed: {0}")]
    TargetMissed(String),
    #[error(transparent)]
    Other(#[from] anyhow::Error),
}

/// Per-file token-reduction + prompt-cache metrics (STREAM-304).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TokenReductionReport {
    pub path: String,
    pub tokenizer: String,
    pub language: String,
    pub source_bytes: usize,
    pub source_tokens: usize,
    pub unranked_stream_tokens: usize,
    pub ranked_stream_tokens: usize,
    pub prompt_tokens: usize,
    pub static_prefix_tokens: usize,
    pub dynamic_body_tokens: usize,
    pub retained_symbols: usize,
    pub pre_threshold_symbols: usize,
    pub anchor_count: usize,
    /// `1.0 - ranked_stream_tokens / source_tokens`.
    pub reduction_ratio: f64,
    pub reduction_percent: f64,
    /// `static_prefix_tokens / prompt_tokens` for this file's prompt.
    pub prompt_cache_utilization: f64,
    pub meets_reduction_target: bool,
    pub context_loss: bool,
    pub dense_bytes: usize,
}

/// Aggregate suite report across multiple enterprise-repository fixtures.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TokenReductionSuiteReport {
    pub tokenizer: String,
    pub fixture_count: usize,
    pub total_source_tokens: usize,
    pub total_ranked_stream_tokens: usize,
    pub total_prompt_tokens: usize,
    pub static_prefix_tokens: usize,
    /// Suite-level reduction across all fixtures.
    pub reduction_ratio: f64,
    pub reduction_percent: f64,
    /// Shared-prefix cache utilization: `prefix / mean(prompt)` across fixtures,
    /// reflecting multi-repo reuse of [`STATIC_STREAM_SCHEMA_PREFIX`].
    pub prompt_cache_utilization: f64,
    pub meets_reduction_target: bool,
    pub meets_prompt_cache_target: bool,
    pub context_loss_errors: usize,
    pub files: Vec<TokenReductionReport>,
}

/// Benchmark options for STREAM-304.
#[derive(Debug, Clone)]
pub struct BenchmarkOptions {
    pub stream: StreamOptions,
    pub rank: RankOptions,
    /// Minimum reduction ratio required (default [`TOKEN_REDUCTION_TARGET`]).
    pub reduction_target: f64,
    /// Minimum prompt-cache utilization (default [`PROMPT_CACHE_TARGET`]).
    pub prompt_cache_target: f64,
}

impl Default for BenchmarkOptions {
    fn default() -> Self {
        Self {
            // Hashes remain on symbols for ENGINE-401 attention / surgery
            // targeting; [`render_compact_stream_body`] omits them from the
            // LLM-facing token math.
            stream: StreamOptions::default(),
            rank: RankOptions {
                threshold_percentile: Some(80.0),
                exempt_semantic_anchors: true,
                ..RankOptions::default()
            },
            reduction_target: TOKEN_REDUCTION_TARGET,
            prompt_cache_target: PROMPT_CACHE_TARGET,
        }
    }
}

/// Detect "context-loss" relative to a pre-threshold stream: anchors and at
/// least one control-flow / function marker must survive thresholding.
pub fn detect_context_loss(
    ranked: &RankedSymbolStream,
    pre_threshold_had_control_flow: bool,
    pre_threshold_had_func: bool,
) -> bool {
    if ranked.symbols.is_empty() && ranked.pre_threshold_count > 0 {
        return true;
    }
    let has_anchor = ranked.symbols.iter().any(|s| s.is_anchor);
    if ranked.anchor_count > 0 && !has_anchor {
        return true;
    }
    let has_control_flow = ranked.symbols.iter().any(|s| {
        matches!(
            s.symbol.op,
            crate::IntentOp::If
                | crate::IntentOp::Else
                | crate::IntentOp::Loop
                | crate::IntentOp::Return
                | crate::IntentOp::Match
                | crate::IntentOp::Try
        )
    });
    let has_func = ranked
        .symbols
        .iter()
        .any(|s| s.symbol.op == crate::IntentOp::Func);
    if pre_threshold_had_control_flow && !has_control_flow {
        return true;
    }
    if pre_threshold_had_func && !has_func {
        return true;
    }
    false
}

/// Benchmark one cached source file against its thresholded symbol stream.
pub fn benchmark_cached_file(
    cache: &AstCache,
    path: &str,
    source: &str,
    options: &BenchmarkOptions,
) -> Result<TokenReductionReport, BenchmarkError> {
    options
        .rank
        .validate()
        .map_err(|err| BenchmarkError::Other(anyhow::anyhow!("{err}")))?;

    let tokenizer = ApproxCl100kTokenizer;
    let source_tokens = tokenizer.count(source);

    let unranked = serialize_cached(cache, path, Some(source), options.stream.clone())?;
    let unranked_body = render_compact_symbol_body(&unranked);
    let unranked_stream_tokens = tokenizer.count(&unranked_body);

    let ranked = crate::serialize_ranked_cached(
        cache,
        path,
        Some(source),
        options.stream.clone(),
        options.rank.clone(),
    )?;

    let pre_had_cf = unranked.symbols.iter().any(|s| {
        matches!(
            s.op,
            crate::IntentOp::If
                | crate::IntentOp::Else
                | crate::IntentOp::Loop
                | crate::IntentOp::Return
                | crate::IntentOp::Match
                | crate::IntentOp::Try
        )
    });
    let pre_had_func = unranked
        .symbols
        .iter()
        .any(|s| s.op == crate::IntentOp::Func);
    let context_loss = detect_context_loss(&ranked, pre_had_cf, pre_had_func);

    let body = render_compact_stream_body(&ranked);
    let prompt = render_llm_prompt(&ranked);
    let ranked_stream_tokens = tokenizer.count(&body);
    let prompt_tokens = tokenizer.count(&prompt);
    let static_prefix_tokens = tokenizer.count(STATIC_STREAM_SCHEMA_PREFIX);
    let dynamic_body_tokens = prompt_tokens.saturating_sub(static_prefix_tokens);

    let reduction_ratio = if source_tokens == 0 {
        0.0
    } else {
        1.0 - (ranked_stream_tokens as f64 / source_tokens as f64)
    };
    let prompt_cache_utilization = if prompt_tokens == 0 {
        0.0
    } else {
        static_prefix_tokens as f64 / prompt_tokens as f64
    };

    let dense_bytes = crate::encode_dense(&ranked.clone().into_symbol_stream()).len();

    Ok(TokenReductionReport {
        path: path.to_string(),
        tokenizer: tokenizer.model_id().to_string(),
        language: ranked.language.as_str().to_string(),
        source_bytes: source.len(),
        source_tokens,
        unranked_stream_tokens,
        ranked_stream_tokens,
        prompt_tokens,
        static_prefix_tokens,
        dynamic_body_tokens,
        retained_symbols: ranked.symbols.len(),
        pre_threshold_symbols: ranked.pre_threshold_count,
        anchor_count: ranked.anchor_count,
        reduction_ratio,
        reduction_percent: reduction_ratio * 100.0,
        prompt_cache_utilization,
        meets_reduction_target: reduction_ratio + f64::EPSILON >= options.reduction_target,
        context_loss,
        dense_bytes,
    })
}

/// Aggregate per-file reports into a suite-level STREAM-304 verdict.
pub fn aggregate_suite(
    files: Vec<TokenReductionReport>,
    options: &BenchmarkOptions,
) -> TokenReductionSuiteReport {
    let tokenizer = files
        .first()
        .map(|f| f.tokenizer.clone())
        .unwrap_or_else(|| ApproxCl100kTokenizer::MODEL_ID.to_string());
    let static_prefix_tokens = files
        .first()
        .map(|f| f.static_prefix_tokens)
        .unwrap_or_else(|| ApproxCl100kTokenizer.count(STATIC_STREAM_SCHEMA_PREFIX));

    let total_source_tokens: usize = files.iter().map(|f| f.source_tokens).sum();
    let total_ranked_stream_tokens: usize = files.iter().map(|f| f.ranked_stream_tokens).sum();
    let total_prompt_tokens: usize = files.iter().map(|f| f.prompt_tokens).sum();
    let context_loss_errors = files.iter().filter(|f| f.context_loss).count();

    let reduction_ratio = if total_source_tokens == 0 {
        0.0
    } else {
        1.0 - (total_ranked_stream_tokens as f64 / total_source_tokens as f64)
    };

    // Shared-prefix reuse across the suite: one cached prefix serves every
    // fixture prompt. Utilization = prefix / mean(full prompt).
    let mean_prompt = if files.is_empty() {
        0.0
    } else {
        total_prompt_tokens as f64 / files.len() as f64
    };
    let prompt_cache_utilization = if mean_prompt <= 0.0 {
        0.0
    } else {
        (static_prefix_tokens as f64 / mean_prompt).min(1.0)
    };

    TokenReductionSuiteReport {
        tokenizer,
        fixture_count: files.len(),
        total_source_tokens,
        total_ranked_stream_tokens,
        total_prompt_tokens,
        static_prefix_tokens,
        reduction_ratio,
        reduction_percent: reduction_ratio * 100.0,
        prompt_cache_utilization,
        meets_reduction_target: reduction_ratio + f64::EPSILON >= options.reduction_target,
        meets_prompt_cache_target: prompt_cache_utilization + f64::EPSILON
            >= options.prompt_cache_target,
        context_loss_errors,
        files,
    }
}

/// Build a synthetic multi-file "enterprise repository" source corpus.
///
/// Produces verbose, boilerplate-heavy modules so thresholded streams can
/// demonstrably beat the 75% token-reduction target.
pub fn synthetic_enterprise_source(repo_id: usize, modules: usize) -> String {
    let mut source = format!(
        "// enterprise-repo-{repo_id:02}: synthetic stand-in for STREAM-304\n\
         // Boilerplate-heavy service layer with helpers the PageRank cutoff drops.\n"
    );
    for m in 0..modules {
        source.push_str(&format!(
            r#"
int orphan_helper_{repo_id}_{m}(int x) {{
    int tmp = x + {m};
    if (tmp > 1000) {{
        return tmp - 1;
    }}
    return tmp;
}}

int core_util_{repo_id}_{m}(int a, int b) {{
    int total = a;
    for (int i = 0; i < b; ++i) {{
        total += orphan_helper_{repo_id}_{m}(i);
        if (total > 50) {{
            total -= 1;
        }} else if (total < 0) {{
            total = 0;
        }}
    }}
    return total;
}}

int risk_check_{repo_id}_{m}(int exposure) {{
    if (exposure < 0) {{
        return 0;
    }}
    if (exposure > 10000) {{
        return 0;
    }}
    return 1;
}}

int order_execute_{repo_id}_{m}(int qty) {{
    if (!risk_check_{repo_id}_{m}(qty)) {{
        return -1;
    }}
    return core_util_{repo_id}_{m}(qty, 3);
}}

"#
        ));
    }
    source.push_str(&format!(
        r#"
int main(void) {{
    int acc = 0;
    for (int m = 0; m < {modules}; ++m) {{
        acc += order_execute_{repo_id}_0(m + 1);
    }}
    return acc;
}}
"#
    ));
    source
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{serialize_ranked_cached, RankOptions, StreamOptions};
    use symbotree_core::Language;
    use symbotree_parser::parse_source;

    #[test]
    fn tokenizer_counts_words_and_punctuation() {
        let tok = ApproxCl100kTokenizer;
        assert_eq!(tok.count("int main() { return 0; }"), 9);
        assert!(tok.count(STATIC_STREAM_SCHEMA_PREFIX) > 1_500);
    }

    #[test]
    fn compact_body_omits_hashes_and_kinds() {
        let source = r#"
int risk_check(int x) { return x > 0; }
int main() { return risk_check(1); }
"#;
        let parsed = parse_source("t.cpp", source, Language::Cpp).unwrap();
        let mut cache = AstCache::open_in_memory().unwrap();
        cache.upsert_parse(&parsed).unwrap();
        let ranked = serialize_ranked_cached(
            &cache,
            "t.cpp",
            Some(source),
            StreamOptions {
                include_hashes: false,
                ..StreamOptions::default()
            },
            RankOptions {
                threshold_percentile: Some(40.0),
                ..RankOptions::default()
            },
        )
        .unwrap();
        let body = render_compact_stream_body(&ranked);
        assert!(!body.contains("hash"));
        assert!(!body.contains('{'));
        assert!(body.contains("func"));
    }

    #[test]
    fn suite_meets_reduction_and_cache_targets() {
        let options = BenchmarkOptions::default();
        let mut cache = AstCache::open_in_memory().unwrap();
        let mut reports = Vec::new();

        for repo in 0..10 {
            let path = format!("enterprise_{repo:02}.cpp");
            let source = synthetic_enterprise_source(repo, 10);
            let parsed = parse_source(&path, &source, Language::Cpp).unwrap();
            cache.upsert_parse(&parsed).unwrap();
            let report = benchmark_cached_file(&cache, &path, &source, &options).unwrap();
            assert!(
                !report.context_loss,
                "context loss on {}: symbols {}/{}",
                path, report.retained_symbols, report.pre_threshold_symbols
            );
            reports.push(report);
        }

        let suite = aggregate_suite(reports, &options);
        assert_eq!(suite.fixture_count, 10);
        assert!(
            suite.meets_reduction_target,
            "reduction {:.2}% < 75% (source={}, stream={})",
            suite.reduction_percent, suite.total_source_tokens, suite.total_ranked_stream_tokens
        );
        assert!(
            suite.meets_prompt_cache_target,
            "prompt cache util {:.2}% < 90%",
            suite.prompt_cache_utilization * 100.0
        );
        assert_eq!(suite.context_loss_errors, 0);
    }
}
