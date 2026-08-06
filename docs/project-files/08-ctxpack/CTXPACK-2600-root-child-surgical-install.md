# CTXPACK-2600 | Root-child surgical install (close remaining F2)

**Type:** Epic (post–CTXPACK-2500; phase 24)
**Status:** Complete
**Owner role:** Principal Architect
**Depends on:** CTXPACK-2500 Complete (2501→2503)
**Outcomes:** Root-parent Excise/Inject and mixed TU-sibling batches prefer
surgical CACHE-201 install via **L3d / L3e** (root-*child*, not whole-file
root); true partial-overlap stays F2 upsert/split; 2503 freeze pins stay green.
Closed by CTXPACK-2603 (`next_open(24)` → **None**).

> **Scope sentinel:** This epic owns the heal / decoder **commit install
> planner** remainder after CTXPACK-2500. It is **not** a pack_context /
> STREAM-302 epic. It does **not** reopen CTXPACK-1800..2500, widen public
> Cloud Run `autonomy-edge`, set `SYMBOTREE_ALLOW_TOOLS=all`, change MCP
> `execute_ast_surgery` schema, or weaken SMT Stage-4 Deny → O(1) rollback.
>
> **Product authorization:** Architect + product asked to open the F2 closeout
> after 2503 freeze. Honesty gate: **architecture → implement → freeze**.
> First ticket is measurement + L3d/L3e legality — **no rewrite**.

---

## 1. Verdict (architecture)

**2502/2503 shipped L3a/L3b/L3c + nested Excise parent-install. Remaining
upsert traffic is almost entirely F3-in-disguise (Excise/Inject parent = file
root), not a failure of L3b/L3c.**

| Path | Behavior after 2503 | Cost still paid |
|------|---------------------|-----------------|
| L3a Replace / L3b N× / L3c LCA / nested Excise | surgical `install_subtree` | Subtree churn only |
| Root-parent Excise/Inject (TU children) | F3 → F2 `upsert_parse` | Whole-file rewrite |
| Mixed batch LCA = file root (e.g. Replace+Inject siblings) | F3 → F2 | Whole-file rewrite |
| Non-containment span overlap | true F2 | Whole-file (or future split) |
| Stage-4 Deny | `cache_untouched` / ≤5ms | Must stay intact |
| Naive whole-file root `install_subtree` | **Rejected as primary fix** | ≈ upsert churn; ordinal/MVCC risk |

**Primary win:** Excise/Inject (and mixed batches) of **translation-unit
children** stop paying whole-file CACHE-201 rewrite — by ratifying
**root-child** attach/detach (L3d) and depth-1 sibling N× (L3e), **not** by
installing the file-root row.

---

## 2. Ticket plan

| ID | Title | Priority | Status | Intent |
|----|-------|----------|--------|--------|
| **CTXPACK-2601** | Architecture + before-state for root-child F2 residues | 116 | **Implemented** | Measure R1/R2/R3; L3d/L3e legality; draft freeze; **no rewrite** |
| **CTXPACK-2602** | Implement L3d/L3e behind `commit_cache_surgical` | 117 | **Implemented** | Root-child Excise/Inject + sibling N×; keep F1–F6 upsert |
| **CTXPACK-2603** | Freeze suites + after-state + LangGraph close | 118 | **Implemented** | Prove 2503 pins under L3d/L3e; `next_open(24)` → None |

### Dependencies

```text
CTXPACK-2500 Complete (next_open(23) was None)
        │
        ▼
Architect / product ask → open phase 24
        │
        ▼
CTXPACK-2601 (architecture + before-state; L3d/L3e; freeze draft)
        │
        ▼
CTXPACK-2602 (root-child planner implementation)
        │
        ▼
CTXPACK-2603 (freeze proof + catalog close)  ← Complete; next_open(24) None
```

---

## 3. Binding facts carried forward (non-negotiable)

1. **2503 freeze currency:** L3a install=1 upsert=0 deleted=56 inserted=42;
   L3b install=2 upsert=0 deleted=85 inserted=64; nested Excise / L3c surgical;
   Stage-4 `cache_untouched` / ≤5ms.
2. **Root Replace of a TU child already surgical** (L3a) — pin is non-root.
3. **Excise/Inject climb to parent;** when parent is file root →
   `ensure_non_root_install` → **F3**.
4. **IN/`COUNT`:** still parked unless 2601 measures a hot spot (default: no).
5. **Freeze pins (2503):** fidelity, merkle, DECODER-504, MVCC CAS, subtree/topo,
   2103 prepare hoist — must stay green under L3d/L3e.

---

## 4. Out of scope (do not sneak in)

| Topic | Why parked / forbidden |
|-------|------------------------|
| Reopen CTXPACK-1800..2500 / STREAM-302 / pack_context | Pack-path + 2500 closed |
| MCP schema / public allowlist / `SYMBOTREE_ALLOW_TOOLS=all` | Scope sentinel / R7 |
| Naive whole-file root install as DoD | Measured ≈ upsert; not the win |
| IN-list / `COUNT(*)` hardening in same PR as L3d | Measurement-gated |
| CTXPACK-2700+ | Not invented here |
| Weakening Stage-4 Deny → O(1) rollback | DECODER-504 pin |

---

## 5. Delivery discipline

1. Epic first (this doc + phase **24** in `agents/tickets.yaml`).
2. One ticket per concern; branch `cursor/ctxpack-260N-…-0a9f`; PRs **→ main**.
3. Commits name `CTXPACK-260N`. Docs under `docs/project-files/08-ctxpack/`.
4. Architecture → implement → freeze (mirror 2501→2503).
5. LangGraph chunk `heal_path_root_child_install`: 2601 hard once landed;
   2602/2603 soft until freeze; 2603 flips all hard (`ctxpack_2603_ok`).
6. Never abort an approved heal on install refuse (F1–F6 upsert).
7. Do **not** invent CTXPACK-2700 / phase 25 in the freeze PR.
