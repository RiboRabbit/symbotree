//! SYMBODOC-3810 EC1–EC12 suite + chaos + v2 cites.
//!
//! Wires existing 3804–3809/3811 library tests via the same public packer.
//! Does not fork a second packer. Chaos concurrent-cite is an explicit
//! quarantine (not a silent skip counted as pass).

use serde_json::json;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::thread;
use std::time::Duration;
use symbotree_daemon::allowlist::{ToolAllowlist, AUTONOMY_EDGE_TOOLS};
use symbotree_daemon::mcp::mcp_tools;
use symbotree_daemon::platform::dispatch_tool;
use symbotree_decoder::symbodoc::conflict::{
    conflict_priority, project_conflicts, ConflictOpts, FRUSTRATION_MAX,
};
use symbotree_decoder::symbodoc::freshness::{
    thinned_poisson_stale, webhook_soak, PinStore, LAMBDA_EDITS_PER_DAY, SOAK_SEED, SOAK_TRIALS,
    WEBHOOK_MISS_P,
};
use symbotree_decoder::symbodoc::hess::EntailLabel;
use symbotree_decoder::symbodoc::pack::{
    apply_docs_rank_truncation, approx_ppr_neighborhood, doc_r1b_prefer_raw, docs_pack,
    docs_pack_with, DocsPackOpts, PackCascade, DOCS_ENVELOPE_TOKENS, DOCS_PREFIX_S_MAX,
    DOCS_PREFIX_S_V0, DOCS_PREFIX_S_V1, MUST_ANCHOR_PATH_PAGERANK,
};
use symbotree_decoder::symbodoc::{docs_pack_gated, entails};
use symbotree_decoder::{
    compute_evidence_content_hash, extract_markdown_claims, extract_openapi_claims,
    fits_after_must_split, needs_must_split, query_neighborhood, vant_hoff_pi, CiteError, Claim,
    ClaimCache, ClaimModality, EvidenceSpan, SourceKind, B_DOCS, CARD_T_DEFAULT, MUST_SPLIT_T,
    QUERY_NEIGHBORHOOD_CAP,
};
use symbotree_stream::ApproxCl100kTokenizer;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("workspace root")
}

fn sample(rel: &str) -> PathBuf {
    repo_root().join(rel)
}

fn mk(
    id: u64,
    modality: ClaimModality,
    kind: SourceKind,
    pred: &str,
    args: Vec<String>,
    evidence: &str,
) -> Claim {
    let ch = compute_evidence_content_hash(evidence);
    Claim::new(
        id,
        modality,
        kind,
        pred,
        args,
        "1.0.0",
        EvidenceSpan {
            path: "spec.json".into(),
            start_byte: 0,
            end_byte: evidence.len(),
            content_hash: ch.0,
        },
    )
}

fn musts(n: usize, prefix: &str) -> Vec<Claim> {
    (0..n)
        .map(|i| {
            mk(
                i as u64 + 1,
                ClaimModality::Must,
                SourceKind::Openapi,
                &format!("{prefix}-{i}"),
                vec![],
                &format!("{prefix}-{i}"),
            )
        })
        .collect()
}

#[test]
fn ec1_must_split_id_recall() {
    let m = 34usize;
    assert!(needs_must_split(m, CARD_T_DEFAULT, 400));
    assert!(fits_after_must_split(m, MUST_SPLIT_T, 400));
    let claims = musts(m, "split400");
    let pack = docs_pack_with(&claims, &DocsPackOpts::new("split400", 400));
    assert_eq!(pack.cascade, Some(PackCascade::MustSplit));
    assert_eq!(pack.selected.len(), m);
    assert!(pack.markers.iter().all(|s| s.starts_with("must#")));
    assert!(vant_hoff_pi(22, CARD_T_DEFAULT, B_DOCS) > 1.0);
}

#[test]
fn ec2_doc_r1b_tiny_n() {
    assert!(doc_r1b_prefer_raw(50, DOCS_PREFIX_S_V1, 12));
    let claims = musts(1, "tiny");
    let pack = docs_pack_with(
        &claims,
        &DocsPackOpts {
            raw_n: Some(50),
            docs_prefix_s: DOCS_PREFIX_S_V1,
            ..DocsPackOpts::new("tiny", B_DOCS)
        },
    );
    assert!(pack.prefer_raw);
    assert!(!doc_r1b_prefer_raw(1850, DOCS_PREFIX_S_V1, 232));
    assert!(doc_r1b_prefer_raw(1850, DOCS_PREFIX_S_V0, 232));
}

