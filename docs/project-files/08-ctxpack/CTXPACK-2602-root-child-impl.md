# CTXPACK-2602 | Implement root-child (L3d/L3e) surgical install

**Type:** Ticket (epic CTXPACK-2600)
**Status:** Pending
**Depends on:** CTXPACK-2601 (architecture + before-state + L3d/L3e legality)

---

## Intent

Extend `commit_cache_surgical` so root-parent Excise/Inject and depth-1 sibling
batches prefer surgical CACHE-201 install via L3d/L3e instead of F3→upsert.

## Constraints

- Keep F1–F6 upsert fallback; **never abort** an approved heal.
- Preserve L3a/L3b/L3c + nested Excise and 2503 after-state currency.
- Prefer root-*child* attach/detach; do **not** make whole-file root install DoD.
- Preserve CTXPACK-2103 prepare hoist; merkle/`source_hash` order.
- Do **not** remove fidelity reparse; do not weaken DECODER-504.
- No MCP / allowlist / pack_context / STREAM-302 / IN-COUNT changes.

## Planned shape (from CTXPACK-2601 §2)

| Path | When |
|------|------|
| **L3d detach/attach** | Excise/Inject whose parent is file root |
| **L3e N× depth-1** | Disjoint TU-child install roots |
| **Existing L3a–L3c** | Unchanged |
| **`upsert_parse` fallback** | F1–F6 / R3 |

## Acceptance (landed in a later PR)

- [ ] R1 root Excise/Inject surgical (upsert=0)
- [ ] R2 Replace+Inject TU siblings surgical
- [ ] R3 still upsert or documented split
- [ ] 2503 L3a/L3b/L3c/Stage-4 pins unchanged
- [ ] LangGraph: harden `ctxpack_2602_ok`; leave 2603 soft
- [ ] Catalog `next_open(24)` → CTXPACK-2603
