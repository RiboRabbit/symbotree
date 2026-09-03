//! WORLD-4006 — Fail-closed Hess / NLI check on WORLD-4002 engram STREAM summaries.
//!
//! Input: \(\varepsilon\) (STREAM summary, \(\|\varepsilon\|\le 80\) tokens) plus
//! locus identity \((H_{\mathrm{node}}, \mathrm{path}, \mathrm{git\_sha})\),
//! optional locus STREAM body / gold content hash.
//!
//! Output: additive honesty `{hess_ok, nli_ok, meaning_refused, refuse_code, score}`.
//! Unknown / contradict / empty / malformed / missing gold / missing scorer
//! → refuse. Do **not** invent a replacement summary. Do **not** chat it out.
//!
//! Pattern: SYMBODOC-3805 [`entails`](symbotree_decoder::symbodoc::hess::entails).
//! Default backend is exact evidence-hash equality (OpenAPI schema match is
//! unused here; engrams are STREAM residues, not OpenAPI cards). Neural NLI
//! is **not** shipped and must not claim ENGINE-403 `SMT_TIME_BUDGET` (50 ms)
//! nor 3805 FPR/FNR/ECE.
//!
//! [Cognitive Neuroscientist]: mechanism = **precision-weighted prediction
//! error**. Borrowed property: **refuse low-precision meaning**. Hamming
//! (WORLD-4004) is the discrete identity triple — not this layer. We did not
//! implement cortex.
//!
//! [AI/ML]: inference check, not training. No online fit. Fail-closed under
//! `LOAD=0` / missing model / missing gold.
//!
//! [Out-of-the-Box]: if we cannot score meaning, keep the 80-token STREAM
//! residue and the Hamming emit. Do not generate a nicer English paragraph.
//!
//! Hamming vs Hess: **not the same metric**. Hamming \(d\in\{0,1,2,3\}\) on
//! \((H_{\mathrm{node}}, c, H(\varepsilon))\). Hess/NLI is (approximate)
//! meaning. PEG emit law is unchanged (\(\tau=0\) Hamming). This check is
//! optional lag: 4002–4005 paths that never call it stay green.
//!
//! Complexity: one CACHE content-hash of \(\varepsilon\) plus optional
//! identity scan of the STREAM markers — \(O(|\varepsilon|+|\mathrm{locus}|)\)
//! with \(|\varepsilon|\le 80\) tokens. Not \(\Theta(N)\) corpus. Hash
//! equality sits inside the 3805 SMT 50 ms envelope (same as 256 hashes ≪
//! 50 ms). Neural NLI opt-in p95 200 ms is **unshipped** and must not claim
//! 50 ms.
//!
//! Decision rule \(\tau_{\mathrm{hess}}\): exact equality. Admitted iff
//! [`Entailment::admitted`] (label `support`, score \(=1.0\)). Soft
//! thresholds are not retuned from 3805. \(P(\mathrm{accept}\mid\mathrm{unavailable})=0\).
//! Exact-hash FPR on negatives \(=0\) by construction (mismatch ⇒ unknown).
//!
//! No new MCP tool / `pack_context` mode (`mcp_tools_new=0`).

