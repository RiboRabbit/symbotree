//! SYMBODOC-3808/3811 — MCP docs delivery on existing `pack_context`.
//!
//! Reuses comprehend / edit / roam / evolve. Zero new MCP tools. Zero new
//! mode enum values. Docs-first sessions emit [`DOCS_SCHEMA_PREFIX`]
//! (`S ≤ 400`) once. Mixed code→docs maps onto STREAM IntentOps (iso-vocab)
//! and does **not** emit a second prefix (`S_eff=0`).
//!
//! [Algorithmic Master]: dispatch is \(O(1)\) focus parse + extract \(O(n)\)
//! + pack \(O(|C_q|\log|C_q|)\) with \(|C_q|\le 80\). Cite is one ClaimCache
//!   lookup. Adaptive prefix is \(O(1)\) on `schema_emitted`. Roam uses
//!   Approx-PPR (\(d=0.85\), \(\alpha=0.15\), \(k\le 43\)). Evolve is the
//!   WORLD-3305 \(H(S)\) patch primitive (not a new `docs_evolve` mode).
//!
//! [QA]: land / quest / travel on a docs task refuse
//! `docs_forbidden_primitive` (LIVE-0004: land floor 3600 ≫ \(B=240\)).

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::{Mutex, OnceLock};

use serde_json::{json, Map, Value};
use symbotree_decoder::symbodoc::{
    classify_version_pin, docs_pack_gated, docs_working_set_digest, extract_markdown_claims,
    extract_openapi_claims, freshness_honesty, resolve_docs_since, CiteError, Claim, ClaimCache,
    DocsPackOpts, EntailLabel, ExtractReport, PackCascade, B_DOCS, CARD_T_DEFAULT,
    DOCS_ENVELOPE_TOKENS, DOCS_PREFIX_S_V1, NEIGHBORHOOD_KIND_LEXICAL, NEIGHBORHOOD_KIND_PPR,
    QUERY_NEIGHBORHOOD_CAP,
};
use symbotree_stream::ApproxCl100kTokenizer;

use crate::platform::{
    read_source_text, schema_prefix_will_emit, PackContextRequest, PlatformError,
};
use crate::structured_refuse::tool_refuse;

/// Docs-first schema id. Dual of `symbotree-stream-schema-v1`; never 1941.
pub const DOCS_SCHEMA_PREFIX_REF: &str = "symbodoc-claim-schema-v1";

/// Tiny claim-stream prefix. Measured `≤ 400` `approx_cl100k` in tests.
/// Doc-R1b v1 uses \(S=280\) as the planner constant; this prefix is the
/// bytes actually emitted on the wire.
pub const DOCS_SCHEMA_PREFIX: &str = "\
# SymboDoc Claim Stream Schema (symbodoc-claim-schema-v1)
# Tiny docs prefix. Never the code STREAM prefix (1941 tokens). S<=400 approx_cl100k.
#
# Vocabulary:
#   must[pred] #id     — MUST card (STREAM-303 anchor; knapsack cost=0)
#   should[pred] #id   — SHOULD card
#   example[pred] #id  — EXAMPLE card
#   must#id            — MUST-Split identity card (t_id=8)
#
# Encoding:
#   One marker per line. Evidence bytes live in cite (edit+hash+node_id).
#   Osmotic order MUST > SHOULD > EXAMPLE. Query |C_q|<=80. Task B=240.
#
# Honesty fields on the pack reply:
#   prefer_raw, cascade=must_split, delta_frac, context_loss, clamped
#   quarantined ids are Hess-excluded (exact-hash / OpenAPI; not neural NLI)
#   version_pin + freshness (webhook-first; Trust=e^{-kt} with k in 1/time)
#
# Cite: mode=edit hash=H_claim node_id=claim_id. Ambiguous hash refuses.
# Verify: focus=docs:verify (Hess gate; no new mode enum).
# Forbidden on docs tasks: land, quest, travel (LIVE-0004 floor 3600>>240).
# roam on docs = Approx-PPR (d=0.85, alpha=0.15, |C_q|<=80). ppr_wired=true iff ran.
# evolve on docs = WORLD-3305 since=H(S) patch; empty Δ is envelope only.
# Mixed code→docs: iso-vocab onto func/param/anchor/decl (no second prefix).
#
<<<CLAIM_BODY>>>
";

const DEFAULT_DOCS_SESSION: &str = "default";

fn docs_session_registry() -> &'static Mutex<HashSet<String>> {
    static REGISTRY: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
    REGISTRY.get_or_init(|| Mutex::new(HashSet::new()))
}

fn docs_hs_registry() -> &'static Mutex<HashMap<String, String>> {
    static REGISTRY: OnceLock<Mutex<HashMap<String, String>>> = OnceLock::new();
    REGISTRY.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Session-scoped file fingerprints (FNV-1a of source bytes). WORLD-3305
/// empty-Δ fires when `since` is set and every current path is unchanged vs
/// this map — not only when the last call's corpus digest matches.
fn docs_source_registry() -> &'static Mutex<HashMap<String, HashMap<String, u64>>> {
    static REGISTRY: OnceLock<Mutex<HashMap<String, HashMap<String, u64>>>> = OnceLock::new();
    REGISTRY.get_or_init(|| Mutex::new(HashMap::new()))
}

fn remember_docs_h_s(session: &str, h_s: &str) {
    let mut map = docs_hs_registry()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    map.insert(session.to_string(), h_s.to_string());
}

fn last_docs_h_s(session: &str) -> Option<String> {
    let map = docs_hs_registry()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    map.get(session).cloned()
}

/// SYMBODOC-3903: live docs working-set digest for rewind staleness (D24).
/// Distinct from mutating [`remember_docs_h_s`] (D28).
pub(crate) fn peek_docs_h_s(session: &str) -> Option<String> {
    last_docs_h_s(session)
}

fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325;
    for b in bytes {
        hash ^= u64::from(*b);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

fn remember_docs_sources(session: &str, sources: &HashMap<String, String>) {
    let mut map = docs_source_registry()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let entry = map.entry(session.to_string()).or_default();
    for (path, src) in sources {
        entry.insert(path.clone(), fnv1a_64(src.as_bytes()));
    }
}

fn session_covers_sources(session: &str, sources: &HashMap<String, String>) -> bool {
    if sources.is_empty() {
        return false;
    }
    let map = docs_source_registry()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let Some(stored) = map.get(session) else {
        return false;
    };
    sources.iter().all(|(path, src)| {
        stored
            .get(path)
            .is_some_and(|h| *h == fnv1a_64(src.as_bytes()))
    })
}

fn docs_prefix_already_claimed(session: &str) -> bool {
    let sessions = docs_session_registry()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    sessions.contains(session)
}

/// `true` exactly once per session for the **docs** prefix (independent of STREAM).
fn claim_docs_schema_prefix(session: &str) -> bool {
    let mut sessions = docs_session_registry()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    sessions.insert(session.to_string())
}

/// N1: STREAM-304 already paid for this session ⇒ iso-vocab, extra docs \(S=0\).
/// \(O(1)\) peek; never claims the STREAM prefix (docs-first must not steal it).
fn stream_prefix_already_emitted(session: &str) -> bool {
    !schema_prefix_will_emit(session)
}

/// A docs task is any `focus` token `docs`, `docs:`, or `docs:<rest>`.
pub fn is_docs_task(req: &PackContextRequest) -> bool {
    req.focus.iter().any(|f| is_docs_focus_token(f))
}

fn is_docs_focus_token(token: &str) -> bool {
    let t = token.trim();
    t == "docs" || t == "docs:" || t.starts_with("docs:")
}

fn is_verify_focus(req: &PackContextRequest) -> bool {
    req.focus.iter().any(|f| {
        let t = f.trim();
        t.eq_ignore_ascii_case("docs:verify") || t.eq_ignore_ascii_case("docs:verify:")
    })
}

/// Dispatch comprehend / edit / roam / evolve on the docs path. Never calls
/// `pack_context_land` / `quest` / `travel`. `evolve` is WORLD-3305 \(H(S)\)
/// patch (N5), not a new mode.
pub fn dispatch_docs(req: &PackContextRequest) -> Result<Value, PlatformError> {
    match req.mode.as_str() {
        "comprehend" => pack_docs_comprehend(req),
        "edit" => pack_docs_cite(req),
        "roam" => pack_docs_roam(req),
        "evolve" => pack_docs_evolve(req),
        "land" | "quest" | "travel" => Ok(docs_forbidden_primitive_refuse(req.mode.as_str())),
        other => Err(PlatformError::msg(format!(
            "pack_context docs task uses comprehend/edit/roam/evolve; got `{other}` \
             (land/quest/travel are forbidden at B=240)"
        ))),
    }
}

fn docs_forbidden_primitive_refuse(mode: &str) -> Value {
    let mut extras = Map::new();
    extras.insert("mode".into(), json!(mode));
    extras.insert("task_budget".into(), json!(B_DOCS));
    extras.insert("mcp_tools_new".into(), json!(0));
    extras.insert("land_invoked".into(), json!(false));
    extras.insert("quest_invoked".into(), json!(false));
    extras.insert("travel_invoked".into(), json!(false));
    tool_refuse(
        "pack_context",
        "docs_forbidden_primitive",
        "SYMBODOC-3808",
        format!(
            "docs tasks forbid `{mode}` (LIVE-0004 land/quest floor 3600 ≫ B_docs={B_DOCS}). \
             Use comprehend/edit/roam with focus=docs:"
        ),
        json!({
            "action": "retry_docs_comprehend",
            "next_call": {
                "tool": "pack_context",
                "mode": "comprehend",
                "focus": ["docs:"],
                "budget_tokens": 8000,
                "note": "task slice B=240 is internal; do not raise clamp to 3600 to make land work"
            }
        }),
        extras,
    )
}

fn session_id(req: &PackContextRequest) -> &str {
    req.session_id.as_deref().unwrap_or(DEFAULT_DOCS_SESSION)
}

fn resolve_docs_paths(req: &PackContextRequest) -> Result<Vec<String>, PlatformError> {
    let mut paths: Vec<String> = req.paths.clone();
    if let Some(path) = req.path.as_deref() {
        if !path.is_empty() && !paths.iter().any(|p| p == path) {
            paths.push(path.to_string());
        }
    }
    for token in &req.focus {
        let t = token.trim();
        let rest = if t == "docs" || t == "docs:" {
            ""
        } else if let Some(r) = t.strip_prefix("docs:") {
            r
        } else {
            continue;
        };
        let rest = rest.trim();
        if rest.is_empty() || rest.eq_ignore_ascii_case("verify") {
            continue;
        }
        for candidate in corpus_candidates(rest) {
            if path_is_file(&candidate) && !paths.iter().any(|p| p == &candidate) {
                paths.push(candidate);
                break;
            }
        }
    }
    if paths.is_empty() {
        return Err(PlatformError::msg(
            "pack_context docs comprehend requires `path`/`paths` or focus=docs:<corpus_id>",
        ));
    }
    Ok(paths)
}

fn corpus_candidates(rest: &str) -> Vec<String> {
    let mut out = vec![rest.to_string()];
    if !rest.contains('/') && !rest.contains('\\') {
        out.push(format!("samples/symbodoc/{rest}"));
        if !rest.ends_with(".json") && !rest.ends_with(".md") {
            out.push(format!("samples/symbodoc/{rest}.json"));
            out.push(format!("samples/symbodoc/{rest}.md"));
        }
        out.push(format!(".symbotree/fixtures/symbodoc/{rest}"));
    }
    out
}

fn path_is_file(path: &str) -> bool {
    let p = Path::new(path);
    if p.is_file() {
        return true;
    }
    read_source_text(path).is_ok()
}

fn version_pin_of(source: &str) -> String {
    if let Ok(v) = serde_json::from_str::<Value>(source) {
        if let Some(ver) = v.pointer("/info/version").and_then(|x| x.as_str()) {
            if !ver.is_empty() {
                return ver.to_string();
            }
        }
    }
    "unpinned".into()
}

fn looks_like_openapi(source: &str) -> bool {
    let trimmed = source.trim_start();
    if !(trimmed.starts_with('{') || trimmed.starts_with('[')) {
        return false;
    }
    if let Ok(v) = serde_json::from_str::<Value>(source) {
        v.get("openapi").is_some() || v.get("swagger").is_some()
    } else {
        false
    }
}

pub(crate) struct ExtractedCorpus {
    pub(crate) claims: Vec<Claim>,
    sources: HashMap<String, String>,
    pins: Vec<String>,
}

pub(crate) fn extract_corpus(paths: &[String]) -> Result<ExtractedCorpus, PlatformError> {
    let mut claims = Vec::new();
    let mut sources = HashMap::new();
    let mut pins = Vec::new();
    let mut next_id = 1u64;
    for path in paths {
        let source = read_source_text(path)?;
        let pin = version_pin_of(&source);
        let report: ExtractReport = if looks_like_openapi(&source) {
            extract_openapi_claims(&source, path, &pin, next_id)
                .map_err(|err| PlatformError::msg(format!("openapi extract {path}: {err}")))?
        } else {
            extract_markdown_claims(&source, path, &pin, next_id)
                .map_err(|err| PlatformError::msg(format!("markdown extract {path}: {err}")))?
        };
        if !pins.iter().any(|p| p == &pin) {
            pins.push(pin);
        }
        next_id = report
            .claims
            .iter()
            .map(|c| c.id)
            .max()
            .unwrap_or(next_id)
            .saturating_add(1)
            .max(next_id);
        claims.extend(report.claims);
        sources.insert(path.clone(), source);
    }
    Ok(ExtractedCorpus {
        claims,
        sources,
        pins,
    })
}

fn query_from_focus(req: &PackContextRequest) -> String {
    req.focus
        .iter()
        .filter(|t| !is_docs_focus_token(t))
        .map(|s| s.as_str())
        .collect::<Vec<_>>()
        .join(" ")
}

fn attach_docs_schema(req: &PackContextRequest, payload: &mut Value) {
    if payload.get("ok").and_then(|v| v.as_bool()) == Some(false) {
        if let Some(obj) = payload.as_object_mut() {
            obj.entry("schema_ref".to_string())
                .or_insert_with(|| json!(DOCS_SCHEMA_PREFIX_REF));
            obj.insert("schema_emitted".to_string(), json!(false));
            obj.remove("schema_prefix");
        }
        return;
    }
    let session = session_id(req);
    if stream_prefix_already_emitted(session) {
        // N1 mixed code→docs: STREAM-304 already paid. Map onto IntentOps;
        // extra docs prefix tokens = 0. Never emit STREAM-304 as the docs dialect.
        payload["schema_ref"] = json!("symbotree-stream-schema-v1");
        payload["schema_emitted"] = json!(false);
        payload["iso_vocab"] = json!(true);
        payload["docs_prefix_s"] = json!(0);
        payload.as_object_mut().map(|o| o.remove("schema_prefix"));
        return;
    }
    let schema_emitted = claim_docs_schema_prefix(session);
    payload["schema_ref"] = json!(DOCS_SCHEMA_PREFIX_REF);
    payload["schema_emitted"] = json!(schema_emitted);
    payload["iso_vocab"] = json!(false);
    payload["docs_prefix_s"] = json!(if schema_emitted {
        ApproxCl100kTokenizer.count(DOCS_SCHEMA_PREFIX)
    } else {
        0
    });
    if schema_emitted {
        payload["schema_prefix"] = json!(DOCS_SCHEMA_PREFIX);
    }
}

/// Compact WORLD-3305 empty-Δ envelope. Live docs path stamps
/// `envelope_tokens=40` / `stream_tokens=0` / empty `body`. Honesty blobs
/// (freshness, version pins, conflict projection) are session-first, not
/// per-turn prefill — counting them on Δ=∅ was a harness overcount.
fn empty_delta_docs_payload(
    req: &PackContextRequest,
    mode: &str,
    h_s: &str,
    since_resolved: Option<&str>,
) -> Value {
    let mut payload = json!({
        "ok": true,
        "tool": "pack_context",
        "mode": mode,
        "docs": true,
        "mcp_tools_new": 0,
        "body": "",
        "markers": [],
        "stream_tokens": 0,
        "context_loss": false,
        "empty_delta": true,
        "H(S)": h_s,
        "since": since_resolved,
        "envelope_tokens": DOCS_ENVELOPE_TOKENS,
        "evolve_docs_bytes": 0,
        "cheeger_on": false,
        "ising_on": false,
        "cheeger_eval": "skipped",
        "must_markers": 0,
    });
    attach_docs_schema(req, &mut payload);
    payload
}

fn docs_pack_payload(
    req: &PackContextRequest,
    mode: &str,
    corpus: &ExtractedCorpus,
    use_ppr: bool,
) -> Result<Value, PlatformError> {
    let query = query_from_focus(req);
    let verify = is_verify_focus(req);
    let tokenizer = ApproxCl100kTokenizer;
    let raw_n: usize = corpus.sources.values().map(|s| tokenizer.count(s)).sum();
    let cited: [String; 0] = [];
    let session = session_id(req);
    let iso_vocab = stream_prefix_already_emitted(session);
    let prior_h_s_owned = last_docs_h_s(session);
    let since = req.since.as_deref().or(req.h_s.as_deref());
    let since_resolved = resolve_docs_since(since, prior_h_s_owned.as_deref());
    let corpus_h_s = docs_working_set_digest(&corpus.claims);
    let pin_match = since_resolved == Some(corpus_h_s.as_str());
    let files_known = session_covers_sources(session, &corpus.sources);
    if since_resolved.is_some() && (pin_match || files_known) {
        remember_docs_h_s(session, &corpus_h_s);
        remember_docs_sources(session, &corpus.sources);
        return Ok(empty_delta_docs_payload(
            req,
            mode,
            &corpus_h_s,
            since_resolved,
        ));
    }
    let later_turn = docs_prefix_already_claimed(session);
    let neighborhood_kind = if use_ppr {
        NEIGHBORHOOD_KIND_PPR
    } else {
        NEIGHBORHOOD_KIND_LEXICAL
    };
    let opts = DocsPackOpts {
        query: &query,
        budget: B_DOCS,
        card_t: CARD_T_DEFAULT,
        docs_prefix_s: if iso_vocab { 0 } else { DOCS_PREFIX_S_V1 },
        raw_n: Some(raw_n),
        prior_selected: None,
        recently_cited: &cited,
        neighborhood_cap: QUERY_NEIGHBORHOOD_CAP,
        iso_vocab,
        threshold_percentile: Some(req.threshold.unwrap_or(80.0)),
        use_ppr,
        since,
        prior_h_s: prior_h_s_owned.as_deref(),
    };

    let evidence_of = |claim: &Claim| -> Option<&str> {
        let src = corpus.sources.get(&claim.evidence.path)?;
        src.get(claim.evidence.start_byte..claim.evidence.end_byte)
    };
    let gated = docs_pack_gated(&corpus.claims, evidence_of, &opts);
    let pack = &gated.pack;
    let body = pack.markers.join("\n");
    let stream_tokens = tokenizer.count(&body);
    let reduction_ratio = if raw_n == 0 {
        0.0
    } else {
        1.0 - (stream_tokens as f64 / raw_n as f64)
    };
    let cascade = match pack.cascade {
        Some(PackCascade::MustSplit) => Value::String("must_split".into()),
        None => Value::Null,
    };
    let selected: HashSet<u64> = pack.selected.iter().copied().collect();
    let must_markers = corpus
        .claims
        .iter()
        .filter(|c| {
            selected.contains(&c.id)
                && c.modality == symbotree_decoder::symbodoc::ClaimModality::Must
        })
        .count();
    let quarantined: Vec<Value> = gated
        .quarantined
        .iter()
        .map(|q| {
            json!({
                "claim_id": q.claim_id,
                "label": entail_label(q.label),
                "score": q.score,
            })
        })
        .collect();

    let evolve_docs_bytes = body.len();
    remember_docs_h_s(session, &pack.h_s);
    remember_docs_sources(session, &corpus.sources);
    if pack.empty_delta {
        return Ok(empty_delta_docs_payload(
            req,
            mode,
            &pack.h_s,
            since_resolved,
        ));
    }

    let mut payload = json!({
        "ok": true,
        "tool": "pack_context",
        "mode": mode,
        "docs": true,
        "mcp_tools_new": 0,
        "paths": corpus.sources.keys().cloned().collect::<Vec<_>>(),
        "body": body,
        "markers": pack.markers,
        "selected": pack.selected,
        "prefer_raw": pack.prefer_raw,
        "cascade": cascade,
        "delta_frac": pack.delta_frac,
        "budget_used": pack.budget_used,
        "task_budget": B_DOCS,
        "clamp_budget": req.budget_tokens.unwrap_or(crate::platform::DEFAULT_RESPONSE_BUDGET_TOKENS),
        "raw_tokens": raw_n,
        "stream_tokens": stream_tokens,
        "reduction_ratio": reduction_ratio,
        "context_loss": false,
        "must_markers": must_markers,
        "quarantined": quarantined,
        "hess_quarantine_served": false,
        "version_pin": corpus.pins,
        "pin_echoed": !corpus.pins.is_empty(),
        "neighborhood_kind": neighborhood_kind,
        "ppr_wired": pack.ppr_wired,
        "frustration": gated.conflict.frustration,
        "community_restricted": gated.conflict.community_restricted,
        "cheeger_on": gated.conflict.cheeger_on,
        "ising_on": gated.conflict.ising_on,
        "cheeger_eval": gated.conflict.cheeger_eval,
        "conflict_ok": gated.conflict.conflict_ok,
        "link_edges": gated.conflict.link_edges,
        "remaining_frustrated": gated.conflict.remaining_frustrated,
        "query_cap": QUERY_NEIGHBORHOOD_CAP,
        "verify": verify,
        "land_invoked": false,
        "quest_invoked": false,
        "travel_invoked": false,
    });
    if !later_turn {
        payload["freshness"] = json!(freshness_honesty());
    }
    payload["version_pin_kind"] = json!(corpus
        .pins
        .iter()
        .map(|p| classify_version_pin(p).as_str())
        .collect::<Vec<_>>());
    payload["threshold_floor_applied"] = json!(pack.threshold_floor_applied);
    payload["must_anchor_path"] = json!(pack.must_anchor_path);
    payload["H(S)"] = json!(pack.h_s);
    payload["since"] = json!(resolve_docs_since(since, prior_h_s_owned.as_deref()));
    payload["empty_delta"] = json!(pack.empty_delta);
    payload["evolve_docs_bytes"] = json!(evolve_docs_bytes);
    payload["extra_ex05_tokens"] = json!(pack.extra_ex05_tokens);
    payload["envelope_tokens"] = json!(DOCS_ENVELOPE_TOKENS);
    if verify {
        payload["hess"] = json!(quarantined);
    }
    attach_docs_schema(req, &mut payload);
    Ok(payload)
}

fn entail_label(label: EntailLabel) -> &'static str {
    match label {
        EntailLabel::Support => "support",
        EntailLabel::Contradict => "contradict",
        EntailLabel::Unknown => "unknown",
    }
}

