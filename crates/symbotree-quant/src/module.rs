//! QUANT-902: low-latency C++ execution module generation.
//!
//! Consumes a QUANT-901 [`TranslateReport`], drives the Local AST Surgery
//! Decoder to emit locality-/branch-optimized native kernels
//! (`quant_execution_module`), compiles the resulting TU with `g++ -O3`,
//! persists the module AST hash, and benchmarks against the original Python
//! strategy (DoD: ≥10× latency improvement).
//!
//! QUANT-903 optionally gates the emitted module with Z3/OfflineSmt BMC so
//! every order-execution path is structurally dependent on a pre-trade risk
//! check before the module is admitted (compile / cache / bench).
//!
//! QUANT-904 optionally attaches bpftime userspace probes to high-risk
//! execution / risk-check AST nodes after admission, measuring
//! signal→order latency mapped to static \(H_{node}\) hashes.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use symbotree_cache::{AstCache, ExecutionModuleRecord};
use symbotree_core::AstNode;
use symbotree_core::{Language, NodeHash, SurgeryIntent, SurgeryOp};
use symbotree_decoder::{
    compile_cpp_binary, compile_native, cpp_toolchain_available, decode_locally, DecodeRequest,
    NativeCompiler,
};
use symbotree_parser::parse_source;
use tempfile::{Builder, NamedTempFile};
use tracing::info;

use crate::latency_profile::{
    profile_execution_latency, LatencyProfileOptions, LatencyProfileReport,
};
use crate::ops::QuantOpKind;
use crate::pipeline::{translate_python_to_cpp, TranslateOptions, TranslateReport};
use crate::risk_gate::{gate_execution_module, RiskGateOptions, RiskGateReport};
use crate::validate::fixture_prices;

/// Minimum C++-vs-Python speedup required by QUANT-902 DoD.
pub const MIN_SPEEDUP: f64 = 10.0;

/// Default price-series length for the latency benchmark.
pub const BENCH_N: usize = 20_000;
/// Default iteration count for the latency benchmark.
pub const BENCH_ITERS: usize = 40;

/// Options for [`generate_execution_module`].
#[derive(Debug, Clone)]
pub struct ModuleOptions {
    /// Persist the module AST + `execution_modules` row into `cache`.
    pub cache_write: bool,
    /// Override the generated module path (defaults to `<stem>.module.cpp`).
    pub module_path: Option<String>,
    /// Directory for the linked native binary (temp dir when `None`).
    pub binary_dir: Option<PathBuf>,
    /// Run the Python-vs-C++ latency benchmark (DoD ≥10×).
    pub benchmark: bool,
    /// Price-series length for the benchmark.
    pub bench_n: usize,
    /// Iteration count for the benchmark.
    pub bench_iters: usize,
    /// QUANT-903: run Z3/OfflineSmt structural risk gatekeeping before admit.
    pub smt_gate: bool,
    /// QUANT-903 DoD: inject an exception-branch risk bypass (expect reject).
    pub inject_risk_bypass: bool,
    /// QUANT-904: attach bpftime probes and profile signal→order latency.
    pub latency_profile: bool,
}

impl Default for ModuleOptions {
    fn default() -> Self {
        Self {
            cache_write: true,
            module_path: None,
            binary_dir: None,
            benchmark: true,
            bench_n: BENCH_N,
            bench_iters: BENCH_ITERS,
            smt_gate: false,
            inject_risk_bypass: false,
            latency_profile: false,
        }
    }
}

/// Latency benchmark report (Python wall time vs C++ binary).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LatencyBenchReport {
    pub python_ns: u128,
    pub cpp_ns: u128,
    pub speedup: f64,
    pub n: usize,
    pub iters: usize,
    pub passed: bool,
    pub detail: String,
}

/// Result of QUANT-902 execution-module generation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModuleReport {
    pub py_path: String,
    pub module_path: String,
    pub module_root_hash: NodeHash,
    pub module_source: String,
    pub binary_path: Option<String>,
    pub compiled: bool,
    pub syntax_ok: bool,
    pub decoder_applied: usize,
    pub llm_syntax_bypassed: bool,
    pub op_kind: String,
    pub bench: Option<LatencyBenchReport>,
    /// QUANT-903 Z3 structural risk gatekeeping (present when `smt_gate`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub risk_gate: Option<RiskGateReport>,
    /// QUANT-904 eBPF / bpftime latency profile (present when `latency_profile`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub latency_profile: Option<LatencyProfileReport>,
    /// True when QUANT-903 blocked emission (SMT reject / bypass).
    #[serde(default)]
    pub module_blocked: bool,
    pub ok: bool,
}

