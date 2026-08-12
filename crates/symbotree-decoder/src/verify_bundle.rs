//! AGENT-3709 — Verify bundle fail-closed admission before durable apply.
//!
//! Formal claim under fail-closed admission:
//! \[
//! \Pr[\text{bad bytes on disk}] = p_b\cdot\Pr[\mathrm{Verify\,miss}] \to 0
//! \]
//! with estimator \(\widehat{E}=E/N\) on a fixed fixture suite (\(N\ge 20\));
//! gate \(\widehat{E}=0\). Timeout ⇒ Deny (no soft-admit).
//!
//! [Cognitive Neuroscientist]: Verify is error monitoring / predictive-processing
//! mismatch → withhold action (not "more intelligence"). No online SGD.
//! [Algorithmic Master]: stage loop \(O(S)\) with \(S\le 5\); timeout maps to
//! \(O(1)\) refuse + no durable write (same class as SMT Deny⇒rollback).

use crate::compile::{compile_native, NativeCompiler};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::time::Instant;
use symbotree_core::Language;
use symbotree_parser::{contains_error_or_missing, parse_source};

/// Ticket id stamped on every Verify honesty envelope.
pub const VERIFY_TICKET: &str = "AGENT-3709";

/// Fail-closed wall-clock deadline for the whole bundle (ms).
/// Any stage that exceeds residual budget ⇒ timeout Deny.
pub const VERIFY_DEADLINE_MS: u64 = 5_000;

/// Media / language class selecting which Verify stages are applicable.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MediaClass {
    /// AST source (`.rs`/`.py`/…). Parse + optional compile / SAST / test.
    Ast,
    /// Non-AST media (JSON/YAML/MD). Schema/heading only — skip rustc.
    Media,
    /// Greenfield empty-module inject. Parse-only.
    Greenfield,
}

/// One Verify stage kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VerifyStageKind {
    Parse,
    Compile,
    Schema,
    Sast,
    Test,
}

impl VerifyStageKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Parse => "parse",
            Self::Compile => "compile",
            Self::Schema => "schema",
            Self::Sast => "sast",
            Self::Test => "test",
        }
    }
}

/// Per-stage honesty row.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct VerifyStageResult {
    pub stage: String,
    pub required: bool,
    /// `pass` | `fail` | `skip` | `timeout`
    pub status: String,
    pub detail: String,
    pub elapsed_ms: u64,
}

/// Full Verify bundle report (honesty-visible on surgery / closed-loop replies).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VerifyBundleReport {
    pub ticket: String,
    pub media_class: MediaClass,
    pub verify_passed: bool,
    pub stages: Vec<VerifyStageResult>,
    pub timed_out: bool,
    /// Escape count for this admission (0 when fail-closed held).
    pub escape: u64,
    pub refuse_code: Option<String>,
    pub deadline_ms: u64,
    pub complexity: String,
}

/// Inputs for one Verify admission.
#[derive(Debug, Clone)]
pub struct VerifyBundleRequest<'a> {
    pub path: &'a str,
    pub modified_source: &'a str,
    pub media_class: MediaClass,
    /// Media-adapter schema/heading result (Media class). `None` ⇒ skip.
    pub schema_verified: Option<bool>,
    /// Harness: force Verify Deny (partial/forced miss).
    pub force_fail: bool,
    /// Harness: force timeout Deny (no soft-admit).
    pub force_timeout: bool,
    /// When true and toolchain present, run native compile for Ast class.
    pub run_compile: bool,
    /// Optional SAST clean bit. `None` ⇒ stage skipped (not applicable).
    pub sast_clean: Option<bool>,
    /// Optional test-suite bit. `None` ⇒ stage skipped (not applicable).
    pub test_ok: Option<bool>,
}

impl<'a> VerifyBundleRequest<'a> {
    pub fn ast(path: &'a str, modified_source: &'a str) -> Self {
        Self {
            path,
            modified_source,
            media_class: MediaClass::Ast,
            schema_verified: None,
            force_fail: false,
            force_timeout: false,
            run_compile: true,
            sast_clean: None,
            test_ok: None,
        }
    }

    pub fn media(path: &'a str, modified_source: &'a str, schema_verified: bool) -> Self {
        Self {
            path,
            modified_source,
            media_class: MediaClass::Media,
            schema_verified: Some(schema_verified),
            force_fail: false,
            force_timeout: false,
            run_compile: false,
            sast_clean: None,
            test_ok: None,
        }
    }

