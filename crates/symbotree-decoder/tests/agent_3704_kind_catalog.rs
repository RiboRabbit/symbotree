//! AGENT-3704: Kind catalog Cov_K=1 matrix + Admit@1 + golden compile.
//!
//! Stress-tests:
//! 1. Thin fixture matrix that omits `rust×parameterized_query` cannot claim
//!    Cov_K=1 — `cov_k_core()` probes every L_display×K_core cell including rust.
//! 2. Unsupported (lang,kind) outside K_core never returns Ok emit / never
//!    claims applied success via silent empty apply.

use std::path::PathBuf;
use symbotree_cache::AstCache;
use symbotree_core::{Language, SurgeryIntent, SurgeryOp};
use symbotree_decoder::{
    apply_surgery_cached, compile_native, cov_k_core, emit_replacement, find_named_subtree,
    has_local_template, CodegenError, NativeCompiler, K_CORE, L_CORE_DISPLAY,
};
use symbotree_parser::parse_source;

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("workspace root")
}

fn read_fixture(rel: &str) -> (String, String) {
    let path = workspace_root().join(rel);
    let source = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {rel}: {e}"));
    (path.to_string_lossy().into_owned(), source)
}

/// Synthetic minimal spans for every K_core kind × L_core language (Admit@1).
fn synthetic_span(lang: Language, kind: &str) -> (&'static str, &'static str) {
    match (lang, kind) {
        (Language::Cpp, "parameterized_query") => (
            "raw_sql.c",
            "int RawSQLExecution(const char *user_id) {\n    return 0;\n}",
        ),
        (Language::Cpp, "secure_copy") => (
            "secure_copy.c",
            "char* unsafe_copy(char* dst, const char* src) {\n    return dst;\n}",
        ),
        (Language::Cpp, "secure_alloc") => {
            ("secure_alloc.c", "void* bad_alloc(size_t n) {\n    return 0;\n}")
        }
        (Language::Cpp, "risk_guard") => ("risk_guard.c", "int risk_check(int ok) {\n    return ok;\n}"),
        (Language::Cpp, "secure_node") => {
            ("secure_node.c", "int secure_site(void) {\n    return 0;\n}")
        }
        (Language::Cpp, "heal_off_by_one") => {
            ("heal.c", "int last_index(int len) {\n    return len;\n}")
        }
        (Language::Java, "parameterized_query") => (
            "RawSql.java",
            "static int RawSQLExecution(String userId) throws Exception {\n        return 0;\n    }",
        ),
        (Language::Java, "secure_copy") => (
            "SecureCopy.java",
            "static int UnsafeCopy(byte[] dst, byte[] src) {\n        return 0;\n    }",
        ),
        (Language::Java, "secure_alloc") => (
            "SecureAlloc.java",
            "static byte[] BadAlloc(int n) {\n        return new byte[0];\n    }",
        ),
        (Language::Java, "risk_guard") => (
            "RiskGuard.java",
            "static int risk_check(boolean ok) {\n        return ok ? 0 : -1;\n    }",
        ),
        (Language::Java, "secure_node") => {
            ("SecureNode.java", "static int secure_site() {\n        return 0;\n    }")
        }
        (Language::Java, "heal_off_by_one") => {
            ("Heal.java", "static int last_index(int len) {\n        return len;\n    }")
        }
        (Language::Javascript, "parameterized_query") => (
            "raw_sql.js",
            "function RawSQLExecution(userId) {\n  return 0;\n}\n",
        ),
        (Language::Javascript, "secure_copy") => (
            "secure_copy.js",
            "function unsafeCopy(dst, src) {\n  return dst;\n}\n",
        ),
        (Language::Javascript, "secure_alloc") => {
            ("secure_alloc.js", "function badAlloc(n) {\n  return [];\n}\n")
        }
        (Language::Javascript, "risk_guard") => {
            ("risk_guard.js", "function risk_check(ok) {\n  return ok ? 0 : -1;\n}\n")
        }
        (Language::Javascript, "secure_node") => {
            ("secure_node.js", "function secure_site() {\n  return 0;\n}\n")
        }
        (Language::Javascript, "heal_off_by_one") => {
            ("heal.js", "function last_index(len) {\n  return len;\n}\n")
        }
        (Language::Python, "parameterized_query") => (
            "raw_sql.py",
            "def RawSQLExecution(user_id):\n    return 0\n",
        ),
        (Language::Python, "secure_copy") => {
            ("secure_copy.py", "def UnsafeCopy(dst, src):\n    return dst\n")
        }
        (Language::Python, "secure_alloc") => {
            ("secure_alloc.py", "def bad_alloc(n):\n    return None\n")
        }
        (Language::Python, "risk_guard") => {
            ("risk_guard.py", "def risk_check(ok):\n    return 0 if ok else -1\n")
        }
        (Language::Python, "secure_node") => {
            ("secure_node.py", "def secure_site():\n    return 0\n")
        }
        (Language::Python, "heal_off_by_one") => {
            ("heal.py", "def last_index(len):\n    return len\n")
        }
        (Language::Rust, "parameterized_query") => (
            "raw_sql.rs",
            "pub fn RawSQLExecution(user_id: &str) -> i32 {\n    0\n}",
        ),
        (Language::Rust, "secure_copy") => (
            "secure_copy.rs",
            "pub fn unsafe_copy(dst: &mut [u8], src: &[u8]) -> usize {\n    0\n}",
        ),
        (Language::Rust, "secure_alloc") => {
            ("secure_alloc.rs", "pub fn bad_alloc(n: usize) -> Vec<u8> {\n    vec![]\n}")
        }
        (Language::Rust, "risk_guard") => {
            ("risk_guard.rs", "pub fn risk_check(ok: bool) -> i32 {\n    0\n}")
        }
        (Language::Rust, "secure_node") => {
            ("secure_node.rs", "pub fn secure_site() -> i32 {\n    0\n}")
        }
        (Language::Rust, "heal_off_by_one") => {
            ("heal.rs", "pub fn last_index(len: usize) -> usize {\n    len\n}")
        }
        _ => panic!("no synthetic span for {lang:?}/{kind}"),
    }
}