/// End-to-end: QUANT-901 translate → Decoder optimized module → compile → bench.
pub fn generate_execution_module_from_python(
    py_path: &str,
    python_source: &str,
    cache: &mut AstCache,
    translate_options: &TranslateOptions,
    module_options: &ModuleOptions,
) -> Result<ModuleReport> {
    let translate = translate_python_to_cpp(py_path, python_source, cache, translate_options)?;
    generate_execution_module(&translate, cache, module_options)
}

/// Drive the Local AST Surgery Decoder over a QUANT-901 translation to emit
/// a high-performance C++ execution module, then compile and optionally bench.
pub fn generate_execution_module(
    translate: &TranslateReport,
    cache: &mut AstCache,
    options: &ModuleOptions,
) -> Result<ModuleReport> {
    let module_path = options
        .module_path
        .clone()
        .unwrap_or_else(|| default_module_path(&translate.py_path));

    let op_kind = primary_op_kind(translate);
    let targets = surgery_targets(translate)?;
    if targets.is_empty() {
        bail!(
            "QUANT-902: no Decoder surgery targets in translated C++ {}",
            translate.cpp_path
        );
    }

    let intents: Vec<SurgeryIntent> = targets
        .iter()
        .map(|(hash, name)| SurgeryIntent {
            target_hash: hash.clone(),
            operation: SurgeryOp::Replace {
                replacement_kind: "quant_execution_module".into(),
            },
            rationale: format!(
                "QUANT-902: emit locality-/branch-optimized native kernel for {name}"
            ),
        })
        .collect();

    let request = DecodeRequest {
        path: translate.cpp_path.clone(),
        language: Language::Cpp,
        source: translate.cpp_source.clone(),
        intents,
        require_smt_admission: false,
    };

    // Decoder emission is local/deterministic; compile verification is separate
    // so missing toolchains still exercise surgery + reparse.
    let decode = decode_locally(&request, None, None).map_err(|err| {
        anyhow::anyhow!("QUANT-902 Decoder failed to emit execution module: {err}")
    })?;

    let mut module_source = decode.modified_source;
    // Surgery preserves surrounding text (includes stay). Stamp QUANT-902 marker.
    if !module_source.contains("QUANT-902") {
        module_source = format!(
            "// QUANT-902 low-latency execution module (Decoder quant_execution_module).\n{module_source}"
        );
    }

    // QUANT-903: Z3 structural risk gatekeeping before compile / cache admit.
    let mut risk_gate = None;
    let mut module_blocked = false;
    if options.smt_gate || options.inject_risk_bypass {
        let gate_opts = RiskGateOptions {
            inject_exception_bypass: options.inject_risk_bypass,
            inject_intent_bypass: options.inject_risk_bypass,
            inject_risk_scaffold: true,
            ..RiskGateOptions::default()
        };
        let gate = gate_execution_module(cache, &module_path, &module_source, &gate_opts)
            .context("QUANT-903 Z3 structural risk gatekeeping")?;
        module_source = gate.gated_source.clone();
        module_blocked = !gate.module_admitted;
        risk_gate = Some(gate);

        if module_blocked {
            info!(
                py_path = %translate.py_path,
                module_path = %module_path,
                inject_risk_bypass = options.inject_risk_bypass,
                "QUANT-903 blocked execution module generation"
            );
            let root_hash = parse_source(&module_path, &module_source, Language::Cpp)
                .map(|p| p.root.hash)
                .unwrap_or_else(|_| NodeHash::from_bytes(module_source.as_bytes()));
            return Ok(ModuleReport {
                py_path: translate.py_path.clone(),
                module_path,
                module_root_hash: root_hash,
                module_source,
                binary_path: None,
                compiled: false,
                syntax_ok: false,
                decoder_applied: decode.applied,
                llm_syntax_bypassed: decode.llm_syntax_bypassed,
                op_kind,
                bench: None,
                risk_gate,
                latency_profile: None,
                module_blocked: true,
                // Accept-path reject ⇒ not ok. Intentional bypass DoD still
                // reports ok=false at the module layer; CLI maps SMT reject → exit 2.
                ok: false,
            });
        }
    }

    let syntax = if cpp_toolchain_available() {
        match NativeCompiler::from_path(&module_path) {
            Some(compiler) => compile_native(compiler, &module_path, &module_source).ok(),
            None => None,
        }
    } else {
        None
    };
    let syntax_ok = syntax.as_ref().map(|r| r.success).unwrap_or(false);
    if let Some(r) = &syntax {
        if !r.success {
            bail!("QUANT-902 module failed native syntax check: {}", r.stderr);
        }
    }

    let module_parsed = parse_source(&module_path, &module_source, Language::Cpp)
        .with_context(|| format!("parsing QUANT-902 module {module_path}"))?;

    let binary_path = if cpp_toolchain_available() {
        let bin = binary_output_path(options, &translate.py_path)?;
        let harness =
            emit_module_bench_harness(&module_source, options.bench_n, options.bench_iters);
        let report = compile_cpp_binary(&module_path, &harness, &bin)
            .with_context(|| format!("linking QUANT-902 module binary {}", bin.display()))?;
        if !report.success {
            bail!(
                "QUANT-902 g++ link failed (status={:?}): {}",
                report.status_code,
                report.stderr
            );
        }
        Some(bin.display().to_string())
    } else {
        None
    };

    if options.cache_write {
        if cache.root_hash(&translate.py_path)?.is_none() {
            bail!(
                "QUANT-902 cache_write requires the Python AST for {} to be cached \
                 (enable TranslateOptions.cache_write before generate_execution_module)",
                translate.py_path
            );
        }
        cache
            .upsert_parse(&module_parsed)
            .context("caching QUANT-902 module AST")?;
        let record = ExecutionModuleRecord {
            py_path: translate.py_path.clone(),
            module_path: module_path.clone(),
            module_root_hash: module_parsed.root.hash.clone(),
            binary_path: binary_path.clone(),
            op_kind: op_kind.clone(),
        };
        cache
            .replace_execution_modules(std::slice::from_ref(&translate.py_path), &[record])
            .context("persisting QUANT-902 execution_modules row")?;
    }

    let bench = if options.benchmark {
        Some(benchmark_python_vs_cpp(
            &translate.py_path,
            binary_path.as_deref(),
            options.bench_n,
            options.bench_iters,
        )?)
    } else {
        None
    };

    // QUANT-904: bpftime latency profiling on admitted modules. When the
    // risk scaffold was not already injected by QUANT-903, profiling ensures
    // it so risk_check / order_execute AST nodes exist for probe attach.
    let latency_profile = if options.latency_profile && !module_blocked {
        let profile_opts = LatencyProfileOptions {
            ensure_risk_scaffold: true,
            binary_dir: options.binary_dir.clone(),
            ..LatencyProfileOptions::default()
        };
        let bin = binary_path.as_deref().map(Path::new);
        Some(
            profile_execution_latency(cache, &module_path, &module_source, bin, &profile_opts)
                .context("QUANT-904 eBPF latency profiling")?,
        )
    } else {
        None
    };

    let compiled = binary_path.is_some();
    let bench_ok = bench.as_ref().map(|b| b.passed).unwrap_or(true);
    let gate_ok = risk_gate
        .as_ref()
        .map(|g| g.module_admitted)
        .unwrap_or(true);
    let latency_ok = latency_profile.as_ref().map(|p| p.ok).unwrap_or(true);
    // Offline (no g++): Decoder surgery + reparse is sufficient. Online: need
    // a syntax-clean and/or linked module, plus the ≥10× bench when requested.
    let ok = decode.reparsed_ok
        && decode.llm_syntax_bypassed
        && decode.applied > 0
        && bench_ok
        && gate_ok
        && latency_ok
        && !module_blocked
        && (compiled || syntax_ok || !cpp_toolchain_available());

    info!(
        py_path = %translate.py_path,
        module_path = %module_path,
        applied = decode.applied,
        compiled,
        "QUANT-902 execution module generated"
    );

    Ok(ModuleReport {
        py_path: translate.py_path.clone(),
        module_path,
        module_root_hash: module_parsed.root.hash,
        module_source,
        binary_path,
        compiled,
        syntax_ok,
        decoder_applied: decode.applied,
        llm_syntax_bypassed: decode.llm_syntax_bypassed,
        op_kind,
        bench,
        risk_gate,
        latency_profile,
        module_blocked,
        ok,
    })
}