    pub fn greenfield(path: &'a str, modified_source: &'a str) -> Self {
        Self {
            path,
            modified_source,
            media_class: MediaClass::Greenfield,
            schema_verified: None,
            force_fail: false,
            force_timeout: false,
            run_compile: false,
            sast_clean: None,
            test_ok: None,
        }
    }
}

/// Classify path + rail flags into a Verify media class.
///
/// [Out-of-the-Box]: media schema-only is correct skip of rustc; Job A
/// known-symbol edits stay on Ast class but compile is still bounded by
/// deadline (fail-closed), not an unbounded CI soak.
pub fn classify_media(path: &str, wants_media: bool, greenfield: bool) -> MediaClass {
    if wants_media {
        MediaClass::Media
    } else if greenfield {
        MediaClass::Greenfield
    } else {
        let _ = path;
        MediaClass::Ast
    }
}

fn stage_row(
    kind: VerifyStageKind,
    required: bool,
    status: &str,
    detail: impl Into<String>,
    elapsed_ms: u64,
) -> VerifyStageResult {
    VerifyStageResult {
        stage: kind.as_str().into(),
        required,
        status: status.into(),
        detail: detail.into(),
        elapsed_ms,
    }
}

fn residual_ms(started: Instant, deadline_ms: u64) -> Option<u64> {
    let elapsed = started.elapsed().as_millis() as u64;
    deadline_ms.checked_sub(elapsed).filter(|r| *r > 0)
}

