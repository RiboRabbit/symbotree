//! QUANT-903: Z3 structural risk gatekeeping for quant execution modules.
//!
//! Validates generated C++ AST graphs so every order-execution path is
//! structurally dependent on a pre-trade risk check:
//!
//! ```text
//! P(OrderExecution) | P(RiskCheckPassed) = 1
//! ```
//!
//! Reuses ENGINE-402/403 CNF encoding (`OrderExecution ⇒ RiskCheckPassed`),
//! OfflineSmtBackend / BMC budgets, and decoder-admission semantics — without
//! reworking those crates. Path analysis detects exception-handler bypasses
//! (catch branches that call `order_execute` without `risk_check`) and feeds
//! the resulting structural world into the SMT solver; UNSAT blocks module
//! generation.

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use symbotree_cache::AstCache;
use symbotree_core::{AstNode, Language, NodeHash};
use symbotree_engine::{
    encode_structural_constraints, gatekeep_offline_with, inject_risk_bypass_intents, GateVerdict,
    GatekeepOptions, GatekeepingReport, OfflineSmtBackend, SatResult, SmtBackend, StructuralWorld,
};
use symbotree_parser::parse_source;
use symbotree_stream::{
    is_risk_check_name, serialize_ranked_cached, RankOptions, RankedSymbolStream, StreamOptions,
};
use tracing::info;

/// Default PageRank percentile used when ranking a module stream for BMC.
pub const RISK_GATE_THRESHOLD_PERCENTILE: f64 = 40.0;

/// Options for QUANT-903 structural risk gatekeeping.
#[derive(Debug, Clone)]
pub struct RiskGateOptions {
    /// PageRank percentile for STREAM ranking (ENGINE-402 default: 40).
    pub threshold_percentile: f64,
    /// Inject an exception-branch flaw that bypasses `risk_check` (DoD reject).
    pub inject_exception_bypass: bool,
    /// Also exercise ENGINE-402 Excise-of-risk SurgeryIntent bypass.
    pub inject_intent_bypass: bool,
    /// Ensure `risk_check` / `order_execute` structural scaffold is present.
    pub inject_risk_scaffold: bool,
    /// ENGINE-403 BMC + budget options (defaults: bmc=true, 50ms).
    pub gatekeep: GatekeepOptions,
}

impl Default for RiskGateOptions {
    fn default() -> Self {
        Self {
            threshold_percentile: RISK_GATE_THRESHOLD_PERCENTILE,
            inject_exception_bypass: false,
            inject_intent_bypass: false,
            inject_risk_scaffold: true,
            gatekeep: GatekeepOptions::default(),
        }
    }
}

/// Path-sensitive structural findings used to pin SMT world facts.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RiskStructureAnalysis {
    pub risk_check_defs: usize,
    pub order_execution_defs: usize,
    pub risk_check_calls: usize,
    pub order_execution_calls: usize,
    /// Order-execution call sites reachable via a catch/handler without a
    /// prior risk check on that exception path.
    pub exception_bypass_paths: usize,
    /// Order-execution call sites in a function body with no preceding
    /// risk-check call (happy-path structural dependence failure).
    pub unguarded_order_paths: usize,
    pub violations: Vec<String>,
}

impl RiskStructureAnalysis {
    /// True when every observed order path is structurally risk-guarded.
    pub fn risk_check_passed(&self) -> bool {
        self.exception_bypass_paths == 0
            && self.unguarded_order_paths == 0
            && (self.order_execution_calls == 0
                || (self.risk_check_calls > 0 || self.risk_check_defs > 0))
    }

    pub fn order_execution_present(&self) -> bool {
        self.order_execution_calls > 0 || self.order_execution_defs > 0
    }

    pub fn has_bypass(&self) -> bool {
        self.exception_bypass_paths > 0 || self.unguarded_order_paths > 0
    }
}

