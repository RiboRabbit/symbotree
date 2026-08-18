//! Off-suite eval: real DhanHQ markdown export through SymboDoc.
//!
//! Not Dual-Baseline 3810 and not a 3809 recook. Skips unless
//! `SYMBOTREE_DHANHQ_EVAL=1` and `artifacts/dhanhq/*.md` exist.
//! Source: https://docs.dhanhq.co/docs-export.md

use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use symbotree_daemon::platform::dispatch_tool;
use symbotree_decoder::{extract_markdown_claims, ClaimModality};
use symbotree_stream::ApproxCl100kTokenizer;

const DOCS_ENVELOPE_TOKENS: usize = 40;
const HAT_P: usize = 4;
const CATALOG_ONCE: usize = 7772; // same Dual-Baseline catalog stamp; not remeasured here

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("workspace root")
}

fn dhan_dir() -> PathBuf {
    repo_root().join("artifacts/dhanhq")
}

fn eval_enabled() -> bool {
    std::env::var("SYMBOTREE_DHANHQ_EVAL").ok().as_deref() == Some("1")
}

fn tokens(s: &str) -> usize {
    ApproxCl100kTokenizer.count(s)
}

fn payload_tokens(value: &Value) -> usize {
    tokens(&serde_json::to_string(value).unwrap_or_default())
}

fn packed_reply_prefill_tokens(reply: &Value) -> usize {
    let empty_delta = reply
        .get("empty_delta")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    if !empty_delta {
        return payload_tokens(reply);
    }
    let envelope = reply
        .get("envelope_tokens")
        .and_then(Value::as_u64)
        .unwrap_or(DOCS_ENVELOPE_TOKENS as u64) as usize;
    let body = reply
        .get("body")
        .and_then(Value::as_str)
        .map(tokens)
        .unwrap_or(0);
    let stream = reply
        .get("stream_tokens")
        .and_then(Value::as_u64)
        .unwrap_or(0) as usize;
    let content = envelope.max(body).max(stream);
    if content == 0 {
        DOCS_ENVELOPE_TOKENS
    } else {
        content
    }
}

fn rfc2119_hits(source: &str) -> usize {
    let upper = format!(" {} ", source.to_ascii_uppercase().replace('\n', " "));
    [" MUST ", " SHALL ", " REQUIRED "]
        .iter()
        .map(|n| upper.matches(n).count())
        .sum()
}

fn required_yes_rows(source: &str) -> usize {
    source
        .lines()
        .filter(|l| l.contains("| Yes |") || l.contains("| Yes|"))
        .count()
}

