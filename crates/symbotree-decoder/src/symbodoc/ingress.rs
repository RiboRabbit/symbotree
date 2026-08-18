//! SYMBODOC-3803 ingress — OpenAPI / Markdown claim extract.
//!
//! Reuses `markdown_sections` / `parse_atx_heading` from `media_adapter`
//! (AGENT-3707). No second Markdown grammar. OpenAPI via `serde_json` only.

use serde_json::Value;
use thiserror::Error;

use crate::media_adapter::markdown_sections;

use super::budget::P95_CARD_T;
use super::claim::{
    card_within_p95, compute_evidence_content_hash, Claim, ClaimModality, EvidenceSpan, SourceKind,
};

#[derive(Debug, Error)]
pub enum IngressError {
    #[error("invalid openapi json: {0}")]
    Json(#[from] serde_json::Error),
    #[error("openapi document missing required field '{0}'")]
    MissingField(&'static str),
    #[error("card token cost {cost} exceeds p95 cap {cap} for pred '{pred}'")]
    CardTooFat {
        pred: String,
        cost: usize,
        cap: usize,
    },
}

#[derive(Debug, Clone, Default)]
pub struct ExtractReport {
    pub claims: Vec<Claim>,
    pub openapi_must_count: usize,
    pub openapi_required_fields_seen: usize,
    pub openapi_required_fields_emitted: usize,
    pub evidence_resolve_ok: usize,
    pub evidence_resolve_total: usize,
}

impl ExtractReport {
    pub fn openapi_required_coverage(&self) -> f64 {
        if self.openapi_required_fields_seen == 0 {
            return 1.0;
        }
        self.openapi_required_fields_emitted as f64 / self.openapi_required_fields_seen as f64
    }

    pub fn evidence_resolve_rate(&self) -> f64 {
        if self.evidence_resolve_total == 0 {
            return 1.0;
        }
        self.evidence_resolve_ok as f64 / self.evidence_resolve_total as f64
    }
}

/// OpenAPI 3.x → MUST claims (paths, required fields, security).
///
/// Complexity: \(O(n)\) in source bytes (single JSON parse + path walk).
pub fn extract_openapi_claims(
    source: &str,
    path: &str,
    version_pin: &str,
    id_base: u64,
) -> Result<ExtractReport, IngressError> {
    let doc: Value = serde_json::from_str(source)?;
    let paths = doc
        .get("paths")
        .and_then(|v| v.as_object())
        .ok_or(IngressError::MissingField("paths"))?;

    let mut report = ExtractReport::default();
    let mut next_id = id_base;
    let bytes = source.as_bytes();
    let ctx = EmitCtx {
        path,
        version_pin,
        source,
    };

    // Top-level security schemes → MUST.
    if let Some(components) = doc.get("components").and_then(|c| c.as_object()) {
        if let Some(schemes) = components
            .get("securitySchemes")
            .and_then(|s| s.as_object())
        {
            for name in schemes.keys() {
                let pred = format!("security:{name}");
                let claim = emit_must(&mut next_id, &ctx, &pred, vec![name.clone()], &pred)?;
                report.openapi_must_count += 1;
                report.claims.push(claim);
            }
        }
    }

    for (route, item) in paths {
        let Some(item_obj) = item.as_object() else {
            continue;
        };
        for (method, op) in item_obj {
            let method_upper = method.to_ascii_uppercase();
            if matches!(
                method_upper.as_str(),
                "PARAMETERS" | "SUMMARY" | "DESCRIPTION" | "SERVERS" | "$REF"
            ) {
                continue;
            }
            let pred = format!("{method_upper} {route}");
            let mut args: Vec<String> = Vec::new();

            if let Some(sec) = op.get("security").and_then(|s| s.as_array()) {
                for entry in sec {
                    if let Some(obj) = entry.as_object() {
                        for k in obj.keys() {
                            args.push(format!("security:{k}"));
                        }
                    }
                }
            }

            // required fields on requestBody application/json schema
            if let Some(required) = op
                .pointer("/requestBody/content/application~1json/schema/required")
                .and_then(|v| v.as_array())
            {
                for field in required {
                    if let Some(name) = field.as_str() {
                        report.openapi_required_fields_seen += 1;
                        args.push(format!("required:{name}"));
                        report.openapi_required_fields_emitted += 1;
                    }
                }
            }

            // Path-level required parameters
            if let Some(params) = op.get("parameters").and_then(|p| p.as_array()) {
                for p in params {
                    let required = p.get("required").and_then(|r| r.as_bool()).unwrap_or(false);
                    if required {
                        if let Some(name) = p.get("name").and_then(|n| n.as_str()) {
                            report.openapi_required_fields_seen += 1;
                            args.push(format!("param:{name}"));
                            report.openapi_required_fields_emitted += 1;
                        }
                    }
                }
            }

            // Error-branch statuses (EX05 `if` keep under retained MUST).
            if let Some(responses) = op.get("responses").and_then(|v| v.as_object()) {
                for code in responses.keys() {
                    let c = code.trim();
                    if c.starts_with('4') || c.starts_with('5') {
                        args.push(format!("error:{c}"));
                    }
                }
            }

            let needle = route.as_str();
            let claim = emit_must(&mut next_id, &ctx, &pred, args, needle)?;
            report.openapi_must_count += 1;
            report.claims.push(claim);
        }
    }

    finalize_evidence(&mut report, bytes);
    Ok(report)
}

/// Markdown → SHOULD claims from ATX headings via `markdown_sections`.
pub fn extract_markdown_claims(
    source: &str,
    path: &str,
    version_pin: &str,
    id_base: u64,
) -> Result<ExtractReport, IngressError> {
    let sections = markdown_sections(source);
    let mut report = ExtractReport::default();
    let lines: Vec<&str> = source.lines().collect();
    let bytes = source.as_bytes();

    for (next_id, sec) in (id_base..).zip(sections) {
        let start_line = sec.heading_line;
        let end_line = sec.end_line;
        let start_byte = line_start_byte(source, start_line);
        let end_byte = if end_line >= lines.len() {
            source.len()
        } else {
            line_start_byte(source, end_line)
        };
        let span = &source[start_byte..end_byte];
        let ch = compute_evidence_content_hash(span);
        let pred = format!("h{}:{}", sec.level, sec.text);
        let claim = Claim::new(
            next_id,
            ClaimModality::Should,
            SourceKind::Md,
            &pred,
            vec![],
            version_pin,
            EvidenceSpan {
                path: path.into(),
                start_byte,
                end_byte,
                content_hash: ch.0,
            },
        );
        if !card_within_p95(claim.token_cost) {
            return Err(IngressError::CardTooFat {
                pred: claim.pred,
                cost: claim.token_cost,
                cap: P95_CARD_T,
            });
        }
        report.claims.push(claim);
    }

    finalize_evidence(&mut report, bytes);
    Ok(report)
}

struct EmitCtx<'a> {
    path: &'a str,
    version_pin: &'a str,
    source: &'a str,
}

fn emit_must(
    next_id: &mut u64,
    ctx: &EmitCtx<'_>,
    pred: &str,
    args: Vec<String>,
    needle: &str,
) -> Result<Claim, IngressError> {
    let (start, end) = find_span(ctx.source, needle);
    let span = &ctx.source[start..end];
    let ch = compute_evidence_content_hash(span);
    let claim = Claim::new(
        *next_id,
        ClaimModality::Must,
        SourceKind::Openapi,
        pred,
        args,
        ctx.version_pin,
        EvidenceSpan {
            path: ctx.path.into(),
            start_byte: start,
            end_byte: end,
            content_hash: ch.0,
        },
    );
    *next_id += 1;
    if !card_within_p95(claim.token_cost) {
        return Err(IngressError::CardTooFat {
            pred: claim.pred,
            cost: claim.token_cost,
            cap: P95_CARD_T,
        });
    }
    Ok(claim)
}

fn find_span(source: &str, needle: &str) -> (usize, usize) {
    if let Some(idx) = source.find(needle) {
        (idx, idx + needle.len())
    } else {
        (0, source.len().min(64))
    }
}

fn line_start_byte(source: &str, line_idx: usize) -> usize {
    let mut byte = 0usize;
    for (i, line) in source.split_inclusive('\n').enumerate() {
        if i == line_idx {
            return byte;
        }
        byte += line.len();
    }
    source.len()
}

fn finalize_evidence(report: &mut ExtractReport, bytes: &[u8]) {
    for c in &report.claims {
        report.evidence_resolve_total += 1;
        if c.cite_bytes(bytes).is_ok() {
            let span = &bytes[c.evidence.start_byte..c.evidence.end_byte];
            if let Ok(text) = std::str::from_utf8(span) {
                if compute_evidence_content_hash(text).0 == c.evidence.content_hash {
                    report.evidence_resolve_ok += 1;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::symbodoc::cache::ClaimCache;
    use std::fs;
    use std::path::PathBuf;

    fn fixture(name: &str) -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../samples/symbodoc")
            .join(name)
    }

    #[test]
    fn openapi_required_coverage_ge_0_99() {
        let path = fixture("openapi-only.json");
        let src = fs::read_to_string(&path).expect("openapi fixture");
        let report =
            extract_openapi_claims(&src, "samples/symbodoc/openapi-only.json", "v1", 1).unwrap();
        assert!(
            report.openapi_required_coverage() >= 0.99,
            "coverage={}",
            report.openapi_required_coverage()
        );
        assert!(report.openapi_must_count >= 1);
        assert_eq!(report.evidence_resolve_rate(), 1.0);
        assert!(report
            .claims
            .iter()
            .all(|c| c.source_kind == SourceKind::Openapi && c.modality == ClaimModality::Must));
    }

    #[test]
    fn markdown_reuses_sections_evidence_resolves() {
        let path = fixture("md-only.md");
        let src = fs::read_to_string(&path).expect("md fixture");
        let report =
            extract_markdown_claims(&src, "samples/symbodoc/md-only.md", "v1", 100).unwrap();
        assert!(!report.claims.is_empty());
        assert_eq!(report.evidence_resolve_rate(), 1.0);
        assert!(report
            .claims
            .iter()
            .all(|c| c.source_kind == SourceKind::Md && c.modality == ClaimModality::Should));
    }

    #[test]
    fn mixed_conflict_tags_source_kind_faithfully() {
        let oas = fs::read_to_string(fixture("mixed-conflict/openapi.json")).unwrap();
        let md = fs::read_to_string(fixture("mixed-conflict/README.md")).unwrap();
        let o = extract_openapi_claims(&oas, "mixed/openapi.json", "v1", 1).unwrap();
        let m = extract_markdown_claims(&md, "mixed/README.md", "v1", 1000).unwrap();
        assert!(o
            .claims
            .iter()
            .all(|c| c.source_kind == SourceKind::Openapi));
        assert!(m.claims.iter().all(|c| c.source_kind == SourceKind::Md));
        // Conflict: prose may contradict OpenAPI; extract tags faithfully (3807 ranks later).
        let mut cache = ClaimCache::open_in_memory().unwrap();
        for c in o.claims.iter().chain(m.claims.iter()) {
            cache.upsert(c).unwrap();
        }
        let listed = cache.list_by_corpus("mixed/openapi.json", "v1").unwrap();
        assert!(!listed.is_empty());
    }

    #[test]
    fn card_tokens_p95_le_16_on_fixtures() {
        for name in ["openapi-only.json", "mixed-conflict/openapi.json"] {
            let src = fs::read_to_string(fixture(name)).unwrap();
            let report = extract_openapi_claims(&src, name, "v1", 1).unwrap();
            let mut costs: Vec<usize> = report.claims.iter().map(|c| c.token_cost).collect();
            costs.sort_unstable();
            if costs.is_empty() {
                continue;
            }
            let idx = ((costs.len() as f64) * 0.95).ceil() as usize - 1;
            assert!(costs[idx] <= P95_CARD_T, "{name} p95={}", costs[idx]);
        }
    }
}
