# SYMBODOC-3802 | Claim IR + \(H_{claim}\) + ClaimCache

**Type:** Ticket  
**Status:** Implemented  
**Gate to 3803:** met (library + unit tests green; no MCP surface).  
**Priority:** 203  
**Depends on:** SYMBODOC-3801  
**Epic:** SYMBODOC-3800

## Intent

Ship the Landauer codec substrate: content-addressed claims with evidence spans, SQLite ClaimCache patterned after AstCache (without implying AST surgery).

## Build

- `Claim` struct: `pred`, `args`, `modality` ∈ {MUST,SHOULD,MAY,EXAMPLE,DEPRECATED}, `version_pin`, `H_claim`, `evidence{path,start,end,content_hash}`, `source_kind` ∈ {openapi,markdown,html,…}
- `H_claim` = structural hash of normalized predicate (dual of \(H_{node}\))
- ClaimCache: upsert/get-by-hash / list-by-corpus; ambiguity enumeration for identical \(H_{claim}\)
- Marker encoding: STREAM-like `must[POST /orders.hdr.token] #id` (D13)
- Cite API (library): return verbatim evidence bytes for `(H_claim, claim_id)`

## Complexity

- Upsert batch: \(O(|C|)\)  
- Lookup: \(O(1)\) expected  
- Ambiguity list: \(O(k)\) for \(k\) matches

## Math claim

Cite is an involution on stored evidence: \(\mathrm{content\_hash}(\mathrm{cite}(c))=\mathrm{content\_hash}(e_c)\). Ambiguous \(H_{claim}\) without `claim_id` ⇒ refuse (error rate otherwise \((k-1)/k\)).

## Metrics / acceptance

| Metric | Target |
|--------|-------:|
| Cite byte-exact on fixtures | \(1.0\) |
| Marker tokens p95 | \(\le 16\) |
| Ambiguous hash without id | refuse \(100\%\) |
| Round-trip upsert→get | \(1.0\) |
| Unit flake | \(\le 1\%\) |

## Gate to 3803

Library + unit tests green; no MCP surface yet.