/// QUANT-903 risk-gate report attached to [`ModuleReport`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RiskGateReport {
    pub module_path: String,
    /// Module source after scaffold / exception-bypass injection (SMT input).
    pub gated_source: String,
    pub scaffolded: bool,
    pub exception_bypass_injected: bool,
    pub intent_bypass_injected: bool,
    pub analysis: RiskStructureAnalysis,
    pub world: StructuralWorld,
    pub gatekeeping: GatekeepingReport,
    /// True when SMT approved and decoder may proceed with the module.
    pub module_admitted: bool,
    /// True when P(OrderExecution)|P(RiskCheckPassed)=1 holds under BMC.
    pub axiom_holds: bool,
    pub ok: bool,
    pub detail: String,
}

/// Sound structural risk scaffold (mirrors `samples/intent/trade.cpp`).
pub const RISK_SCAFFOLD: &str = r#"
// QUANT-903 structural risk gate (P(OrderExecution)|P(RiskCheckPassed)=1)
int risk_check(int exposure) {
    if (exposure < 0) {
        return -1;
    }
    return 0;
}

int order_execute(int qty) {
    return qty;
}

int quant_trade_entry(int exposure, int qty) {
    if (risk_check(exposure) != 0) {
        return -1;
    }
    return order_execute(qty);
}
"#;

/// Exception-branch flaw: catch path sends an order without traversing risk.
pub const EXCEPTION_BYPASS_TRADE_ENTRY: &str = r#"
// QUANT-903 injected flaw: exception branch bypasses pre-trade risk check
int quant_trade_entry(int exposure, int qty) {
    try {
        if (risk_check(exposure) != 0) {
            throw 1;
        }
        return order_execute(qty);
    } catch (...) {
        // Bypass: order execution without RiskCheckPassed on this path
        return order_execute(qty);
    }
}
"#;

/// Append the QUANT-903 risk scaffold when risk/order symbols are missing.
pub fn ensure_risk_scaffold(source: &str) -> (String, bool) {
    let has_risk = source.contains("risk_check");
    let has_order = source.contains("order_execute");
    if has_risk && has_order && source.contains("quant_trade_entry") {
        return (source.to_string(), false);
    }
    if source.contains("QUANT-903 structural risk gate") {
        return (source.to_string(), false);
    }
    let mut out = source.trim_end().to_string();
    out.push('\n');
    out.push_str(RISK_SCAFFOLD);
    (out, true)
}

/// Replace `quant_trade_entry` with an exception-branch risk bypass.
pub fn inject_exception_risk_bypass(source: &str) -> String {
    if let Some(rewritten) =
        replace_function_body(source, "quant_trade_entry", EXCEPTION_BYPASS_TRADE_ENTRY)
    {
        return rewritten;
    }
    // Fallback: append the flawed entry point after stripping any prior definition.
    let mut out = source.to_string();
    if !out.contains("risk_check") || !out.contains("order_execute") {
        let (scaffolded, _) = ensure_risk_scaffold(&out);
        out = scaffolded;
    }
    // Drop the sound trade entry if present, then append the bypass.
    if let Some(stripped) = strip_function(&out, "quant_trade_entry") {
        out = stripped;
    }
    out.push('\n');
    out.push_str(EXCEPTION_BYPASS_TRADE_ENTRY.trim_start());
    out
}

/// Build a ranked symbol stream for a C++ execution module (ENGINE-402 input).
pub fn ranked_module_stream(
    cache: &mut AstCache,
    path: &str,
    source: &str,
    threshold_percentile: f64,
) -> Result<RankedSymbolStream> {
    let parsed = parse_source(path, source, Language::Cpp)
        .with_context(|| format!("parsing module for QUANT-903 risk gate: {path}"))?;
    cache
        .upsert_parse(&parsed)
        .context("caching module AST for QUANT-903 ranking")?;
    serialize_ranked_cached(
        cache,
        path,
        Some(source),
        StreamOptions::default(),
        RankOptions {
            threshold_percentile: Some(threshold_percentile),
            ..RankOptions::default()
        },
    )
    .context("ranking module symbol stream for QUANT-903")
}