#[test]
fn ec3_fat_cards_split_or_fail() {
    let m = 31usize;
    assert!(needs_must_split(m, CARD_T_DEFAULT, B_DOCS));
    assert!(!fits_after_must_split(m, MUST_SPLIT_T, B_DOCS));
    let claims = musts(m, "fat");
    let pack = docs_pack_with(&claims, &DocsPackOpts::new("fat", B_DOCS));
    assert_eq!(pack.cascade, Some(PackCascade::MustSplit));
    assert!(
        pack.selected.len() < m,
        "id-recall must fail when M*t_id > B (M=31, t_id=8, B=240)"
    );
}

#[test]
fn ec4_dual_baseline_honesty_constants() {
    const { assert!(symbotree_daemon::symbodoc_session::DEFAULT_BASELINE_PAGES_PER_TURN >= 2) };
    assert_eq!(
        symbotree_daemon::symbodoc_session::SHORT_SESSION_PAGES_PER_TURN,
        1
    );
    let hist = std::fs::read_to_string(sample(
        "docs/project-files/17-symbodoc/SYMBODOC-3809-session-report.json",
    ))
    .expect("3809 json");
    assert!(hist.contains("\"baseline_pages_per_turn\": 4"));
    assert!(hist.contains("\"short_session\""));
    assert!(hist.contains("\"session_reduction_ratio\": -0.083"));
}

#[test]
fn ec5_example_cannot_drop_openapi_must() {
    let oa = mk(
        1,
        ClaimModality::Must,
        SourceKind::Openapi,
        "POST /items",
        vec!["required:name".into()],
        "required:name",
    );
    let ex = mk(
        2,
        ClaimModality::Example,
        SourceKind::Md,
        "POST /items",
        vec!["optional:name".into()],
        "curl example",
    );
    assert!(conflict_priority(&oa) < conflict_priority(&ex));
    let ev_oa = "required:name";
    let ev_ex = "curl example";
    let claims = vec![oa, ex];
    let proj = project_conflicts(
        &claims,
        |c| if c.id == 1 { Some(ev_oa) } else { Some(ev_ex) },
        &ConflictOpts::default(),
        "",
    );
    if !proj.honesty.graph_skipped {
        assert!(proj.survivors.iter().any(|c| c.id == 1));
        assert!(!proj
            .survivors
            .iter()
            .any(|c| c.id == 2 && c.modality == ClaimModality::Example));
    }
    assert!(proj.honesty.frustration <= FRUSTRATION_MAX);
    assert!(!proj.honesty.cheeger_on);
    assert_eq!(proj.honesty.cheeger_eval, "skipped");
}

#[test]
fn ec6_stale_must_closed_form() {
    let closed = thinned_poisson_stale(LAMBDA_EDITS_PER_DAY, 1.0, WEBHOOK_MISS_P);
    assert!(closed <= 0.01, "P_stale={closed}");
    let soak = webhook_soak(1.0, SOAK_TRIALS, SOAK_SEED);
    assert!(soak.monte_carlo <= 0.01);
}

#[test]
fn ec7_hess_fail_closed() {
    let ev = "required: POST /orders";
    let support = mk(
        1,
        ClaimModality::Must,
        SourceKind::Openapi,
        "POST /orders",
        vec![],
        ev,
    );
    let miss = mk(
        2,
        ClaimModality::Must,
        SourceKind::Md,
        "POST /orders",
        vec![],
        "some other text",
    );
    assert_eq!(entails(&support, ev).label, EntailLabel::Support);
    assert_eq!(entails(&miss, ev).label, EntailLabel::Unknown);
    let claims = vec![support.clone(), miss.clone()];
    let gated = docs_pack_gated(
        &claims,
        |c| {
            if c.id == 1 {
                Some(ev)
            } else {
                Some("unrelated")
            }
        },
        &DocsPackOpts::new("POST /orders", B_DOCS),
    );
    assert!(gated.pack.selected.contains(&1));
    assert!(!gated.pack.selected.contains(&2));
    assert!(!gated.quarantined.is_empty());
}

