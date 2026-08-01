//! SECURITY-802 DoD: surgical AST patching for SQL-injection and buffer
//! overflow fixtures via structural SurgeryIntents (NodeHash only).

use std::path::PathBuf;
use symbotree_core::Language;
use symbotree_decoder::{apply_surgery, compile_native, NativeCompiler};
use symbotree_parser::parse_source;
use symbotree_sast::{plan_remediations, scan_all_vulnerabilities, vulnerability_scan_cleared};

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("workspace root")
}

fn load_suite() -> (String, String) {
    let path = workspace_root().join("samples/vuln-patch/injection_suite.c");
    let source = std::fs::read_to_string(&path).expect("read injection_suite.c");
    (path.to_string_lossy().into_owned(), source)
}

#[test]
fn scans_five_known_injection_vulnerabilities() {
    let (path, source) = load_suite();
    let parsed = parse_source(&path, &source, Language::Cpp).unwrap();
    let findings = scan_all_vulnerabilities(&parsed, &source, false);
    assert!(
        findings.len() >= 5,
        "DoD testing strategy: ≥5 known injection sites, got {}",
        findings.len()
    );
    assert!(findings.iter().any(|f| f.rule_id == "raw-sql"));
    assert!(findings.iter().any(|f| {
        f.rule_id == "unsafe-strcpy" || f.matched_name == "strcpy" || f.matched_name == "strcat"
    }));
    assert!(findings
        .iter()
        .any(|f| f.matched_name == "memcpy" || f.rule_id == "unsanitized-copy"));
}

#[test]
fn surgically_patches_sql_and_buffer_paths_with_fidelity() {
    let (path, source) = load_suite();
    let parsed = parse_source(&path, &source, Language::Cpp).unwrap();
    let plan = plan_remediations(&parsed, &source);
    assert!(
        plan.plans
            .iter()
            .any(|p| p.replacement_kind == "parameterized_query"),
        "SQL-injection path must emit parameterized_query"
    );
    assert!(
        plan.plans
            .iter()
            .any(|p| p.replacement_kind == "secure_copy"),
        "buffer/overflow path must emit secure_copy"
    );
    assert!(
        plan.intents.len() >= 5,
        "expected intents for all five sites"
    );

    let report = apply_surgery(&path, &source, Language::Cpp, &plan.intents).unwrap();
    assert!(report.reparsed_ok, "patched source must re-parse cleanly");
    assert!(report.replaced >= 5);
    assert!(
        report.fidelity.outside_identical,
        "surrounding indentation/comments must be byte-identical outside spans"
    );
    assert!(
        report.fidelity.diff_local_to_targets,
        "diff must stay local to surgery targets"
    );

    // Surrounding fidelity markers from the fixture must survive.
    assert!(report
        .modified_source
        .contains("keep-me: surrounding comment before SQL"));
    assert!(report
        .modified_source
        .contains("keep-me: surrounding comment before strcpy"));
    assert!(report
        .modified_source
        .contains("keep-me: blank line above strcat site stays put"));

    // SQL path: concatenation excised, parameterized form present.
    assert!(report.modified_source.contains("id=?"));
    assert!(report.modified_source.contains("execute_sql_bound"));
    assert!(
        !report.modified_source.contains("snprintf"),
        "vulnerable SQL concatenation must be excised"
    );

    // Buffer path: classic overflow callees gone; secure_copy markers present.
    assert!(!report.modified_source.contains("strcpy("));
    assert!(!report.modified_source.contains("strcat("));
    assert!(!report.modified_source.contains("memcpy("));
    assert!(!report.modified_source.contains("sprintf("));
    assert!(report.modified_source.contains("secure_copy"));

    let reparsed = parse_source(&path, &report.modified_source, Language::Cpp).unwrap();
    assert!(
        vulnerability_scan_cleared(&reparsed, &report.modified_source),
        "content-aware SAST re-scan must clear after surgical patching; remaining={:?}",
        scan_all_vulnerabilities(&reparsed, &report.modified_source, true)
    );

    let compile = compile_native(NativeCompiler::Gcc, &path, &report.modified_source)
        .expect("compile helper");
    assert!(
        compile.success,
        "gcc -fsyntax-only must accept patched suite: {}",
        compile.stderr
    );
}

#[test]
fn sibling_safe_file_has_no_patch_intents() {
    let path = workspace_root().join("samples/vuln-patch/safe_sibling.c");
    let source = std::fs::read_to_string(&path).unwrap();
    let path_s = path.to_string_lossy().into_owned();
    let parsed = parse_source(&path_s, &source, Language::Cpp).unwrap();
    let plan = plan_remediations(&parsed, &source);
    assert!(plan.findings_before.is_empty());
    assert!(plan.intents.is_empty());
    assert!(source.contains("keep-me: sibling comment must never change"));
}
