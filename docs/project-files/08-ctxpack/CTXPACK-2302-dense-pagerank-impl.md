# CTXPACK-2302 | Implement dense PageRank behind same public API

**Type:** Ticket (epic CTXPACK-2300)
**Status:** Implemented
**Severity of the defect it closes:** HashMap churn on STREAM-302 ranked packs — implementation after 2301 freeze contract
**Depends on:** CTXPACK-2301

---

## 1. The problem, measured

CTXPACK-2301 specifies the dense layout and freeze contract. Until this ticket
lands, every ranked pack still pays HashMap insert/lookup/realloc for scores,
degrees, inbound lists, and per-iteration scratch.

---

## 2. The fix

1. Implement dense adjacency / score storage **pagerank-local** per 2301 design
   (CSR inbound + `Vec<f64>` ping-pong). `StructuralGraph.adjacency` stays
   `HashMap<u64, Vec<u64>>` — minimal surface churn; densify the hot path only.
2. Keep public API stable: `pub fn pagerank(...) -> HashMap<u64, f64>` built
   once from dense vectors after normalize.
3. Do **not** change damping, iterations semantics, tolerance, percentile math,
   floor, or `SEMANTIC_ANCHOR_SCORE` behavior.
4. Preserve CTXPACK-2201/2202 single AST / single ASG fetch on the ranked path.
5. Harden LangGraph `pack_path_dense_pagerank` for 2302; leave 2303 soft.

### Layout (landed)

```text
index_of:     HashMap<u64, u32>   # once at build
out_degree:   Vec<usize>
inbound_off:  Vec<u32>            # CSR offsets
inbound_adj:  Vec<u32>            # dense source indices
scores/next:  Vec<f64>            # ping-pong; no per-iter alloc
```

Pull-order preservation: scan `nodes` in insertion order, append sources in
outbound `Vec` order into inbound CSR (matches HashMap-pull associativity).

---

## 3. After-state counters (vs CTXPACK-2301 before-state)

Measured 2026-08-05 by
`rank::tests::ctxpack_2302_after_state_dense_pagerank_churn_on_stream_304`
(default `RankOptions`; same AST+ASG path as 2301 spike).

| Counter | Before (2301) | After (2302) |
|---------|---------------|--------------|
| HashMap constructs (scores / out_degree / inbound / next) | `3+I` (41..=58) | **0** |
| Per-iter scratch allocs | `I` (38..=55) | **0** |
| Index map HashMap | n/a | **1** at build |
| nodes / edges | 1771..=2117 / 1799..=2142 | **unchanged** (1771..=2117 / 1799..=2142) |
| iterations | 38..=55 | **unchanged** (38..=55) |

---

## 4. Equality result (2301 contract; epic freeze stays in 2303)

| Mode | Result |
|------|--------|
| **Primary — bit-identical** | **10/10 STREAM-304 fixtures** bit-identical vs HashMap-pull baseline when both normalize in `nodes` / `0..n` order (CSR pull-order preservation holds). |
| Footnote — historical `values().sum()` | max abs residual **≈ 9.99e-16**; percentile keep-sets identical. Known 2301 §3 normalize-order residual. Production dense uses deterministic `0..n` sum. |
| Third equality mode | **Not invented.** 2303 ratifies dense `0..n` bit-identical freeze baseline (preferred) — do not silently ratify ε here. |

---

## 5. Acceptance

- [x] Dense storage used on the ranked PageRank hot path (pagerank-local CSR)
- [x] Allocation / HashMap-construct counters improve vs 2301 before-state
- [x] Unit tests for hand-built DAGs and existing rank tests still pass
- [x] Equality: bit-identical pull path; historical residual documented for 2303
- [x] No MCP / allowlist / surgery changes
- [x] Catalog: CTXPACK-2302 `implemented`; `next_open(21)` → CTXPACK-2303

## 6. Out of scope

Freeze-suite closeout (CTXPACK-2303), CTXPACK-2400 surgery, regenerating frozen
reports unless 2303 explicitly ratifies a non-byte-identical exception.
