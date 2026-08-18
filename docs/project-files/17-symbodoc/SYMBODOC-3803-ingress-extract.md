# SYMBODOC-3803 | Ingress — Markdown / OpenAPI / HTML normalize + claim extract

**Type:** Ticket  
**Status:** Open  
**Priority:** 204  
**Depends on:** SYMBODOC-3802  
**Epic:** SYMBODOC-3800

## Intent

Deterministic ingress producing Claim IR. Prefer OpenAPI/schema extract; Markdown/HTML fill residual prose contracts.

## Build

- Normalizers: OpenAPI 3.x → MUST claims (paths, required fields, security schemes)
- Markdown: section AST (tree-sitter-md **or** heading parser) → candidate claims with evidence offsets
- HTML → text/MD pipeline (allowlisted)
- Card token estimator (`approx_cl100k`); **hard cap** p95 \(t\le 16\) (v1 compact codec; EC3)
- **OpenAPI table IR first** (method, path, required, security) — denser than NL cards
- Corpus manifest under `samples/symbodoc/` (≥3 fixtures: openapi-only, md-only, mixed+conflict)

## Complexity

- Parse/extract: \(O(n)\) in source bytes  
- Give up: perfect NLP of all prose; residual unmarked sentences stay unpacked

## Math claim

OpenAPI MUST set \(C_{\mathrm{oas}}\) is injected with modality MUST and `source_kind=openapi`. For modality-monotone pack later, \(C_{\mathrm{oas}}\) precedes prose MUST of equal score only via Conflict Priority (3807); extract itself must tag source_kind faithfully (metric: tag accuracy \(=1.0\) on fixtures).

## Metrics / acceptance

| Metric | Target |
|--------|-------:|
| OpenAPI required-field → MUST coverage | \(\ge 0.99\) on fixtures |
| Evidence offsets resolve in file | \(1.0\) |
| Card tokens p95 | \(\le 16\) |
| Extract p95 on 100kB MD | \(\le 200\,\mathrm{ms}\) local |

## Gate to 3804

Fixtures + extract tests green; ClaimCache populated in integration test.
