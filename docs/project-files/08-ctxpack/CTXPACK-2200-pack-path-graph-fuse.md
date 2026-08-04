# CTXPACK-2200 | Pack-path graph fuse / single AST materialization

**Type:** Epic (post–CTXPACK-2100)
**Status:** Open (CTXPACK-2201 → CTXPACK-2202 → CTXPACK-2203)
**Owner role:** Principal Architect
**Depends on:** CTXPACK-2100 complete (2101 single ranked serialize, 2102 masked warm skip, 2103 ancestor prepare hoist), CTXPACK-1801 (`pack_context`), STREAM-301..304, CACHE-201
**Outcomes:** `serialize_ranked_cached` stops paying for a second SQLite AST materialization and redundant ASG edge loads on every ranked pack — without changing STREAM-302 PageRank math, percentile cutoff, anchors, MCP surface, or public allowlists.

> **Scope sentinel:** This epic removes *duplicate AST / ASG I/O* on the
> existing ranked serialize path. It does **not** change STREAM-302 PageRank
> damping, iterations, `SEMANTIC_ANCHOR_SCORE`, percentile math, or the
> symbol-count floor (CTXPACK-2003). It does **not** dense-rewrite PageRank
> HashMaps. It does **not** touch surgery / decoder / Z3 / BMC. It does **not**
> use `refresh_parse_with` as a pack fast path. It does **not** add an MCP tool,
> server, or gateway. It does **not** widen the public Cloud Run
> `autonomy-edge` allowlist or set `SYMBOTREE_ALLOW_TOOLS=all`.

---

## 1. Verdict (architecture)

**CTXPACK-2100 removed wasted stream walks, warm parse/upsert, and SQL prepare
churn. The ranked pack path still materializes the same AST twice.**

Today `serialize_ranked_cached` does:

1. `serialize_cached` → `AstCache::subtree_as_ast` + stream walk
2. `StructuralGraph::from_cache` → **`subtree_as_ast` again** + `collect_ast`

That is two recursive CTE assemblies and two tree walks of the same root per
ranked pack (and CTXPACK-1904 can multiply attempts). ASG edges are also fetched
more than once on the ranked path (`serialize_cached` anchors, ranked glue,
`from_cache`).

Graph-fuse is the correct next epic because:

- It is **pure I/O / materialization**, not ranking math — freeze suites should
  hold byte-for-byte if the shared root is identical.
- It compounds with 2101 (one ranked call) and 2102 (warm skip): warm packs still
  pay the double materialization on every threshold attempt.
- Dense PageRank and surgery remain higher-risk / different owners — park them
  as **CTXPACK-2300** / **CTXPACK-2400** (not opened here).

---

## 2. Ticket plan

| ID | Title | Priority | Status | Intent |
|----|-------|----------|--------|--------|
| **CTXPACK-2201** | Single AST materialization in `serialize_ranked_cached` | 81 | Implemented on its PR | Load root once; `serialize_ast` + `from_ast`; keep `from_cache` for other callers |
| **CTXPACK-2202** | Single ASG edge fetch on ranked path | 82 | Follows 2201 | Fetch `asg_edges` once; thread into serialize + rank |
| **CTXPACK-2203** | Freeze-suite proof + LangGraph closeout | 83 | Follows 2202 | STREAM-304 / 2002 ratchet hold; hard `pack_path_graph_fuse` chunk; `next_open` None |

### Dependencies

```text
CTXPACK-2100 (complete; next_open was None)
        │
        ▼
CTXPACK-2201 (single subtree_as_ast per ranked pack)
        │
        ▼
CTXPACK-2202 (single asg_edges fetch)
        │
        ▼
CTXPACK-2203 (freeze proof + catalog close)
```

---

## 3. Measured before / after (call counts — acceptance currency)

| Path | Before | After |
|------|--------|-------|
| `subtree_as_ast` per `serialize_ranked_cached` | **2** | **1** |
| Tree walks of root (stream + graph collect) | 2 separate loads | 1 load, 2 in-memory walks of the **same** `AstNode` |
| `asg_edges()` on ranked path (typical anchors-on) | up to **3** | **1** |
| STREAM-302 scores / retained sets | reference | **unchanged** (freeze / ratchet) |

Prefer call-count counters or a thin test spy over vibes. Wall-clock is
supporting evidence only.

---

## 4. Out of scope (parked — do not sneak in)

| Future epic | Topic | Why parked |
|-------------|-------|------------|
| **CTXPACK-2300** | Dense PageRank (HashMap→Vec / adjacency arrays) | Touches STREAM-302 numerics; FP cutoff risk; needs its own freeze gates |
| **CTXPACK-2400** | Surgery / `install_subtree` beyond prepare hoist | Different hot path; heal-loop owners |

Also out: `refresh_parse_with` pack fast path, MCP allowlist widen, reopening
1800/1900/2000/2100 completed tickets.

---

## 5. Delivery discipline (non-negotiable)

Same as CTXPACK-2000 / 2100:

1. Epic first (this doc + phase 13 in `agents/tickets.yaml`).
2. One ticket per concern; branch `cursor/ctxpack-220N-…-1435`; PRs **→ main**.
3. Commit messages name the ticket id.
4. Per ticket: markdown, catalog entry, LangGraph chunk assertions, tests.
5. `catalog.next_open()` advances 2201 → 2202 → 2203 → None.