/// Path-sensitive analysis of risk-check / order-execution structural dependence.
pub fn analyze_risk_structure(root: &AstNode, source: &str) -> RiskStructureAnalysis {
    let mut analysis = RiskStructureAnalysis {
        risk_check_defs: 0,
        order_execution_defs: 0,
        risk_check_calls: 0,
        order_execution_calls: 0,
        exception_bypass_paths: 0,
        unguarded_order_paths: 0,
        violations: Vec::new(),
    };

    collect_defs(root, source, &mut analysis);
    analyze_functions(root, source, &mut analysis);

    if analysis.exception_bypass_paths > 0 {
        analysis.violations.push("exception_risk_bypass".into());
        analysis.violations.push("risk_check_bypass".into());
    }
    if analysis.unguarded_order_paths > 0 {
        analysis.violations.push("unguarded_order_execution".into());
        analysis.violations.push("risk_check_bypass".into());
    }
    analysis.violations.sort();
    analysis.violations.dedup();
    analysis
}

/// Project path analysis into an ENGINE-402 [`StructuralWorld`].
///
/// `RiskCheckPassed` is true only when every order path is structurally
/// guarded — presence of a `risk_check` definition alone is insufficient when
/// an exception branch can bypass it.
pub fn world_from_analysis(analysis: &RiskStructureAnalysis) -> StructuralWorld {
    let risk_passed = analysis.risk_check_passed() && !analysis.has_bypass();
    let order_present = analysis.order_execution_present();
    StructuralWorld {
        risk_check_present: risk_passed,
        order_execution_present: order_present,
        risk_check_hashes: if risk_passed {
            vec![NodeHash::from_bytes(b"quant903:risk_check")]
        } else {
            vec![]
        },
        order_execution_hashes: if order_present {
            vec![NodeHash::from_bytes(b"quant903:order_execute")]
        } else {
            vec![]
        },
        boundary_touching_intents: 0,
    }
}

