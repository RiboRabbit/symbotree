//! Execute QA-1202 scenarios through the Local AST Surgery Decoder.

use crate::catalog::{Scenario, ScenarioManifest};
use crate::report::{BenchMetrics, ScenarioResult};
use anyhow::{anyhow, Context, Result};
use std::time::Instant;
use symbotree_core::{Language, SurgeryIntent, SurgeryOp};
use symbotree_decoder::{decode_locally, find_named_subtree, DecodeRequest, NativeCompiler};
use symbotree_parser::{contains_error_or_missing, parse_source};

#[derive(Debug, Clone)]
pub struct EvaluationOutcome {
    pub results: Vec<ScenarioResult>,
    pub metrics: BenchMetrics,
}

/// Run every scenario in `manifest` (Pass@1 — single attempt each).
pub fn run_evaluation(manifest: &ScenarioManifest) -> Result<EvaluationOutcome> {
    let mut results = Vec::with_capacity(manifest.scenarios.len());
    for scenario in &manifest.scenarios {
        results.push(run_scenario(scenario)?);
    }
    let metrics = BenchMetrics::from_results(&results);
    Ok(EvaluationOutcome { results, metrics })
}

/// Drive one scenario through decoder admission-free `decode_locally`
/// (same surface as CLI-1101 `symbotree decode` without `--smt-gate`).
pub fn run_scenario(scenario: &Scenario) -> Result<ScenarioResult> {
    let started = Instant::now();
    let source = scenario.read_source()?;
    let language = scenario.language.as_core();
    let path = scenario.source_path();
    let path_str = path.to_string_lossy().to_string();

    let outcome = run_scenario_inner(scenario, &path_str, &source, language);
    let latency_ms = started.elapsed().as_secs_f64() * 1000.0;

    match outcome {
        Ok(inner) => Ok(ScenarioResult {
            id: scenario.id.clone(),
            category: format!("{:?}", scenario.category),
            language: language.as_str().to_string(),
            path: scenario.path.clone(),
            pass_at_1: inner.pass,
            syntax_error: inner.syntax_error,
            latency_ms,
            replaced: inner.replaced,
            reparsed_ok: inner.reparsed_ok,
            compile_ok: inner.compile_ok,
            detail: inner.detail,
        }),
        Err(err) => Ok(ScenarioResult {
            id: scenario.id.clone(),
            category: format!("{:?}", scenario.category),
            language: language.as_str().to_string(),
            path: scenario.path.clone(),
            pass_at_1: false,
            // A failed re-parse / ERROR-node AST counts as a syntax error.
            syntax_error: err.to_string().contains("syntax")
                || err.to_string().contains("ERROR")
                || err.to_string().contains("reparse"),
            latency_ms,
            replaced: 0,
            reparsed_ok: false,
            compile_ok: None,
            detail: err.to_string(),
        }),
    }
}

struct InnerOk {
    pass: bool,
    syntax_error: bool,
    replaced: u64,
    reparsed_ok: bool,
    compile_ok: Option<bool>,
    detail: String,
}

fn run_scenario_inner(
    scenario: &Scenario,
    path_str: &str,
    source: &str,
    language: Language,
) -> Result<InnerOk> {
    let parsed = parse_source(path_str, source, language)
        .with_context(|| format!("parse baseline for {}", scenario.id))?;

    let target =
        find_named_subtree(&parsed.root, source, &scenario.target_name).ok_or_else(|| {
            anyhow!(
                "no AST subtree named `{}` in {}",
                scenario.target_name,
                scenario.path
            )
        })?;

    let intent = SurgeryIntent {
        target_hash: target.hash.clone(),
        operation: SurgeryOp::Replace {
            replacement_kind: scenario.replacement_kind.clone(),
        },
        rationale: format!("QA-1202 {} via {}", scenario.id, scenario.replacement_kind),
    };

    let compiler = if scenario.compile {
        NativeCompiler::from_path(path_str)
    } else {
        None
    };

    let request = DecodeRequest {
        path: path_str.to_string(),
        language,
        source: source.to_string(),
        intents: vec![intent],
        require_smt_admission: false,
    };

    let report = match decode_locally(&request, None, compiler) {
        Ok(report) => report,
        Err(err) => {
            let msg = err.to_string();
            let syntax = msg.contains("reparse") || msg.contains("syntax");
            return Ok(InnerOk {
                pass: false,
                syntax_error: syntax,
                replaced: 0,
                reparsed_ok: false,
                compile_ok: None,
                detail: msg,
            });
        }
    };

    // Independent syntax audit: ERROR/MISSING nodes in the patched AST.
    let syntax_error = match parse_source(path_str, &report.modified_source, language) {
        Ok(reparsed) => contains_error_or_missing(&reparsed.root),
        Err(_) => true,
    };

    let mut failures = Vec::new();
    if !report.reparsed_ok || syntax_error {
        failures.push("syntax_error");
    }
    if report.replaced == 0 {
        failures.push("no_replace");
    }
    for needle in &scenario.expect_contains {
        if !report.modified_source.contains(needle) {
            failures.push("missing_expect");
            break;
        }
    }
    for needle in &scenario.forbid_contains {
        if report.modified_source.contains(needle) {
            failures.push("forbid_hit");
            break;
        }
    }
    let compile_ok = report.compile.as_ref().map(|c| c.success);
    if let Some(false) = compile_ok {
        failures.push("compile_failed");
    }

    let pass = failures.is_empty() && !syntax_error;
    Ok(InnerOk {
        pass,
        syntax_error,
        replaced: report.replaced as u64,
        reparsed_ok: report.reparsed_ok && !syntax_error,
        compile_ok,
        detail: if pass {
            "ok".into()
        } else {
            format!("failures={failures:?}")
        },
    })
}
