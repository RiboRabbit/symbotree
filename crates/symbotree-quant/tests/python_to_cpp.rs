//! QUANT-901 DoD: MA crossover AST ingestion + Black-Scholes math match.

use std::path::PathBuf;

use symbotree_cache::{AstCache, SCHEMA_VERSION};
use symbotree_core::{AsgEdgeType, Language};
use symbotree_parser::parse_source;
use symbotree_quant::{
    assert_ma_crossover_math_match, discover_quant_ops, translate_python_to_cpp, QuantOpKind,
    TranslateOptions,
};

fn sample(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../samples/quant")
        .join(name)
}

#[test]
fn ma_crossover_parses_into_unified_ast_and_asg() {
    let path = sample("ma_crossover.py");
    let source = std::fs::read_to_string(&path).expect("read ma_crossover.py");
    let path_str = path.to_str().unwrap();

    let parsed = parse_source(path_str, &source, Language::Python).expect("parse Python");
    assert!(parsed.node_count > 10, "expected a non-trivial AST");
    assert_eq!(parsed.language, Language::Python);

    let ops = discover_quant_ops(&parsed, &source);
    assert!(
        ops.iter()
            .any(|o| o.kind == QuantOpKind::MovingAverageCrossover),
        "expected MovingAverageCrossover kernel op, got {:?}",
        ops.iter().map(|o| o.kind.as_str()).collect::<Vec<_>>()
    );
    assert!(ops.iter().any(|o| o.kind == QuantOpKind::DataFrame));
    assert!(ops.iter().any(|o| o.kind == QuantOpKind::RollingMean));

    let mut cache = AstCache::open_in_memory().unwrap();
    let report = translate_python_to_cpp(
        path_str,
        &source,
        &mut cache,
        &TranslateOptions {
            cache_write: true,
            validate_math: false,
            ..TranslateOptions::default()
        },
    )
    .expect("translate MA crossover");

    assert!(report.ok);
    assert!(report.cpp_source.contains("moving_average_crossover"));
    assert!(report.cpp_source.contains("rolling_mean_at"));
    assert!(report
        .mapped_op_kinds
        .iter()
        .any(|k| k == "moving_average_crossover" || k == "rolling_mean"));

    // ASG translates_to edge: Python(@QuantKernel) → C++(@NativeKernel)
    assert!(
        report.asg.edges.iter().any(|e| {
            e.edge_type == AsgEdgeType::TranslatesTo
                && e.from.language == Language::Python
                && e.to.language == Language::Cpp
                && e.from.anchors.iter().any(|a| a == "QuantKernel")
                && e.to.anchors.iter().any(|a| a == "NativeKernel")
        }),
        "missing translates_to ASG edge: {:?}",
        report.asg.connection_labels()
    );

    // SQLite records H_node_py alongside H_node_cpp.
    let pairs = cache.translations_for_py(path_str).unwrap();
    assert!(!pairs.is_empty());
    assert!(pairs.iter().any(|p| p.op_kind == "root"));
    assert!(pairs.iter().all(|p| !p.h_node_py.as_str().is_empty()));
    assert!(pairs.iter().all(|p| !p.h_node_cpp.as_str().is_empty()));
    assert_eq!(
        cache.root_hash(path_str).unwrap().unwrap(),
        report.py_root_hash
    );
    assert_eq!(
        cache.root_hash(&report.cpp_path).unwrap().unwrap(),
        report.cpp_root_hash
    );

    // Cached ASG edges include translates_to.
    let asg_edges = cache.asg_edges().unwrap();
    assert!(asg_edges
        .iter()
        .any(|e| e.edge_type == AsgEdgeType::TranslatesTo.as_str()));

    // Mathematical / signal equivalence of the mapped ops.
    assert!(assert_ma_crossover_math_match(&report.cpp_source).unwrap());
}

#[test]
fn black_scholes_cpp_ast_matches_python_math() {
    let path = sample("black_scholes.py");
    let source = std::fs::read_to_string(&path).expect("read black_scholes.py");
    let path_str = path.to_str().unwrap();

    let mut cache = AstCache::open_in_memory().unwrap();
    let report = translate_python_to_cpp(
        path_str,
        &source,
        &mut cache,
        &TranslateOptions {
            cache_write: true,
            validate_math: true,
            ..TranslateOptions::default()
        },
    )
    .expect("translate Black-Scholes");

    assert!(report.ok, "report not ok: math={:?}", report.math);
    assert!(report
        .ops
        .iter()
        .any(|o| o.kind == QuantOpKind::BlackScholesCall));
    assert!(report.cpp_source.contains("black_scholes_call"));
    assert!(report.cpp_source.contains("std::erf"));
    assert!(report.cpp_source.contains("std::log"));

    let math = report.math.expect("math report required");
    assert!(math.matched, "{}", math.detail);
    assert!(math.python_call > 0.0);
    assert!(math.cpp_call.unwrap() > 0.0);

    let pairs = cache.translations().unwrap();
    assert!(pairs.iter().any(|p| p.op_kind == "black_scholes_call"
        || p.op_kind == "function"
        || p.op_kind == "root"));
    // Dual-language hashes persist together.
    assert!(pairs
        .iter()
        .any(|p| { p.py_path.contains("black_scholes") && p.cpp_path.contains("black_scholes") }));
}

#[test]
fn schema_v5_records_translation_pairs_on_disk() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("quant.db");
    let path = sample("ma_crossover.py");
    let source = std::fs::read_to_string(&path).unwrap();
    let path_str = path.to_str().unwrap();

    {
        let mut cache = AstCache::open(db.to_str().unwrap()).unwrap();
        assert_eq!(cache.schema_version().unwrap(), Some(SCHEMA_VERSION));
        let report = translate_python_to_cpp(
            path_str,
            &source,
            &mut cache,
            &TranslateOptions {
                cache_write: true,
                ..TranslateOptions::default()
            },
        )
        .unwrap();
        assert!(report.ok);
    }

    let cache = AstCache::open(db.to_str().unwrap()).unwrap();
    assert_eq!(cache.schema_version().unwrap(), Some(SCHEMA_VERSION));
    let pairs = cache.translations_for_py(path_str).unwrap();
    assert!(!pairs.is_empty());
    cache.validate_schema().unwrap();
}