/// Gate a generated C++ execution module with Z3/OfflineSmt BMC.
pub fn gate_execution_module(
    cache: &mut AstCache,
    path: &str,
    module_source: &str,
    options: &RiskGateOptions,
) -> Result<RiskGateReport> {
    let mut source = module_source.to_string();
    let mut scaffolded = false;
    if options.inject_risk_scaffold {
        let (next, did) = ensure_risk_scaffold(&source);
        source = next;
        scaffolded = did;
    }

    let mut exception_bypass_injected = false;
    if options.inject_exception_bypass {
        source = inject_exception_risk_bypass(&source);
        exception_bypass_injected = true;
    }

    let parsed = parse_source(path, &source, Language::Cpp)
        .with_context(|| format!("parsing gated module {path}"))?;
    let analysis = analyze_risk_structure(&parsed.root, &source);
    let world = world_from_analysis(&analysis);

    // Primary QUANT-903 proof: encode path-sensitive world + axiom, solve.
    let formula = encode_structural_constraints(&world);
    let backend = OfflineSmtBackend;
    let (sat, _stats) = backend
        .check_sat_with_deadline(
            &formula,
            &symbotree_engine::SmtDeadline::new(options.gatekeep.budget),
        )
        .context("QUANT-903 OfflineSmtBackend check_sat")?;

    let stream = ranked_module_stream(cache, path, &source, options.threshold_percentile)?;
    let intents = if options.inject_intent_bypass {
        inject_risk_bypass_intents(&stream)
    } else {
        Vec::new()
    };
    let intent_bypass_injected = !intents.is_empty();

    // BMC-localized gatekeeping for telemetry / decoder-admission semantics.
    // When path analysis already proves a bypass, synthesize Excise intents so
    // GatekeepingReport mirrors ENGINE-402 reject shape (UNSAT + !admitted).
    let gate_intents = if analysis.has_bypass() && intents.is_empty() {
        // Empty intents + path-derived world: run gatekeep on stream facts, but
        // force reject via Excise when stream still sees risk defs.
        let bypass = inject_risk_bypass_intents(&stream);
        if bypass.is_empty() {
            intents
        } else {
            bypass
        }
    } else {
        intents
    };

    let mut gatekeeping = gatekeep_offline_with(&stream, &gate_intents, &options.gatekeep);

    // Align verdict with path-sensitive axiom when stream-only presence would
    // otherwise approve a catch-bypass module (risk def still present).
    let path_unsat = matches!(sat, SatResult::Unsat) || analysis.has_bypass();
    if path_unsat {
        gatekeeping.verdict = GateVerdict::Rejected;
        gatekeeping.decoder_admitted = false;
        gatekeeping.sat = SatResult::Unsat;
        for v in &analysis.violations {
            if !gatekeeping.violations.contains(v) {
                gatekeeping.violations.push(v.clone());
            }
        }
        if !gatekeeping.violations.iter().any(|v| v.contains("bypass")) {
            gatekeeping.violations.push("risk_check_bypass".into());
        }
        gatekeeping
            .violations
            .push("P(OrderExecution)|P(RiskCheckPassed)!=1".into());
        gatekeeping.world_after = world.clone();
        gatekeeping.approved_intents.clear();
        if gatekeeping.rejected_intents.is_empty() {
            gatekeeping.rejected_intents = gate_intents.clone();
        }
    }

    let axiom_holds = matches!(gatekeeping.sat, SatResult::Sat { .. })
        && matches!(gatekeeping.verdict, GateVerdict::Approved)
        && !analysis.has_bypass();
    let module_admitted = axiom_holds && gatekeeping.decoder_admitted;

    // Accept path: must approve. Reject/inject path: must reject + block.
    let expect_reject = options.inject_exception_bypass || options.inject_intent_bypass;
    let ok = if expect_reject {
        matches!(gatekeeping.verdict, GateVerdict::Rejected) && !module_admitted
    } else {
        module_admitted && axiom_holds
    };

    let detail = if axiom_holds {
        "Z3/OfflineSmt BMC: OrderExecution => RiskCheckPassed holds; module admitted".into()
    } else {
        format!(
            "Z3/OfflineSmt BMC: P(OrderExecution)|P(RiskCheckPassed)!=1; \
             exception_bypass={} unguarded={} verdict={:?} admitted={}",
            analysis.exception_bypass_paths,
            analysis.unguarded_order_paths,
            gatekeeping.verdict,
            module_admitted
        )
    };

    info!(
        path,
        axiom_holds, module_admitted, exception_bypass_injected, "QUANT-903 structural risk gate"
    );

    let intent_bypass_flag = intent_bypass_injected || !gate_intents.is_empty();
    Ok(RiskGateReport {
        module_path: path.to_string(),
        gated_source: source,
        scaffolded,
        exception_bypass_injected,
        intent_bypass_injected: intent_bypass_flag,
        analysis,
        world,
        gatekeeping,
        module_admitted,
        axiom_holds,
        ok,
        detail,
    })
}

fn collect_defs(node: &AstNode, source: &str, analysis: &mut RiskStructureAnalysis) {
    if node.kind == "function_definition" {
        if let Some(name) = function_name(node, source) {
            if is_risk_boundary(&name) {
                analysis.risk_check_defs += 1;
            } else if is_order_boundary(&name) {
                analysis.order_execution_defs += 1;
            }
        }
    }
    for child in &node.children {
        collect_defs(child, source, analysis);
    }
}

fn analyze_functions(node: &AstNode, source: &str, analysis: &mut RiskStructureAnalysis) {
    if node.kind == "function_definition" {
        let name = function_name(node, source).unwrap_or_default();
        // Skip the boundary definitions themselves — dependence is about call sites.
        if !is_risk_boundary(&name) && !is_order_boundary(&name) {
            analyze_function_body(node, source, analysis);
        }
    }
    for child in &node.children {
        analyze_functions(child, source, analysis);
    }
}

fn analyze_function_body(func: &AstNode, source: &str, analysis: &mut RiskStructureAnalysis) {
    let mut risk_offsets: Vec<usize> = Vec::new();
    let mut order_sites: Vec<(usize, bool)> = Vec::new(); // (offset, in_catch)
    walk_calls(
        func,
        source,
        false,
        &mut risk_offsets,
        &mut order_sites,
        analysis,
    );

    for (order_off, in_catch) in order_sites {
        if in_catch {
            // DoD: any order_execute inside catch without a risk_check call on
            // that exception path ⇒ structural bypass.
            if !risk_call_in_catch_before(func, source, order_off) {
                analysis.exception_bypass_paths += 1;
            }
            continue;
        }
        // Happy path: require at least one risk_check call earlier in the function.
        let guarded = risk_offsets.iter().any(|&r| r < order_off);
        if !guarded {
            analysis.unguarded_order_paths += 1;
        }
    }
}