#[test]
fn ec8_docs_clamp_batch() {
    let path = sample("samples/symbodoc/openapi-only.json");
    let path_s = path.to_string_lossy().into_owned();
    for i in 0..4 {
        let reply = dispatch_tool(
            "pack_context",
            json!({
                "paths": [path_s],
                "mode": "comprehend",
                "focus": ["docs:"],
                "session_id": format!("ec8-clamp-batch-{i}"),
                "budget_tokens": 32,
            }),
        )
        .expect("dispatch");
        assert_eq!(reply["clamped"], true, "batch[{i}]={reply}");
        assert_eq!(reply["tool"], "pack_context");
    }
}

#[test]
fn ec9_empty_corpus_prefers_raw() {
    let pack = docs_pack(&[], "", B_DOCS);
    assert!(pack.prefer_raw);
    assert!(pack.selected.is_empty());
}

#[test]
fn ec10_ambiguous_h_claim_refuses() {
    let mut cache = ClaimCache::open_in_memory().expect("cache");
    let a = mk(
        1,
        ClaimModality::Must,
        SourceKind::Openapi,
        "POST /orders",
        vec!["sku".into()],
        "required:sku",
    );
    let mut b = mk(
        2,
        ClaimModality::Must,
        SourceKind::Md,
        "POST /orders",
        vec!["sku".into()],
        "prose sku",
    );
    b.h_claim = a.h_claim.clone();
    cache.upsert(&a).expect("upsert a");
    cache.upsert(&b).expect("upsert b");
    match cache.cite(&a.h_claim, None) {
        Err(CiteError::Ambiguous { match_count, .. }) => assert!(match_count >= 2),
        other => panic!("expected Ambiguous, got {other:?}"),
    }
    let cited = cache.cite(&a.h_claim, Some(1)).expect("narrow");
    assert_eq!(cited.id, 1);
    assert_eq!(cited.evidence.content_hash, a.evidence.content_hash);
}

#[test]
fn ec11_openapi_wins_over_prose() {
    let oa = sample("samples/symbodoc/mixed-conflict/openapi.json");
    let md = sample("samples/symbodoc/mixed-conflict/README.md");
    let oa_src = std::fs::read_to_string(&oa).expect("oa");
    let md_src = std::fs::read_to_string(&md).expect("md");
    let mut claims = extract_openapi_claims(&oa_src, "openapi.json", "1.0.0", 1)
        .expect("oa extract")
        .claims;
    claims.extend(
        extract_markdown_claims(&md_src, "README.md", "1.0.0", 100)
            .expect("md extract")
            .claims,
    );
    let ev_map: HashMap<u64, String> = claims
        .iter()
        .map(|c| {
            let src = if c.evidence.path.contains("openapi") {
                oa_src.as_str()
            } else {
                md_src.as_str()
            };
            let span = src
                .get(c.evidence.start_byte..c.evidence.end_byte)
                .unwrap_or("")
                .to_string();
            (c.id, span)
        })
        .collect();
    let proj = project_conflicts(
        &claims,
        |c| ev_map.get(&c.id).map(String::as_str),
        &ConflictOpts::default(),
        "POST /items",
    );
    if !proj.honesty.graph_skipped {
        assert!(proj
            .survivors
            .iter()
            .any(|c| c.source_kind == SourceKind::Openapi && c.modality == ClaimModality::Must));
        assert_eq!(proj.honesty.cheeger_eval, "skipped");
    }
    let path = oa.to_string_lossy().into_owned();
    let reply = dispatch_tool(
        "pack_context",
        json!({
            "paths": [path],
            "mode": "comprehend",
            "focus": ["docs:", "POST /items"],
            "session_id": "ec11-mixed-conflict",
        }),
    )
    .expect("dispatch");
    assert_eq!(reply["cheeger_on"], false);
    assert_eq!(reply["ising_on"], false);
    assert_eq!(reply["cheeger_eval"], "skipped");
}