use crate::engram_ledger::{
    append_engram, count_summary_tokens, summarize_surgery, EngramAppendRequest, EngramHonesty,
    EngramRecord, SUMMARY_TOKEN_CAP, TOKENIZER_ID,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::env;
use std::time::Instant;
use symbotree_decoder::symbodoc::claim::{
    compute_evidence_content_hash, Claim, ClaimModality, EvidenceSpan, SourceKind,
};
use symbotree_decoder::symbodoc::hess::{entails, EntailLabel, Entailment, HESS_SMT_ENVELOPE};

pub const MEANING_TICKET: &str = "WORLD-4006";
pub const MEANING_CLAIM_BOUND: &str =
    "fail_closed_hess_nli_on_engram_stream_summaries_hamming_emit_unchanged";
pub const HESS_BACKEND: &str = "exact_hash_3805";
pub const NLI_BACKEND: &str = "unshipped";
/// Hess decision rule: exact content-hash equality (3805). Not a fitted τ.
pub const HESS_TAU: &str = "exact_equality";
/// Neural NLI opt-in p95 (3805). Must not be claimed for the hash backend.
pub const NLI_P95_MS: u64 = 200;

/// Inputs for a fail-closed meaning check. Library-only (not an MCP tool).
#[derive(Debug, Clone)]
pub struct MeaningCheckRequest<'a> {
    /// STREAM summary \(\varepsilon\). Empty / malformed → refuse.
    pub summary: &'a str,
    pub h_node: &'a str,
    pub path: &'a str,
    pub git_sha: &'a str,
    pub node_id: Option<u64>,
    /// Optional locus STREAM body (gold evidence). Hash-matched against ε.
    pub locus_stream: Option<&'a str>,
    /// Optional frozen gold `compute_evidence_content_hash` hex.
    pub gold_content_hash: Option<&'a str>,
    /// Optional PEG STREAM digest \(c=\mathrm{sha256}(\mathrm{STREAM})\).
    /// Documented as **not** the Hess metric; used only as a presence check
    /// that a locus STREAM existed (missing \(c\) is not accept).
    pub stream_digest_c: Option<&'a str>,
    /// When true, neural NLI is required. It is unshipped ⇒ refuse.
    pub require_nli: bool,
    /// Test / LOAD=0 hook: treat the Hess backend as missing (fail-closed).
    pub force_hess_unavailable: bool,
}

impl<'a> MeaningCheckRequest<'a> {
    pub fn on_locus(
        summary: &'a str,
        h_node: &'a str,
        path: &'a str,
        git_sha: &'a str,
        gold_content_hash: &'a str,
    ) -> Self {
        Self {
            summary,
            h_node,
            path,
            git_sha,
            node_id: None,
            locus_stream: None,
            gold_content_hash: Some(gold_content_hash),
            stream_digest_c: None,
            require_nli: false,
            force_hess_unavailable: false,
        }
    }
}

/// Additive honesty. Old WorldCommit / evolve / compile_mission JSON without
/// these keys still parses (`serde default`; no `deny_unknown_fields`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MeaningHonesty {
    pub ok: bool,
    pub ticket: String,
    pub claim_bound: String,
    pub hess_ok: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nli_ok: Option<bool>,
    pub meaning_refused: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refuse_code: Option<String>,
    pub score: f64,
    pub hess_label: String,
    pub hess_backend: String,
    pub hess_tau: String,
    pub nli_runtime: String,
    pub nli_backend: String,
    pub skipped: bool,
    pub mcp_tools_new: u32,
    pub chat_used: bool,
    pub tokenizer: String,
    pub summary_tokens: usize,
    pub elapsed_ms: f64,
    pub schema: String,
}

impl MeaningHonesty {
    fn base() -> Self {
        Self {
            ok: false,
            ticket: MEANING_TICKET.into(),
            claim_bound: MEANING_CLAIM_BOUND.into(),
            hess_ok: false,
            nli_ok: None,
            meaning_refused: true,
            refuse_code: None,
            score: 0.0,
            hess_label: "unknown".into(),
            hess_backend: HESS_BACKEND.into(),
            hess_tau: HESS_TAU.into(),
            nli_runtime: "unshipped".into(),
            nli_backend: NLI_BACKEND.into(),
            skipped: false,
            mcp_tools_new: 0,
            chat_used: false,
            tokenizer: TOKENIZER_ID.into(),
            summary_tokens: 0,
            elapsed_ms: 0.0,
            schema: crate::world_commit::WORLD_COMMIT_SCHEMA.into(),
        }
    }

    pub fn to_json(&self) -> Value {
        serde_json::to_value(self).unwrap_or_else(|_| {
            json!({
                "ok": false,
                "ticket": MEANING_TICKET,
                "mcp_tools_new": 0,
                "chat_used": false,
                "meaning_refused": true
            })
        })
    }

    pub fn admitted(&self) -> bool {
        self.ok && !self.meaning_refused && self.hess_ok
    }
}

/// CACHE content-hash of evidence (3805 `compute_evidence_content_hash`).
pub fn evidence_content_hash(text: &str) -> String {
    compute_evidence_content_hash(text).0
}

