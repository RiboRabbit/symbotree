//! DECODER-502 DoD: strict fidelity & formatting preservation.
//!
//! Surgical patches on a poorly-formatted legacy fixture must leave every
//! byte outside the target node's range 100% identical, and the unified
//! diff may only touch lines covered by the structural command.

use std::path::PathBuf;
use symbotree_cache::AstCache;
use symbotree_core::{Language, SurgeryIntent, SurgeryOp};
use symbotree_decoder::{
    apply_surgery, apply_surgery_cached, assert_diff_local_to_spans, assert_outside_byte_identity,
    decode_locally, find_named_subtree, localize_intent, unified_diff, DecodeRequest, SourceSpan,
};
use symbotree_parser::parse_source;

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("workspace root")
}

fn legacy_messy_fixture() -> (String, String) {
    let path = workspace_root().join("samples/intent/legacy_messy.c");
    let source = std::fs::read_to_string(&path).expect("read legacy_messy.c");
    (path.to_string_lossy().into_owned(), source)
}

/// Extract the exact outside regions (prefix + suffix) around a byte span.
fn outside_regions(source: &str, start: usize, end: usize) -> (&str, &str) {
    (&source[..start], &source[end..])
}

#[test]
fn maps_byte_range_and_line_column_of_excised_node() {
    let (path, source) = legacy_messy_fixture();
    let parsed = parse_source(&path, &source, Language::Cpp).unwrap();
    let target = find_named_subtree(&parsed.root, &source, "RawSQLExecution").unwrap();

    let intent = SurgeryIntent {
        target_hash: target.hash.clone(),
        operation: SurgeryOp::Replace {
            replacement_kind: "parameterized_query".into(),
        },
        rationale: "map span".into(),
    };
    let report = apply_surgery(&path, &source, Language::Cpp, &[intent]).unwrap();
    assert_eq!(report.edits.len(), 1);
    let edit = &report.edits[0];
    assert_eq!(edit.start_byte, target.start_byte);
    assert_eq!(edit.end_byte, target.end_byte);
    assert_eq!(edit.start_row, target.start_row);
    assert_eq!(edit.start_column, target.start_column);
    assert_eq!(edit.end_row, target.end_row);
    assert_eq!(edit.end_column, target.end_column);
    assert!(edit.start_byte < edit.end_byte);
}

#[test]
fn poorly_formatted_legacy_outside_span_remains_byte_identical() {
    let (path, source) = legacy_messy_fixture();
    // Fixture must actually contain irregular tabs / mixed spacing.
    assert!(source.contains('\t'), "fixture must include tabs");
    assert!(
        source.contains("/*\tsibling") || source.contains("sibling ahead"),
        "fixture must include irregular block-comment layout"
    );

    let parsed = parse_source(&path, &source, Language::Cpp).unwrap();
    let target = find_named_subtree(&parsed.root, &source, "RawSQLExecution").unwrap();
    let start = target.start_byte;
    let end = target.end_byte;
    let (prefix_before, suffix_before) = outside_regions(&source, start, end);

    // Sibling markers that must survive verbatim.
    assert!(prefix_before.contains("sibling_keep"));
    assert!(prefix_before.contains('\t'));
    assert!(suffix_before.contains("sibling_also"));
    assert!(suffix_before.contains("four-space indent"));

    let mut cache = AstCache::open_in_memory().unwrap();
    cache.upsert_parse(&parsed).unwrap();
    let intent = SurgeryIntent {
        target_hash: target.hash.clone(),
        operation: SurgeryOp::Replace {
            replacement_kind: "parameterized_query".into(),
        },
        rationale: "replace RawSQLExecution preserving sibling formatting".into(),
    };
    let _ = localize_intent(&cache, &path, &intent).unwrap();

    let report = apply_surgery_cached(&cache, &path, &source, Language::Cpp, &[intent]).unwrap();

    assert!(report.fidelity.outside_identical);
    assert!(report.fidelity.diff_local_to_targets);
    assert!(report.replaced >= 1);
    assert!(report.modified_source.contains("id=?"));
    assert!(!report.modified_source.contains("snprintf"));

    // Strict string comparison on outside regions (DoD).
    let repl_len = report.edits[0].injected_len;
    let modified = &report.modified_source;
    assert_eq!(
        &modified[..start],
        prefix_before,
        "prefix (sibling_keep + irregular comments) must be byte-identical"
    );
    assert_eq!(
        &modified[start + repl_len..],
        suffix_before,
        "suffix (sibling_also + main) must be byte-identical"
    );
    assert_outside_byte_identity(&source, modified, start, end, repl_len).unwrap();

    // Sibling function bodies / comments untouched.
    assert!(modified.contains("int\tsibling_keep(void)\t{"));
    assert!(modified.contains("/* tab-indented block comment inside sibling */"));
    assert!(modified.contains("  	return 0; /* mixed spaces+tabs before return */"));
    assert!(modified.contains("int  sibling_also(void)"));
    assert!(modified.contains("    /* four-space indent in a tab-heavy file */"));
}

