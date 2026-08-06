# CTXPACK-2203 | Graph-fuse freeze proof + LangGraph closeout

**Type:** Ticket (epic CTXPACK-2200)
**Status:** Implemented
**Severity of the defect it closes:** Process / honesty — without a freeze gate, graph-fuse could drift STREAM-302 outputs silently
**Depends on:** CTXPACK-2201, CTXPACK-2202

---

## 1. The problem, measured

2201/2202 change *how* the AST and ASG are loaded, not *what* PageRank should
compute. The only honest closeout is to prove the frozen numbers and catalogs
agree:

- STREAM-304 suite / session accounting discipline (as CTXPACK-2003 treated the
  session report)
- CTXPACK-2002 real-repo ratchet holds (aggregate / context_loss / clamp /
  escalation counts within tolerance)
- LangGraph `pack_path_graph_fuse` chunk hard-requires 2201+2202 contracts
- Catalog: all phase-13 tickets `implemented`; `next_open` is **None**

---

## 2. The fix

1. Freeze hold is **by construction** (I/O-only fuse) plus static LangGraph pins:
   damping `0.85`, `MIN_THRESHOLD_PRE_SYMBOLS = 5`, `SEMANTIC_ANCHOR_SCORE`,
   public `pagerank` return type still `HashMap<u64, f64>` (storage densified
   later under CTXPACK-2300/2302; dense freeze ownership moved to
   `pack_path_dense_pagerank` / CTXPACK-2303 — this ticket no longer implies
   "HashMap PageRank forever"), STREAM-304 manifest still **10** fixtures,
   CTXPACK-1802 session report present, `compare_to_baseline` + ratchet
   regression tests present.
2. Flip LangGraph soft flags → hard (`ctxpack_2203_ok` / `freeze_suite_hold`).
3. Catalog: CTXPACK-2201..2203 `implemented`; `next_open` **None**; epic Complete.
4. Did **not** regenerate frozen reports (byte-identical rule as CTXPACK-2003).

### Measured call counts (epic §3 currency)

| Path | Before fuse | After 2201+2202 |
|------|-------------|-----------------|
| `subtree_as_ast` / ranked pack | 2 | **1** |
| `asg_edges()` / ranked pack (ASG on) | 2 (post-2201) / up to 3 | **1** |
| STREAM-302 scores / retained sets | reference | **unchanged** |

---

## 3. Acceptance

- [x] STREAM-304 / ratchet evidence pinned in `pack_path_graph_fuse` (no unexplained drift)
- [x] `pack_path_graph_fuse` `ok` requires 2201+2202+freeze hold
- [x] `catalog.next_open()` is `None`; epic CTXPACK-2200 complete
- [x] Session accounting / catalog_status tests expect closed catalog again
- [x] No PageRank algorithm change sneaks in under “cleanup”

## 4. Out of scope

Opening CTXPACK-2300 / 2400; MCP surface changes; rewriting 2100 tickets.
