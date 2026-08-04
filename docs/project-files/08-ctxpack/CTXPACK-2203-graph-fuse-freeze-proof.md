# CTXPACK-2203 | Graph-fuse freeze proof + LangGraph closeout

**Type:** Ticket (epic CTXPACK-2200)
**Status:** Pending (lands after CTXPACK-2202)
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

1. Re-run (or CI-prove) freeze / ratchet evidence; record before/after in this
   doc and epic §3 if wall-clock was collected.
2. Flip LangGraph soft flags → hard; soft-fail catalog entries for 2201–2203
   removed.
3. Update epic status to Complete; planner / `PACK_CONTEXT_TICKETS` already list
   2201–2203.
4. Do **not** regenerate frozen reports unless byte-identical or an explicit
   documented exception (same rule as CTXPACK-2003).

---

## 3. Acceptance

- [ ] STREAM-304 / ratchet evidence attached or CI-green with no unexplained drift
- [ ] `pack_path_graph_fuse` `ok` requires 2201+2202 contracts
- [ ] `catalog.next_open()` is `None`; epic CTXPACK-2200 complete
- [ ] Session accounting / catalog_status tests expect closed catalog again
- [ ] No PageRank algorithm change sneaks in under “cleanup”

## 4. Out of scope

Opening CTXPACK-2300 / 2400; MCP surface changes; rewriting 2100 tickets.