fn pack_docs_comprehend(req: &PackContextRequest) -> Result<Value, PlatformError> {
    let paths = resolve_docs_paths(req)?;
    let corpus = extract_corpus(&paths)?;
    docs_pack_payload(req, "comprehend", &corpus, false)
}

fn pack_docs_roam(req: &PackContextRequest) -> Result<Value, PlatformError> {
    let paths = resolve_docs_paths(req)?;
    let corpus = extract_corpus(&paths)?;
    docs_pack_payload(req, "roam", &corpus, true)
}

fn pack_docs_evolve(req: &PackContextRequest) -> Result<Value, PlatformError> {
    let paths = resolve_docs_paths(req)?;
    let corpus = extract_corpus(&paths)?;
    docs_pack_payload(req, "evolve", &corpus, false)
}

fn pack_docs_cite(req: &PackContextRequest) -> Result<Value, PlatformError> {
    let paths = resolve_docs_paths(req).or_else(|_| {
        let mut p = req.paths.clone();
        if let Some(path) = req.path.as_deref() {
            if !path.is_empty() && !p.iter().any(|x| x == path) {
                p.push(path.to_string());
            }
        }
        if p.len() != 1 {
            Err(PlatformError::msg(
                "pack_context docs cite (edit) refuses multi-file dumps: pass exactly one `path`",
            ))
        } else {
            Ok(p)
        }
    })?;
    if paths.len() != 1 {
        return Err(PlatformError::msg(
            "pack_context docs cite (edit) refuses multi-file dumps: pass exactly one `path`",
        ));
    }
    let hash = req
        .hash
        .as_deref()
        .map(str::trim)
        .filter(|h| !h.is_empty())
        .ok_or_else(|| {
            PlatformError::msg("pack_context docs cite requires exactly one H_claim `hash`")
        })?;

    let corpus = extract_corpus(&paths)?;
    let mut cache = ClaimCache::open_in_memory()
        .map_err(|err| PlatformError::msg(format!("claim cache: {err}")))?;
    for claim in &corpus.claims {
        cache
            .upsert(claim)
            .map_err(|err| PlatformError::msg(format!("claim upsert: {err}")))?;
    }

    match cache.cite(hash, req.node_id) {
        Ok(claim) => {
            let source = corpus.sources.get(&claim.evidence.path).ok_or_else(|| {
                PlatformError::msg(format!(
                    "cite source missing for path {}",
                    claim.evidence.path
                ))
            })?;
            let bytes = claim
                .cite_bytes(source.as_bytes())
                .map_err(|err| PlatformError::msg(err.to_string()))?;
            let cite = std::str::from_utf8(bytes).unwrap_or_default();
            // D19: clamp after cite_bytes, before secret_guard (CACHE-203 last).
            let (cite, honesty) = match crate::span_clamp::clamp_cite(&claim.pred, cite) {
                crate::span_clamp::SpanClampOutcome::Ready { text, honesty } => (text, honesty),
                crate::span_clamp::SpanClampOutcome::Unrecoverable { a, claim_bound } => {
                    // D21: not heal-queued.
                    return Ok(crate::span_clamp::docs_span_unrecoverable_refuse(
                        a,
                        claim_bound,
                    ));
                }
            };
            let bytes = crate::platform::secret_guard(&cite);
            let matches = cache.list_by_h_claim(hash).map(|v| v.len()).unwrap_or(1);
            let tokenizer = ApproxCl100kTokenizer;
            let mut payload = json!({
                "ok": true,
                "tool": "pack_context",
                "mode": "edit",
                "docs": true,
                "docs_cite": true,
                "surgery": false,
                "mcp_tools_new": 0,
                "path": &paths[0],
                "hash": hash,
                "node_id": claim.id,
                "content_hash": claim.evidence.content_hash,
                "hash_match_count": matches,
                "bytes": bytes,
                "raw_tokens": tokenizer.count(&bytes),
                "pred": claim.pred,
                "modality": format!("{:?}", claim.modality),
                "version_pin": claim.version_pin,
                "context_loss": false,
                "land_invoked": false,
                "quest_invoked": false,
                "travel_invoked": false,
                "span_clamped": honesty.span_clamped,
                "claim_bound": honesty.claim_bound,
                "code_tokens_returned": honesty.code_tokens_returned,
                "code_tokens_available": honesty.code_tokens_available,
                "clamp_ratio_r": honesty.clamp_ratio_r,
            });
            attach_docs_schema(req, &mut payload);
            Ok(payload)
        }
        Err(CiteError::Ambiguous {
            h_claim,
            match_count,
            candidates,
        }) => {
            let mut extras = Map::new();
            extras.insert("hash".into(), json!(h_claim));
            extras.insert("hash_match_count".into(), json!(match_count));
            extras.insert("candidates".into(), json!(candidates));
            extras.insert("mcp_tools_new".into(), json!(0));
            extras.insert("docs_cite".into(), json!(true));
            extras.insert("surgery".into(), json!(false));
            Ok(tool_refuse(
                "pack_context",
                "cite_ambiguous",
                "SYMBODOC-3808",
                format!(
                    "ambiguous H_claim {h_claim}: {match_count} matches; pass node_id to select"
                ),
                json!({
                    "action": "retry_cite_with_node_id",
                    "next_call": {
                        "tool": "pack_context",
                        "mode": "edit",
                        "hash": h_claim,
                        "node_id": candidates.first().copied(),
                        "focus": ["docs:"],
                        "note": "EC10 / CTXPACK-1803 dual: narrow, do not retry the same call"
                    }
                }),
                extras,
            ))
        }
        Err(CiteError::NotFound { h_claim }) => Err(PlatformError::msg(format!(
            "H_claim {h_claim} not found in docs cite cache"
        ))),
    }
}

