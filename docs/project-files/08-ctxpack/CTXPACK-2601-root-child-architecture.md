# CTXPACK-2601 | Root-child F2 architecture + before-state counters

**Type:** Ticket (epic CTXPACK-2600)
**Status:** Implemented
**Severity of the defect it closes:** Root-parent Excise/Inject and mixed
TU-sibling batches still pay whole-file CACHE-201 rewrite (F3→F2 upsert) —
design + counters must land before any planner rewrite
**Depends on:** CTXPACK-2503, architect/product ask to open phase 24

---

## 1. The problem, measured

After CTXPACK-2502/2503, `commit_cache_surgical` accepts L3a/L3b/L3c and nested
Excise parent-install. Excise/Inject still **prefer the parent** as install
root (`preferred_install_root`). When that parent is the translation-unit
(file root), `ensure_non_root_install` refuses with **F3** and commit falls
back to `upsert_parse` (surfaced as F2 to callers).

```text
Excise/Inject pin (TU child)
        → preferred install = parent
        → parent.parent_node_id is None
        → SurgicalCommitRefuse("F3") → upsert_parse
```

**Replace of a TU child is already surgical (L3a)** — the pin itself is
non-root. The gap is Excise/Inject (and batches that force a root LCA).

This ticket **does not rewrite** `commit_cache_surgical`. It records before-state
counters for R1/R2 residues, extends legality with **L3d / L3e**, rejects naive
whole-file root install as the primary fix, and drafts the 2603 freeze contract.

### Before-state counters (acceptance currency)

Measured by `crates/symbotree-decoder/tests/ctxpack_2601_before_state.rs` via
`symbotree_cache::{CacheWriteChurnSnapshot, take_last_cache_write_churn}`.

| Fixture / path | Counter | Value |
|----------------|---------|-------|
| `raw_sql.c` Root Excise `execute_sql` (R1) | `full_upsert_count` | **1** |
| same | `install_subtree_count` | **0** |
| same | `nodes_deleted` | **197** (whole file) |
| `raw_sql.c` Replace+Inject siblings (R2) | upsert / install | **1 / 0** |
| same | `nodes_deleted` | **197** (whole file) |
| `raw_sql.c` L3a Replace control | install / upsert / del / ins | **1 / 0 / 56 / 42** |
| `raw_sql.c` L3b N× disjoint Replace | install / upsert | **≥2 / 0** |
| Stage-4 Deny | commit | **none** (`cache_untouched`) |
| Whole-file root install counterfactual | vs upsert deletes | **≈ equal** — reject as primary DoD |
| IN/`COUNT` | — | **Parked** (no new hot spot) |

### Residue taxonomy

| ID | Surface | Gate today | 2602 target |
|----|---------|------------|-------------|
| **R1** | Root-parent Excise/Inject (TU children) | F3 → upsert | **L3d** root-child detach/attach |
| **R2** | Mixed batch whose LCA is file root | F3 → upsert | **L3e** depth-1 sibling N× (+ L3d for Inject) |
| **R3** | Non-containment span overlap | true F2 | Stay upsert **or** sequential split — no merge invent |

---

## 2. Extended surgical legality (2602 contract)

### Prefer surgical install when **all** hold (extends 2501 L3a–L3c)

| # | Condition |
|---|-----------|
| L1–L2, L4–L6 | Unchanged from CTXPACK-2401 / 2501 |
| L3a–L3c | Unchanged — must not regress 2503 currency |
| **L3d** | **Root-child:** Excise/Inject (or Replace) whose structural parent is the file root — install/detach/attach the **child** under a stable root row; **do not** `install_subtree` the file-root node |
| **L3e** | **Depth-1 sibling N×:** pairwise disjoint TU-child install roots → N× child ops in topo order (no climb to root LCA) |

### L3d mechanics (draft for 2602)

| Op | Install shape | Notes |
|----|---------------|-------|
| **Replace** TU child | Existing L3a `install_subtree(pin)` | Already live |
| **Excise** TU child | Delete pin subtree rows; update root metadata / sibling ordinals; **no root rewrite** | New detach path |
| **Inject** at TU scope | Insert new child rows with `parent_node_id = root`; refresh merkle/`source_hash` | New attach path |

