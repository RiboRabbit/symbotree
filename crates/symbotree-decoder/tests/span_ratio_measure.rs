//! SYMBODOC-3901: measure \(r=\lceil Q_{0.95}(e/c)\rceil\) on frozen fixtures.
//!
//! \(c=\mathrm{count}(\mathrm{pred})\), \(e=\mathrm{count}(\mathrm{cite\_bytes})\) via
//! `ApproxCl100kTokenizer`. Skip \(c=0\). Hold out
//! `samples/symbodoc/mixed-conflict/openapi.json` (one fixture file; legit
//! OpenAPI MUST) from the p95 fit. Not the md-only wide-cite tail.
//!
//! Mathematical claim: \(r\) is an **empirical robustness quantile**, not an
//! information-theoretic optimum. No closed form for “best \(r\)” exists without
//! a loss on false-clamp vs token waste.

use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use symbotree_decoder::symbodoc::{extract_markdown_claims, extract_openapi_claims, Claim};
use symbotree_stream::ApproxCl100kTokenizer;

/// One fixture file reserved from the p95 fit (ADR §3). Chosen as the
/// mixed-conflict OpenAPI MUST file so the 3902 kill is unclamped recall on a
/// legit must-cite, not on the empirical wide-cite tail the quantile is
/// designed to tolerate.
const HOLDOUT_REL: &str = "samples/symbodoc/mixed-conflict/openapi.json";
const JSON_REL: &str = "docs/project-files/17-symbodoc/SYMBODOC-3901-span-ratio.json";
const MD_ONLY_REL: &str = "samples/symbodoc/md-only.md";

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("workspace root")
}

fn looks_like_openapi(source: &str) -> bool {
    let trimmed = source.trim_start();
    if !(trimmed.starts_with('{') || trimmed.starts_with('[')) {
        return false;
    }
    serde_json::from_str::<Value>(source)
        .ok()
        .map(|v| v.get("openapi").is_some() || v.get("swagger").is_some())
        .unwrap_or(false)
}

fn extract_file(path: &Path, rel: &str, id_base: u64) -> (Vec<Claim>, String) {
    let source = fs::read_to_string(path).unwrap_or_else(|e| panic!("read {rel}: {e}"));
    let report = if looks_like_openapi(&source) {
        extract_openapi_claims(&source, rel, "v1", id_base)
            .unwrap_or_else(|e| panic!("openapi extract {rel}: {e}"))
    } else {
        extract_markdown_claims(&source, rel, "v1", id_base)
            .unwrap_or_else(|e| panic!("markdown extract {rel}: {e}"))
    };
    (report.claims, source)
}

/// Nearest-rank percentile: \(Q_p = x_{(\lceil p n \rceil)}\) on 1-indexed sorted \(x\).
fn nearest_rank_quantile(sorted: &[f64], p: f64) -> f64 {
    assert!(!sorted.is_empty(), "quantile of empty set");
    let n = sorted.len();
    let rank = ((p * n as f64).ceil() as usize).clamp(1, n);
    sorted[rank - 1]
}

struct Row {
    corpus: String,
    path: String,
    claim_id: u64,
    h_claim: String,
    pred: String,
    c: usize,
    e: usize,
    ratio: f64,
    holdout: bool,
}