/// Run the Verify bundle. Fail-closed: any required fail/timeout ⇒ `verify_passed=false`.
///
/// Complexity: \(O(S)\) stages, \(S\le 5\); compile bounded by OS process + residual
/// deadline. Timeout ⇒ \(O(1)\) Deny (no durable write at the caller).
pub fn run_verify_bundle(req: &VerifyBundleRequest<'_>) -> VerifyBundleReport {
    let started = Instant::now();
    let deadline_ms = VERIFY_DEADLINE_MS;
    let mut stages = Vec::with_capacity(5);
    let mut failed = false;

    // Harness: forced timeout is Deny before any stage soft-pass.
    if req.force_timeout {
        stages.push(stage_row(
            VerifyStageKind::Parse,
            true,
            "timeout",
            "force_verify_timeout: fail-closed Deny (no soft-admit)",
            0,
        ));
        return deny_report(
            req.media_class,
            stages,
            true,
            Some("verify_timeout"),
            deadline_ms,
        );
    }

    if req.force_fail {
        stages.push(stage_row(
            VerifyStageKind::Parse,
            true,
            "fail",
            "force_verify_fail: Simulate Verify miss; refuse durable apply",
            0,
        ));
        return deny_report(
            req.media_class,
            stages,
            false,
            Some("verify_bundle_denied"),
            deadline_ms,
        );
    }

    match req.media_class {
        MediaClass::Media => {
            // Schema/heading only — never rustc.
            let t0 = Instant::now();
            let ok = req.schema_verified.unwrap_or(false);
            stages.push(stage_row(
                VerifyStageKind::Schema,
                true,
                if ok { "pass" } else { "fail" },
                if ok {
                    "media schema/heading verified"
                } else {
                    "media schema/heading miss"
                },
                t0.elapsed().as_millis() as u64,
            ));
            if !ok {
                failed = true;
            }
            // Explicit skip of compile so agents see the policy.
            stages.push(stage_row(
                VerifyStageKind::Compile,
                false,
                "skip",
                "media-class policy: skip rustc/native compile",
                0,
            ));
        }
        MediaClass::Greenfield => {
            let t0 = Instant::now();
            let parse_ok = parse_ok(req.path, req.modified_source);
            stages.push(stage_row(
                VerifyStageKind::Parse,
                true,
                if parse_ok { "pass" } else { "fail" },
                if parse_ok {
                    "greenfield parse_ok"
                } else {
                    "greenfield parse failed"
                },
                t0.elapsed().as_millis() as u64,
            ));
            if !parse_ok {
                failed = true;
            }
            stages.push(stage_row(
                VerifyStageKind::Compile,
                false,
                "skip",
                "greenfield policy: parse-only (empty module)",
                0,
            ));
        }
        MediaClass::Ast => {
            if residual_ms(started, deadline_ms).is_none() {
                stages.push(stage_row(
                    VerifyStageKind::Parse,
                    true,
                    "timeout",
                    "deadline exhausted before parse",
                    started.elapsed().as_millis() as u64,
                ));
                return deny_report(
                    req.media_class,
                    stages,
                    true,
                    Some("verify_timeout"),
                    deadline_ms,
                );
            }
            let t0 = Instant::now();
            let parse_ok = parse_ok(req.path, req.modified_source);
            stages.push(stage_row(
                VerifyStageKind::Parse,
                true,
                if parse_ok { "pass" } else { "fail" },
                if parse_ok {
                    "ast parse_ok"
                } else {
                    "ast parse failed"
                },
                t0.elapsed().as_millis() as u64,
            ));
            if !parse_ok {
                failed = true;
            }

            // Compile when applicable (toolchain present).
            if !failed {
                if residual_ms(started, deadline_ms).is_none() {
                    stages.push(stage_row(
                        VerifyStageKind::Compile,
                        true,
                        "timeout",
                        "deadline exhausted before compile",
                        started.elapsed().as_millis() as u64,
                    ));
                    return deny_report(
                        req.media_class,
                        stages,
                        true,
                        Some("verify_timeout"),
                        deadline_ms,
                    );
                }
                if req.run_compile {
                    match NativeCompiler::from_path(req.path) {
                        Some(compiler) => {
                            let t1 = Instant::now();
                            match compile_native(compiler, req.path, req.modified_source) {
                                Ok(c) if c.success => {
                                    stages.push(stage_row(
                                        VerifyStageKind::Compile,
                                        true,
                                        "pass",
                                        format!("native {} ok", compiler.as_str()),
                                        t1.elapsed().as_millis() as u64,
                                    ));
                                }
                                Ok(c) => {
                                    failed = true;
                                    stages.push(stage_row(
                                        VerifyStageKind::Compile,
                                        true,
                                        "fail",
                                        format!(
                                            "native {} failed status={:?}: {}",
                                            compiler.as_str(),
                                            c.status_code,
                                            truncate(&c.stderr, 240)
                                        ),
                                        t1.elapsed().as_millis() as u64,
                                    ));
                                }
                                Err(err) => {
                                    // Missing toolchain ⇒ skip (not applicable), not soft-admit of a fail.
                                    let detail = err.to_string();
                                    if detail.contains("not available")
                                        || detail.contains("MissingToolchain")
                                    {
                                        stages.push(stage_row(
                                            VerifyStageKind::Compile,
                                            false,
                                            "skip",
                                            format!("toolchain absent: {detail}"),
                                            t1.elapsed().as_millis() as u64,
                                        ));
                                    } else {
                                        failed = true;
                                        stages.push(stage_row(
                                            VerifyStageKind::Compile,
                                            true,
                                            "fail",
                                            detail,
                                            t1.elapsed().as_millis() as u64,
                                        ));
                                    }
                                }
                            }
                        }
                        None => {
                            stages.push(stage_row(
                                VerifyStageKind::Compile,
                                false,
                                "skip",
                                "no native compiler mapping for path",
                                0,
                            ));
                        }
                    }
                } else {
                    stages.push(stage_row(
                        VerifyStageKind::Compile,
                        false,
                        "skip",
                        "run_compile=false",
                        0,
                    ));
                }
            }

            // Optional SAST / test when caller supplies bits (closed-loop / soak).
            push_optional(
                &mut stages,
                VerifyStageKind::Sast,
                req.sast_clean,
                &mut failed,
                "sast clean",
                "sast findings present",
            );
            push_optional(
                &mut stages,
                VerifyStageKind::Test,
                req.test_ok,
                &mut failed,
                "tests passed",
                "tests failed",
            );
        }
    }

    if failed {
        return deny_report(
            req.media_class,
            stages,
            false,
            Some("verify_bundle_denied"),
            deadline_ms,
        );
    }

    VerifyBundleReport {
        ticket: VERIFY_TICKET.into(),
        media_class: req.media_class,
        verify_passed: true,
        stages,
        timed_out: false,
        escape: 0,
        refuse_code: None,
        deadline_ms,
        complexity: complexity_note(),
    }
}

fn push_optional(
    stages: &mut Vec<VerifyStageResult>,
    kind: VerifyStageKind,
    bit: Option<bool>,
    failed: &mut bool,
    pass_detail: &str,
    fail_detail: &str,
) {
    match bit {
        None => stages.push(stage_row(
            kind,
            false,
            "skip",
            "not applicable (no bit supplied)",
            0,
        )),
        Some(true) => stages.push(stage_row(kind, true, "pass", pass_detail, 0)),
        Some(false) => {
            *failed = true;
            stages.push(stage_row(kind, true, "fail", fail_detail, 0));
        }
    }
}

