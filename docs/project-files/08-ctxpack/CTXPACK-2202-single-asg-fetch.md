# CTXPACK-2202 | Single ASG edge fetch on ranked path

**Type:** Ticket (epic CTXPACK-2200)
**Status:** Pending (lands after CTXPACK-2201)
**Severity of the defect it closes:** Low–medium redundant SQLite reads — `asg_edges()` loaded multiple times per ranked pack when anchors / ASG options are on
**Depends on:** CTXPACK-2201 (single root already in hand)

---

## 1. The problem, measured

On a typical ranked pack with ASG anchors / `include_asg_edges`:

| Call site | `asg_edges()` |
|-----------|----------------|
| `serialize_cached` → `attach_asg_anchors` | 1 |
| `serialize_ranked_cached` glue | 1 |
| `StructuralGraph::from_cache` (pre-2201) / ranked path | 1 |

Up to **three** identical edge-table reads. After 2201, `from_cache` is gone from
this path, but serialize + ranked glue can still double-fetch.

---

## 2. The fix

Inside `serialize_ranked_cached` (post-2201 shape):

1. If any of `stream_options.include_asg_anchors`, `rank_options.include_asg_edges`,
   or `rank_options.exempt_semantic_anchors` need edges → **one** `asg_edges()`.
2. Pass the same slice into stream ASG attach + `from_ast` + `rank_symbol_stream_with_asg`.
3. Prefer a small internal helper over widening public APIs; if
   `serialize_ast` / attach needs edges, thread `asg_edges: &[CachedAsgEdge]`
   rather than re-querying.

No change to ASG semantics, anchor exemption, or edge_type rules.

---

## 3. Acceptance

- [ ] Ranked path issues at most one `asg_edges()` when ASG work is enabled
- [ ] When ASG options are all off, zero fetches (same as today)
- [ ] Anchor retention / STREAM-303 exemption tests still pass
- [ ] Catalog `next_open` → CTXPACK-2203
- [ ] LangGraph asserts single-fetch contract

## 4. Out of scope

Changing ASG schema, multi-file ASG discovery order, PageRank dense rewrite,
platform comprehend loop.