fn default_module_path(py_path: &str) -> String {
    if let Some(stem) = py_path.strip_suffix(".py") {
        format!("{stem}.module.cpp")
    } else {
        format!("{py_path}.module.cpp")
    }
}

fn primary_op_kind(translate: &TranslateReport) -> String {
    for kind in [
        QuantOpKind::MovingAverageCrossover,
        QuantOpKind::BlackScholesCall,
        QuantOpKind::BlackScholesPut,
        QuantOpKind::RollingMean,
    ] {
        if translate.ops.iter().any(|o| o.kind == kind) {
            return kind.as_str().to_string();
        }
    }
    translate
        .mapped_op_kinds
        .first()
        .cloned()
        .unwrap_or_else(|| "quant_kernel".into())
}

fn surgery_targets(translate: &TranslateReport) -> Result<Vec<(NodeHash, String)>> {
    let parsed = parse_source(&translate.cpp_path, &translate.cpp_source, Language::Cpp)?;
    // Prefer whole `function_definition` spans. Tree-sitter C++ nests the
    // symbol under a declarator, so DECODER `find_named_subtree` can fall
    // back to a bare identifier — Replace on that would splice mid-signature.
    let wanted = [
        "moving_average_crossover",
        "black_scholes_call",
        "black_scholes_put",
    ];
    let mut out = Vec::new();
    collect_cpp_function_targets(&parsed.root, &translate.cpp_source, &wanted, &mut out);
    Ok(out)
}

