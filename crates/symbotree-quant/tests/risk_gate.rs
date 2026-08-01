//! QUANT-903 DoD: Z3 structural risk gatekeeping for quant execution modules.

use std::path::PathBuf;

use symbotree_cache::AstCache;
use symbotree_core::Language;
use symbotree_engine::{GateVerdict, SatResult};
use symbotree_parser::parse_source;
use symbotree_quant::{
    analyze_risk_structure, gate_execution_module, generate_execution_module_from_python,
    inject_exception_risk_bypass, ModuleOptions, RiskGateOptions, TranslateOptions, RISK_SCAFFOLD,
};

fn sample_quant(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../samples/quant")
        .join(name)
}

#[test]
fn sound_trade_fixture_axiom_holds() {
    let path = sample_quant("trade_sound.cpp");
    let source = std::fs::read_to_string(&path).expect("read trade_sound.cpp");
    let mut cache = AstCache::open_in_memory().unwrap();
    let report = gate_execution_module(
        &mut cache,
        path.to_str().unwrap(),
        &source,
        &RiskGateOptions {
            inject_risk_scaffold: false,
            ..RiskGateOptions::default()
        },
    )
    .expect("gate sound trade");

    assert!(report.axiom_holds, "{}", report.detail);
    assert!(report.module_admitted);
    assert!(report.ok);
    assert_eq!(report.gatekeeping.verdict, GateVerdict::Approved);
    assert!(report.gatekeeping.decoder_admitted);
    assert!(matches!(report.gatekeeping.sat, SatResult::Sat { .. }));
    assert!(report.analysis.risk_check_defs >= 1);
    assert!(report.analysis.order_execution_defs >= 1);
    assert_eq!(report.analysis.exception_bypass_paths, 0);
}

#[test]
fn exception_bypass_fixture_rejected_by_z3_bmc() {
    let path = sample_quant("trade_bypass.cpp");
    let source = std::fs::read_to_string(&path).expect("read trade_bypass.cpp");
    let mut cache = AstCache::open_in_memory().unwrap();
    let report = gate_execution_module(
        &mut cache,
        path.to_str().unwrap(),
        &source,
        &RiskGateOptions {
            inject_risk_scaffold: false,
            ..RiskGateOptions::default()
        },
    )
    .expect("gate bypass trade");

    assert!(!report.axiom_holds, "{}", report.detail);
    assert!(!report.module_admitted);
    assert!(!report.gatekeeping.decoder_admitted);
    assert_eq!(report.gatekeeping.verdict, GateVerdict::Rejected);
    assert!(matches!(report.gatekeeping.sat, SatResult::Unsat));
    assert!(report.analysis.exception_bypass_paths >= 1);
    assert!(
        report
            .gatekeeping
            .violations
            .iter()
            .any(|v| v.contains("bypass") || v.contains("P(OrderExecution)")),
        "violations={:?}",
        report.gatekeeping.violations
    );
}

#[test]
fn inject_exception_bypass_into_sound_strategy_blocks_module() {
    let flawed = inject_exception_risk_bypass(RISK_SCAFFOLD);
    assert!(flawed.contains("catch"));
    let parsed = parse_source("inject.cpp", &flawed, Language::Cpp).unwrap();
    let analysis = analyze_risk_structure(&parsed.root, &flawed);
    assert!(analysis.exception_bypass_paths >= 1, "{analysis:?}");

    let mut cache = AstCache::open_in_memory().unwrap();
    let report = gate_execution_module(
        &mut cache,
        "samples/quant/injected_bypass.cpp",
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
    assert_eq!(report.gatekeeping.verdict, GateVerdict::Rejected);
}

#[test]
fn generate_module_smt_gate_accepts_sound_ma_with_scaffold() {
    let path = sample_quant("ma_crossover.py");
    let source = std::fs::read_to_string(&path).unwrap();
    let mut cache = AstCache::open_in_memory().unwrap();
    let report = generate_execution_module_from_python(
        path.to_str().unwrap(),
        &source,
        &mut cache,
        &TranslateOptions {
            cache_write: true,
            validate_math: false,
            ..TranslateOptions::default()
        },
        &ModuleOptions {
            cache_write: true,
            benchmark: false,
            smt_gate: true,
            inject_risk_bypass: false,
            ..ModuleOptions::default()
        },
    )
    .expect("QUANT-903 gated module");

    assert!(report.decoder_applied > 0);
    let gate = report.risk_gate.as_ref().expect("risk_gate present");
    assert!(gate.module_admitted, "{}", gate.detail);
    assert!(gate.axiom_holds);
    assert!(report.module_source.contains("risk_check"));
    assert!(report.module_source.contains("order_execute"));
    assert!(!report.module_blocked);
    assert!(report.ok, "report not ok: risk_gate={gate:?}");
}

#[test]
fn generate_module_inject_risk_bypass_blocks_emission() {
    let path = sample_quant("ma_crossover.py");
    let source = std::fs::read_to_string(&path).unwrap();
    let mut cache = AstCache::open_in_memory().unwrap();
    let report = generate_execution_module_from_python(
        path.to_str().unwrap(),
        &source,
        &mut cache,
        &TranslateOptions {
            cache_write: true,
            validate_math: false,
            ..TranslateOptions::default()
        },
        &ModuleOptions {
            cache_write: true,
            benchmark: false,
            smt_gate: true,
            inject_risk_bypass: true,
            ..ModuleOptions::default()
        },
    )
    .expect("QUANT-903 bypass module path");

    assert!(report.module_blocked);
    assert!(!report.ok);
    assert!(report.binary_path.is_none());
    let gate = report.risk_gate.as_ref().expect("risk_gate");
    assert!(!gate.module_admitted);
    assert!(!gate.axiom_holds);
    assert_eq!(gate.gatekeeping.verdict, GateVerdict::Rejected);
    assert!(gate.exception_bypass_injected);
    assert!(
        cache
            .execution_modules_for_py(path.to_str().unwrap())
            .unwrap()
            .is_empty(),
        "blocked modules must not land in execution_modules"
    );
}