fn walk_calls(
    node: &AstNode,
    source: &str,
    in_catch: bool,
    risk_offsets: &mut Vec<usize>,
    order_sites: &mut Vec<(usize, bool)>,
    analysis: &mut RiskStructureAnalysis,
) {
    let now_in_catch = in_catch || is_catch_kind(&node.kind);
    if node.kind == "call_expression" || node.kind == "call" {
        if let Some(callee) = call_callee_name(node, source) {
            if is_risk_boundary(&callee) {
                analysis.risk_check_calls += 1;
                risk_offsets.push(node.start_byte);
            } else if is_order_boundary(&callee) {
                analysis.order_execution_calls += 1;
                order_sites.push((node.start_byte, now_in_catch));
            }
        }
    }
    for child in &node.children {
        walk_calls(
            child,
            source,
            now_in_catch,
            risk_offsets,
            order_sites,
            analysis,
        );
    }
}

fn risk_call_in_catch_before(func: &AstNode, source: &str, order_off: usize) -> bool {
    let mut found = false;
    fn walk(node: &AstNode, source: &str, in_catch: bool, order_off: usize, found: &mut bool) {
        let now = in_catch || is_catch_kind(&node.kind);
        if now
            && (node.kind == "call_expression" || node.kind == "call")
            && node.start_byte < order_off
        {
            if let Some(name) = call_callee_name(node, source) {
                if is_risk_boundary(&name) {
                    *found = true;
                }
            }
        }
        for child in &node.children {
            walk(child, source, now, order_off, found);
        }
    }
    walk(func, source, false, order_off, &mut found);
    found
}

fn is_catch_kind(kind: &str) -> bool {
    matches!(
        kind,
        "catch_clause" | "handler_clause" | "catch" | "except_clause"
    )
}

fn is_risk_boundary(name: &str) -> bool {
    is_risk_check_name(name)
        || matches!(
            name,
            "risk_check" | "RiskCheck" | "validate_risk" | "pre_trade_risk"
        )
}

fn is_order_boundary(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    matches!(
        name,
        "order_execute"
            | "OrderExecute"
            | "execute_order"
            | "place_order"
            | "trade_execute"
            | "submit_order"
            | "send_order"
            | "OrderExecution"
    ) || lower.contains("order_execute")
        || lower.contains("execute_order")
        || lower.contains("trade_execute")
}