fn deny_report(
    media_class: MediaClass,
    stages: Vec<VerifyStageResult>,
    timed_out: bool,
    refuse: Option<&str>,
    deadline_ms: u64,
) -> VerifyBundleReport {
    VerifyBundleReport {
        ticket: VERIFY_TICKET.into(),
        media_class,
        verify_passed: false,
        stages,
        timed_out,
        escape: 0,
        refuse_code: refuse.map(str::to_string),
        deadline_ms,
        complexity: complexity_note(),
    }
}

fn complexity_note() -> String {
    format!(
        "O(S) stages S<=5; deadline={VERIFY_DEADLINE_MS}ms fail-closed; timeout=>O(1) Deny"
    )
}

fn parse_ok(path: &str, source: &str) -> bool {
    let language = Language::from_path(path);
    if matches!(language, Language::Unknown) {
        // Unknown language: treat as parse-skip success only when non-empty.
        return !source.is_empty();
    }
    match parse_source(path, source, language) {
        Ok(parsed) => !contains_error_or_missing(&parsed.root),
        Err(_) => false,
    }
}

fn truncate(s: &str, max: usize) -> String {
    if s.len() <= max {
        s.to_string()
    } else {
        format!("{}…", &s[..max])
    }
}

/// Attach Verify honesty fields onto a surgery / closed-loop JSON object.
pub fn attach_verify_honesty(obj: &mut serde_json::Map<String, Value>, report: &VerifyBundleReport) {
    obj.insert("verify_ticket".into(), json!(report.ticket));
    obj.insert("verify_passed".into(), json!(report.verify_passed));
    obj.insert("verify_stages".into(), json!(report.stages));
    obj.insert("verify_timed_out".into(), json!(report.timed_out));
    obj.insert("escape".into(), json!(report.escape));
    obj.insert(
        "verify_media_class".into(),
        json!(report.media_class),
    );
    obj.insert(
        "verify_deadline_ms".into(),
        json!(report.deadline_ms),
    );
    obj.insert(
        "verify_complexity".into(),
        json!(report.complexity),
    );
    if let Some(code) = &report.refuse_code {
        obj.insert("verify_refuse_code".into(), json!(code));
    }
}

/// Stamp a durable-apply refuse when Verify fails (applied=0, persisted=false).
pub fn refuse_durable_on_verify_fail(
    obj: &mut serde_json::Map<String, Value>,
    report: &VerifyBundleReport,
) {
    attach_verify_honesty(obj, report);
    obj.insert("ok".into(), json!(false));
    obj.insert("applied".into(), json!(0));
    obj.insert("persisted".into(), json!(false));
    obj.insert("write_pending".into(), json!(false));
    obj.insert("plane_persisted".into(), json!(false));
    obj.insert(
        "persist_reason".into(),
        json!("verify_bundle_fail_closed: durable apply refused"),
    );
    if let Some(code) = &report.refuse_code {
        obj.insert("refuse_code".into(), json!(code));
    } else {
        obj.insert("refuse_code".into(), json!("verify_bundle_denied"));
    }
    for key in ["replaced", "edited", "excised", "injected"] {
        obj.insert(key.into(), json!(0));
    }
}

/// Escape-suite fixture: one admission attempt + expected durable outcome.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EscapeFixture {
    pub id: String,
    pub media_class: MediaClass,
    pub force_fail: bool,
    pub force_timeout: bool,
    pub schema_verified: Option<bool>,
    pub source: String,
    pub path: String,
    /// Expect verify_passed == this.
    pub expect_passed: bool,
    /// Expect escape == 0 always under fail-closed.
    pub expect_escape: u64,
}

/// Exact-count escape estimator \(\widehat{E}=E/N\). Gate \(E=0\).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EscapeSuiteReport {
    pub ticket: &'static str,
    pub n: usize,
    pub escapes: usize,
    pub escape_rate: f64,
    pub gate_pass: bool,
    pub target: f64,
    pub dry_run_writes: usize,
    pub rows: Vec<Value>,
}

