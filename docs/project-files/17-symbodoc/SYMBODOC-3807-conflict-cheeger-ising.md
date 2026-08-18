# SYMBODOC-3807 | Conflict Priority + optional Cheeger / Ising

**Type:** Ticket  
**Status:** Open  
**Priority:** 208  
**Depends on:** SYMBODOC-3804, SYMBODOC-3805  
**Epic:** SYMBODOC-3800  
**Default:** Features **off** unless corpus flags `conflict_rate>0.01` or \(|C|>5000`

## Intent

Handle contradictory sources without dropping OpenAPI MUST. Optional community pack (Cheeger) and consistency projection (Ising/BP) for large/conflicted corpora.

## Build

- Conflict Priority Stack: OpenAPI MUST ≻ prose MUST ≻ SHOULD ≻ EXAMPLE
- Linked-pair graph from NLI contradict edges
- Projection: drop lower-priority endpoint of each frustrated edge
- Optional: Fiedler sweep to restrict pack to query community
- Feature flags + honesty fields `frustration`, `community_restricted`

## Complexity

- Priority projection: \(O(|E_{\mathrm{link}}|)\)  
- BP on trees: \(O(|C|)\); general graphs: capped Gibbs iterations  
- Lanczos community: \(O(k|E|)\) when enabled  
- **Give up** global sparsest cut optimum (UG-hard); Cheeger sweep approximate

## Math claims

1. Priority projection never decreases OpenAPI MUST recall.  
2. Frustration \(\mathrm{Frustr}(S)\le 0.02\) after projection on eval conflict set.  
3. Cheeger sweep conductance within classical \(\lambda_2/2\le h\le\sqrt{2\lambda_2}\) motivation (report \(\lambda_2\), \(h\)).

## Metrics / acceptance

| Metric | Target |
|--------|-------:|
| OpenAPI MUST recall under conflicts | \(1.0\) |
| Frustration | \(\le 0.02\) |
| Flag-off overhead vs 3804 | \(\le 5\%\) latency |
| Multi-hop F1 lift when on (suite subset) | \(\ge +0.08\) vs top-k |

## Gate to 3810

Conflict fixtures green; default-off path bit-identical to 3804 on no-conflict corpora.
