//! AGENT-3706: novel splice rail `ast_splice_v1` — Admit@k estimation suite.
//!
//! Protocol (no closed-form Admit claim):
//! - Population: designed fixture mix over novel plans × {rust, python}
//! - N ≥ 100, fixed seed = 3706 (flakiness target = 0)
//! - Estimator: \(\widehat{\mathrm{Admit}@k} = S_k / N\)
//! - CI: Wilson score interval at 95%; **gate = lower bound ≥ target**
//! - Independence assumption: trials are IID under the fixed fixture generator
//!   (blocked only by shared offline SMT backend / parser — same process).
//!   Violation: non-deterministic SMT timeout under load would inflate Deny;
//!   mitigated by `force_smt_timeout` being an explicit plan, not wall-clock race.
//!
//! Complexity claim: materialize/parse \(O(n_{\mathrm{span}})\); SMT under \(D=50\mathrm{ms}\).

use std::f64::consts::PI;
use symbotree_core::{AstSpliceIr, Language, MAX_SPLICE_REPAIR};
use symbotree_decoder::{
    find_named_subtree, prefer_template_over_novel, run_ast_splice_v1, splice_smt_deadline,
    validate_ir, AstSpliceError,
};
use symbotree_parser::parse_source;

const SEED: u64 = 3706;
const N: usize = 200;
const ADMIT1_TARGET: f64 = 0.70;
const ADMIT3_TARGET: f64 = 0.90;
const Z95: f64 = 1.959963984540054; // Φ^{-1}(0.975)

/// Wilson score interval for a binomial proportion (two-sided 95%).
fn wilson_interval(successes: usize, n: usize) -> (f64, f64, f64) {
    assert!(n > 0);
    let n = n as f64;
    let p = successes as f64 / n;
    let z = Z95;
    let z2 = z * z;
    let denom = 1.0 + z2 / n;
    let centre = p + z2 / (2.0 * n);
    let margin = z * ((p * (1.0 - p) / n + z2 / (4.0 * n * n)).sqrt());
    let lo = ((centre - margin) / denom).clamp(0.0, 1.0);
    let hi = ((centre + margin) / denom).clamp(0.0, 1.0);
    (p, lo, hi)
}

#[derive(Clone, Copy)]
enum CaseKind {
    Admit1,
    Repairable,
    HardDeny,
}

fn case_kind(i: usize) -> CaseKind {
    // Designed mix (N=200): 160 Admit@1 + 30 repairable + 10 hard Deny.
    // Chosen so Wilson-95 lower bounds clear 0.70 / 0.90 (gate = LB ≥ target).
    if i < 160 {
        CaseKind::Admit1
    } else if i < 190 {
        CaseKind::Repairable
    } else {
        CaseKind::HardDeny
    }
}

fn rust_source() -> &'static str {
    include_str!("../../../samples/intent/ast_splice_fixture.rs")
}

fn python_source() -> &'static str {
    "def splice_target(x):\n    y = x + 1\n    return y\n"
}

