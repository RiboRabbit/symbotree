# CTXPACK-2502 | Implement Excise / Inject / LCA install planner

**Type:** Ticket (epic CTXPACK-2500)
**Status:** Pending
**Depends on:** CTXPACK-2501 (architecture + before-state + legality matrix)

---

## Intent

Extend `commit_cache_surgical` beyond single-target **Replace** so approved
heals whose edits satisfy L3b (N× disjoint) or L3c (LCA cover) prefer
`install_subtree` (+ `update_source_hash`) over full-file `upsert_parse`.

## Constraints

- Keep F1–F6 upsert fallback; **never abort** an approved heal.
- Preserve single-target Replace path and 2402/2403 after-state currency.
- Preserve CTXPACK-2103 prepare hoist; do not regress merkle order/filter.
- Do **not** remove fidelity reparse in `apply_surgery`.
- DECODER-504 O(1) rollback must remain cache-untouched until commit.
- No MCP / allowlist / pack_context / STREAM-302 changes.
- IN/`COUNT` hardening only if 2501 measured a hot spot (it did not — stay parked).

## Planned shape (from CTXPACK-2501 §2)

| Path | When |
|------|------|
| **N× `install_subtree`** | L3b: disjoint non-overlapping Replace(/ratified Excise/Inject) batch, topo-ordered |
| **One LCA `install_subtree`** | L3c: one LCA covers the batch |
| **Existing Replace surgical** | L3a unchanged |
| **`upsert_parse` fallback** | F1–F6 |

## Acceptance (landed in a later PR)

- [ ] Legal multi-op / Excise / Inject under L3b/L3c record surgical installs
- [ ] Illegal batches still one upsert (F2)
- [ ] Replace-only + Stage-4 pins unchanged
- [ ] LangGraph: harden `ctxpack_2502_ok`; leave 2503 soft
- [ ] Catalog `next_open(23)` → CTXPACK-2503