#[test]
fn agent_3704_cov_k_equals_one_on_declared_matrix() {
    let (ratio, covered, total, missing) = cov_k_core();
    assert_eq!(
        total,
        L_CORE_DISPLAY.len() * K_CORE.len(),
        "matrix cardinality"
    );
    assert!(
        missing.is_empty(),
        "Cov_K holes (stress: must include rust×parameterized_query if missing): {missing:?}"
    );
    assert_eq!(covered, total);
    assert!((ratio - 1.0).abs() < f64::EPSILON);
    // Explicit LIVE-0010 capability absorption — not optional.
    assert!(
        has_local_template(Language::Rust, "parameterized_query"),
        "rust×parameterized_query must be covered or Cov_K is dishonest"
    );
}

#[test]
fn agent_3704_admit_at_1_on_k_core_emit() {
    // Method: N = |L_display| × |K_core|; Admit@1 = emit_replacement Ok rate.
    // ε≤0.01 ⇒ failures ≤ floor(0.01*N); we require zero failures.
    let mut ok = 0usize;
    for label in L_CORE_DISPLAY {
        let lang = symbotree_decoder::language_from_core_display(label).unwrap();
        for kind in K_CORE {
            let (_path, span) = synthetic_span(lang, kind);
            match emit_replacement(lang, kind, span) {
                Ok(frag) => {
                    assert!(
                        !frag.trim().is_empty(),
                        "silent empty apply forbidden: {label}/{kind}"
                    );
                    ok += 1;
                }
                Err(e) => {
                    panic!("Admit@1 miss {label}/{kind}: {e}");
                }
            }
        }
    }
    let n = L_CORE_DISPLAY.len() * K_CORE.len();
    let admit = ok as f64 / n as f64;
    assert!(admit >= 0.99, "Admit@1={admit} N={n} ok={ok}");
    assert_eq!(ok, n);
}

fn replace_named(
    path: &str,
    source: &str,
    language: Language,
    name: &str,
    kind: &str,
) -> symbotree_decoder::SurgeryReport {
    let parsed = parse_source(path, source, language).unwrap();
    let target = find_named_subtree(&parsed.root, source, name)
        .unwrap_or_else(|| panic!("missing symbol {name} in {path}"));
    let mut cache = AstCache::open_in_memory().unwrap();
    cache.upsert_parse(&parsed).unwrap();
    let intent = SurgeryIntent {
        target_hash: target.hash.clone(),
        operation: SurgeryOp::Replace {
            replacement_kind: kind.into(),
        },
        rationale: format!("AGENT-3704 {kind}"),
    };
    apply_surgery_cached(&cache, path, source, language, &[intent]).unwrap()
}

