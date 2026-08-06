# CTXPACK-2502 | Implement Excise / Inject / LCA install planner

**Type:** Ticket (epic CTXPACK-2500)
**Status:** Implemented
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

## Landed shape (from CTXPACK-2501 §2)

| Path | When |
|------|------|
| **N× `install_subtree`** | L3b: disjoint non-overlapping Replace(/ratified Excise/Inject) batch, topo-ordered |
| **One LCA `install_subtree`** | L3c: one LCA covers the batch |
| **Existing Replace surgical** | L3a unchanged (single-target Replace) |
| **`upsert_parse` fallback** | F1–F6 |

### Excise / Inject

- **Nested Excise/Inject** (non-root parent) → parent `install_subtree`.
- **Root-parent Excise/Inject** (file-scope function) → still **F3 → F2 upsert**
  (documented remainder for 2503; never abort).

### After-state currency (`ctxpack_2502_after_state.rs`)

| Fixture / path | Counter | Value |
|----------------|---------|-------|
| raw_sql Replace control | install / upsert / deleted / inserted | **1 / 0 / 56 / 42** |
| N× disjoint Replace (RawSQLExecution + execute_sql) | install / upsert | **≥2 / 0** |
| Nested Excise (expression_statement under RawSQLExecution) | install / upsert | **≥1 / 0** |
| L3c Replace parent + nested Excise | install / upsert | **≥1 / 0** |
| Replace+Inject file-scope (root parent) | upsert / install | **1 / 0** (F2) |
| Root Excise `execute_sql` | upsert / install | **1 / 0** (F2/F3) |
| Stage-4 Deny | commit | **none** (`cache_untouched`) |

## Acceptance

- [x] Legal multi-op / Excise / Inject under L3b/L3c record surgical installs
- [x] Illegal batches still one upsert (F2)
- [x] Replace-only + Stage-4 pins unchanged
- [x] LangGraph: harden `ctxpack_2502_ok`; leave 2503 soft
- [x] Catalog `next_open(23)` → CTXPACK-2503

## Remaining F2 surfaces (documented in CTXPACK-2503; not closed via root install)

1. Root-parent Excise / Inject (translation-unit children).
2. Mixed batches whose LCA is the file root (e.g. Replace+Inject siblings).
3. Non-containment span overlap between install roots.

Full freeze ratification (fidelity/merkle/MVCC suite hold under all new shapes)
landed in **CTXPACK-2503** — epic CTXPACK-2500 Complete; `next_open(23)` None.
