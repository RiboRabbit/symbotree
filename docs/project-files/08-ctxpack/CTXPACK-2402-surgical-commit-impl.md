# CTXPACK-2402 | Implement surgical cache commit

**Type:** Ticket (epic CTXPACK-2400)
**Status:** Implemented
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

## Shipped shape

`SurgeryWorkspace::commit` → `commit_cache_surgical` helper:

| Path | When |
|------|------|
| **`install_subtree` + `update_source_hash` (L6)** | Single-target **Replace**, baseline `node_id` resolvable, non-root parent (L1–L6). Post-surgery subtree located by replacement span; ids remapped so install root matches the *pre-edit* cached `node_id`. |
| **`upsert_parse` fallback** | F1–F6: multi-intent, Excise/Inject, missing/ambiguous target, root install (F3), span locate failure, install precondition error. **Never aborts an approved heal.** |

`install_subtree` internals (string-built `IN (...)` deletes, `COUNT(*)`) left
unhardened — not measured as a win in this ticket.

## After-state counters (vs CTXPACK-2401 before-state)

Spy: `symbotree_cache::{CacheWriteChurnSnapshot, take_last_cache_write_churn}`.
Tests: `crates/symbotree-decoder/tests/ctxpack_2402_after_state.rs`.

| Fixture / path | Counter | Before (2401) | After (2402) |
|----------------|---------|---------------|--------------|
| `samples/intent/raw_sql.c` Replace `RawSQLExecution` heal commit | `full_upsert_count` | **1** | **0** |
| same | `install_subtree_count` | **0** | **≥1** (measured **1**) |
| same | `nodes_deleted` | **197** (whole file) | **56** (subtree) |
| same | `nodes_inserted` | **183** (whole post-surgery tree) | **42** (new subtree) |
| same | surgical candidate nodes | **56** | **56** (unchanged) |
| raw_sql multi-intent (Replace + Inject) | commit write | 1 full upsert | **1 full upsert** (documented F2 fallback; not N× install) |
| Stage-4 Deny on `rollback_cascade.c` | commit upsert | none (`cache_untouched`) | **unchanged** |

## Acceptance

- [x] Legal single-target commits record `install_subtree_count ≥ 1` and
      `full_upsert_count = 0` on the 2401 fixtures.
- [x] Fallback to `upsert_parse` when legality matrix says so (multi-intent tested).
- [x] L6 `files.source_hash` refreshed after surgical install.
- [x] LangGraph: harden `ctxpack_2402_ok`; leave 2403 soft.
- [x] Catalog `next_open(22)` → CTXPACK-2403.
- [x] No MCP / allowlist / pack_context / STREAM-302 / fidelity-reparse /
      Stage-4 rollback changes.