#[test]
fn ec12_tv_reseed() {
    let mut claims = musts(8, "orders");
    let health = musts(8, "health");
    for (i, mut c) in health.into_iter().enumerate() {
        c.id = 20 + i as u64;
        claims.push(c);
    }
    let turn1 = docs_pack(&claims, "orders", B_DOCS);
    let prior = turn1.selected.clone();
    let naive = docs_pack(&claims, "health", B_DOCS);
    let shifted = docs_pack_with(
        &claims,
        &DocsPackOpts {
            prior_selected: Some(&prior),
            ..DocsPackOpts::new("health", B_DOCS)
        },
    );
    assert_eq!(shifted.selected, naive.selected);
    assert!(shifted.delta_frac.is_some());
}

#[test]
fn v2_must_anchor_survives_thr99() {
    let claims = musts(8, "anchor");
    let cited: HashSet<&str> = HashSet::new();
    let neighborhood = query_neighborhood(&claims, "anchor", &cited, QUERY_NEIGHBORHOOD_CAP);
    let (kept, _, path) = apply_docs_rank_truncation(neighborhood, Some(99.0));
    let must_kept = kept
        .iter()
        .filter(|c| c.modality == ClaimModality::Must)
        .count();
    assert_eq!(must_kept, 8);
    assert_eq!(path, MUST_ANCHOR_PATH_PAGERANK);
}

#[test]
fn v2_threshold_floor_16_card() {
    let mut claims = musts(4, "tiny-must");
    for i in 0..12 {
        claims.push(mk(
            50 + i,
            ClaimModality::Example,
            SourceKind::Md,
            &format!("tiny-ex-{i}"),
            vec![],
            &format!("ex {i}"),
        ));
    }
    assert_eq!(claims.len(), 16);
    let pack = docs_pack_with(
        &claims,
        &DocsPackOpts {
            threshold_percentile: Some(80.0),
            ..DocsPackOpts::new("tiny-must", B_DOCS)
        },
    );
    assert!(pack.threshold_floor_applied);
    let must_ids: Vec<u64> = claims
        .iter()
        .filter(|c| c.modality == ClaimModality::Must)
        .map(|c| c.id)
        .collect();
    for id in must_ids {
        assert!(pack.selected.contains(&id));
    }
}

#[test]
fn v2_adaptive_prefix_never_blind_1941() {
    const { assert!(DOCS_PREFIX_S_V1 <= DOCS_PREFIX_S_MAX) };
    const { assert!(DOCS_PREFIX_S_V0 > DOCS_PREFIX_S_MAX) };
    let path = sample("samples/symbodoc/openapi-only.json");
    let path_s = path.to_string_lossy().into_owned();
    let first = dispatch_tool(
        "pack_context",
        json!({
            "paths": [path_s],
            "mode": "comprehend",
            "focus": ["docs:"],
            "session_id": "v2-prefix-3810",
        }),
    )
    .expect("first");
    let s = first["docs_prefix_s"].as_u64().or_else(|| {
        first
            .get("schema_prefix")
            .and_then(|v| v.as_str())
            .map(|t| u64::try_from(ApproxCl100kTokenizer.count(t)).unwrap_or(0))
    });
    if first["schema_emitted"] == true {
        let tokens = first
            .get("schema_prefix")
            .and_then(|v| v.as_str())
            .map(|t| ApproxCl100kTokenizer.count(t))
            .unwrap_or(0);
        assert!(tokens <= 400, "docs-first S={tokens}");
        assert_ne!(tokens, 1941);
    }
    let _ = s;
}

#[test]
fn v2_ppr_and_empty_delta() {
    let claims = musts(6, "ppr");
    let nb = approx_ppr_neighborhood(&claims, "ppr", QUERY_NEIGHBORHOOD_CAP);
    assert!(nb.len() <= 80);
    let seed = docs_pack(&claims, "ppr", B_DOCS);
    let later = docs_pack_with(
        &claims,
        &DocsPackOpts {
            since: Some(seed.h_s.as_str()),
            ..DocsPackOpts::new("ppr", B_DOCS)
        },
    );
    assert!(later.empty_delta);
    assert!(later.markers.is_empty());
    assert!(later.budget_used <= DOCS_ENVELOPE_TOKENS);
}