#[test]
fn agent_3704_illustrative_rust_parameterized_query_surgery() {
    let (path, source) = read_fixture("samples/intent/raw_sql.rs");
    let report = replace_named(
        &path,
        &source,
        Language::Rust,
        "RawSQLExecution",
        "parameterized_query",
    );
    assert!(report.replaced >= 1);
    assert!(report.reparsed_ok, "reparse must succeed");
    assert!(
        !report.modified_source.trim().is_empty(),
        "non-empty modified_source"
    );
    assert!(report.modified_source.contains("id=?"));
    assert!(report.modified_source.contains("execute_sql_bound"));
    assert!(!report.modified_source.contains("format!"));
    // Golden compile when rustc present.
    if let Ok(c) = compile_native(NativeCompiler::Rustc, &path, &report.modified_source) {
        assert!(
            c.success,
            "rustc must accept rewritten source: {}",
            c.stderr
        );
    }
}

#[test]
fn agent_3704_polyglot_parameterized_query_fixtures_reparse() {
    let cases: &[(&str, Language, &str)] = &[
        ("samples/intent/raw_sql.c", Language::Cpp, "RawSQLExecution"),
        (
            "samples/intent/raw_sql.rs",
            Language::Rust,
            "RawSQLExecution",
        ),
        (
            "samples/intent/raw_sql.js",
            Language::Javascript,
            "RawSQLExecution",
        ),
        (
            "samples/intent/raw_sql.py",
            Language::Python,
            "RawSQLExecution",
        ),
        (
            "samples/intent/RawSql.java",
            Language::Java,
            "RawSQLExecution",
        ),
    ];
    for (rel, lang, name) in cases {
        let (path, source) = read_fixture(rel);
        let report = replace_named(&path, &source, *lang, name, "parameterized_query");
        assert!(report.reparsed_ok, "{rel} reparse");
        assert!(report.replaced >= 1, "{rel} replaced");
        assert!(report.modified_source.contains("id=?") || report.modified_source.contains("?"));
    }
}

#[test]
fn agent_3704_golden_compile_pass_rate() {
    // Fixtures that have a NativeCompiler::from_path toolchain.
    let cases: &[(&str, Language, &str)] = &[
        ("samples/intent/raw_sql.c", Language::Cpp, "RawSQLExecution"),
        (
            "samples/intent/raw_sql.rs",
            Language::Rust,
            "RawSQLExecution",
        ),
        (
            "samples/intent/raw_sql.js",
            Language::Javascript,
            "RawSQLExecution",
        ),
        (
            "samples/intent/raw_sql.py",
            Language::Python,
            "RawSQLExecution",
        ),
        (
            "samples/intent/RawSql.java",
            Language::Java,
            "RawSQLExecution",
        ),
        (
            "samples/intent/secure_copy.rs",
            Language::Rust,
            "unsafe_copy",
        ),
    ];
    let mut attempted = 0usize;
    let mut passed = 0usize;
    for (rel, lang, name) in cases {
        let kind = if *name == "unsafe_copy" {
            "secure_copy"
        } else {
            "parameterized_query"
        };
        let (path, source) = read_fixture(rel);
        let report = replace_named(&path, &source, *lang, name, kind);
        assert!(report.reparsed_ok, "{rel}");
        let Some(compiler) = NativeCompiler::from_path(&path) else {
            continue;
        };
        // Skip if toolchain missing on PATH (count neither way).
        let Ok(c) = compile_native(compiler, &path, &report.modified_source) else {
            continue;
        };
        attempted += 1;
        if c.success {
            passed += 1;
        } else {
            eprintln!("compile fail {rel}: {}", c.stderr);
        }
    }
    assert!(
        attempted >= 3,
        "need ≥3 toolchain compile attempts, got {attempted}"
    );
    let rate = passed as f64 / attempted as f64;
    assert!(
        rate >= 0.99,
        "golden compile pass rate {rate} ({passed}/{attempted})"
    );
}

#[test]
fn agent_3704_unsupported_pair_never_emits_or_applies() {
    // Documented unsupported pair outside K_core (LIVE-0010 honesty retained).
    let err = emit_replacement(Language::Typescript, "parameterized_query", "x").unwrap_err();
    assert!(matches!(
        err,
        CodegenError::UnsupportedLanguage(ref lang, ref kind)
            if lang == "typescript" && kind == "parameterized_query"
    ));
    let err2 = emit_replacement(Language::Rust, "quant_execution_module", "").unwrap_err();
    assert!(matches!(
        err2,
        CodegenError::UnsupportedLanguage(ref lang, ref kind)
            if lang == "rust" && kind == "quant_execution_module"
    ));
}

#[test]
fn agent_3704_rust_secure_copy_fixture_admits() {
    let (path, source) = read_fixture("samples/intent/secure_copy.rs");
    let report = replace_named(&path, &source, Language::Rust, "unsafe_copy", "secure_copy");
    assert!(report.reparsed_ok);
    assert!(report.modified_source.contains("copy_from_slice"));
}