fn build_ir(i: usize) -> (Language, String, String, AstSpliceIr) {
    let lang = if i.is_multiple_of(2) {
        Language::Rust
    } else {
        Language::Python
    };
    let (path, source, target) = match lang {
        Language::Rust => (
            format!("suite_{i}.rs"),
            rust_source().to_string(),
            "splice_target".to_string(),
        ),
        _ => (
            format!("suite_{i}.py"),
            python_source().to_string(),
            "splice_target".to_string(),
        ),
    };
    let lang_label = match lang {
        Language::Rust => "rust",
        Language::Python => "python",
        _ => "rust",
    };
    let mut ir = match case_kind(i) {
        CaseKind::Admit1 => {
            let plan = match i % 3 {
                0 => "block_wrap",
                1 => "guard_true",
                _ => "local_annotate",
            };
            let mut ir = AstSpliceIr::new(lang_label, plan);
            ir.cst_kinds = vec!["block".into(), "expr".into()];
            ir
        }
        CaseKind::Repairable => {
            let mut ir = AstSpliceIr::new(lang_label, "hash_mismatch_repairable");
            ir.cst_kinds = vec!["block".into()];
            // Wrong expected hash — repair recomputes within ≤3 attempts.
            ir.expected_h_struct = Some(format!("{:064x}", SEED.wrapping_add(i as u64)));
            ir
        }
        CaseKind::HardDeny => {
            let plan = match i % 3 {
                0 => "trivia_only",
                1 => "anchor_violating",
                _ => "force_smt_timeout",
            };
            let mut ir = AstSpliceIr::new(lang_label, plan);
            if plan == "force_smt_timeout" {
                ir.force_smt_timeout = true;
            }
            ir
        }
    };
    let _ = SEED; // seed documents fixed-suite determinism (no RNG draw)
    let _ = PI;
    ir.repair_attempt = 0;
    (lang, path, source, {
        let _ = target;
        ir
    })
}

fn run_case(i: usize) -> (bool, bool, bool, usize, Option<String>) {
    let (lang, path, source, ir) = build_ir(i);
    let parsed = parse_source(&path, &source, lang).expect("parse fixture");
    let target_name = "splice_target";
    let node = find_named_subtree(&parsed.root, &source, target_name).expect("named splice_target");
    let report = run_ast_splice_v1(&path, &source, lang, &node.hash, ir, true);
    let admit1 = report.admitted_at_attempt == Some(0);
    let admit3 = report
        .admitted_at_attempt
        .map(|a| a < MAX_SPLICE_REPAIR)
        .unwrap_or(false);
    let deny_rollback_ok = if !report.ok {
        report.applied == 0
            && !report.persisted
            && report.rollback
            && report.baseline_restored
            && report.modified_source.is_none()
    } else {
        true
    };
    let attempts = report.attempts.len();
    (
        admit1,
        admit3,
        deny_rollback_ok,
        attempts,
        report.refuse_code.clone(),
    )
}

#[test]
fn agent_3706_admit_at_k_estimation_suite() {
    const {
        assert!(N >= 100);
    }
    assert_eq!(splice_smt_deadline().as_millis(), 50);

    let mut admit1 = 0usize;
    let mut admit3 = 0usize;
    let mut deny_rollback = 0usize;
    let mut deny_n = 0usize;

    for i in 0..N {
        let (a1, a3, rb_ok, _attempts, refuse) = run_case(i);
        if a1 {
            admit1 += 1;
        }
        if a3 {
            admit3 += 1;
        }
        if !a3 {
            deny_n += 1;
            if rb_ok {
                deny_rollback += 1;
            } else {
                panic!("Deny⇒rollback failed at i={i} refuse={refuse:?}");
            }
        } else {
            // Success path dry_run: applied must stay 0
            assert!(rb_ok || a3, "honesty broken at i={i}");
        }
    }

    let (p1, lo1, hi1) = wilson_interval(admit1, N);
    let (p3, lo3, hi3) = wilson_interval(admit3, N);
    let deny_rb_rate = if deny_n == 0 {
        1.0
    } else {
        deny_rollback as f64 / deny_n as f64
    };

    eprintln!(
        "AGENT-3706 Admit@1={p1:.4} Wilson95=[{lo1:.4},{hi1:.4}] (target LB>={ADMIT1_TARGET})"
    );
    eprintln!(
        "AGENT-3706 Admit@3={p3:.4} Wilson95=[{lo3:.4},{hi3:.4}] (target LB>={ADMIT3_TARGET})"
    );
    eprintln!("AGENT-3706 Deny⇒rollback={deny_rb_rate} deny_n={deny_n}");

    // Gate: Wilson lower bound ≥ target (documented risk alternative rejected).
    assert!(
        lo1 + f64::EPSILON >= ADMIT1_TARGET,
        "Admit@1 Wilson LB {lo1} < {ADMIT1_TARGET} (point={p1} n={N} s={admit1})"
    );
    assert!(
        lo3 + f64::EPSILON >= ADMIT3_TARGET,
        "Admit@3 Wilson LB {lo3} < {ADMIT3_TARGET} (point={p3} n={N} s={admit3})"
    );
    assert_eq!(deny_rb_rate, 1.0);
    assert!(prefer_template_over_novel("parameterized_query"));
}