fn measure() -> (Vec<Row>, Value) {
    let root = workspace_root();
    let corpora: &[(&str, &str)] = &[
        ("openapi-only", "samples/symbodoc/openapi-only.json"),
        ("md-only", MD_ONLY_REL),
        ("mixed-conflict", "samples/symbodoc/mixed-conflict"),
    ];
    let mut rows = Vec::new();
    let mut next_id = 1u64;
    for (corpus, rel) in corpora {
        let abs = root.join(rel);
        let files: Vec<(PathBuf, String)> = if abs.is_dir() {
            let mut v: Vec<_> = fs::read_dir(&abs)
                .expect("mixed-conflict dir")
                .filter_map(|e| e.ok())
                .map(|e| e.path())
                .filter(|p| p.is_file())
                .collect();
            v.sort();
            v.into_iter()
                .map(|p| {
                    let rel = p
                        .strip_prefix(&root)
                        .expect("under root")
                        .to_string_lossy()
                        .replace('\\', "/");
                    (p, rel)
                })
                .collect()
        } else {
            vec![(abs, (*rel).to_string())]
        };
        for (path, rel_path) in files {
            let (claims, source) = extract_file(&path, &rel_path, next_id);
            let src_bytes = source.as_bytes();
            for claim in &claims {
                next_id = next_id.max(claim.id.saturating_add(1));
                let c = ApproxCl100kTokenizer.count(&claim.pred);
                if c == 0 {
                    continue;
                }
                let cite = claim.cite_bytes(src_bytes).unwrap_or_else(|e| {
                    panic!("cite_bytes {}: {e}", claim.id);
                });
                let cite_text = std::str::from_utf8(cite).unwrap_or_default();
                let e = ApproxCl100kTokenizer.count(cite_text);
                let ratio = e as f64 / c as f64;
                rows.push(Row {
                    corpus: (*corpus).into(),
                    path: rel_path.clone(),
                    claim_id: claim.id,
                    h_claim: claim.h_claim.clone(),
                    pred: claim.pred.clone(),
                    c,
                    e,
                    ratio,
                    holdout: rel_path == HOLDOUT_REL,
                });
            }
        }
    }
    rows.sort_by(|a, b| (&a.path, a.claim_id).cmp(&(&b.path, b.claim_id)));

    let mut fit: Vec<f64> = rows
        .iter()
        .filter(|r| !r.holdout)
        .map(|r| r.ratio)
        .collect();
    fit.sort_by(|a, b| a.partial_cmp(b).unwrap());
    assert!(!fit.is_empty(), "fit set empty after holdout; cannot pin r");
    let p50 = nearest_rank_quantile(&fit, 0.50);
    let p95 = nearest_rank_quantile(&fit, 0.95);
    let p100 = *fit.last().unwrap();
    let r_ceil_p95 = p95.ceil() as u64;
    assert!(r_ceil_p95 >= 1, "r must be finite and ≥ 1");

    let report = json!({
        "n": fit.len(),
        "n_holdout": rows.iter().filter(|r| r.holdout).count(),
        "n_skipped_c0": 0,
        "p50": p50,
        "p95": p95,
        "p100": p100,
        "r_ceil_p95": r_ceil_p95,
        "holdout_rule": "one fixture file: samples/symbodoc/mixed-conflict/openapi.json is excluded from the p95 fit (legit OpenAPI MUST). 3902 kill: unclamped recall ≥ 0.95 on that holdout. Not the md-only wide-cite tail — Q_0.95 is designed to clamp that 5% tail.",
        "holdout_path": HOLDOUT_REL,
        "quantile_method": "nearest-rank: Q_p = sorted[ceil(p*n)-1] on fit ratios (c>0, holdout excluded)",
        "mathematical_claim": "r = ceil(Q_0.95(e/c)) is an empirical robustness quantile (tolerate a 5% tail of legitimately wide cites), not an information-theoretic optimum. No closed form for best r exists without a loss on false-clamp vs token waste.",
        "tokenizer": "ApproxCl100kTokenizer",
        "c_definition": "count(pred)",
        "e_definition": "count(cite_bytes) unmasked",
        "corpora": ["openapi-only", "md-only", "mixed-conflict"],
        "rows": rows.iter().map(|r| json!({
            "corpus": r.corpus,
            "path": r.path,
            "claim_id": r.claim_id,
            "h_claim": r.h_claim,
            "pred": r.pred,
            "c": r.c,
            "e": r.e,
            "ratio": r.ratio,
            "holdout": r.holdout,
        })).collect::<Vec<_>>(),
    });
    (rows, report)
}

#[test]
fn measure_span_ratio_pins_r_ceil_p95() {
    let (_rows, report) = measure();
    let json_path = workspace_root().join(JSON_REL);
    if std::env::var("SPAN_RATIO_WRITE").ok().as_deref() == Some("1") || !json_path.exists() {
        fs::create_dir_all(json_path.parent().unwrap()).expect("docs dir");
        fs::write(
            &json_path,
            serde_json::to_string_pretty(&report).unwrap() + "\n",
        )
        .expect("write span-ratio JSON");
    }
    let committed: Value =
        serde_json::from_str(&fs::read_to_string(&json_path).expect("committed JSON"))
            .expect("parse committed JSON");
    let live_r = report["r_ceil_p95"].as_u64().unwrap();
    let pin_r = committed["r_ceil_p95"].as_u64().expect("r_ceil_p95");
    assert!(
        pin_r >= live_r,
        "CLAMP pin may round up only: committed r_ceil_p95={pin_r} < live ceil(p95)={live_r}"
    );
    assert!((1..1_000_000).contains(&pin_r), "r must be finite and ≥ 1");
    assert_eq!(committed["holdout_path"], HOLDOUT_REL);
    assert!(committed["holdout_rule"]
        .as_str()
        .unwrap()
        .contains(HOLDOUT_REL));
    assert_eq!(
        committed["n"].as_u64().unwrap(),
        report["n"].as_u64().unwrap()
    );
    let live_p95 = report["p95"].as_f64().unwrap();
    let pin_p95 = committed["p95"].as_f64().unwrap();
    assert!(
        (live_p95 - pin_p95).abs() < 1e-9,
        "p95 drifted: live={live_p95} committed={pin_p95}"
    );
}
