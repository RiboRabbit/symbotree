# CTXPACK-2603 | Root-child install freeze proof + epic close

**Type:** Ticket (epic CTXPACK-2600)
**Status:** Implemented
**Severity of the defect it closes:** Process / honesty — without a freeze gate,
L3d/L3e root-child install could drift fidelity, merkle, DECODER-504 rollback,
or MVCC CAS silently after CTXPACK-2602
**Depends on:** CTXPACK-2601, CTXPACK-2602

---

## 1. The problem, measured

2602 extends *how* approved heal commits write CACHE-201
(`commit_cache_surgical` → L3d root-child detach/attach + L3e depth-1 sibling
N×, with F1–F6 `upsert_parse` fallback). The only honest closeout is to prove
the CTXPACK-2601 §3 freeze pins under those shipped shapes and close the epic:

- Fidelity `outside_identical` + span-local diffs
- `verify_merkle` after L3d / L3e installs
- DECODER-504 O(1) rollback ≤5ms; `cache_untouched` until commit
- MVCC CAS reject / distinct subtree publish
- Subtree surgery + topo DAG lock
- CTXPACK-2103 prepare hoist (no prepare-in-loop regression)
- After-state counters from 2602 still hold (R1/R2 surgical; R3 F2 refuse)
- 2503 L3a/L3b/L3c/nested Excise currency still holds
- LangGraph `heal_path_root_child_install` hard-requires 2601+2602+freeze
- Catalog: all phase-24 tickets `implemented`; `next_open(24)` is **None**

---

## 2. The fix

1. Prove freeze suites green under L3d/L3e (+ 2503 shapes) — **no** planner rewrite.
2. Pin 2602 after-state currency (R1/R2/R3 + L3a/L3b/L3c + Stage-4).
3. Flip LangGraph soft → hard (`ctxpack_2603_ok` / `freeze_suite_root_child_hold`).
4. Catalog: CTXPACK-2601..2603 `implemented`; epic CTXPACK-2600 **Complete**.
5. Do **not** reopen pack_context / STREAM-302, widen allowlists, harden
   IN/`COUNT(*)`, ratify naive whole-file root install as DoD, or invent
   CTXPACK-2700.

---

## 3. Freeze equality contract — **ratified**

CTXPACK-2601 §3 draft is ratified under the shipped L3d/L3e root-child surgical
install planner. Legal surface is unchanged from 2602:

| Shape | Commit path |
|-------|-------------|
| L3a single-target Replace | surgical `install_subtree` |
| L3b N× disjoint Replace | N× surgical installs |
| L3c LCA cover | one LCA `install_subtree` |
| Nested Excise (non-root parent) | parent `install_subtree` |
| **L3d** root-child Excise/Inject | `detach_subtree` / `attach_subtree` |
| **L3e** depth-1 sibling N× | N× surgical (falls out of L3b ordering) |
| Non-containment span overlap (R3) | **F2 upsert refuse** (documented; never abort) |
| Stage-4 Deny | `cache_untouched` / ≤5ms |
| Naive whole-file root install | **Rejected as DoD** (≈ upsert churn) |

### After-state currency (from CTXPACK-2602 — still holds)

| Fixture / path | Counter | Value |
|----------------|---------|-------|
| R1 root Excise `execute_sql` (L3d detach) | install / upsert / deleted / inserted | **1 / 0 / 29 / 0** |
| R2 Replace+Inject TU siblings (L3e) | install / upsert / deleted / inserted | **2 / 0 / 56 / 76** |
| R3 non-containment span overlap | | F2 upsert refuse string present |
| L3a Replace `RawSQLExecution` | install / upsert / deleted / inserted | **1 / 0 / 56 / 42** |
| L3b N× disjoint Replace | install / upsert / deleted / inserted | **2 / 0 / 85 / 64** |
| Nested Excise / L3c | install / upsert | **≥1 / 0** (L3c **1 / 0 / 56 / 42**) |
| Stage-4 Deny | commit | **none** (`cache_untouched` / ≤5ms) |

Spy: `CacheWriteChurnSnapshot` / `take_last_cache_write_churn`.
Suite: `crates/symbotree-decoder/tests/ctxpack_2603_freeze.rs` (also
`ctxpack_2602_after_state.rs`). Asserts `verify_merkle` + `outside_identical`
on surgical paths.

### Freeze evidence (2026-08-06)

| Gate / suite | Result |
|--------------|--------|
| `strict_fidelity` (outside_identical / span-local) | **pass** (5/5) |
| `ctxpack_2603_freeze` R1/R2/R3 + L3a/L3b/L3c + Stage-4 + merkle | **pass** (8/8); R1 install=1 upsert=0 deleted=29 inserted=0; R2 install=2 upsert=0 deleted=56 inserted=76; L3a 1/0/56/42; L3b 2/0/85/64 |
| `ctxpack_2602_after_state` (currency twin) | **pass** (7/7) |
| `ctxpack_2502_after_state` (2503 shapes under L3d/L3e) | **pass** (7/7) |
| `ast_memory_rollback` (DECODER-504 ≤5ms / cache_untouched) | **pass** (4/4) |
| `subtree_surgery` | **pass** (3/3) |
| `topo_dag_lock` | **pass** (8/8) |
| cache `mvcc_concurrency` + `mvcc` unit (CAS / distinct subtree) | **pass** (5+2) |
| CTXPACK-2103 prepare hoist (no prepare-in-loop regression) | **held** (`crates/symbotree-cache/src/lib.rs` hoist comment; planner uses L3d/L3e) |
| MCP / allowlist / `SYMBOTREE_ALLOW_TOOLS=all` | **unchanged** |
| CTXPACK-2700 invented | **No** |
| Naive whole-file root install (F3') ratified as DoD | **No** |

---

## 4. Acceptance

- [x] Freeze pins green under L3d/L3e (+ 2503 shapes); evidence table above
- [x] `heal_path_root_child_install` `ok` requires 2601+2602+freeze hold
- [x] `catalog.next_open(24)` is `None`; epic CTXPACK-2600 complete
- [x] Session accounting / catalog_status / graph tests expect closed phase-24
- [x] No CTXPACK-2700 / pack_context / STREAM-302 / MCP / allowlist sneak-ins
- [x] R3 F2 refuse held; naive whole-file root install not ratified as DoD

## 5. Out of scope (parked — not opened)

| Topic | Why parked |
|-------|------------|
| Naive whole-file root install as DoD | Architect reject; ≈ upsert churn |
| Optional IN-list / `COUNT(*)` hardening | Not measured as a win; not DoD |
| CTXPACK-2700+ / phase 25 | Explicitly forbidden; product must ask |
| pack_context / STREAM-302 reopen | Pack-path epics 1800–2300 closed |
| Public Cloud Run allowlist widen | Scope sentinel / R7 |
| Planner rewrite of `commit_cache_surgical` | Freeze-only unless real regression |