### Keep full `upsert_parse` when **any** hold

| # | Condition | Why |
|---|-----------|-----|
| F1 | Target missing / hash ambiguous | Cannot name `node_id` |
| F2 | Non-containment overlap after expand/split fails (R3) | Safer whole-file |
| F3' | Whole-file root install still **not** ratified as DoD | Prefer L3d/L3e |
| F4–F6 | ASG / redaction / install precondition | Unchanged — never abort |

### Policy choice for 2602

1. Prefer **L3e** when depth-1 roots are pairwise disjoint.
2. Prefer **L3d** for single root-parent Excise/Inject.
3. For R2 Replace+Inject siblings: Replace via L3a/L3e + Inject via L3d attach.
4. If neither L3d nor L3e holds → F2 upsert (never abort).
5. **Do not** ship naive `install_subtree(file_root)` as the win metric.

### Non-goals for 2602

- Changing SurgeryIntent surface / MCP schema / allowlists
- Removing fidelity reparse in `apply_surgery`
- Weakening DECODER-504
- IN/`COUNT` hardening unless measured hot spot
- Reopening pack_context / STREAM-302
- Ratifying whole-file root install as primary DoD

---

## 3. Freeze equality contract (draft for CTXPACK-2603 — **ratified** in 2603)

### Pins (must stay green under L3d/L3e)

| Pin | Source / suite |
|-----|----------------|
| Fidelity `outside_identical` + span-local | `strict_fidelity.rs` |
| Merkle `verify_merkle` after L3d/L3e | cache merkle + after-state |
| DECODER-504 O(1) rollback ≤5ms; `cache_untouched` | `ast_memory_rollback.rs` |
| MVCC CAS / distinct subtree | `mvcc_concurrency.rs` / `mvcc.rs` |
| Subtree surgery + topo DAG lock | `subtree_surgery.rs`, `topo_dag_lock.rs` |
| CTXPACK-2103 prepare hoist | no prepare-in-loop regression |
| 2503 L3a/L3b/L3c/nested Excise currency | must not regress |
| No MCP / allowlist widen | epic scope sentinel |

### Acceptance currency (2603 after-state targets)

| Counter | Target |
|---------|--------|
| Root Excise `execute_sql` (R1) | `install_subtree_count ≥ 1` **or** dedicated detach count ≥1; `full_upsert_count = 0` |
| Replace+Inject TU siblings (R2) | surgical (upsert=0) |
| R3 partial overlap | still **1 upsert** or documented sequential split |
| L3a control | install=1 upsert=0 deleted=56 inserted=42 |
| Stage-4 Deny | still zero commit writes; ≤5ms |

---

## 4. The fix (design + measurement only) — landed

1. Epic CTXPACK-2600 + phase **24** catalog opened.
2. Before-state counters recorded on decoder fixtures (§1 table).
3. Legality matrix extended with L3d / L3e; whole-file root install rejected as primary (§2).
4. Freeze contract drafted (§3).
5. LangGraph `heal_path_root_child_install`: 2601 hard; 2602/2603 soft.
6. **No production rewrite of `commit_cache_surgical` in this ticket.**
7. IN/`COUNT` remains parked.

---

## 5. Acceptance

- [x] Epic + ticket markdown under `docs/project-files/08-ctxpack/`
- [x] Phase 24 in `agents/tickets.yaml`; `next_open(24)` → CTXPACK-2602
- [x] Before-state counter table with measured numbers
- [x] L3d/L3e legality + freeze draft; F3' rejected as primary
- [x] LangGraph chunk hard for 2601 only
- [x] Root Excise / Replace+Inject still F2-upsert (honesty pin)

## 6. Out of scope

Implementing L3d/L3e (2602); freeze proof closeout (2603); pack_context;
STREAM-302; MCP/allowlist; IN/`COUNT` hardening; weakening DECODER-504;
naive whole-file root install ratification as DoD.
