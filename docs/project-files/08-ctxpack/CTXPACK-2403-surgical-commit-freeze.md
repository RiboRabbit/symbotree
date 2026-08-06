# CTXPACK-2403 | Surgical heal-path freeze proof + epic close

**Type:** Ticket (epic CTXPACK-2400)
**Status:** Implemented
**Severity of the defect it closes:** Process / honesty — without a freeze gate,
surgical commit could drift fidelity, merkle, DECODER-504 rollback, or MVCC CAS
silently
**Depends on:** CTXPACK-2401, CTXPACK-2402

---

## 1. The problem, measured

2402 changes *how* approved heal commits write CACHE-201 (`commit_cache_surgical`
→ `install_subtree` + `update_source_hash`, with F1–F6 `upsert_parse` fallback).
The only honest closeout is to prove the CTXPACK-2401 §3 freeze pins under that
shipped surgical path and close the epic:

- Fidelity `outside_identical` + span-local diffs
- `verify_merkle` after surgical install
- DECODER-504 O(1) rollback ≤5ms; `cache_untouched` until commit
- MVCC CAS reject / distinct subtree publish
- Subtree surgery + topo DAG lock
- CTXPACK-2103 prepare hoist (no prepare-in-loop regression)
- After-state counters from 2402 still hold
- LangGraph `heal_path_surgery_install` hard-requires 2401+2402+freeze
- Catalog: all phase-22 tickets `implemented`; `next_open(22)` is **None**

---

## 2. The fix

1. Prove freeze suites green under surgical commit (no second rewrite).
2. Pin 2402 after-state currency (install / upsert / delete / Stage-4).
3. Flip LangGraph soft → hard (`ctxpack_2403_ok` / `freeze_suite_surgery_hold`).
4. Catalog: CTXPACK-2401..2403 `implemented`; epic CTXPACK-2400 **Complete**.
5. Do **not** reopen pack_context / STREAM-302, widen allowlists, expand
   Excise/Inject LCA surgical install, harden IN/`COUNT(*)`, or open
   CTXPACK-2500.

---

## 3. Freeze equality contract — **ratified**

CTXPACK-2401 §3 draft is ratified under the shipped single-target **Replace**
surgical commit path. Legal surface is unchanged from 2402 (multi-intent /
Excise / Inject / root → upsert fallback F2/F3).

### After-state currency (from CTXPACK-2402 — still holds)

| Fixture / path | Counter | 2401 before | 2402/2403 after |
|----------------|---------|-------------|-----------------|
| `samples/intent/raw_sql.c` Replace `RawSQLExecution` | `full_upsert_count` | 1 | **0** |
| same | `install_subtree_count` | 0 | **1** |
| same | `nodes_deleted` | 197 | **56** |
| same | `nodes_inserted` | 183 | **42** |
| multi-intent Replace+Inject | commit write | 1 upsert | **1 upsert** (F2) |
| Stage-4 Deny | commit | none | **cache_untouched** / ≤5ms |

Spy: `CacheWriteChurnSnapshot` / `take_last_cache_write_churn`.
Suite: `crates/symbotree-decoder/tests/ctxpack_2402_after_state.rs` (also asserts
`verify_merkle` + `source_hash` refresh on the raw_sql Replace fixture).

### Freeze evidence (2026-08-06)

| Gate / suite | Result |
|--------------|--------|
| `strict_fidelity` (outside_identical / span-local) | **pass** (5/5) |
| `ctxpack_2402_after_state` surgical churn + merkle + source_hash | **pass** (3/3); install=1 upsert=0 deleted=56 inserted=42 |
| `ast_memory_rollback` (DECODER-504 ≤5ms / cache_untouched) | **pass** (4/4) |
| `subtree_surgery` | **pass** (3/3) |
| `topo_dag_lock` | **pass** (8/8) |
| cache `mvcc_concurrency` + `mvcc` unit (CAS / distinct subtree) | **pass** (5+2) |
| cache merkle recompute / tamper detect | **pass** |
| CTXPACK-2103 prepare hoist (no prepare-in-loop regression) | **held** (hoist comment + surgical path uses `install_subtree`) |
| MCP / allowlist / `SYMBOTREE_ALLOW_TOOLS=all` | **unchanged** |
| CTXPACK-2500 opened | **No** |

---

## 4. Acceptance

- [x] Freeze pins green under surgical commit; evidence table above
- [x] `heal_path_surgery_install` `ok` requires 2401+2402+freeze hold
- [x] `catalog.next_open(22)` is `None`; epic CTXPACK-2400 complete
- [x] Session accounting / catalog_status / graph tests expect closed phase-22
- [x] No CTXPACK-2500 / pack_context / STREAM-302 / MCP / allowlist sneak-ins

## 5. Out of scope (parked — not opened)

| Topic | Why parked |
|-------|------------|
| Excise / Inject / LCA multi-install planner | Beyond 2402 legal surface; product must ask |
| Optional IN-list / `COUNT(*)` hardening | Not measured as a win; not DoD |
| CTXPACK-2500+ | New epic only after product asks |
| pack_context / STREAM-302 reopen | Pack-path epics 1800–2300 closed |
| Public Cloud Run allowlist widen | Scope sentinel / R7 |
