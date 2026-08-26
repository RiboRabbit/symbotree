# SYMBODOC-3902 | Span-ratio clamp on `pack_docs_cite`

**Type:** Ticket  
**Status:** Implemented (`CLAMP_RATIO_R=17`; cite → clamp → mask)  
**Priority:** 214  
**Depends on:** SYMBODOC-3901  
**Epic:** SYMBODOC-3900  
**Does not:** implement the ring; change osmotic \(|C_q|\); recook \(\rho\); enqueue heal; touch code comprehend/edit.

## Intent

Feature **D**. Wide docs cites stop overflowing a small claim. Legit must-cites stay whole. Secrets stay masked. Forbidden primitives still refuse first.

## Build (after 3901 pins \(r\))

In `pack_docs_cite` (`symbodoc.rs`), after `cite_bytes` and **before** `secret_guard`:

1. \(c=\) `ApproxCl100kTokenizer.count(&claim.pred)`
2. \(e=\) count of full cite (UTF-8; current code already treats bytes as UTF-8 for mask)
3. \(B=r\cdot c\) with pinned `CLAMP_RATIO_R`
4. If \(e\le B\): pass full bytes; `span_clamped=false`
5. Else truncate to \(B\) tokens **centered on the evidence span** (span start is already the cite region). UTF-8 safe (never split a codepoint).
6. If even the minimal anchor \(a>B\): `tool_refuse(..., "docs_span_unrecoverable", ...)` — **do not** `ingest_heal_queue`
7. Then `secret_guard` on the (possibly truncated) string
8. Stamp honesty fields (D25)

**[Algorithmic Master]** Extra work is one tokenize of pred + one tokenize of cite + a linear UTF-8 walk: \(O(|pred|+|cite|)\), same class as today’s cite. No index.

**Illustrative (not a fixture):** a 9-token MUST (`pred` ≈ “POST /v1/orders requires Idempotency-Key”) whose `cite_bytes` currently dumps a 4k-token OpenAPI file. After D, the reply is the operation block around that path, `span_clamped=true`, `code_tokens_returned\le r\cdot 9`.

## Tests (add next to existing in `symbodoc.rs` / `tests/symbodoc_edge_cases.rs`)

| # | Case | Expect |
|---|------|--------|
| 1 | Wide cite (\(e>r c\)) | `span_clamped=true`; returned \(\le B\); `ok=true` |
| 2 | Legit must-cite on holdout | `span_clamped=false`; full evidence; recall \(\ge 0.95\) |
| 3 | Secret in cite after clamp | mask present (CACHE-203 last) |
| 4 | Mixed iso-vocab extra \(S\) | \(=0\) (existing test unchanged) |
| 5 | `land`/`quest`/`travel` + docs | `docs_forbidden_primitive`; no clamp fields |
| 6 | Code comprehend/edit | bit-identical vs pre-3902 on a frozen fixture hash |
| 7 | \(a>B\) | `ok=false`, `docs_span_unrecoverable`, heal queue empty |
| 8 | Re-derive \(r\) | `CLAMP_RATIO_R >= ceil(p95)` |

## Metrics / acceptance

| Metric | Target | Measured how |
|--------|-------:|--------------|
| Wide-cite clamp rate (constructed) | \(1.0\) | test 1 |
| Holdout unclamped recall | \(\ge 0.95\) | test 2 |
| Secret leak post-clamp | \(0\) | test 3 |
| Forbidden-primitive precedence | \(1.0\) | test 5 |
| Heal enqueue on unrecoverable | \(0\) | test 7 |
| Code-path hash | unchanged | test 6 |
| `mcp_tools_new` | \(0\) | existing |

## Falsifiers

Clamp before mask; clamp on comprehend claim stream; land+docs grows clamp honesty; heal ingest; invented \(r\); 3809/3810 JSON rewrite.

## Catalog

`next_open(49)=SYMBODOC-3903` after this is `implemented` if 3903 still pending; else 3904.
