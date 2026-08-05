# CTXPACK-2303 | Dense PageRank freeze proof + LangGraph closeout

**Type:** Ticket (epic CTXPACK-2300)
**Status:** Pending
**Severity of the defect it closes:** Process / honesty — without a freeze gate, dense PageRank could drift STREAM-302 retained sets silently
**Depends on:** CTXPACK-2301, CTXPACK-2302

---

## 1. The problem, measured

2302 changes *how* scores are stored and iterated, which can change FP
accumulation order. The only honest closeout is to prove frozen numbers and
catalogs agree with the 2301 contract:

- STREAM-304 suite / session accounting discipline
- CTXPACK-2002 real-repo ratchet holds
- Retained symbol sets bit-identical **or** explicitly ratified equal under the
  drafted contract
- LangGraph `pack_path_dense_pagerank` hard-requires 2301+2302+freeze
- Catalog: all phase-21 tickets `implemented`; `next_open(21)` is **None**

---

## 2. The fix

1. Prove freeze hold (scores / retained sets) per 2301 contract; pin damping
   `0.85`, `MIN_THRESHOLD_PRE_SYMBOLS = 5`, `SEMANTIC_ANCHOR_SCORE`, STREAM-304
   manifest still **10** fixtures, CTXPACK-2002 ratchet tests present.
2. Flip LangGraph soft flags → hard (`ctxpack_2303_ok` / dense freeze hold).
3. Update CTXPACK-2203's historical "HashMap PageRank retained" pin so it no
   longer blocks the densified implementation (freeze moves to this chunk).
4. Catalog: CTXPACK-2301..2303 `implemented`; epic Complete.
5. Do **not** regenerate frozen reports unless the ratified contract requires a
   documented, reviewed update.

---

## 3. Acceptance

- [ ] STREAM-304 / ratchet / retained-set evidence pinned in
      `pack_path_dense_pagerank`
- [ ] `pack_path_dense_pagerank` `ok` requires 2301+2302+freeze hold
- [ ] `catalog.next_open(21)` is `None`; epic CTXPACK-2300 complete
- [ ] Session accounting / catalog_status tests expect closed phase-21 catalog
- [ ] No CTXPACK-2400 / MCP / allowlist sneak-ins

## 4. Out of scope

Opening CTXPACK-2400; MCP surface changes; reopening 2100/2200 tickets.