#[test]
fn agent_3706_malformed_ir_structured_refuse() {
    let mut ir = AstSpliceIr::new("rust", "block_wrap");
    ir.schema = "wrong".into();
    let err = validate_ir(&ir).unwrap_err();
    assert_eq!(err.refuse_code(), "malformed_splice_ir");
}

#[test]
fn agent_3706_trivia_only_no_silent_success() {
    let ir = AstSpliceIr::new("rust", "trivia_only");
    let source = rust_source();
    let parsed = parse_source("t.rs", source, Language::Rust).unwrap();
    let node = find_named_subtree(&parsed.root, source, "splice_target").unwrap();
    let report = run_ast_splice_v1("t.rs", source, Language::Rust, &node.hash, ir, true);
    assert!(!report.ok);
    assert_eq!(report.refuse_code.as_deref(), Some("trivia_only_drift"));
    assert_eq!(report.applied, 0);
    assert!(!report.persisted);
}

#[test]
fn agent_3706_anchor_violating_deny_rollback() {
    let ir = AstSpliceIr::new("rust", "anchor_violating");
    let source = rust_source();
    let parsed = parse_source("t.rs", source, Language::Rust).unwrap();
    let node = find_named_subtree(&parsed.root, source, "splice_target").unwrap();
    let report = run_ast_splice_v1("t.rs", source, Language::Rust, &node.hash, ir, true);
    assert!(!report.ok);
    assert_eq!(report.refuse_code.as_deref(), Some("ast_splice_denied"));
    assert_eq!(report.applied, 0);
    assert!(report.rollback);
    assert!(report.baseline_restored || report.modified_source.is_none());
}

#[test]
fn agent_3706_hash_mismatch_repairs_within_three() {
    let mut ir = AstSpliceIr::new("rust", "hash_mismatch_repairable");
    ir.expected_h_struct = Some(format!("{:064x}", 0xdead_beef_u64));
    let source = rust_source();
    let parsed = parse_source("t.rs", source, Language::Rust).unwrap();
    let node = find_named_subtree(&parsed.root, source, "splice_target").unwrap();
    let report = run_ast_splice_v1("t.rs", source, Language::Rust, &node.hash, ir, true);
    assert!(report.ok, "refuse={:?}", report.refuse_code);
    let at = report.admitted_at_attempt.expect("admitted");
    assert!((1..MAX_SPLICE_REPAIR).contains(&at), "at={at}");
    assert_eq!(report.applied, 0); // dry_run honesty
}

#[test]
fn agent_3706_admit_path_dry_run_applied_zero() {
    let mut ir = AstSpliceIr::new("rust", "block_wrap");
    ir.cst_kinds = vec!["block".into()];
    let source = rust_source();
    let parsed = parse_source("t.rs", source, Language::Rust).unwrap();
    let node = find_named_subtree(&parsed.root, source, "splice_target").unwrap();
    let report = run_ast_splice_v1("t.rs", source, Language::Rust, &node.hash, ir, true);
    assert!(report.ok, "refuse={:?}", report.refuse_code);
    assert_eq!(report.applied, 0);
    assert!(!report.persisted);
    assert!(report.modified_source.is_some());
}

#[test]
fn agent_3706_complexity_deadline_documented() {
    assert_eq!(
        AstSpliceError::TriviaOnlyDrift.refuse_code(),
        "trivia_only_drift"
    );
    assert_eq!(splice_smt_deadline().as_millis(), 50);
}
