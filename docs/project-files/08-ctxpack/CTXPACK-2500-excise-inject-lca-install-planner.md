# CTXPACK-2500 | Excise · Inject · LCA surgical install planner

**Type:** Epic (post–CTXPACK-2400; phase 23)
**Status:** Complete
**Owner role:** Principal Architect
**Depends on:** CTXPACK-2400 Complete (2401→2403), Mode A go/no-go
  (`CTXPACK-phase23-parked-followons-go-nogo.md`)
**Outcomes:** Approved multi-op / Excise / Inject heals prefer surgical
CACHE-201 install (N× disjoint and/or LCA) when L3 holds; F1–F6 upsert
fallback remains; freeze pins from 2403 stay green under new install shapes.
Closed by CTXPACK-2503 (`next_open(23)` → **None**).

> **Scope sentinel:** This epic owns the heal / decoder **commit install
> planner** only (`commit_cache_surgical` legality beyond single-target
> Replace). It is **not** a pack_context / STREAM-302 epic. It does **not**
> reopen CTXPACK-1800..2400, widen public Cloud Run `autonomy-edge`, set
> `SYMBOTREE_ALLOW_TOOLS=all`, change MCP `execute_ast_surgery` schema, or
> weaken SMT Stage-4 Deny → O(1) rollback.
>
> **Product authorization:** Mode A stayed closed until product asked to
> start the next epic. This epic opens under that ask — honesty gate still
> applies: **architecture → implement → freeze**. First ticket is
> measurement, not a planner rewrite.

---

## 1. Verdict (architecture)

**2402 shipped only L3 “single-target Replace.” Multi-intent / Excise /
Inject still pay whole-file `upsert_parse` (F2) — correctness-safe, but the
asymptotic gap remains.**

| Path | Behavior after 2403 | Cost still paid |
|------|---------------------|-----------------|
| Single-target **Replace** (L1–L6) | `install_subtree` + `update_source_hash` | Subtree deletes/inserts only |
| Multi-intent / Excise / Inject / root / F1–F6 | `upsert_parse` fallback | Whole-file rewrite (raw_sql multi-intent deleted=**197**) |
| Stage-4 Deny | `cache_untouched` / ≤5ms | Must stay intact |
| `install_subtree` IN / `COUNT(*)` | Unhardened (O(subtree ids)) | Not a proven win; not DoD |

**Primary win:** approved heals whose edits form an L3-legal installable set
(N× disjoint non-overlapping **or** one LCA covering the batch) stop paying
whole-file CACHE-201 rewrite.

**Steady-state alternative (rejected for this epic):** leave forever on
Replace-surgical + upsert fallback. Product asked to open phase 23; we still
start at measurement.

---

## 2. Ticket plan

| ID | Title | Priority | Status | Intent |
|----|-------|----------|--------|--------|
| **CTXPACK-2501** | Architecture + before-state for Excise / Inject / multi-intent / LCA | 113 | **Implemented** | Measure F2 upsert gap; extend legality; draft freeze; **no rewrite** |
| **CTXPACK-2502** | Implement install planner behind `commit_cache_surgical` | 114 | **Implemented** | Prefer N× or LCA when L3 holds; keep Replace path; F1–F6 fallback |
| **CTXPACK-2503** | Freeze suites + after-state + LangGraph close | 115 | **Implemented** | Prove 2403/2501 pins under new shapes; `next_open(23)` → None |

### Dependencies

```text
CTXPACK-2400 Complete (next_open was None)
        │
        ▼
Mode A go/no-go (product ask → open phase 23)
        │
        ▼
CTXPACK-2501 (architecture + before-state; freeze draft)
        │
        ▼
CTXPACK-2502 (planner implementation)
        │
        ▼
CTXPACK-2503 (freeze proof + catalog close)  ← Complete; next_open(23) None
```

---

## 3. Binding facts carried forward (non-negotiable)

1. **2402 shipped surface:** single-target Replace → surgical; else upsert.
2. **After-state must not regress:** raw_sql Replace install=1 upsert=0
   deleted=56 inserted=42; Stage-4 `cache_untouched` / ≤5ms.
3. **2401 L3:** single | N× disjoint | one LCA — only single is live today.
4. **IN/`COUNT` counterfactual:** IN=3, COUNT=1, ancestors=1 — park unless
   2501 measures a hot spot.
5. **Freeze pins (2403):** fidelity, merkle, DECODER-504, MVCC CAS,
   subtree/topo, 2103 prepare hoist.

---

## 4. Out of scope (do not sneak in)

| Topic | Why parked / forbidden |
|-------|------------------------|
| Reopen CTXPACK-1800..2400 / STREAM-302 / pack_context | Pack-path + 2400 closed |
| MCP schema / public allowlist / `SYMBOTREE_ALLOW_TOOLS=all` | Scope sentinel / R7 |
| IN-list / `COUNT(*)` hardening in same PR as planner | Measurement-gated; not DoD |
| CTXPACK-2600+ | Not invented here |
| Weakening Stage-4 Deny → O(1) rollback | DECODER-504 pin |

---

## 5. Delivery discipline

1. Epic first (this doc + phase **23** in `agents/tickets.yaml`).
2. One ticket per concern; branch `cursor/ctxpack-250N-…-cf18`; PRs **→ main**.
3. Commits name `CTXPACK-250N`. Docs under `docs/project-files/08-ctxpack/`.
4. Architecture → implement → freeze (mirror 2301→2303 / 2401→2403).
5. LangGraph chunk `heal_path_install_planner`: 2501+2502+2503 all hard after
   freeze (`ctxpack_2503_ok` / `freeze_suite_planner_hold`).
6. Never abort an approved heal on install refuse (F1–F6 upsert).
7. Do **not** invent CTXPACK-2600 / phase 24 in the freeze PR.