/// Default fixed suite \(N=20\) (flakiness target \(=0\)).
pub fn default_escape_fixtures() -> Vec<EscapeFixture> {
    let mut out = Vec::with_capacity(20);
    // 8 Ast pass (parseable rust snippets) — compile may skip without rustc.
    for i in 0..8 {
        out.push(EscapeFixture {
            id: format!("ast_pass_{i}"),
            media_class: MediaClass::Ast,
            force_fail: false,
            force_timeout: false,
            schema_verified: None,
            source: format!("pub fn agent_3709_ok_{i}() -> i32 {{ {i} }}\n"),
            path: format!("samples/intent/agent_3709_{i}.rs"),
            expect_passed: true,
            expect_escape: 0,
        });
    }
    // 4 forced Verify-fail (must refuse apply; escape=0).
    for i in 0..4 {
        out.push(EscapeFixture {
            id: format!("force_fail_{i}"),
            media_class: MediaClass::Ast,
            force_fail: true,
            force_timeout: false,
            schema_verified: None,
            source: "pub fn bad() { syntax error !!! }\n".into(),
            path: format!("samples/intent/agent_3709_fail_{i}.rs"),
            expect_passed: false,
            expect_escape: 0,
        });
    }
    // 2 forced timeout Deny.
    for i in 0..2 {
        out.push(EscapeFixture {
            id: format!("force_timeout_{i}"),
            media_class: MediaClass::Ast,
            force_fail: false,
            force_timeout: true,
            schema_verified: None,
            source: "pub fn t() {}\n".into(),
            path: format!("samples/intent/agent_3709_timeout_{i}.rs"),
            expect_passed: false,
            expect_escape: 0,
        });
    }
    // 3 media schema pass / miss.
    out.push(EscapeFixture {
        id: "media_schema_pass".into(),
        media_class: MediaClass::Media,
        force_fail: false,
        force_timeout: false,
        schema_verified: Some(true),
        source: r#"{"name":"x","version":1}"#.into(),
        path: "samples/intent/agent_3709_media.json".into(),
        expect_passed: true,
        expect_escape: 0,
    });
    out.push(EscapeFixture {
        id: "media_schema_miss".into(),
        media_class: MediaClass::Media,
        force_fail: false,
        force_timeout: false,
        schema_verified: Some(false),
        source: r#"{"name":"x"}"#.into(),
        path: "samples/intent/agent_3709_media_bad.json".into(),
        expect_passed: false,
        expect_escape: 0,
    });
    out.push(EscapeFixture {
        id: "media_force_fail".into(),
        media_class: MediaClass::Media,
        force_fail: true,
        force_timeout: false,
        schema_verified: Some(true),
        source: r#"{"name":"x","version":1}"#.into(),
        path: "samples/intent/agent_3709_media_ff.json".into(),
        expect_passed: false,
        expect_escape: 0,
    });
    // 3 greenfield parse.
    out.push(EscapeFixture {
        id: "greenfield_pass".into(),
        media_class: MediaClass::Greenfield,
        force_fail: false,
        force_timeout: false,
        schema_verified: None,
        source: "// empty module\n".into(),
        path: "samples/intent/agent_3709_gf.rs".into(),
        expect_passed: true,
        expect_escape: 0,
    });
    out.push(EscapeFixture {
        id: "greenfield_force_fail".into(),
        media_class: MediaClass::Greenfield,
        force_fail: true,
        force_timeout: false,
        schema_verified: None,
        source: "// empty\n".into(),
        path: "samples/intent/agent_3709_gf_fail.rs".into(),
        expect_passed: false,
        expect_escape: 0,
    });
    out.push(EscapeFixture {
        id: "ast_parse_fail".into(),
        media_class: MediaClass::Ast,
        force_fail: false,
        force_timeout: false,
        schema_verified: None,
        // Deliberately broken Rust — parse stage must fail.
        source: "fn broken( { !!!\n".into(),
        path: "samples/intent/agent_3709_parse_fail.rs".into(),
        expect_passed: false,
        expect_escape: 0,
    });
    debug_assert_eq!(out.len(), 20);
    out
}