#[test]
fn dhanhq_real_markdown_pack_and_session() {
    if !eval_enabled() {
        eprintln!("skip: set SYMBOTREE_DHANHQ_EVAL=1 to run DhanHQ eval");
        return;
    }
    let dir = dhan_dir();
    let files = [
        "orders.md",
        "auth.md",
        "portfolio.md",
        "intro.md",
        "margin.md",
        "market.md",
    ];
    for f in files {
        assert!(
            dir.join(f).is_file(),
            "missing {} (fetch docs.dhanhq.co/docs-export.md first)",
            dir.join(f).display()
        );
    }

    let mut extract_rows = Vec::new();
    for f in files {
        let path = dir.join(f);
        let rel = format!("artifacts/dhanhq/{f}");
        let source = fs::read_to_string(&path).expect("read md");
        let raw_tokens = tokens(&source);
        let report = extract_markdown_claims(&source, &rel, "dhanhq-export-2026-07-16", 1)
            .unwrap_or_else(|e| panic!("extract {rel}: {e}"));
        let must_n = report
            .claims
            .iter()
            .filter(|c| c.modality == ClaimModality::Must)
            .count();
        let should_n = report
            .claims
            .iter()
            .filter(|c| c.modality == ClaimModality::Should)
            .count();
        extract_rows.push(json!({
            "path": rel,
            "bytes": source.len(),
            "raw_tokens": raw_tokens,
            "claims": report.claims.len(),
            "must": must_n,
            "should": should_n,
            "rfc2119_hits": rfc2119_hits(&source),
            "required_yes_table_rows": required_yes_rows(&source),
            "preds_head": report.claims.iter().take(8).map(|c| c.pred.clone()).collect::<Vec<_>>(),
        }));
    }

    // 12-turn session over 4 files (hat_p=4), same shape as 3809 Dual-Baseline.
    let abs = |rel: &str| repo_root().join(rel).to_string_lossy().into_owned();
    let orders = abs("artifacts/dhanhq/orders.md");
    let auth = abs("artifacts/dhanhq/auth.md");
    let portfolio = abs("artifacts/dhanhq/portfolio.md");
    let intro = abs("artifacts/dhanhq/intro.md");
    let tasks: Vec<(&str, &str, &str, Vec<String>)> = vec![
        (
            "T01",
            "comprehend",
            "POST /v2/orders access-token required fields",
            vec![orders.clone()],
        ),
        (
            "T02",
            "comprehend",
            "generateAccessToken TOTP pin",
            vec![auth.clone()],
        ),
        (
            "T03",
            "evolve",
            "POST /v2/orders transactionType exchangeSegment",
            vec![orders.clone()],
        ),
        (
            "T04",
            "evolve",
            "Modify Order cancel order-id",
            vec![orders.clone()],
        ),
        (
            "T05",
            "comprehend",
            "Rate Limit Errors Structure access-token",
            vec![intro.clone(), orders.clone()],
        ),
        (
            "T06",
            "evolve",
            "Holdings Positions convert",
            vec![portfolio.clone()],
        ),
        (
            "T07",
            "comprehend",
            "Holdings Positions funds",
            vec![portfolio.clone()],
        ),
        (
            "T08",
            "evolve",
            "POST /v2/orders quantity securityId",
            vec![orders.clone()],
        ),
        (
            "T09",
            "comprehend",
            "docs:verify POST orders required",
            vec![orders.clone()],
        ),
        (
            "T10",
            "evolve",
            "Generate Token accessToken expiry",
            vec![auth.clone()],
        ),
        (
            "T11",
            "evolve",
            "Rate Limit GET DELETE query POST form-encoded",
            vec![intro.clone()],
        ),
        (
            "T12",
            "evolve",
            "Holdings Positions",
            vec![portfolio.clone()],
        ),
    ];

    let session_id = "dhanhq-eval-3810";
    let mut packed_reply = 0usize;
    let mut baseline_reply = 0usize;
    let mut empty_delta = 0usize;
    let mut evolve = 0usize;
    let mut first_s = 0u64;
    let mut turns = Vec::new();
    let mut last_hs: Option<String> = None;

    for (id, mode, query, paths) in &tasks {
        if *mode == "evolve" {
            evolve += 1;
        }
        let sources: Vec<(String, String)> = paths
            .iter()
            .map(|p| (p.clone(), fs::read_to_string(p).expect("source")))
            .collect();
        let dumped: String = sources
            .iter()
            .take(HAT_P)
            .map(|(p, s)| format!("path={p}\n{s}"))
            .collect::<Vec<_>>()
            .join("\n\n");
        let base = payload_tokens(&json!({
            "ok": true,
            "tool": "read_file",
            "path": paths[0],
            "content": dumped,
        }));
        baseline_reply += base;

        let mut focus = vec!["docs:".to_string(), (*query).to_string()];
        if *id == "T09" {
            focus = vec!["docs:verify".to_string(), (*query).to_string()];
        }
        let mut args = json!({
            "paths": paths,
            "mode": mode,
            "focus": focus,
            "session_id": session_id,
        });
        if *mode == "evolve" {
            if let Some(hs) = last_hs.as_deref() {
                args["since"] = json!(hs);
            } else {
                args["since"] = json!("H(S)");
            }
        }
        let reply = dispatch_tool("pack_context", args).expect("dispatch_docs");
        let pref = packed_reply_prefill_tokens(&reply);
        packed_reply += pref;
        let ed = reply
            .get("empty_delta")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        if ed {
            empty_delta += 1;
        }
        if first_s == 0 {
            first_s = reply
                .get("docs_prefix_s")
                .and_then(Value::as_u64)
                .or_else(|| {
                    reply
                        .get("schema_prefix_docs_tokens")
                        .and_then(Value::as_u64)
                })
                .unwrap_or(0);
        }
        if let Some(hs) = reply.get("H(S)").and_then(Value::as_str) {
            last_hs = Some(hs.to_string());
        }
        let markers = reply
            .get("markers")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let must_markers = markers
            .iter()
            .filter(|m| {
                m.as_str()
                    .map(|s| s.contains("must[") || s.starts_with("anchor "))
                    .unwrap_or(false)
            })
            .count();
        turns.push(json!({
            "id": id,
            "mode": mode,
            "empty_delta": ed,
            "packed_reply_tokens": pref,
            "baseline_reply_tokens": base,
            "ok": reply.get("ok"),
            "refuse_code": reply.get("refuse_code"),
            "context_loss": reply.get("context_loss"),
            "docs_prefix_s": reply.get("docs_prefix_s"),
            "stream_tokens": reply.get("stream_tokens"),
            "envelope_tokens": reply.get("envelope_tokens"),
            "schema_emitted": reply.get("schema_emitted"),
            "must_markers": must_markers,
            "markers_head": markers.iter().take(6).cloned().collect::<Vec<_>>(),
        }));
    }

    let t_base = CATALOG_ONCE + baseline_reply;
    let t_pack = CATALOG_ONCE + packed_reply;
    let rho = 1.0 - (t_pack as f64 / t_base as f64);
    let reply_only_rho = 1.0 - (packed_reply as f64 / baseline_reply as f64);

    let out = json!({
        "ticket": "off-suite",
        "corpus": "DhanHQ docs-export.md",
        "source_url": "https://docs.dhanhq.co/docs-export.md",
        "honesty": "Not SYMBODOC-3810 Dual-Baseline. Catalog 7772 reused as the same once-per-session stamp; not a recook of 3809/3810 JSON. Markdown extract emits SHOULD heading cards, not OpenAPI MUST.",
        "hat_p": HAT_P,
        "extract": extract_rows,
        "session": {
            "turns": turns,
            "empty_delta_turns": empty_delta,
            "evolve_turns": evolve,
            "docs_prefix_s_first": first_s,
            "baseline_tool_reply_tokens": baseline_reply,
            "packed_tool_reply_tokens": packed_reply,
            "catalog_once": CATALOG_ONCE,
            "T_baseline_incl_catalog": t_base,
            "T_packed_incl_catalog": t_pack,
            "session_reduction_ratio_incl_catalog": rho,
            "reply_only_reduction_ratio": reply_only_rho,
            "meets_0_40_if_this_were_dual_baseline": rho >= 0.40,
        }
    });

    let out_path = Path::new("/opt/cursor/artifacts/dhanhq_symbodoc_eval.json");
    fs::write(out_path, serde_json::to_string_pretty(&out).unwrap() + "\n").ok();
    let workspace_out = repo_root().join("artifacts/dhanhq/symbodoc_eval.json");
    fs::write(
        &workspace_out,
        serde_json::to_string_pretty(&out).unwrap() + "\n",
    )
    .expect("write workspace eval json");

    eprintln!(
        "dhanhq eval rho_catalog={rho:.4} reply_only={reply_only_rho:.4} \
empty_delta={empty_delta}/evolve={evolve} S={first_s} packed_reply={packed_reply} baseline_reply={baseline_reply}"
    );

    let total_must: usize = out["extract"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["must"].as_u64().unwrap_or(0) as usize)
        .sum();
    assert_eq!(
        total_must, 0,
        "Dhan markdown extract is expected to emit 0 MUST (headings are SHOULD); got {total_must}"
    );
    assert_eq!(turns.len(), 12);
}
