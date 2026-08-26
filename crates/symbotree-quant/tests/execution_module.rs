//! QUANT-902 DoD: Decoder emits native C++ modules that compile and beat
//! Python by ≥10× on a basic quantitative strategy.

use std::path::PathBuf;

use symbotree_cache::{AstCache, SCHEMA_VERSION};
use symbotree_decoder::cpp_toolchain_available;
use symbotree_quant::{
    generate_execution_module, generate_execution_module_from_python, translate_python_to_cpp,
    ModuleOptions, TranslateOptions, MIN_SPEEDUP,
};

fn sample(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../samples/quant")
        .join(name)
}

#[test]
fn ma_crossover_module_compiles_and_beats_python_10x() {
    let path = sample("ma_crossover.py");
    let source = std::fs::read_to_string(&path).expect("read ma_crossover.py");
    let path_str = path.to_str().unwrap();

    let mut cache = AstCache::open_in_memory().unwrap();
    let report = generate_execution_module_from_python(
        path_str,
        &source,
        &mut cache,
        &TranslateOptions {
            cache_write: true,
            validate_math: false,
            ..TranslateOptions::default()
        },
        &ModuleOptions {
            cache_write: true,
            benchmark: true,
            bench_n: 12_000,
            bench_iters: 30,
            ..ModuleOptions::default()
        },
    )
    .expect("QUANT-902 module generation");

    assert!(report.decoder_applied > 0, "Decoder must apply surgery");
    assert!(report.llm_syntax_bypassed);
    assert!(report.module_source.contains("prefix"));
    assert!(report.module_source.contains("moving_average_crossover"));
    assert!(report.module_source.contains("(gt << 1) - 1"));
    assert!(!report.module_root_hash.as_str().is_empty());

    let modules = cache.execution_modules_for_py(path_str).unwrap();
    assert_eq!(modules.len(), 1);
    assert_eq!(modules[0].module_root_hash, report.module_root_hash);
    assert_eq!(modules[0].op_kind, "moving_average_crossover");

    if cpp_toolchain_available() {
        assert!(report.compiled, "expected linked native binary");
        assert!(report.syntax_ok, "expected g++/gcc syntax-clean module");
        let bench = report.bench.as_ref().expect("benchmark report");
        assert!(
            bench.passed,
            "expected ≥{MIN_SPEEDUP}x speedup, got {:.2}x ({})",
            bench.speedup, bench.detail
        );
        assert!(bench.speedup >= MIN_SPEEDUP);
        assert!(bench.cpp_ns > 0);
        assert!(bench.python_ns > bench.cpp_ns);
    }

    assert!(report.ok, "module report not ok: bench={:?}", report.bench);
}

#[test]
fn black_scholes_module_compiles_via_decoder() {
    let path = sample("black_scholes.py");
    let source = std::fs::read_to_string(&path).expect("read black_scholes.py");
    let path_str = path.to_str().unwrap();

    let mut cache = AstCache::open_in_memory().unwrap();
    let translate = translate_python_to_cpp(
        path_str,
        &source,
        &mut cache,
        &TranslateOptions {
            cache_write: true,
            validate_math: false,
            ..TranslateOptions::default()
        },
    )
    .expect("translate");

    let report = generate_execution_module(
        &translate,
        &mut cache,
        &ModuleOptions {
            cache_write: true,
            // BS kernel is tiny; MA crossover is the 10x DoD fixture.
            benchmark: false,
            ..ModuleOptions::default()
        },
    )
    .expect("module from BS translation");

    assert!(report.decoder_applied >= 1);
    assert!(report.module_source.contains("black_scholes_call"));
    assert!(report.module_source.contains("inv_sigma_sqrt_t"));
    assert!(cache.execution_modules_for_py(path_str).unwrap().len() == 1);

    if cpp_toolchain_available() {
        assert!(report.compiled || report.syntax_ok);
    }
    assert!(report.ok);
}

#[test]
fn schema_v6_persists_execution_module_hashes() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("quant902.db");
    let path = sample("ma_crossover.py");
    let source = std::fs::read_to_string(&path).unwrap();
    let path_str = path.to_str().unwrap();

    {
        let mut cache = AstCache::open(db.to_str().unwrap()).unwrap();
        assert_eq!(cache.schema_version().unwrap(), Some(SCHEMA_VERSION));
        let report = generate_execution_module_from_python(
            path_str,
            &source,
            &mut cache,
            &TranslateOptions {
                cache_write: true,
                ..TranslateOptions::default()
            },
            &ModuleOptions {
                cache_write: true,
                benchmark: false,
                ..ModuleOptions::default()
            },
        )
        .unwrap();
        assert!(report.ok);
    }

    let cache = AstCache::open(db.to_str().unwrap()).unwrap();
    assert_eq!(cache.schema_version().unwrap(), Some(SCHEMA_VERSION));
    let modules = cache.execution_modules().unwrap();
    assert!(!modules.is_empty());
    assert!(modules
        .iter()
        .all(|m| !m.module_root_hash.as_str().is_empty()));
    cache.validate_schema().unwrap();
}
