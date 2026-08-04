# CTXPACK-2202 | Single ASG edge fetch on ranked path

**Type:** Ticket (epic CTXPACK-2200)
**Status:** Implemented
**Severity of the defect it closes:** Low–medium redundant SQLite reads — `asg_edges()` loaded multiple times per ranked pack when anchors / ASG options are on
**Depends on:** CTXPACK-2201 (single root already in hand)

---

## 1. The problem, measured

On a typical ranked pack with ASG anchors / `include_asg_edges` (post-2201):

| Call site | `asg_edges()` |
|-----------|----------------|
| `serialize_from_cached_root` → `attach_asg_anchors` | 1 |
| `serialize_ranked_cached` glue | 1 |

**Before:** **2** identical edge-table reads on the ranked path.  
**After:** **1** when any ASG option is on; **0** when all are off.

---

## 2. The fix

Inside `serialize_ranked_cached` (post-2201 shape):

1. If any of `stream_options.include_asg_anchors`, `rank_options.include_asg_edges`,
   or `rank_options.exempt_semantic_anchors` need edges → **one** `asg_edges()`.
2. Pass the same slice into stream ASG attach + `from_ast` + `rank_symbol_stream_with_asg`.
3. `serialize_from_cached_root` takes `&[CachedAsgEdge]` and does **not** call
   `asg_edges()` itself (`serialize_cached` still fetches when anchors-on alone).

No change to ASG semantics, anchor exemption, or edge_type rules.
Preserves CTXPACK-2100 + CTXPACK-2201 invariants.

---

## 3. Acceptance

- [x] Ranked path issues at most one `asg_edges()` when ASG work is enabled
- [x] When ASG options are all off, zero fetches (same as today)
- [x] Anchor retention / STREAM-303 exemption tests still pass
- [x] Catalog `next_open` → CTXPACK-2203
- [x] LangGraph asserts single-fetch contract (`ctxpack_2202_ok` hard)

## 4. Out of scope

Changing ASG schema, multi-file ASG discovery order, PageRank dense rewrite,
platform comprehend loop, CTXPACK-2203 freeze closeout.
