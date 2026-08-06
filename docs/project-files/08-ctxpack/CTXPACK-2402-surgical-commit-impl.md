# CTXPACK-2402 | Implement surgical cache commit

**Type:** Ticket (epic CTXPACK-2400)
**Status:** Pending
**Depends on:** CTXPACK-2401 (architecture + before-state + legality matrix)

---

## Intent

On approved heal / decoder commit, prefer surgical CACHE-201 update
(`AstCache::install_subtree` / narrowly scoped refresh) over full-file
`upsert_parse`, per the CTXPACK-2401 legality matrix.

## Constraints

- Keep public APIs stable unless 2401 narrowly ratifies a change.
- Preserve CTXPACK-2103 prepare hoist; do not regress merkle order/filter.
- Optionally harden string-built `IN` lists / redundant `COUNT(*)` only if
  measured.
- Do **not** remove fidelity reparse in `apply_surgery`.
- DECODER-504 O(1) rollback must remain cache-untouched until commit.
- No MCP / allowlist / pack_context / STREAM-302 changes.

## Acceptance (summary)

- Legal single-target commits record `install_subtree_count ≥ 1` and
  `full_upsert_count = 0` on the 2401 fixtures.
- Fallback to `upsert_parse` when legality matrix says so.
- LangGraph: harden `ctxpack_2402_ok`; leave 2403 soft.
