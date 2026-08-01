//! DECODER-501 DoD: RawSQLExecution → parameterized_query + native gcc compile.

use std::path::PathBuf;
use symbotree_cache::AstCache;
use symbotree_core::{Language, SurgeryIntent, SurgeryOp};
use symbotree_decoder::{
    apply_surgery_cached, compile_native, decode_locally, find_named_subtree, localize_intent,
    parse_intent_batch_str, DecodeRequest, NativeCompiler,
};
use symbotree_parser::parse_source;

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("workspace root")
}

fn raw_sql_fixture() -> (String, String) {
    let path = workspace_root().join("samples/intent/raw_sql.c");
    let source = std::fs::read_to_string(&path).expect("read raw_sql.c");
    (path.to_string_lossy().into_owned(), source)
}

#[test]
fn excise_and_inject_via_structural_intent() {
    let (path, source) = raw_sql_fixture();
    let parsed = parse_source(&path, &source, Language::Cpp).unwrap();
    let target = find_named_subtree(&parsed.root, &source, "RawSQLExecution").unwrap();

    // Excise the vulnerable function, then inject a parameterized_query node
    // at the former site via Replace (excise+inject fused) — also exercise a
    // pure Inject beside execute_sql_bound.
    let replace = SurgeryIntent {
        target_hash: target.hash.clone(),
        operation: SurgeryOp::Replace {
            replacement_kind: "parameterized_query".into(),
        },
        rationale: "replace RawSQLExecution with parameterized_query".into(),
    };

    let bound = find_named_subtree(&parsed.root, &source, "execute_sql_bound").unwrap();
    let inject = SurgeryIntent {
        target_hash: bound.hash.clone(),
        operation: SurgeryOp::Inject {
            replacement_kind: "risk_guard".into(),
        },
        rationale: "inject risk_guard beside execute_sql_bound".into(),
    };

    let mut cache = AstCache::open_in_memory().unwrap();
    cache.upsert_parse(&parsed).unwrap();
    // Localize via H_node query (DoD).
    let hit = localize_intent(&cache, &path, &replace).unwrap();
    assert_eq!(hit.hash, target.hash);
    assert_eq!(hit.node_id, target.id);

    let report =
        apply_surgery_cached(&cache, &path, &source, Language::Cpp, &[replace, inject]).unwrap();

    assert!(report.replaced >= 1);
    assert!(report.injected >= 1);
    assert!(report.reparsed_ok);
    assert!(report.modified_source.contains("execute_sql_bound"));
    assert!(report.modified_source.contains("id=?"));
    assert!(!report.modified_source.contains("snprintf"));
    assert!(report.modified_source.contains("risk_guard"));
}

#[test]
fn replace_raw_sql_compiles_natively_with_gcc() {
    let (path, source) = raw_sql_fixture();
    let parsed = parse_source(&path, &source, Language::Cpp).unwrap();
    let target = find_named_subtree(&parsed.root, &source, "RawSQLExecution").unwrap();
    assert_eq!(target.kind, "function_definition");

    let mut cache = AstCache::open_in_memory().unwrap();
    cache.upsert_parse(&parsed).unwrap();
    let localized = localize_intent(
        &cache,
        &path,
        &SurgeryIntent {
            target_hash: target.hash.clone(),
            operation: SurgeryOp::Replace {
                replacement_kind: "parameterized_query".into(),
            },
            rationale: "localize".into(),
        },
    )
    .unwrap();
    assert_eq!(localized.hash.as_str(), target.hash.as_str());

    // Protocol Buffer–shaped intent JSON (never raw LLM syntax).
    let intent_json = format!(
        r#"[{{
            "target_hash": "{}",
            "operation": {{ "replace": {{ "replacement_kind": "parameterized_query" }} }},
            "rationale": "replace RawSQLExecution with parameterized_query"
        }}]"#,
        target.hash.as_str()
    );
    let intents = parse_intent_batch_str(&intent_json).unwrap();

    let request = DecodeRequest {
        path: path.clone(),
        language: Language::Cpp,
        source: source.clone(),
        intents,
        require_smt_admission: false,
    };
    let report = decode_locally(&request, None, Some(NativeCompiler::Gcc)).unwrap();

    assert!(report.llm_syntax_bypassed);
    assert!(report.reparsed_ok);
    assert_eq!(report.replaced, 1);
    assert!(
        report.modified_source.contains("ParameterizedQuery")
            || report.modified_source.contains("RawSQLExecution")
    );
    assert!(report.modified_source.contains("id=?"));
    assert!(
        !report.modified_source.contains("snprintf"),
        "vulnerable concatenation must be excised"
    );
    let compile = report.compile.expect("compile report");
    assert!(
        compile.success,
        "gcc must accept surgically rewritten source: {}",
        compile.stderr
    );

    // Double-check via the compile helper alone.
    let again = compile_native(NativeCompiler::Gcc, &path, &report.modified_source).unwrap();
    assert!(again.success, "{}", again.stderr);
}

#[test]
fn cache_nodes_by_hash_localizes_surgery_target() {
    let (path, source) = raw_sql_fixture();
    let parsed = parse_source(&path, &source, Language::Cpp).unwrap();
    let target = find_named_subtree(&parsed.root, &source, "RawSQLExecution").unwrap();
    let mut cache = AstCache::open_in_memory().unwrap();
    cache.upsert_parse(&parsed).unwrap();
    let hits = cache.nodes_by_hash(&path, &target.hash).unwrap();
    assert!(!hits.is_empty());
    assert_eq!(hits[0].kind, "function_definition");
    assert_eq!(hits[0].start_byte, target.start_byte);
    assert_eq!(hits[0].end_byte, target.end_byte);
}
