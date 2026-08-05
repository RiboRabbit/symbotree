# CTXPACK-2302 | Implement dense PageRank behind same public API

**Type:** Ticket (epic CTXPACK-2300)
**Status:** Pending
**Severity of the defect it closes:** HashMap churn on STREAM-302 ranked packs — implementation after 2301 freeze contract
**Depends on:** CTXPACK-2301

---

## 1. The problem, measured

CTXPACK-2301 specifies the dense layout and freeze contract. Until this ticket
lands, every ranked pack still pays HashMap insert/lookup/realloc for scores,
degrees, inbound lists, and per-iteration scratch.

---

## 2. The fix

1. Implement dense adjacency / score storage per 2301 design inside
   `StructuralGraph` and/or `pagerank` (prefer minimal surface churn).
2. Keep public API stable: `pub fn pagerank(...) -> HashMap<u64, f64>` (or a
   narrowly ratified equivalent that callers already tolerate — default is keep
   returning HashMap built once from dense vectors).
3. Do **not** change damping, iterations semantics, tolerance, percentile math,
   floor, or `SEMANTIC_ANCHOR_SCORE` behavior.
4. Preserve CTXPACK-2201/2202 single AST / single ASG fetch on the ranked path.
5. Harden LangGraph `pack_path_dense_pagerank` for 2302; leave 2303 soft.

---

## 3. Acceptance

- [ ] Dense storage used on the ranked PageRank hot path
- [ ] Allocation / HashMap-construct counters improve vs 2301 before-state
- [ ] Unit tests for hand-built DAGs and existing rank tests still pass
- [ ] No MCP / allowlist / surgery changes
- [ ] Catalog: CTXPACK-2302 `implemented`; `next_open(21)` → CTXPACK-2303

## 4. Out of scope

Freeze-suite closeout (CTXPACK-2303), CTXPACK-2400 surgery, regenerating frozen
reports unless 2303 explicitly ratifies a non-byte-identical exception.
