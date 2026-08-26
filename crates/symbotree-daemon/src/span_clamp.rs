//! SYMBODOC-3902 feature D: claim-relative span-ratio clamp on cite bytes.
//!
//! \(B = r\cdot c\) with pinned \(r=\lceil Q_{0.95}(e/c)\rceil=17\) from
//! `SYMBODOC-3901-span-ratio.json`. \(r\) is an empirical robustness quantile,
//! not an information-theoretic optimum.
//!
//! Complexity: one tokenize of pred + cite + a linear UTF-8 walk:
//! \(O(|pred|+|cite|)\), same class as today's cite. Exact on the tokenizer's
//! token grid; we give up sub-token precision (the tokenizer's own model).

use serde_json::{json, Map, Value};
use symbotree_stream::ApproxCl100kTokenizer;

use crate::structured_refuse::tool_refuse;

/// Pinned \(r=\lceil Q_{0.95}\rceil\) (round **up** only vs the committed JSON).
pub const CLAMP_RATIO_R: u32 = 17;

/// Ring / cite honesty on a successful (possibly truncated) cite.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpanClampHonesty {
    pub span_clamped: bool,
    pub claim_bound: usize,
    pub code_tokens_returned: usize,
    pub code_tokens_available: usize,
    pub clamp_ratio_r: u32,
}

/// Outcome of the D clamp (before CACHE-203 `secret_guard`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpanClampOutcome {
    Ready {
        text: String,
        honesty: SpanClampHonesty,
    },
    Unrecoverable {
        a: usize,
        claim_bound: usize,
    },
}

/// Byte ranges of `ApproxCl100kTokenizer` tokens; each range is a UTF-8
/// char-boundary slice of `text`.
pub fn token_spans(text: &str) -> Vec<(usize, usize)> {
    let mut spans = Vec::new();
    let mut rest = text;
    let mut offset = 0usize;
    while !rest.is_empty() {
        let mut chars = rest.chars();
        let Some(ch) = chars.next() else {
            break;
        };
        let ch_len = ch.len_utf8();
        if ch.is_whitespace() {
            offset += ch_len;
            rest = &rest[ch_len..];
            continue;
        }
        let start = offset;
        offset += ch_len;
        rest = &rest[ch_len..];
        if ch.is_ascii_alphanumeric() || ch == '_' {
            while let Some(c) = rest.chars().next() {
                if c.is_ascii_alphanumeric() || c == '_' {
                    let n = c.len_utf8();
                    offset += n;
                    rest = &rest[n..];
                } else {
                    break;
                }
            }
        }
        spans.push((start, offset));
    }
    spans
}

fn minimal_anchor_tokens(_e: usize) -> usize {
    1
}

/// Clamp `cite` to \(B=r c\) tokens, UTF-8 safe, **anchor-centered** on `pred`
/// if it occurs in `cite`, else on the midpoint.
pub fn clamp_cite(pred: &str, cite: &str) -> SpanClampOutcome {
    let c = ApproxCl100kTokenizer.count(pred);
    let spans = token_spans(cite);
    debug_assert_eq!(spans.len(), ApproxCl100kTokenizer.count(cite));
    let e = spans.len();
    let b = CLAMP_RATIO_R as usize * c;
    let a = minimal_anchor_tokens(e);
    if a > b {
        return SpanClampOutcome::Unrecoverable { a, claim_bound: b };
    }
    if e <= b {
        return SpanClampOutcome::Ready {
            text: cite.to_string(),
            honesty: SpanClampHonesty {
                span_clamped: false,
                claim_bound: b,
                code_tokens_returned: e,
                code_tokens_available: e,
                clamp_ratio_r: CLAMP_RATIO_R,
            },
        };
    }
    let text = truncate_anchor_centered(cite, &spans, pred, b);
    let returned = ApproxCl100kTokenizer.count(&text);
    debug_assert!(returned <= b);
    SpanClampOutcome::Ready {
        text,
        honesty: SpanClampHonesty {
            span_clamped: true,
            claim_bound: b,
            code_tokens_returned: returned,
            code_tokens_available: e,
            clamp_ratio_r: CLAMP_RATIO_R,
        },
    }
}

fn truncate_anchor_centered(cite: &str, spans: &[(usize, usize)], pred: &str, b: usize) -> String {
    if spans.is_empty() || b == 0 {
        return String::new();
    }
    let anchor_byte = pred
        .is_empty()
        .then_some(cite.len() / 2)
        .or_else(|| cite.find(pred))
        .unwrap_or(cite.len() / 2);
    let anchor_idx = spans
        .iter()
        .position(|&(s, e)| s <= anchor_byte && anchor_byte < e)
        .unwrap_or(spans.len() / 2);
    let mut start_i = anchor_idx.saturating_sub(b / 2);
    let mut end_i = (start_i + b).min(spans.len());
    if end_i.saturating_sub(start_i) < b && end_i == spans.len() {
        start_i = end_i.saturating_sub(b);
    }
    if start_i >= end_i {
        end_i = (start_i + 1).min(spans.len());
    }
    let start_b = spans[start_i].0;
    let end_b = spans[end_i - 1].1;
    cite[start_b..end_b].to_string()
}