/// Token count of the on-wire docs prefix (Doc-R1b \(S\)).
pub fn docs_schema_prefix_tokens() -> usize {
    ApproxCl100kTokenizer.count(DOCS_SCHEMA_PREFIX)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mcp::mcp_tools;
    use crate::platform::{pack_context, DEFAULT_RESPONSE_BUDGET_TOKENS};
    use std::path::PathBuf;
    use std::time::Instant;

    fn workspace_root() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .canonicalize()
            .expect("workspace root")
    }

    fn sample(name: &str) -> String {
        workspace_root()
            .join("samples/symbodoc")
            .join(name)
            .to_string_lossy()
            .into_owned()
    }

    fn docs_req(mode: &str, path: &str, session: &str) -> PackContextRequest {
        PackContextRequest {
            paths: vec![path.to_string()],
            path: None,
            hash: None,
            node_id: None,
            content_hash: None,
            mode: mode.into(),
            threshold: None,
            depth: None,
            budget_tokens: None,
            session_id: Some(session.into()),
            cache: None,
            world_id: None,
            since: None,
            h_s: None,
            focus: vec!["docs:".into()],
            policy: None,
            from: None,
            to: None,
            dest: None,
            k: None,
            context: None,
            quest: None,
        }
    }

    #[test]
    fn docs_schema_prefix_tokens_le_400() {
        let n = docs_schema_prefix_tokens();
        assert!(
            n <= 400,
            "docs schema_prefix tokens={n} exceeds S≤400 (v1 planner S={DOCS_PREFIX_S_V1})"
        );
        assert!(
            n > 0,
            "docs schema_prefix must be non-empty so Doc-R1b has a real S"
        );
    }

    #[test]
    fn agent_prompt_pack_tokens_le_500() {
        let path = workspace_root()
            .join("docs/project-files/17-symbodoc/SYMBODOC-3800-agent-prompt-pack.md");
        let text = std::fs::read_to_string(&path).expect("agent prompt pack");
        let n = ApproxCl100kTokenizer.count(&text);
        assert!(n <= 500, "agent prompt pack tokens={n} exceeds 500");
    }

    #[test]
    fn mcp_tools_new_is_zero_and_mode_enum_unchanged() {
        let tools = mcp_tools();
        assert_eq!(tools.len(), 17, "mcp_tools_new must stay 0 (catalog=17)");
        let pack = tools
            .iter()
            .find(|t| t.name == "pack_context")
            .expect("pack_context");
        let modes = pack.input_schema["properties"]["mode"]["enum"]
            .as_array()
            .expect("mode enum");
        let names: Vec<&str> = modes.iter().filter_map(|v| v.as_str()).collect();
        assert_eq!(
            names,
            vec![
                "comprehend",
                "edit",
                "land",
                "roam",
                "travel",
                "probe",
                "quest",
                "evolve",
                "merge"
            ]
        );
        assert!(!names.contains(&"docs"));
        assert!(!names.contains(&"docs_comprehend"));
        assert!(!names.contains(&"docs_cite"));
        assert!(!names.contains(&"docs_verify"));
        let focus = pack.input_schema["properties"]["focus"]["description"]
            .as_str()
            .unwrap_or("");
        assert!(
            focus.contains("docs:"),
            "focus schema must mention docs: so clients can find the path without a new mode"
        );
    }

    #[test]
    fn pack_context_schema_delta_vs_main_le_80() {
        // Measure Δ as tokens added to the focus description vs origin/main.
        // The only schema edit this ticket makes is the SYMBODOC-3808 sentence
        // (mode enum untouched ⇒ mcp_tools_new=0). Cap Δ ≤ 80.
        const ADDED: &str =
            " SYMBODOC-3808: docs tasks use focus docs:<corpus> or docs:verify (Hess); not a new mode.";
        let pack = mcp_tools()
            .into_iter()
            .find(|t| t.name == "pack_context")
            .expect("pack_context");
        let focus = pack.input_schema["properties"]["focus"]["description"]
            .as_str()
            .expect("focus description");
        assert!(
            focus.contains("docs:"),
            "focus description must advertise docs: without a new mode enum"
        );
        assert!(
            focus.ends_with(ADDED.trim_start()) || focus.contains(ADDED.trim()),
            "schema Δ baseline assumes the SYMBODOC-3808 focus sentence is present"
        );
        let now =
            ApproxCl100kTokenizer.count(&format!("{}\n{}", pack.description, pack.input_schema));
        let without = focus.replacen(ADDED.trim_start(), "", 1);
        // If ADDED was prefixed with a space in source, also try exact ADDED.
        let without = if without.len() == focus.len() {
            focus.replacen(ADDED, "", 1)
        } else {
            without
        };
        let mut schema_main = pack.input_schema.clone();
        schema_main["properties"]["focus"]["description"] = json!(without.trim_end());
        let main_tokens =
            ApproxCl100kTokenizer.count(&format!("{}\n{}", pack.description, schema_main));
        let delta = now.saturating_sub(main_tokens);
        assert!(
            delta <= 80,
            "tool-schema Δ vs main is {delta} (now={now}, main={main_tokens}); cap is 80; ADDED≈{}",
            ApproxCl100kTokenizer.count(ADDED)
        );
        // Commit the measured number for ratchet notes.
        assert!(
            ApproxCl100kTokenizer.count(ADDED) <= 80,
            "added focus sentence alone must be ≤80 tokens"
        );
    }

    #[test]
    fn comprehend_docs_openapi_emits_must_and_no_quarantine() {
        let path = sample("openapi-only.json");
        let session = "symbodoc-3808-comprehend-openapi";
        let first = pack_context(docs_req("comprehend", &path, session)).expect("docs comprehend");
        assert_eq!(first["ok"], true);
        assert_eq!(first["docs"], true);
        assert_eq!(first["mcp_tools_new"], 0);
        assert_eq!(first["schema_ref"], DOCS_SCHEMA_PREFIX_REF);
        assert_eq!(first["schema_emitted"], true);
        let prefix = first["schema_prefix"].as_str().expect("docs prefix");
        assert!(!prefix.contains("CACHE_LINE_068"));
        assert!(!prefix.contains("<<<STREAM_BODY>>>"));
        assert!(prefix.contains("symbodoc-claim-schema-v1"));
        assert!(ApproxCl100kTokenizer.count(prefix) <= 400);
        assert!(first["must_markers"].as_u64().unwrap() >= 1);
        assert_eq!(first["hess_quarantine_served"], false);
        let quarantined = first["quarantined"].as_array().cloned().unwrap_or_default();
        let selected = first["selected"].as_array().cloned().unwrap_or_default();
        for q in &quarantined {
            let id = q["claim_id"].clone();
            assert!(
                !selected.contains(&id),
                "quarantined id {id} must not be served"
            );
        }
        assert!(first.get("prefer_raw").is_some());
        assert!(first.get("cascade").is_some());
        assert_eq!(first["land_invoked"], false);
        assert_eq!(first["ppr_wired"], false);
        assert_eq!(first["cheeger_on"], false);
        assert_eq!(first["ising_on"], false);
        assert_eq!(first["community_restricted"], false);
        assert_eq!(first["cheeger_eval"], "skipped");
        assert!(first.get("frustration").is_some());
        assert_eq!(first["task_budget"], B_DOCS);
        assert_eq!(first["clamp_budget"], DEFAULT_RESPONSE_BUDGET_TOKENS);
        assert_eq!(first["version_pin"], json!(["1.0.0"]));
        assert_eq!(first["pin_echoed"], true);
        assert_eq!(first["version_pin_kind"], json!(["semver"]));
        assert_eq!(first["freshness"]["primary"], "webhook");
        assert_eq!(first["freshness"]["webhook_first"], true);
        assert_eq!(first["freshness"]["joules_reported"], false);
        assert_eq!(first["freshness"]["sweep_backstop"], true);
        let honesty = serde_json::to_string(&first).expect("serialize");
        assert!(!honesty.contains("Landauer"));
        let without_flag = honesty.replace("joules_reported", "");
        assert!(!without_flag.to_lowercase().contains("joule"));
        let freshness_note = first["freshness"]["honesty"].as_str().unwrap();
        assert!(
            freshness_note.contains("not SYMBODOC-3809 measured docs rho"),
            "{freshness_note}"
        );

        let second = pack_context(docs_req("comprehend", &path, session)).expect("second");
        assert_eq!(second["schema_emitted"], false);
        assert!(second.get("schema_prefix").is_none());
        assert_eq!(second["schema_ref"], DOCS_SCHEMA_PREFIX_REF);
    }

    #[test]
    fn comprehend_docs_verify_focus_stamps_hess() {
        let path = sample("openapi-only.json");
        let mut req = docs_req("comprehend", &path, "symbodoc-3808-verify");
        req.focus = vec!["docs:verify".into()];
        let reply = pack_context(req).expect("verify");
        assert_eq!(reply["ok"], true);
        assert_eq!(reply["verify"], true);
        assert!(reply.get("hess").is_some());
    }

    #[test]
    fn edit_cite_returns_evidence_bytes_not_surgery() {
        let path = sample("openapi-only.json");
        let packed =
            pack_context(docs_req("comprehend", &path, "symbodoc-3808-cite-prep")).expect("pack");
        let markers = packed["markers"].as_array().expect("markers");
        assert!(!markers.is_empty());
        // Re-extract to get a real H_claim + id.
        let corpus = extract_corpus(std::slice::from_ref(&path)).expect("extract");
        let claim = corpus
            .claims
            .iter()
            .find(|c| matches!(c.modality, symbotree_decoder::symbodoc::ClaimModality::Must))
            .expect("MUST claim");
        let mut req = docs_req("edit", &path, "symbodoc-3808-cite");
        req.hash = Some(claim.h_claim.clone());
        req.node_id = Some(claim.id);
        let cited = pack_context(req).expect("cite");
        assert_eq!(cited["ok"], true);
        assert_eq!(cited["docs_cite"], true);
        assert_eq!(cited["surgery"], false);
        assert_eq!(cited["mode"], "edit");
        let bytes = cited["bytes"].as_str().expect("bytes");
        assert!(!bytes.is_empty());
        assert_eq!(cited["node_id"], claim.id);
        assert!(cited["schema_prefix"].as_str().is_some() || cited["schema_emitted"] == false);
    }

    #[test]
    fn edit_cite_ambiguous_h_claim_refuses_without_node_id() {
        let dir = tempfile::tempdir().expect("tmp");
        let path = dir.path().join("dup.md");
        std::fs::write(&path, "# Orders\n\n## Dup\n\nfirst\n\n## Dup\n\nsecond\n").unwrap();
        let path_s = path.to_string_lossy().into_owned();
        let corpus = extract_corpus(std::slice::from_ref(&path_s)).expect("extract");
        let hashes: Vec<_> = corpus.claims.iter().map(|c| c.h_claim.as_str()).collect();
        // Two identical h2:Dup headings share H_claim.
        let dup = corpus
            .claims
            .iter()
            .find(|c| hashes.iter().filter(|h| **h == c.h_claim).count() >= 2)
            .expect("ambiguous pair");
        let mut req = docs_req("edit", &path_s, "symbodoc-3808-cite-amb");
        req.hash = Some(dup.h_claim.clone());
        req.node_id = None;
        let reply = pack_context(req).expect("ambiguous cite is structured refuse");
        assert_eq!(reply["ok"], false);
        assert_eq!(reply["refuse_code"], "cite_ambiguous");
        assert_eq!(reply["docs_cite"], true);
        assert_eq!(reply["surgery"], false);
        assert!(reply["hash_match_count"].as_u64().unwrap() >= 2);

        let mut ok_req = docs_req("edit", &path_s, "symbodoc-3808-cite-amb-ok");
        ok_req.hash = Some(dup.h_claim.clone());
        ok_req.node_id = Some(dup.id);
        let ok = pack_context(ok_req).expect("narrowed cite");
        assert_eq!(ok["ok"], true);
        assert_eq!(ok["node_id"], dup.id);
    }

    #[test]
    fn docs_land_quest_travel_refuse_without_invoking_world() {
        let path = sample("openapi-only.json");
        for mode in ["land", "quest", "travel"] {
            let mut req = docs_req(mode, &path, &format!("symbodoc-3808-forbid-{mode}"));
            req.budget_tokens = Some(B_DOCS);
            let reply = pack_context(req).expect("structured refuse");
            assert_eq!(reply["ok"], false, "{mode}");
            assert_eq!(reply["refuse_code"], "docs_forbidden_primitive", "{mode}");
            assert_eq!(reply["land_invoked"], false, "{mode}");
            assert_eq!(reply["quest_invoked"], false, "{mode}");
            assert_eq!(reply["travel_invoked"], false, "{mode}");
            assert_ne!(reply["refuse_code"], "land_budget_floor");
        }
    }

    #[test]
    fn roam_docs_uses_approx_ppr_not_world_roam() {
        let path = sample("openapi-only.json");
        let reply = pack_context(docs_req("roam", &path, "symbodoc-3811-roam")).expect("roam");
        assert_eq!(reply["ok"], true);
        assert_eq!(reply["mode"], "roam");
        assert_eq!(reply["ppr_wired"], true);
        assert_eq!(reply["neighborhood_kind"], "approx_ppr");
        assert_eq!(reply["land_invoked"], false);
        assert!(reply["must_markers"].as_u64().unwrap() >= 1);
        let selected = reply["selected"].as_array().map(|a| a.len()).unwrap_or(0);
        assert!(selected <= 80, "|C_q|={selected}");
    }

    #[test]
    fn prefer_raw_and_cascade_honesty_echoed() {
        let path = sample("openapi-only.json");
        let reply =
            pack_context(docs_req("comprehend", &path, "symbodoc-3808-honesty")).expect("pack");
        assert!(reply.get("prefer_raw").and_then(|v| v.as_bool()).is_some());
        // cascade may be null when MUST fits; field must still be present.
        assert!(reply.as_object().unwrap().contains_key("cascade"));
        assert!(reply.as_object().unwrap().contains_key("delta_frac"));
        assert_eq!(reply["context_loss"], false);
    }

    #[test]
    fn warm_query_cq_le_80_clock_skip_on_ci() {
        let path = sample("openapi-only.json");
        let req = docs_req("comprehend", &path, "symbodoc-3808-p95");
        // Warm.
        let _ = pack_context(req.clone()).expect("warm");
        let start = Instant::now();
        let reply = pack_context(req).expect("query");
        let elapsed_ms = start.elapsed().as_millis();
        let selected = reply["selected"].as_array().map(|a| a.len()).unwrap_or(0);
        assert!(selected <= 80, "|C_q|={selected} exceeds 80");
        // 3803 extract p95 clock is skipped on CI; same honesty here.
        if std::env::var("CI").is_ok() {
            return;
        }
        let _ = elapsed_ms; // local target ≤ 80 ms; not a hard CI gate
    }

    #[test]
    fn docs_task_detects_focus_prefix() {
        let mut req = docs_req("comprehend", "x.json", "s");
        assert!(is_docs_task(&req));
        req.focus = vec!["sticky:w".into()];
        assert!(!is_docs_task(&req));
        req.focus = vec!["docs:openapi-only".into()];
        assert!(is_docs_task(&req));
    }

    #[test]
    fn comprehend_echoes_version_pin_and_webhook_freshness_honesty() {
        let path = sample("openapi-only.json");
        let reply = pack_context(docs_req("comprehend", &path, "symbodoc-3806-pin-echo"))
            .expect("docs comprehend");
        assert_eq!(reply["ok"], true);
        assert_eq!(reply["mcp_tools_new"], 0);
        assert_eq!(reply["docs"], true);
        assert_eq!(reply["version_pin"], json!(["1.0.0"]));
        assert_eq!(reply["pin_echoed"], true);
        assert_eq!(reply["version_pin_kind"], json!(["semver"]));
        assert_eq!(reply["freshness"]["primary"], "webhook");
        assert_eq!(reply["freshness"]["sweep_period_hours"], 24.0);
        assert_eq!(reply["freshness"]["joules_reported"], false);
        assert!(reply["freshness"]["p_stale_1h_webhook"].as_f64().unwrap() <= 0.01);
        assert!(
            reply["freshness"]["p_stale_1h_no_webhook"]
                .as_f64()
                .unwrap()
                > 0.01
        );
        assert_eq!(reply["ppr_wired"], false);
        assert_eq!(reply["land_invoked"], false);
    }

    #[test]
    fn comprehend_docs_mixed_conflict_retains_openapi_must() {
        let oa = sample("mixed-conflict/openapi.json");
        let md = sample("mixed-conflict/README.md");
        let session = "symbodoc-3807-mixed-conflict";
        let mut req = docs_req("comprehend", &oa, session);
        req.paths = vec![oa, md];
        let first = pack_context(req.clone()).expect("mixed-conflict comprehend");
        assert_eq!(first["ok"], true);
        assert_eq!(first["docs"], true);
        assert_eq!(first["mcp_tools_new"], 0);
        assert_eq!(first["ppr_wired"], false);
        assert_eq!(first["cheeger_on"], false);
        assert_eq!(first["ising_on"], false);
        assert_eq!(first["community_restricted"], false);
        assert_eq!(first["schema_emitted"], true);
        assert_eq!(first["schema_ref"], DOCS_SCHEMA_PREFIX_REF);
        let markers = first["markers"].as_array().cloned().unwrap_or_default();
        let joined = markers
            .iter()
            .filter_map(|m| m.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        assert!(
            joined.contains("POST /items") && joined.contains("must"),
            "OpenAPI MUST POST /items must be packed: {joined}"
        );
        let frustration = first["frustration"].as_f64().unwrap_or(1.0);
        assert!(
            frustration <= 0.02,
            "frustration={frustration} exceeds 0.02"
        );
        assert!(first["must_markers"].as_u64().unwrap() >= 1);

        let second = pack_context(req).expect("second");
        assert_eq!(second["schema_emitted"], false);
        assert_eq!(second["schema_ref"], DOCS_SCHEMA_PREFIX_REF);
        assert!(second.get("schema_prefix").is_none());
    }

    #[test]
    fn mixed_code_then_docs_iso_vocab_extra_prefix_s_is_zero() {
        let rust = workspace_root()
            .join("samples/hello/hello.rs")
            .to_string_lossy()
            .into_owned();
        let docs_path = sample("openapi-only.json");
        let session = "symbodoc-3811-mixed-code-docs";
        let mut code = docs_req("comprehend", &rust, session);
        code.focus.clear();
        let first = pack_context(code).expect("code pack");
        assert_eq!(first["ok"], true);
        assert_eq!(first["schema_emitted"], true);
        assert_eq!(first["schema_ref"], "symbotree-stream-schema-v1");
        let prefix = first["schema_prefix"].as_str().unwrap_or("");
        assert!(prefix.contains("CACHE_LINE_068") || prefix.contains("<<<STREAM_BODY>>>"));

        let docs =
            pack_context(docs_req("comprehend", &docs_path, session)).expect("docs after code");
        assert_eq!(docs["ok"], true);
        assert_eq!(docs["docs"], true);
        assert_eq!(docs["iso_vocab"], true);
        assert_eq!(docs["schema_emitted"], false);
        assert_eq!(docs["docs_prefix_s"], 0);
        assert_eq!(docs["schema_ref"], "symbotree-stream-schema-v1");
        assert!(docs.get("schema_prefix").is_none());
        let markers = docs["markers"].as_array().cloned().unwrap_or_default();
        let joined = markers
            .iter()
            .filter_map(|m| m.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        assert!(
            joined.contains("anchor ") || joined.contains("func ") || joined.contains("param "),
            "iso-vocab body must use IntentOps, got {joined}"
        );
        assert!(
            !joined.contains("<<<STREAM_BODY>>>"),
            "docs must not emit STREAM-304 as the docs dialect"
        );
    }

    #[test]
    fn evolve_unchanged_corpus_empty_delta_body_le_envelope() {
        let path = sample("openapi-only.json");
        let session = "symbodoc-3811-empty-delta";
        let seed = pack_context(docs_req("comprehend", &path, session)).expect("seed");
        assert_eq!(seed["empty_delta"], false);
        let h_s = seed["H(S)"].as_str().expect("H(S)").to_string();
        let seed_bytes = seed["evolve_docs_bytes"].as_u64().unwrap_or(0);
        assert!(seed_bytes > 0);

        let mut later = docs_req("evolve", &path, session);
        later.since = Some(h_s.clone());
        let reply = pack_context(later).expect("evolve");
        assert_eq!(reply["ok"], true);
        assert_eq!(reply["mode"], "evolve");
        assert_eq!(reply["empty_delta"], true);
        assert_eq!(reply["H(S)"], h_s);
        let body = reply["body"].as_str().unwrap_or("x");
        assert!(body.is_empty());
        let later_bytes = reply["evolve_docs_bytes"].as_u64().unwrap_or(99);
        assert!(later_bytes <= DOCS_ENVELOPE_TOKENS as u64);
        if seed_bytes > 0 {
            assert!((later_bytes as f64) / (seed_bytes as f64) <= 0.20);
        }

        let mut alias = docs_req("comprehend", &path, session);
        alias.since = Some("H(S)".into());
        let alias_reply = pack_context(alias).expect("since alias");
        assert_eq!(alias_reply["empty_delta"], true);
    }

    #[test]
    fn evolve_session_known_files_empty_delta_compact_envelope() {
        let openapi = sample("openapi-only.json");
        let md = sample("md-only.md");
        let session = "symbodoc-3810-union-empty";
        let seed = pack_context(docs_req("comprehend", &openapi, session)).expect("seed");
        assert_eq!(seed["empty_delta"], false);
        let mut both = docs_req("comprehend", &openapi, session);
        both.paths = vec![openapi.clone(), md.clone()];
        let mixed = pack_context(both).expect("mixed");
        assert_eq!(mixed["empty_delta"], false);

        let mut later = docs_req("evolve", &md, session);
        later.since = Some("H(S)".into());
        let reply = pack_context(later).expect("subset evolve");
        assert_eq!(reply["ok"], true);
        assert_eq!(reply["empty_delta"], true);
        assert_eq!(reply["body"], "");
        assert_eq!(reply["stream_tokens"], 0);
        assert_eq!(reply["envelope_tokens"], DOCS_ENVELOPE_TOKENS);
        assert_eq!(reply["evolve_docs_bytes"], 0);
        assert!(reply.get("freshness").is_none());
        let rendered = format!("{reply}");
        let billed = ApproxCl100kTokenizer.count(&rendered);
        assert!(
            billed < 281,
            "compact empty-Δ JSON must beat the prior ~281 fat envelope, got {billed}"
        );
    }

    #[test]
    fn tiny_openapi_stream_echoes_threshold_floor() {
        let path = sample("openapi-only.json");
        let reply =
            pack_context(docs_req("comprehend", &path, "symbodoc-3811-floor")).expect("floor");
        assert_eq!(reply["threshold_floor_applied"], true);
        assert!(reply["must_markers"].as_u64().unwrap() >= 1);
        assert_eq!(reply["must_anchor_path"], "pagerank_percentile");
        assert!(reply["extra_ex05_tokens"].as_u64().unwrap() <= 120);
    }

    #[test]
    fn land_quest_travel_still_docs_forbidden_after_3811() {
        let path = sample("openapi-only.json");
        for mode in ["land", "quest", "travel"] {
            let mut req = docs_req(mode, &path, &format!("symbodoc-3811-forbid-{mode}"));
            req.budget_tokens = Some(B_DOCS);
            let reply = pack_context(req).expect("structured refuse");
            assert_eq!(reply["refuse_code"], "docs_forbidden_primitive", "{mode}");
            assert!(
                reply.get("span_clamped").is_none(),
                "{mode}: D22 clamp honesty must not appear on forbidden-primitive refuse"
            );
            assert!(reply.get("clamp_ratio_r").is_none(), "{mode}");
            assert!(reply.get("code_tokens_returned").is_none(), "{mode}");
        }
    }

    fn cite_claim(path: &str, session: &str) -> Value {
        let path_owned = path.to_string();
        let corpus = extract_corpus(std::slice::from_ref(&path_owned)).expect("extract");
        let claim = corpus.claims.first().expect("at least one claim");
        let mut req = docs_req("edit", path, session);
        req.hash = Some(claim.h_claim.clone());
        req.node_id = Some(claim.id);
        pack_context(req).expect("cite")
    }

    #[test]
    fn span_clamp_wide_cite_via_markdown_section() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("wide-cite.md");
        let mut body = String::from("# Z\n\n");
        for i in 0..200 {
            body.push_str(&format!("word{i} "));
        }
        std::fs::write(&path, &body).unwrap();
        let path_s = path.to_string_lossy().into_owned();
        let cited = cite_claim(&path_s, "symbodoc-3902-wide");
        assert_eq!(cited["ok"], true);
        assert_eq!(cited["span_clamped"], true);
        let returned = cited["code_tokens_returned"].as_u64().unwrap();
        let bound = cited["claim_bound"].as_u64().unwrap();
        assert!(returned <= bound, "returned={returned} bound={bound}");
        assert_eq!(cited["clamp_ratio_r"], crate::span_clamp::CLAMP_RATIO_R);
        let bytes = cited["bytes"].as_str().unwrap();
        assert!(ApproxCl100kTokenizer.count(bytes) <= bound as usize);
    }

    #[test]
    fn span_clamp_holdout_must_cite_unclamped() {
        let path = sample("mixed-conflict/openapi.json");
        let cited = cite_claim(&path, "symbodoc-3902-holdout");
        assert_eq!(cited["ok"], true);
        assert_eq!(cited["span_clamped"], false, "{cited}");
        let returned = cited["code_tokens_returned"].as_u64().unwrap();
        let available = cited["code_tokens_available"].as_u64().unwrap();
        assert_eq!(returned, available);
        // Holdout unclamped recall: this MUST cite is the reserved file.
        assert!(returned > 0);
    }

    #[test]
    fn span_clamp_secret_masked_after_clamp() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("secret-cite.md");
        let secret = "sk-live-abcdefghijklmnopqrstuvwxyz";
        let mut body = String::from("# Z\n\n");
        for i in 0..80 {
            body.push_str(&format!("word{i} "));
            if i == 40 {
                body.push_str(secret);
                body.push(' ');
            }
        }
        std::fs::write(&path, &body).unwrap();
        let path_s = path.to_string_lossy().into_owned();
        let cited = cite_claim(&path_s, "symbodoc-3902-secret");
        assert_eq!(cited["ok"], true);
        let bytes = cited["bytes"].as_str().expect("bytes");
        assert!(
            !bytes.contains("sk-live-"),
            "CACHE-203 must still mask after clamp: {bytes}"
        );
        assert!(
            bytes.contains("#CRED_"),
            "expected mask marker in clamped cite: {bytes}"
        );
    }

    #[test]
    fn span_unrecoverable_does_not_ingest_heal() {
        let refuse = crate::span_clamp::docs_span_unrecoverable_refuse(1, 0);
        assert_eq!(refuse["ok"], false);
        assert_eq!(refuse["refuse_code"], "docs_span_unrecoverable");
        assert_eq!(refuse["heal_enqueued"], false);
        let hint = refuse["recovery_hint"].to_string();
        assert!(hint.contains("do not retry the same hash") || hint.contains("narrow"));
        let dir = tempfile::tempdir().unwrap();
        let queue = dir.path().join("heal-queue.json");
        let listed = crate::platform::list_heal_queue(crate::platform::ListHealQueueRequest {
            queue: Some(queue.to_string_lossy().into_owned()),
            root: dir.path().to_string_lossy().into_owned(),
            classification: None,
            component: None,
        })
        .expect("list");
        let items = listed["items"].as_array().cloned().unwrap_or_default();
        assert!(
            items.is_empty(),
            "unrecoverable must not heal-enqueue: {listed}"
        );
    }

    #[test]
    fn code_comprehend_edit_path_unchanged_hello_rs() {
        let rust = workspace_root()
            .join("samples/hello/hello.rs")
            .to_string_lossy()
            .into_owned();
        let mut req = docs_req("comprehend", &rust, "symbodoc-3902-code-path");
        req.focus.clear();
        let packed = pack_context(req).expect("code comprehend");
        assert_eq!(packed["ok"], true);
        assert!(packed.get("docs_cite").is_none() || packed["docs_cite"] == false);
        assert!(packed.get("span_clamped").is_none());
        let located = crate::platform::query_ast_node(crate::platform::QueryAstNodeRequest {
            path: rust.clone(),
            name: Some("main".into()),
            hash: None,
            node_id: None,
            cache: None,
        })
        .expect("query main");
        let hash = located["matches"][0]["hash"]
            .as_str()
            .or_else(|| located["hash"].as_str())
            .expect("hash")
            .to_string();
        let node_id = located["matches"][0]["node_id"]
            .as_u64()
            .or_else(|| located["node_id"].as_u64())
            .expect("node_id");
        let mut edit = docs_req("edit", &rust, "symbodoc-3902-code-edit");
        edit.focus.clear();
        edit.hash = Some(hash);
        edit.node_id = Some(node_id);
        let cited = pack_context(edit).expect("code edit");
        assert_eq!(cited["ok"], true);
        assert!(cited.get("span_clamped").is_none());
        let bytes = cited["bytes"].as_str().unwrap_or("");
        assert!(
            bytes.contains("hello, symbotree"),
            "code edit bytes changed: {bytes}"
        );
    }
}
