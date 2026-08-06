# CTXPACK-2503 | Install-planner freeze proof + epic close

**Type:** Ticket (epic CTXPACK-2500)
**Status:** Implemented
**Severity of the defect it closes:** Process / honesty — without a freeze gate,
the multi-shape install planner could drift fidelity, merkle, DECODER-504
rollback, or MVCC CAS under L3a/L3b/L3c / nested Excise silently
**Depends on:** CTXPACK-2501, CTXPACK-2502

---

## 1. The problem, measured

2502 extends *how* approved heal commits write CACHE-201
(`commit_cache_surgical` → L3a Replace / L3b N× / L3c LCA / nested Excise
parent-install, with F1–F6 `upsert_parse` fallback). The only honest closeout
is to prove the CTXPACK-2501 §3 freeze pins under those shipped shapes and
close the epic:

- Fidelity `outside_identical` + span-local diffs
- `verify_merkle` after L3a / L3b / L3c / nested Excise installs
- DECODER-504 O(1) rollback ≤5ms; `cache_untouched` until commit
- MVCC CAS reject / distinct subtree publish
- Subtree surgery + topo DAG lock
- CTXPACK-2103 prepare hoist (no prepare-in-loop regression)
- After-state counters from 2502 still hold (Replace control + new shapes)
- LangGraph `heal_path_install_planner` hard-requires 2501+2502+freeze
- Catalog: all phase-23 tickets `implemented`; `next_open(23)` is **None**

---

## 2. The fix

1. Prove freeze suites green under L3a / L3b / L3c / nested Excise (no second
   planner rewrite).
2. Pin 2502 after-state currency (install / upsert / delete / Stage-4 / F2).
3. Flip LangGraph soft → hard (`ctxpack_2503_ok` / `freeze_suite_planner_hold`).
4. Catalog: CTXPACK-2501..2503 `implemented`; epic CTXPACK-2500 **Complete**.
5. Do **not** reopen pack_context / STREAM-302, widen allowlists, harden
   IN/`COUNT(*)`, ratify root-level install (F3), or invent CTXPACK-2600.

---

## 3. Freeze equality contract — **ratified**

CTXPACK-2501 §3 draft is ratified under the shipped multi-shape surgical
install planner. Legal surface is unchanged from 2502:

| Shape | Commit path |
|-------|-------------|
| L3a single-target Replace | surgical `install_subtree` |
| L3b N× disjoint Replace | N× surgical installs |
| L3c LCA cover | one LCA `install_subtree` |
| Nested Excise (non-root parent) | parent `install_subtree` |
| Root-parent Excise/Inject / root LCA / non-containment overlap | **F2 upsert** (documented remainder; never abort) |
| Stage-4 Deny | `cache_untouched` / ≤5ms |

### After-state currency (from CTXPACK-2502 — still holds)

| Fixture / path | Counter | Value |
|----------------|---------|-------|
| `samples/intent/raw_sql.c` Replace `RawSQLExecution` (L3a) | `install_subtree_count` / `full_upsert_count` / deleted / inserted | **1 / 0 / 56 / 42** |
| N× disjoint Replace (RawSQLExecution + execute_sql) (L3b) | install / upsert / deleted / inserted | **2 / 0 / 85 / 64** |
| Nested Excise under RawSQLExecution | install / upsert | **≥1 / 0** |
| L3c Replace parent + nested Excise | install / upsert / deleted / inserted | **1 / 0 / 56 / 42** |
| Replace+Inject file-scope (root parent) | upsert / install | **1 / 0** (F2) |
| Root Excise `execute_sql` | upsert / install | **1 / 0** (F2/F3) |
| Stage-4 Deny | commit | **none** (`cache_untouched`) |

Spy: `CacheWriteChurnSnapshot` / `take_last_cache_write_churn`.
Suite: `crates/symbotree-decoder/tests/ctxpack_2502_after_state.rs` (also asserts
`verify_merkle` on L3a/L3b/L3c/nested Excise surgical paths). No separate
`ctxpack_2503_freeze.rs` — 2502 after-state already pins freeze currency.

### Remaining F2 surfaces (document only — do **not** “fix” via root install)

1. Root-parent Excise / Inject (translation-unit children).
2. Mixed batches whose LCA is the file root (e.g. Replace+Inject siblings).
3. Non-containment span overlap between install roots.

These stay on F1–F6 upsert fallback. Never abort an approved heal. Root-level
install (F3) is **not** ratified in this ticket.

### Freeze evidence (2026-08-06)

| Gate / suite | Result |
|--------------|--------|
| `strict_fidelity` (outside_identical / span-local) | **pass** (5/5) |
| `ctxpack_2502_after_state` L3a/L3b/L3c/nested Excise + F2 + Stage-4 + merkle | **pass** (7/7); L3a install=1 upsert=0 deleted=56 inserted=42; L3b install=2 upsert=0 deleted=85 inserted=64; L3c install=1 upsert=0 deleted=56 inserted=42 |
| `ast_memory_rollback` (DECODER-504 ≤5ms / cache_untouched) | **pass** (4/4) |
| `subtree_surgery` | **pass** (3/3) |
| `topo_dag_lock` | **pass** (8/8) |
| cache `mvcc_concurrency` + `mvcc` unit (CAS / distinct subtree) | **pass** (5+2) |
| cache merkle recompute / tamper detect | **pass** |
| CTXPACK-2103 prepare hoist (no prepare-in-loop regression) | **held** (`crates/symbotree-cache/src/lib.rs` hoist comment; planner uses `install_subtree`) |
| MCP / allowlist / `SYMBOTREE_ALLOW_TOOLS=all` | **unchanged** |
| CTXPACK-2600 invented | **No** |
| Root-level install (F3) ratified | **No** |

---

## 4. Acceptance

- [x] Freeze pins green under L3a/L3b/L3c/nested Excise; evidence table above
- [x] `heal_path_install_planner` `ok` requires 2501+2502+freeze hold
- [x] `catalog.next_open(23)` is `None`; epic CTXPACK-2500 complete
- [x] Session accounting / catalog_status / graph tests expect closed phase-23
- [x] No CTXPACK-2600 / pack_context / STREAM-302 / MCP / allowlist sneak-ins
- [x] Remaining F2 surfaces documented; root install not ratified

## 5. Out of scope (parked — not opened)

| Topic | Why parked |
|-------|------------|
| Root-level install (F3) ratification | Remaining F2; never abort → upsert |
| Optional IN-list / `COUNT(*)` hardening | Not measured as a win; not DoD |
| CTXPACK-2600+ / phase 24 | Explicitly forbidden; product must ask |
| pack_context / STREAM-302 reopen | Pack-path epics 1800–2300 closed |
| Public Cloud Run allowlist widen | Scope sentinel / R7 |