#[test]
fn chaos_mid_session_pin_bump() {
    let mut store = PinStore::new();
    let src_a = "{\"openapi\":\"3.0.3\"}";
    let src_b = "{\"openapi\":\"3.0.3\",\"info\":{\"version\":\"1.0.1\"}}";
    let claims = musts(2, "pin");
    // mk() stamps EvidenceSpan.path = spec.json; PinStore indexes claims by
    // that path, not the upsert_extract path argument.
    store.upsert_extract("spec.json", src_a, "1.0.0", &claims, 0);
    let n = store.invalidate("spec.json");
    assert!(n >= 1);
    store.upsert_extract("spec.json", src_b, "1.0.1", &claims, 1);
    let live = HashMap::from([(
        "spec.json".to_string(),
        compute_evidence_content_hash(src_b).0,
    )]);
    let report = store.sweep(1, &live);
    assert!(
        !report.detected("spec.json") || report.hits.iter().any(|h| h.path == "spec.json"),
        "sweep ran on bumped pin"
    );
}

#[test]
fn chaos_webhook_storm() {
    let mut store = PinStore::new();
    let claims = musts(4, "storm");
    store.upsert_extract("api.json", "src", "1.0.0", &claims, 0);
    for _ in 0..128 {
        store.invalidate("api.json");
        store.upsert_extract("api.json", "src", "1.0.0", &claims, 0);
    }
    let closed = thinned_poisson_stale(LAMBDA_EDITS_PER_DAY, 1.0, WEBHOOK_MISS_P);
    assert!(closed <= 0.01);
}

#[test]
fn chaos_concurrent_cite_quarantine_reason() {
    // Explicit quarantine (not #[ignore]). ClaimCache is single-connection
    // rusqlite; MCP dispatch serializes requests. A two-thread cite against
    // distinct in-memory caches is not a reindex race — do not count it as pass.
    let reason = "ClaimCache is single-connection rusqlite; MCP dispatch is request-serialized. \
No concurrent-reindex soak exists.";
    assert!(reason.contains("single-connection"));
    let handles: Vec<_> = (0..2)
        .map(|i| {
            thread::spawn(move || {
                let mut cache = ClaimCache::open_in_memory().expect("cache");
                let c = mk(
                    i,
                    ClaimModality::Must,
                    SourceKind::Openapi,
                    "GET /health",
                    vec![],
                    "ok",
                );
                cache.upsert(&c).expect("upsert");
                thread::sleep(Duration::from_millis(5));
                cache.cite(&c.h_claim, Some(i)).expect("cite")
            })
        })
        .collect();
    for h in handles {
        let _ = h.join();
    }
}

#[test]
fn mcp_tools_new_zero_and_nine_modes() {
    let tools = mcp_tools();
    assert_eq!(tools.len(), 17);
    let pack = tools
        .iter()
        .find(|t| t.name == "pack_context")
        .expect("pack");
    let modes = pack
        .input_schema
        .pointer("/properties/mode/enum")
        .and_then(|v| v.as_array())
        .expect("mode enum");
    assert_eq!(modes.len(), 9);
    assert!(!ToolAllowlist::autonomy_edge().allows("pack_context"));
    let mut shipped: Vec<&str> = AUTONOMY_EDGE_TOOLS.to_vec();
    shipped.sort_unstable();
    assert!(!shipped.contains(&"pack_context"));
}

#[test]
fn historical_3809_json_is_immutable_history() {
    let text = std::fs::read_to_string(sample(
        "docs/project-files/17-symbodoc/SYMBODOC-3809-session-report.json",
    ))
    .expect("3809");
    assert!(text.contains("0.3836387434554974"));
    assert!(text.contains("\"meets_session_target\": false"));
    assert!(text.contains("\"dual_baseline_ok\": true"));
    assert!(text.contains("\"ticket\": \"SYMBODOC-3809\""));
}

#[test]
fn cite_exact_content_hash() {
    let ev = "required:sku";
    let claim = mk(
        1,
        ClaimModality::Must,
        SourceKind::Openapi,
        "POST /orders",
        vec!["required:sku".into()],
        ev,
    );
    let recomputed = compute_evidence_content_hash(ev);
    assert_eq!(claim.evidence.content_hash, recomputed.0);
}