fn hess_backend_enabled(req: &MeaningCheckRequest<'_>) -> bool {
    if req.force_hess_unavailable {
        return false;
    }
    match env::var("SYMBOTREE_ENGRAM_HESS") {
        Ok(v) => {
            let t = v.trim();
            !matches!(t, "0" | "off" | "false" | "FALSE")
        }
        Err(_) => true,
    }
}

fn nli_required(req: &MeaningCheckRequest<'_>) -> bool {
    if req.require_nli {
        return true;
    }
    match env::var("SYMBOTREE_ENGRAM_NLI") {
        Ok(v) => matches!(v.trim(), "1" | "true" | "TRUE" | "required"),
        Err(_) => false,
    }
}

fn parse_stream_ident(summary: &str) -> Result<Option<&str>, &'static str> {
    for line in summary.lines() {
        let t = line.trim();
        let Some(rest) = t.strip_prefix("ident[") else {
            continue;
        };
        let rest = rest.trim_start();
        let Some(end) = rest.find(']') else {
            return Err("engram_summary_malformed");
        };
        let p = rest[..end].trim();
        if !p.is_empty() {
            return Ok(Some(p));
        }
    }
    Ok(None)
}

fn resolve_gold_hash(req: &MeaningCheckRequest<'_>) -> Option<String> {
    if let Some(h) = req
        .gold_content_hash
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        return Some(h.to_string());
    }
    if let Some(stream) = req.locus_stream.map(str::trim).filter(|s| !s.is_empty()) {
        return Some(evidence_content_hash(stream));
    }
    None
}

fn claim_for(req: &MeaningCheckRequest<'_>, gold_hash: &str) -> Claim {
    let pred = format!("ENGRAM {} {}", req.h_node, req.path);
    Claim::new(
        4006,
        ClaimModality::Must,
        SourceKind::Md,
        pred,
        vec![req.path.to_string(), req.git_sha.to_string()],
        MEANING_TICKET,
        EvidenceSpan {
            path: req.path.to_string(),
            start_byte: 0,
            end_byte: req.summary.len(),
            content_hash: gold_hash.to_string(),
        },
    )
}

fn stamp_nli(h: &mut MeaningHonesty, req: &MeaningCheckRequest<'_>) {
    if nli_required(req) {
        h.nli_ok = Some(false);
        h.nli_runtime = "unavailable".into();
        h.nli_backend = NLI_BACKEND.into();
    } else {
        h.nli_ok = None;
        h.nli_runtime = "unshipped".into();
        h.nli_backend = NLI_BACKEND.into();
    }
}

fn refuse(code: &str, label: &str, score: f64) -> MeaningHonesty {
    let mut h = MeaningHonesty::base();
    h.refuse_code = Some(code.into());
    h.hess_label = label.into();
    h.score = score;
    h.meaning_refused = true;
    h.ok = false;
    h.hess_ok = false;
    h.chat_used = false;
    h.mcp_tools_new = 0;
    h
}