pub fn docs_span_unrecoverable_refuse(a: usize, claim_bound: usize) -> Value {
    let mut extras = Map::new();
    extras.insert("mcp_tools_new".into(), json!(0));
    extras.insert("docs_cite".into(), json!(true));
    extras.insert("surgery".into(), json!(false));
    extras.insert("docs_span_anchor_tokens".into(), json!(a));
    extras.insert("docs_span_budget".into(), json!(claim_bound));
    extras.insert("heal_enqueued".into(), json!(false));
    tool_refuse(
        "pack_context",
        "docs_span_unrecoverable",
        "SYMBODOC-3902",
        format!(
            "minimal UTF-8-safe anchor tokens a={a} exceed claim bound B=r*c={claim_bound} (r={CLAMP_RATIO_R})"
        ),
        json!({
            "action": "narrow_cite",
            "next_call": {
                "tool": "pack_context",
                "mode": "edit",
                "note": "narrow the cite (node_id / smaller evidence) or raise c by citing a more specific claim — do not retry the same hash"
            }
        }),
        extras,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokenizer_token_spans_match_count() {
        let s = "POST /orders { \"sku\": 1 } 你好";
        assert_eq!(token_spans(s).len(), ApproxCl100kTokenizer.count(s));
    }

    #[test]
    fn wide_cite_clamps_to_b() {
        let pred = "x"; // c = 1, B = 17
        let cite = (0..80).map(|i| format!("tok{i} ")).collect::<String>();
        let e = ApproxCl100kTokenizer.count(&cite);
        assert!(e > CLAMP_RATIO_R as usize);
        match clamp_cite(pred, &cite) {
            SpanClampOutcome::Ready { text, honesty } => {
                assert!(honesty.span_clamped);
                assert!(honesty.code_tokens_returned <= honesty.claim_bound);
                assert_eq!(honesty.claim_bound, CLAMP_RATIO_R as usize);
                assert_eq!(honesty.code_tokens_available, e);
                assert_eq!(honesty.clamp_ratio_r, CLAMP_RATIO_R);
                assert!(ApproxCl100kTokenizer.count(&text) <= honesty.claim_bound);
                assert!(text.is_char_boundary(text.len()));
            }
            SpanClampOutcome::Unrecoverable { .. } => panic!("expected clamp, not refuse"),
        }
    }

    #[test]
    fn empty_pred_is_unrecoverable() {
        match clamp_cite("", "hello world") {
            SpanClampOutcome::Unrecoverable { a, claim_bound } => {
                assert_eq!(a, 1);
                assert_eq!(claim_bound, 0);
            }
            SpanClampOutcome::Ready { .. } => panic!("empty pred must refuse"),
        }
    }

    #[test]
    fn utf8_never_splits_codepoint() {
        let pred = "x";
        let cite = "éééééééééééééééééééééééééééééééé";
        match clamp_cite(pred, cite) {
            SpanClampOutcome::Ready { text, honesty } => {
                assert!(
                    honesty.span_clamped || honesty.code_tokens_available <= honesty.claim_bound
                );
                assert!(text.is_char_boundary(0));
                assert!(text.is_char_boundary(text.len()));
                assert!(text.chars().all(|c| c == 'é' || c.is_whitespace()));
            }
            SpanClampOutcome::Unrecoverable { .. } => panic!("é tokens should fit or clamp"),
        }
    }

    #[test]
    fn clamp_ratio_r_is_at_least_ceil_p95() {
        let raw =
            include_str!("../../../docs/project-files/17-symbodoc/SYMBODOC-3901-span-ratio.json");
        let v: Value = serde_json::from_str(raw).expect("3901 JSON");
        let p95 = v["p95"].as_f64().expect("p95");
        let ceil = p95.ceil() as u32;
        assert!(
            CLAMP_RATIO_R >= ceil,
            "CLAMP_RATIO_R={CLAMP_RATIO_R} < ceil(p95)={ceil} (round up only)"
        );
        let pin = v["r_ceil_p95"].as_u64().unwrap() as u32;
        assert_eq!(
            CLAMP_RATIO_R, pin,
            "daemon pin must match committed r_ceil_p95"
        );
    }
}