fn collect_cpp_function_targets(
    node: &AstNode,
    source: &str,
    wanted: &[&str],
    out: &mut Vec<(NodeHash, String)>,
) {
    if node.kind == "function_definition" {
        let end = node.end_byte.min(source.len());
        let start = node.start_byte.min(end);
        let span = &source[start..end];
        if let Some(name) = extract_cpp_fn_name(span) {
            if wanted.contains(&name.as_str()) && !out.iter().any(|(_, existing)| existing == &name)
            {
                out.push((node.hash.clone(), name));
            }
        }
    }
    for child in &node.children {
        collect_cpp_function_targets(child, source, wanted, out);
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

fn binary_output_path(options: &ModuleOptions, py_path: &str) -> Result<PathBuf> {
    let stem = Path::new(py_path)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("quant_module");
    if let Some(dir) = &options.binary_dir {
        std::fs::create_dir_all(dir)?;
        Ok(dir.join(format!("{stem}_exec")))
    } else {
        let tmp = Builder::new()
            .prefix(&format!("symbotree-{stem}-"))
            .suffix(".bin")
            .tempfile()
            .context("creating temp binary path")?;
        let path = tmp.path().to_path_buf();
        // Persist path after NamedTempFile drop by keeping the name.
        drop(tmp);
        Ok(path)
    }
}

/// Standalone harness that times `BENCH_ITERS` runs of the MA crossover kernel
/// (or Black-Scholes when that is the only kernel) and prints nanoseconds.
fn emit_module_bench_harness(module_source: &str, n: usize, iters: usize) -> String {
    if module_source.contains("moving_average_crossover") {
        format!(
            r#"{module_source}
#include <chrono>
#include <cstdint>
#include <cstdio>
#include <vector>

int main() {{
    std::vector<double> prices({n});
    for (std::size_t i = 0; i < prices.size(); ++i) {{
        prices[i] = 100.0 + static_cast<double>(i % 97) * 0.25;
    }}
    volatile std::int64_t sink = 0;
    const auto t0 = std::chrono::steady_clock::now();
    for (int iter = 0; iter < {iters}; ++iter) {{
        auto signal = moving_average_crossover(prices, 5, 20);
        sink += signal.empty() ? 0 : signal[signal.size() - 1];
    }}
    const auto t1 = std::chrono::steady_clock::now();
    const auto ns = std::chrono::duration_cast<std::chrono::nanoseconds>(t1 - t0).count();
    std::printf("%lld %lld\n", static_cast<long long>(ns), static_cast<long long>(sink));
    return 0;
}}
"#
        )
    } else {
        format!(
            r#"{module_source}
#include <chrono>
#include <cstdint>
#include <cstdio>

int main() {{
    volatile double sink = 0.0;
    const auto t0 = std::chrono::steady_clock::now();
    for (int iter = 0; iter < {iters}; ++iter) {{
        sink += black_scholes_call(100.0, 100.0, 1.0, 0.05, 0.2);
    }}
    const auto t1 = std::chrono::steady_clock::now();
    const auto ns = std::chrono::duration_cast<std::chrono::nanoseconds>(t1 - t0).count();
    std::printf("%lld %.6f\n", static_cast<long long>(ns), static_cast<double>(sink));
    return 0;
}}
"#
        )
    }
}

/// Benchmark the original Python strategy against the compiled C++ module.
pub fn benchmark_python_vs_cpp(
    py_path: &str,
    binary_path: Option<&str>,
    n: usize,
    iters: usize,
) -> Result<LatencyBenchReport> {
    let python_ns = time_python_strategy(py_path, n, iters)?;
    let Some(bin) = binary_path else {
        return Ok(LatencyBenchReport {
            python_ns,
            cpp_ns: 0,
            speedup: 0.0,
            n,
            iters,
            passed: false,
            detail: "g++ unavailable; cannot assert 10x speedup".into(),
        });
    };

    let run = Command::new(bin)
        .output()
        .with_context(|| format!("running QUANT-902 binary {bin}"))?;
    if !run.status.success() {
        bail!(
            "QUANT-902 binary exited {}: {}",
            run.status,
            String::from_utf8_lossy(&run.stderr)
        );
    }
    let stdout = String::from_utf8_lossy(&run.stdout);
    let cpp_ns: u128 = stdout
        .split_whitespace()
        .next()
        .context("missing C++ timing")?
        .parse()
        .context("parsing C++ nanoseconds")?;

    let speedup = if cpp_ns == 0 {
        f64::INFINITY
    } else {
        python_ns as f64 / cpp_ns as f64
    };
    let passed = speedup >= MIN_SPEEDUP;
    Ok(LatencyBenchReport {
        python_ns,
        cpp_ns,
        speedup,
        n,
        iters,
        passed,
        detail: if passed {
            format!("C++ module is {speedup:.1}x faster than Python (DoD ≥{MIN_SPEEDUP}x)")
        } else {
            format!("speedup {speedup:.2}x < required {MIN_SPEEDUP}x")
        },
    })
}

fn time_python_strategy(py_path: &str, n: usize, iters: usize) -> Result<u128> {
    // Pure-Python nested-loop port of samples/quant/ma_crossover.py (same
    // rolling-mean + crossover semantics) so CI does not depend on Pandas.
    let script = if py_path.contains("black_scholes") {
        python_bs_bench_script(iters)
    } else {
        python_ma_bench_script(n, iters)
    };

    let mut tmp = NamedTempFile::with_suffix(".py")?;
    tmp.write_all(script.as_bytes())?;
    tmp.flush()?;

    let started = Instant::now();
    let output = Command::new("python3")
        .arg(tmp.path())
        .output()
        .context("invoking python3 for QUANT-902 baseline")?;
    let wall_ns = started.elapsed().as_nanos();
    if !output.status.success() {
        bail!(
            "python baseline failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    // Prefer the script's steady-clock measurement; fall back to wall time.
    if let Some(tok) = stdout.split_whitespace().next() {
        if let Ok(ns) = tok.parse::<u128>() {
            return Ok(ns);
        }
    }
    Ok(wall_ns)
}

fn python_ma_bench_script(n: usize, iters: usize) -> String {
    format!(
        r#"
import time

def rolling_mean_at(prices, idx, window):
    if idx + 1 < window:
        return 0.0
    s = 0.0
    start = idx + 1 - window
    for i in range(start, idx + 1):
        s += prices[i]
    return s / float(window)

def moving_average_crossover(prices, short_window=5, long_window=20):
    signal = []
    for idx in range(len(prices)):
        ma_short = rolling_mean_at(prices, idx, short_window)
        ma_long = rolling_mean_at(prices, idx, long_window)
        signal.append(1 if ma_short > ma_long else -1)
    return signal

prices = [100.0 + float(i % 97) * 0.25 for i in range({n})]
sink = 0
t0 = time.perf_counter_ns()
for _ in range({iters}):
    signal = moving_average_crossover(prices, 5, 20)
    sink += signal[-1] if signal else 0
t1 = time.perf_counter_ns()
print(t1 - t0, sink)
"#
    )
}

fn python_bs_bench_script(iters: usize) -> String {
    format!(
        r#"
import math
import time

def norm_cdf(x):
    return 0.5 * (1.0 + math.erf(x / math.sqrt(2.0)))

def black_scholes_call(S, K, T, r, sigma):
    d1 = (math.log(S / K) + (r + 0.5 * sigma * sigma) * T) / (sigma * math.sqrt(T))
    d2 = d1 - sigma * math.sqrt(T)
    return S * norm_cdf(d1) - K * math.exp(-r * T) * norm_cdf(d2)

sink = 0.0
t0 = time.perf_counter_ns()
for _ in range({iters}):
    sink += black_scholes_call(100.0, 100.0, 1.0, 0.05, 0.2)
t1 = time.perf_counter_ns()
print(t1 - t0, sink)
"#
    )
}

/// Convenience: ensure the fixture price series still matches QUANT-901.
pub fn module_fixture_prices() -> Vec<f64> {
    fixture_prices()
}