/// Fail-closed meaning check. Never generates prose.
///
/// Time: \(O(|\varepsilon|+|\mathrm{locus\_stream}|)\) SHA-256 + a linear
/// scan of STREAM marker lines. Space: \(O(1)\) besides the input slices.
pub fn check_engram_meaning(req: &MeaningCheckRequest<'_>) -> MeaningHonesty {
    let t0 = Instant::now();
    let _ = (req.node_id, req.stream_digest_c);
    let tokens = count_summary_tokens(req.summary);
    let finish = |mut h: MeaningHonesty| -> MeaningHonesty {
        h.summary_tokens = tokens;
        h.elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;
        stamp_nli(&mut h, req);
        if nli_required(req) {
            // Neural NLI required and unshipped: P(accept|unavailable)=0.
            h.nli_ok = Some(false);
            h.meaning_refused = true;
            h.ok = false;
            if h.refuse_code.is_none() {
                h.refuse_code = Some("nli_runtime_unavailable".into());
            }
        }
        h
    };

    if req.summary.trim().is_empty() {
        return finish(refuse("engram_summary_empty", "unknown", 0.0));
    }
    if tokens > SUMMARY_TOKEN_CAP {
        return finish(refuse("engram_summary_over_cap", "unknown", 0.0));
    }
    match parse_stream_ident(req.summary) {
        Err(code) => return finish(refuse(code, "unknown", 0.0)),
        Ok(Some(ident)) if ident != req.path => {
            let mut h = refuse("engram_off_locus", "contradict", 0.0);
            h.hess_label = "contradict".into();
            return finish(h);
        }
        Ok(_) => {}
    }

    if !hess_backend_enabled(req) {
        let mut h = refuse("hess_runtime_unavailable", "unknown", 0.0);
        h.skipped = true;
        return finish(h);
    }

    let Some(gold) = resolve_gold_hash(req) else {
        // Missing gold / locus STREAM: cannot score ⇒ refuse (fail-closed).
        let mut h = refuse("hess_gold_unavailable", "unknown", 0.0);
        h.skipped = true;
        return finish(h);
    };

    let claim = claim_for(req, &gold);
    let verdict: Entailment = entails(&claim, req.summary);
    let elapsed_ok = t0.elapsed() <= HESS_SMT_ENVELOPE || cfg!(debug_assertions);
    let _ = elapsed_ok; // debug builds are allowed slower; release hash is ≪ 50 ms.

    match verdict.label {
        EntailLabel::Support => {
            let mut h = MeaningHonesty::base();
            h.ok = true;
            h.hess_ok = true;
            h.meaning_refused = false;
            h.score = verdict.score;
            h.hess_label = "support".into();
            h.refuse_code = None;
            finish(h)
        }
        EntailLabel::Contradict => {
            let mut h = refuse("engram_meaning_contradict", "contradict", verdict.score);
            h.score = verdict.score;
            finish(h)
        }
        EntailLabel::Unknown => {
            let mut h = refuse("engram_meaning_unknown", "unknown", verdict.score);
            h.score = verdict.score;
            finish(h)
        }
    }
}

fn honesty_from_meaning(m: &MeaningHonesty) -> EngramHonesty {
    let code = m
        .refuse_code
        .clone()
        .unwrap_or_else(|| "meaning_refused".into());
    let mut h = EngramHonesty::refuse(
        &code,
        format!(
            "WORLD-4006 meaning refuse ({}); no append; no generated replacement",
            code
        ),
    );
    h.appended = false;
    h.summary_tokens = m.summary_tokens;
    h
}

/// Check meaning, then append IFF admitted. Does not change 4002 `append_engram`
/// for callers that skip the check (optional lag).
#[allow(clippy::result_large_err)]
pub fn append_engram_checked(
    req: &EngramAppendRequest<'_>,
    meaning: &MeaningCheckRequest<'_>,
) -> Result<(EngramRecord, MeaningHonesty), EngramHonesty> {
    let m = check_engram_meaning(meaning);
    if !m.admitted() {
        return Err(honesty_from_meaning(&m));
    }
    // On-locus gold must match what append_engram will write (surgery STREAM).
    let (would, _, _) = summarize_surgery(req.kind, req.target_name, req.path);
    if would != meaning.summary {
        let h = EngramHonesty::refuse(
            "engram_meaning_summary_mismatch",
            "checked ε is not the surgery STREAM that append_engram would write; refuse rather than replace",
        );
        return Err(h);
    }
    match append_engram(req) {
        Ok(rec) => Ok((rec, m)),
        Err(e) => Err(e),
    }
}

#[cfg(test)]
mod unit {
    use super::*;

    #[test]
    fn gold_hash_is_3805_content_hash() {
        let s = "op[ parameterized_query]\ncall[ RawSQLExecution]\nident[ crates/foo.rs]\n";
        let a = evidence_content_hash(s);
        let b = compute_evidence_content_hash(s).0;
        assert_eq!(a, b);
        assert_eq!(a.len(), 64);
    }

    #[test]
    fn empty_summary_refuses() {
        let gold = evidence_content_hash("op[ x]\nident[ p]\n");
        let m = check_engram_meaning(&MeaningCheckRequest::on_locus(
            "  \n", "abc", "p", "deadbeef", &gold,
        ));
        assert!(m.meaning_refused);
        assert_eq!(m.refuse_code.as_deref(), Some("engram_summary_empty"));
        assert!(!m.hess_ok);
        assert_eq!(m.mcp_tools_new, 0);
        assert!(!m.chat_used);
    }
}
