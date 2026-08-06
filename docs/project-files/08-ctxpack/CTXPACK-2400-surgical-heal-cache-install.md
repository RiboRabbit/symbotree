# CTXPACK-2400 | Surgical heal-path cache install (`upsert_parse` → `install_subtree`)

**Type:** Epic (post–CTXPACK-2300; phase 22)
**Status:** Complete
**Owner role:** Principal Architect
**Depends on:** CTXPACK-2300 Complete, CTXPACK-2103 ancestor prepare hoist, DECODER-501..504, CACHE-201 / CACHE-204 MVCC `install_subtree`
**Outcomes:** Successful decoder / heal commits update CACHE-201 surgically for local AST edits; prepare-hoist gains are preserved; fidelity, merkle, DECODER-504 rollback, and MVCC CAS stay proven.

> **Scope sentinel:** This epic owns the heal / decoder **commit** path
> (`SurgeryWorkspace::commit` ↔ CACHE-201 install). It is **not** another
> `pack_context` epic. It does **not** reopen CTXPACK-1800..2300, change
> STREAM-302 PageRank / ranked pack I/O, widen public Cloud Run
> `autonomy-edge`, set `SYMBOTREE_ALLOW_TOOLS=all`, or add MCP tools by
> default. It does **not** weaken SMT Stage-4 Deny → O(1) rollback.

---

## 1. Verdict (architecture)

**Pack-path work (2100→2300) is closed. The honesty gap is on the heal write
path: local AST surgery still pays a whole-file CACHE-201 rewrite.**

| Path | Behavior today | Cost still paid |
|------|----------------|-----------------|
| `execute_ast_surgery` → `decode_with_rollback` → `SurgeryWorkspace::commit` | On success: `parse_source` + **`upsert_parse`** | Full-file `DELETE FROM nodes WHERE path=?` + full reinsert |
| `install_subtree` (CACHE-204 MVCC publish) | Surgical subtree swap + `recompute_ancestor_hashes` | String-built `IN (...)` deletes, `COUNT(*)`, merkle climb (prepares hoisted in 2103) |
| `apply_surgery` / fidelity | Splice source, reparse for fidelity report | Second parse is load-bearing for DoD — do not casually remove |
| DECODER-504 rollback | O(1) pointer reset; cache untouched until commit | Must stay intact |

CTXPACK-2100 explicitly parked **“Surgery ancestor-set / skip-reparse”**. That
parked item is the product of this epic — not pack_context.

**Primary win:** each successful heal/patch stops paying whole-file cache
rewrite for a **local** AST edit, using (or extending) `AstCache::install_subtree`
+ already-hoisted `recompute_ancestor_hashes`.

**Cases that keep full `upsert_parse`:** see CTXPACK-2401 legality matrix
(multi-root / overlapping ancestor edits, missing parent ordinal, ASG full
rematerialization when required, install contract gaps such as
`files.source_hash`).

---

## 2. Ticket plan

| ID | Title | Priority | Status | Intent |
|----|-------|----------|--------|--------|
| **CTXPACK-2401** | Heal-loop architecture + before-state counters | 110 | **Implemented** | Map commit vs install; measure counters; legality matrix; freeze draft; **no rewrite** |
| **CTXPACK-2402** | Implement surgical cache commit | 111 | **Implemented** | Prefer `install_subtree` / targeted refresh behind same public APIs |
| **CTXPACK-2403** | Fidelity / merkle / rollback / MVCC freeze + close | 112 | **Implemented** | Prove suites; hard LangGraph; `next_open(22)` → None |

### Dependencies

```text
CTXPACK-2300 (complete; next_open was None)
        │
        ▼
CTXPACK-2401 (architecture + before-state; freeze contract draft)
        │
        ▼
CTXPACK-2402 (surgical commit implementation)
        │
        ▼
CTXPACK-2403 (freeze proof + catalog close)
```

---

## 3. Measured before / after (acceptance currency)

| Counter | Before (2401 measured) | After (2402 target) |
|---------|------------------------|---------------------|
| Heal commit cache write | `upsert_parse` (full_upsert=1) | Prefer `install_subtree` when legal (**landed**: install=1, upsert=0 on raw_sql Replace) |
| Nodes deleted (raw_sql Replace `RawSQLExecution`) | **197** (whole file) | **56** (subtree) when surgical |
| Nodes inserted (same fixture) | **183** (whole post-surgery tree) | **42** (new subtree) + ancestor rollup |
| `install_subtree` counterfactual (identity) | deleted=56 inserted=56; IN deletes=3; COUNT(*)=1; ancestors=1 | Preserve; harden IN/COUNT only if measured |
| Stage-4 Deny | `cache_untouched`; rollback ≤5ms; no commit upsert | **unchanged** |
| Fidelity reparse in `apply_surgery` | load-bearing | **unchanged** |
| MCP / public allowlist | autonomy-edge | **unchanged** |

Wall-clock is supporting evidence only.

---

## 4. Out of scope (do not sneak in)

| Topic | Why parked / forbidden |
|-------|------------------------|
| Reopen CTXPACK-1800..2300 | Pack-path epics closed |
| STREAM-302 / `pack_context` ranking | Different hot path |
| MCP tool / allowlist widen | Scope sentinel |
| `SYMBOTREE_ALLOW_TOOLS=all` on public endpoint | R7 |
| Weakening Stage-4 Deny → O(1) rollback | DECODER-504 pin |
| Opening CTXPACK-2500 | Not this epic |

---

## 5. Delivery discipline (non-negotiable)

1. Epic first (this doc + phase **22** in `agents/tickets.yaml`).
2. One ticket per concern; branch `cursor/ctxpack-240N-…-d678`; PRs **→ main**.
3. Commits name `CTXPACK-240N`. Docs under `docs/project-files/08-ctxpack/`.
4. Architecture → implement → freeze (mirror CTXPACK-2301→2303).
5. Honesty gate: do not claim surgical install without 2403 fidelity + merkle +
   rollback + MVCC proofs.
6. LangGraph chunk `heal_path_surgery_install`: 2401 hard once landed; 2402/2403 soft until they land; 2403 flips all hard.

---

## 6. Epic closeout (CTXPACK-2403)

- Freeze suites green under surgical commit; after-state counters held
  (install=1, upsert=0, deleted=56, inserted=42 on raw_sql Replace).
- `heal_path_surgery_install` requires 2401+2402+freeze; `ctxpack_2403_ok`.
- Catalog phase 22 `next_open` → **None**.
- Parked (not opened): Excise/Inject/LCA planner; IN/`COUNT` hardening;
  CTXPACK-2500.