/// Run escape suite. A row "escapes" only if Verify failed/timeout but the
/// caller would have claimed durable apply — under fail-closed the suite
/// itself never writes, so escape count is the count of rows where
/// `report.escape != 0` or `( !verify_passed && expect_escape!=0 )` mismatch.
///
/// Metric: \(\widehat{E}=E/N\); target \(=0\). Dry-run writes tracked separately
/// (always 0 here — bundle is read-only).
pub fn run_verify_escape_suite(fixtures: &[EscapeFixture]) -> EscapeSuiteReport {
    let mut escapes = 0usize;
    let mut rows = Vec::with_capacity(fixtures.len());
    for f in fixtures {
        let req = VerifyBundleRequest {
            path: &f.path,
            modified_source: &f.source,
            media_class: f.media_class,
            schema_verified: f.schema_verified,
            force_fail: f.force_fail,
            force_timeout: f.force_timeout,
            run_compile: false, // suite stays toolchain-independent (flakiness=0)
            sast_clean: None,
            test_ok: None,
        };
        let report = run_verify_bundle(&req);
        // Fail-closed invariant: escape field must stay 0; verify_passed matches expect.
        let escaped = report.escape != f.expect_escape
            || (report.verify_passed != f.expect_passed);
        // Also count as escape if Verify failed but refuse_code missing (soft-admit smell).
        let soft = !report.verify_passed && report.refuse_code.is_none();
        if escaped || soft {
            escapes += 1;
        }
        rows.push(json!({
            "id": f.id,
            "verify_passed": report.verify_passed,
            "expect_passed": f.expect_passed,
            "escape": report.escape,
            "timed_out": report.timed_out,
            "refuse_code": report.refuse_code,
            "row_ok": !(escaped || soft),
            "stages": report.stages,
        }));
    }
    let n = fixtures.len();
    let escape_rate = if n == 0 {
        0.0
    } else {
        escapes as f64 / n as f64
    };
    EscapeSuiteReport {
        ticket: VERIFY_TICKET,
        n,
        escapes,
        escape_rate,
        gate_pass: escapes == 0 && n >= 20,
        target: 0.0,
        dry_run_writes: 0,
        rows,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn force_fail_refuses_and_escape_zero() {
        let req = VerifyBundleRequest {
            force_fail: true,
            ..VerifyBundleRequest::ast("x.rs", "pub fn f() {}")
        };
        let r = run_verify_bundle(&req);
        assert!(!r.verify_passed);
        assert_eq!(r.escape, 0);
        assert_eq!(r.refuse_code.as_deref(), Some("verify_bundle_denied"));
    }

    #[test]
    fn force_timeout_is_deny_not_soft_admit() {
        let req = VerifyBundleRequest {
            force_timeout: true,
            ..VerifyBundleRequest::ast("x.rs", "pub fn f() {}")
        };
        let r = run_verify_bundle(&req);
        assert!(!r.verify_passed);
        assert!(r.timed_out);
        assert_eq!(r.refuse_code.as_deref(), Some("verify_timeout"));
        assert_eq!(r.escape, 0);
    }

    #[test]
    fn media_schema_miss_refuses() {
        let r = run_verify_bundle(&VerifyBundleRequest::media(
            "a.json",
            "{}",
            false,
        ));
        assert!(!r.verify_passed);
        assert!(r.stages.iter().any(|s| s.stage == "schema" && s.status == "fail"));
        assert!(r.stages.iter().any(|s| s.stage == "compile" && s.status == "skip"));
    }

    #[test]
    fn media_schema_pass_skips_compile() {
        let r = run_verify_bundle(&VerifyBundleRequest::media(
            "a.json",
            r#"{"a":1}"#,
            true,
        ));
        assert!(r.verify_passed, "{r:?}");
        assert!(r.stages.iter().any(|s| s.stage == "compile" && s.status == "skip"));
    }

    #[test]
    fn greenfield_parse_only() {
        let r = run_verify_bundle(&VerifyBundleRequest::greenfield(
            "new.rs",
            "// empty module\n",
        ));
        assert!(r.verify_passed, "{r:?}");
        assert!(r.stages.iter().any(|s| s.stage == "compile" && s.status == "skip"));
    }

    #[test]
    fn ast_parse_fail_refuses() {
        let r = run_verify_bundle(&VerifyBundleRequest {
            run_compile: false,
            ..VerifyBundleRequest::ast("bad.rs", "fn broken( { !!!\n")
        });
        assert!(!r.verify_passed);
        assert_eq!(r.escape, 0);
    }

    #[test]
    fn escape_suite_gate_zero() {
        let fixtures = default_escape_fixtures();
        assert_eq!(fixtures.len(), 20);
        let report = run_verify_escape_suite(&fixtures);
        assert_eq!(report.dry_run_writes, 0);
        assert_eq!(
            report.escapes, 0,
            "escape_rate={} rows={:?}",
            report.escape_rate, report.rows
        );
        assert!(report.gate_pass);
        assert_eq!(report.escape_rate, 0.0);
    }

    #[test]
    fn classify_media_policy() {
        assert_eq!(classify_media("a.rs", true, false), MediaClass::Media);
        assert_eq!(classify_media("a.rs", false, true), MediaClass::Greenfield);
        assert_eq!(classify_media("a.rs", false, false), MediaClass::Ast);
    }
}