#[test]
fn modifying_one_function_does_not_alter_sibling_spacing_or_comments() {
    let (path, source) = legacy_messy_fixture();
    let parsed = parse_source(&path, &source, Language::Cpp).unwrap();
    let target = find_named_subtree(&parsed.root, &source, "RawSQLExecution").unwrap();
    let sibling = find_named_subtree(&parsed.root, &source, "sibling_keep").unwrap();
    let also = find_named_subtree(&parsed.root, &source, "sibling_also").unwrap();

    let sibling_text = source[sibling.start_byte..sibling.end_byte].to_string();
    let also_text = source[also.start_byte..also.end_byte].to_string();
    // Comments immediately preceding sibling_also (between RawSQL and sibling_also).
    let between = source[target.end_byte..also.start_byte].to_string();

    let report = apply_surgery(
        &path,
        &source,
        Language::Cpp,
        &[SurgeryIntent {
            target_hash: target.hash.clone(),
            operation: SurgeryOp::Replace {
                replacement_kind: "parameterized_query".into(),
            },
            rationale: "body surgery".into(),
        }],
    )
    .unwrap();

    let repl_len = report.edits[0].injected_len;
    let modified = &report.modified_source;
    // After replace, sibling_keep is still in the prefix (unchanged coordinates).
    assert_eq!(
        &modified[sibling.start_byte..sibling.end_byte],
        sibling_text.as_str()
    );
    // sibling_also shifts by delta = repl_len - excised_len.
    let delta = repl_len as isize - (target.end_byte - target.start_byte) as isize;
    let also_start = (also.start_byte as isize + delta) as usize;
    let also_end = (also.end_byte as isize + delta) as usize;
    assert_eq!(&modified[also_start..also_end], also_text.as_str());
    let between_start = (target.start_byte + repl_len) as usize;
    let between_end = also_start;
    assert_eq!(&modified[between_start..between_end], between.as_str());
}

#[test]
fn unified_diff_only_touches_targeted_lines() {
    let (path, source) = legacy_messy_fixture();
    let parsed = parse_source(&path, &source, Language::Cpp).unwrap();
    let target = find_named_subtree(&parsed.root, &source, "RawSQLExecution").unwrap();
    let span = SourceSpan::from_node(target);

    let report = apply_surgery(
        &path,
        &source,
        Language::Cpp,
        &[SurgeryIntent {
            target_hash: target.hash.clone(),
            operation: SurgeryOp::Replace {
                replacement_kind: "parameterized_query".into(),
            },
            rationale: "diff locality".into(),
        }],
    )
    .unwrap();

    assert_diff_local_to_spans(
        &source,
        &report.modified_source,
        std::slice::from_ref(&span),
    )
    .unwrap();
    let diff = unified_diff(&path, &source, &report.modified_source);
    assert!(!diff.is_empty());
    assert_eq!(report.fidelity.unified_diff, diff);
    // Sibling identifiers must not appear as deleted/added lines.
    for line in diff.lines() {
        if line.starts_with('-') || line.starts_with('+') {
            assert!(
                !line.contains("sibling_keep")
                    && !line.contains("sibling_also")
                    && !line.contains("four-space indent")
                    && !line.contains("tab-indented block comment inside sibling"),
                "diff leaked sibling formatting: {line}"
            );
        }
    }
    assert!(report.fidelity.diff_local_to_targets);
}

#[test]
fn decode_locally_reports_fidelity_on_legacy_fixture() {
    let (path, source) = legacy_messy_fixture();
    let parsed = parse_source(&path, &source, Language::Cpp).unwrap();
    let target = find_named_subtree(&parsed.root, &source, "RawSQLExecution").unwrap();
    let report = decode_locally(
        &DecodeRequest {
            path: path.clone(),
            language: Language::Cpp,
            source: source.clone(),
            intents: vec![SurgeryIntent {
                target_hash: target.hash.clone(),
                operation: SurgeryOp::Replace {
                    replacement_kind: "parameterized_query".into(),
                },
                rationale: "decode fidelity".into(),
            }],
            require_smt_admission: false,
        },
        None,
        None,
    )
    .unwrap();
    assert!(report.fidelity.outside_identical);
    assert!(report.fidelity.diff_local_to_targets);
    assert!(report.llm_syntax_bypassed);
    assert!(!report.fidelity.spans.is_empty());
}
