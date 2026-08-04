# CTXPACK-2201 | Single AST materialization in `serialize_ranked_cached`

**Type:** Ticket (epic CTXPACK-2200)
**Status:** Implemented
**Severity of the defect it closes:** Medium–high latency on every ranked pack — a second SQLite `subtree_as_ast` (recursive CTE) with no unique information once the root is already in memory
**Depends on:** CTXPACK-2100 complete, CTXPACK-2101 (`serialize_ranked_cached` is the sole pack walk), STREAM-302 `StructuralGraph::from_ast` / `from_cache`

---

## 1. The problem, measured

`serialize_ranked_cached` today:

```text
serialize_cached
  └─ subtree_as_ast(path, root_id)     # load #1
  └─ serialize_ast(root, …)

StructuralGraph::from_cache
  └─ subtree_as_ast(path, root_id)     # load #2 — identical root
  └─ from_ast(root, …)
```

Call count: **`subtree_as_ast` = 2 per ranked pack**. Under CTXPACK-1904 the
ladder multiplies attempts. Warm skip (2102) does not help here — the cache hit
still rebuilds the tree twice for rank.

`serialize_ranked_ast` already shares one in-memory root. The cache path must
match that shape.

---

## 2. The fix

In `serialize_ranked_cached` only:

1. Resolve `root_id` / `language` once.
2. `let root = cache.subtree_as_ast(...)?` **once**.
3. `serialize_ast(&root, …)` (respect existing `StreamOptions`, including ASG
   anchor attach — may still call `asg_edges` here until CTXPACK-2202).
4. `StructuralGraph::from_ast(&root, …)` — **do not** call `from_cache`.
5. `rank_symbol_stream_with_asg` unchanged.

Keep `StructuralGraph::from_cache` public for other callers (CLI, tests, surgery
adjuncts). Do **not** change PageRank, percentile, floor, or `pre_had_*`.

---

## 3. Acceptance

- [x] `serialize_ranked_cached` performs exactly one `subtree_as_ast` (test spy,
      counter, or structural assert that `from_cache` is not called from this
      function)
- [x] Ranked stream scores / retained symbol sets match pre-change on STREAM-304
      fixtures (or documented equivalent equality test)
- [x] `pre_had_*`, floor, escalation contracts unchanged
- [x] `from_cache` still exists and its unit tests pass
- [x] No MCP / allowlist / platform warm-skip changes
- [x] Ticket docs + catalog `status: implemented`; `next_open` → CTXPACK-2202
- [x] LangGraph soft→partial: assert single-materialization contract for 2201

## 4. Out of scope

ASG fetch dedupe (CTXPACK-2202), freeze-suite closeout (CTXPACK-2203), dense
PageRank (CTXPACK-2300), surgery path (CTXPACK-2400).