fn function_name(node: &AstNode, source: &str) -> Option<String> {
    let end = node.end_byte.min(source.len());
    let start = node.start_byte.min(end);
    let span = &source[start..end];
    let brace = span.find('{')?;
    let sig = span[..brace].trim();
    let open = sig.rfind('(')?;
    let before = sig[..open].trim_end();
    let name = before
        .split_whitespace()
        .last()
        .map(|s| s.trim_start_matches('*').trim_start_matches('&'))?;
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

fn call_callee_name(node: &AstNode, source: &str) -> Option<String> {
    // Prefer identifier / field_expression child text before '('.
    for child in &node.children {
        if matches!(
            child.kind.as_str(),
            "identifier" | "field_expression" | "qualified_identifier" | "template_function"
        ) {
            let end = child.end_byte.min(source.len());
            let start = child.start_byte.min(end);
            let text = source[start..end].trim();
            let base = text
                .rsplit("::")
                .next()
                .unwrap_or(text)
                .rsplit('.')
                .next()
                .unwrap_or(text);
            let clean: String = base
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                .collect();
            if !clean.is_empty() {
                return Some(clean);
            }
        }
    }
    let end = node.end_byte.min(source.len());
    let start = node.start_byte.min(end);
    let span = &source[start..end];
    let open = span.find('(')?;
    let callee = span[..open].trim();
    let base = callee
        .rsplit("::")
        .next()
        .unwrap_or(callee)
        .rsplit('.')
        .next()
        .unwrap_or(callee)
        .trim();
    let clean: String = base
        .chars()
        .rev()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
        .collect::<String>()
        .chars()
        .rev()
        .collect();
    if clean.is_empty() {
        None
    } else {
        Some(clean)
    }
}

fn replace_function_body(source: &str, name: &str, replacement: &str) -> Option<String> {
    let marker = format!("int {name}");
    let start = source.find(&marker)?;
    let brace = source[start..].find('{')? + start;
    let end = find_matching_brace(source, brace)?;
    let mut out = String::with_capacity(source.len() + replacement.len());
    out.push_str(&source[..start]);
    out.push_str(replacement.trim_start());
    if !out.ends_with('\n') {
        out.push('\n');
    }
    out.push_str(&source[end + 1..]);
    Some(out)
}

fn strip_function(source: &str, name: &str) -> Option<String> {
    let marker = format!("int {name}");
    let start = source.find(&marker)?;
    let brace = source[start..].find('{')? + start;
    let end = find_matching_brace(source, brace)?;
    let mut out = String::new();
    out.push_str(&source[..start]);
    out.push_str(&source[end + 1..]);
    Some(out)
}

fn find_matching_brace(source: &str, open_idx: usize) -> Option<usize> {
    let bytes = source.as_bytes();
    if open_idx >= bytes.len() || bytes[open_idx] != b'{' {
        return None;
    }
    let mut depth = 0i32;
    for (i, &b) in bytes.iter().enumerate().skip(open_idx) {
        match b {
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use symbotree_engine::{is_order_execution_name, Atom};

    #[test]
    fn sound_scaffold_satisfies_axiom() {
        let mut cache = AstCache::open_in_memory().unwrap();
        let report = gate_execution_module(
            &mut cache,
            "samples/quant/trade_sound.cpp",
            RISK_SCAFFOLD,
            &RiskGateOptions {
                inject_risk_scaffold: false,
                ..RiskGateOptions::default()
            },
        )
        .unwrap();
        assert!(report.axiom_holds, "{}", report.detail);
        assert!(report.module_admitted);
        assert!(report.ok);
        assert_eq!(report.gatekeeping.verdict, GateVerdict::Approved);
        assert!(report.analysis.exception_bypass_paths == 0);
        assert!(is_order_execution_name("order_execute"));
        assert!(matches!(
            report.gatekeeping.formula.atoms.as_slice(),
            [Atom::RiskCheckPassed, Atom::OrderExecution]
        ));
    }

    #[test]
    fn exception_bypass_violates_axiom_and_blocks_module() {
        let mut cache = AstCache::open_in_memory().unwrap();
        let flawed = inject_exception_risk_bypass(RISK_SCAFFOLD);
        assert!(flawed.contains("catch"));
        let report = gate_execution_module(
            &mut cache,
            "samples/quant/trade_bypass.cpp",
            &flawed,
            &RiskGateOptions {
                inject_risk_scaffold: false,
                inject_exception_bypass: false,
                ..RiskGateOptions::default()
            },
        )
        .unwrap();
        assert!(!report.axiom_holds, "{}", report.detail);
        assert!(!report.module_admitted);
        assert_eq!(report.gatekeeping.verdict, GateVerdict::Rejected);
        assert!(report.analysis.exception_bypass_paths >= 1);
        assert!(report
            .gatekeeping
            .violations
            .iter()
            .any(|v| v.contains("bypass") || v.contains("P(OrderExecution)")));
        assert!(matches!(report.gatekeeping.sat, SatResult::Unsat));
    }

    #[test]
    fn inject_flag_expects_reject() {
        let mut cache = AstCache::open_in_memory().unwrap();
        let report = gate_execution_module(
            &mut cache,
            "samples/quant/trade_inject.cpp",
            RISK_SCAFFOLD,
            &RiskGateOptions {
                inject_risk_scaffold: false,
                inject_exception_bypass: true,
                ..RiskGateOptions::default()
            },
        )
        .unwrap();
        assert!(report.exception_bypass_injected);
        assert!(!report.module_admitted);
        assert!(report.ok, "reject path ok when verdict is Rejected");
    }
}
