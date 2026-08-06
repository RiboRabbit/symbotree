# CTXPACK-2501 | Install-planner architecture + before-state counters

**Type:** Ticket (epic CTXPACK-2500)
**Status:** Implemented
**Severity of the defect it closes:** Approved multi-op / Excise / Inject heals
still pay whole-file CACHE-201 rewrite (F2 upsert) — design + counters must
land before any planner rewrite
**Depends on:** CTXPACK-2403, Mode A go/no-go (product ask to open phase 23)

---

## 1. The problem, measured

After CTXPACK-2402/2403, `commit_cache_surgical` accepts **only** single-target
**Replace** (L1–L6). Everything else refuses with F2 and falls back to
`upsert_parse`:

```text
pins != 1 OR edits != 1 OR replaced != 1 OR injected > 0 OR excised > 0
        → SurgicalCommitRefuse("F2") → upsert_parse
```

That is correctness-safe (never abort approved heal) but leaves the L3 gap:
N× disjoint non-overlapping installs and LCA-cover installs were named in
2401 and never shipped.

This ticket **does not rewrite** `commit_cache_surgical`. It records before-state
counters for the F2 paths, extends the legality matrix for Excise / Inject /
multi-intent / LCA vs N×, and drafts the 2503 freeze contract — same honesty
pattern as CTXPACK-2401 / 2301.

### Before-state counters (acceptance currency)

Measured by `crates/symbotree-decoder/tests/ctxpack_2501_before_state.rs` via
`symbotree_cache::{CacheWriteChurnSnapshot, take_last_cache_write_churn}`.

| Fixture / path | Counter | Value |
|----------------|---------|-------|
| `samples/intent/raw_sql.c` Replace+Inject (multi-intent) | `full_upsert_count` | **1** |
| same | `install_subtree_count` | **0** |
| same | `nodes_deleted` | **197** (whole file) |
| same | `nodes_inserted` | post-surgery tree size |
| same | waste vs Replace-only surgical deletes (56) | **≈3.5×** |
| `raw_sql.c` single **Inject** on `execute_sql_bound` | commit write | **1 upsert** (F2) |
| `raw_sql.c` single **Excise** on `execute_sql` | commit write | **1 upsert** (F2) |
| `raw_sql.c` single **Replace** `RawSQLExecution` (control) | install / upsert | **1 / 0** (must not regress) |
| Stage-4 Deny on `rollback_cascade.c` | commit | **none** (`cache_untouched`) |
| IN/`COUNT` identity counterfactual (from 2401) | IN=3, COUNT=1, ancestors=1 | **Not** a proven win — stay parked |

---

## 2. Extended surgical legality matrix (2502 contract)

### Prefer surgical install when **all** hold (extends 2401 L1–L6)

| # | Condition |
|---|-----------|
| L1–L2, L4–L6 | Unchanged from CTXPACK-2401 |
| L3a | **Single-target Replace** (already shipped in 2402) |
| L3b | **N× disjoint:** every intent is Replace (or ratified Excise/Inject), targets resolve, and no target’s subtree ancestor-overlaps another — then N× `install_subtree` in safe topo order |
| L3c | **LCA cover:** overlapping or multi-shape batch that shares one LCA whose subtree covers all edits — then **one** `install_subtree` at the LCA (ids remapped; ordinals preserved) |

### Excise / Inject span rules (new — draft for 2502)

| Op | Locate / remap | Notes |
|----|----------------|-------|
| **Replace** | Post-surgery span at edit start..start+injected_len; remap root to pre-edit `node_id` | Live today |
| **Excise** | Post-surgery: sibling/parent span after removal; install at parent or excised-target pin per 2502 choice | Must not leave orphan ordinals |
| **Inject** | Post-surgery: new node span; may need parent install or LCA | Inject-only today always F2 |

### Keep full `upsert_parse` when **any** hold (F1–F6 unchanged intent)

| # | Condition | Why |
|---|-----------|-----|
| F1 | Target missing / hash ambiguous | Cannot name `node_id` |
| F2 | Overlapping / unordered multi-edits that fail L3b and L3c | Safer whole-file rewrite |
| F3 | Root-level install not ratified | Unchanged |
| F4–F6 | ASG / redaction / install precondition | Unchanged — never abort approved heal |

### Policy choice for 2502 (decision in impl, measured in 2501)

Prefer **N× disjoint** when L3b holds (minimal delete churn). Prefer **LCA**
when L3c holds and N× would ancestor-overlap. If neither holds → F2 upsert.

### Non-goals for 2502

- Changing SurgeryIntent surface / MCP schema / allowlists
- Removing fidelity reparse in `apply_surgery`
- Weakening DECODER-504
- IN/`COUNT` hardening unless 2501 shows a hot spot (it does **not**)
- Reopening pack_context / STREAM-302

---

## 3. Freeze equality contract (draft for CTXPACK-2503) — **ratified in CTXPACK-2503**

### Pins (must stay green under new install shapes)

| Pin | Source / suite |
|-----|----------------|
| Fidelity `outside_identical` + span-local | `strict_fidelity.rs` |
| Merkle `verify_merkle` after surgical / multi install | cache merkle + after-state |
| DECODER-504 O(1) rollback ≤5ms; `cache_untouched` until commit | `ast_memory_rollback.rs` |
| MVCC CAS / distinct subtree | `mvcc_concurrency.rs` / `mvcc.rs` |
| Subtree surgery + topo DAG lock | `subtree_surgery.rs`, `topo_dag_lock.rs` |
| CTXPACK-2103 prepare hoist | no prepare-in-loop regression |
| 2402 Replace after-state currency | install=1 upsert=0 deleted=56 inserted=42 |
| No MCP / allowlist widen | epic scope sentinel |

### Acceptance currency (2503 after-state targets)

| Counter | Target |
|---------|--------|
| Legal multi-intent / Excise / Inject under L3b or L3c | `install_subtree_count ≥ 1`, `full_upsert_count = 0` |
| Illegal / overlapping batch | still **1 upsert** (F2) — never abort |
| Replace-only control | unchanged vs 2402/2403 |
| Stage-4 Deny | still zero commit writes; ≤5ms |

---

## 4. The fix (design + measurement only) — landed

1. Epic CTXPACK-2500 + phase **23** catalog opened.
2. Before-state counters recorded on decoder fixtures (§1 table).
3. Legality matrix extended for L3b / L3c + Excise/Inject span draft (§2).
4. Freeze contract drafted (§3).
5. LangGraph `heal_path_install_planner`: 2501 hard; 2502/2503 soft.
6. **No production rewrite of `commit_cache_surgical` in this ticket.**
7. IN/`COUNT` remains parked (no hot spot on 56-node fixture).

---

## 5. Acceptance

- [x] Epic + ticket markdown under `docs/project-files/08-ctxpack/`
- [x] Phase 23 in `agents/tickets.yaml`; `next_open(23)` → CTXPACK-2502
- [x] Before-state counter table with measured numbers
- [x] Extended legality matrix + freeze draft
- [x] LangGraph chunk hard for 2501 only
- [x] Surgical commit path still F2-upsert for Excise / Inject / multi-intent
  (honesty pin)

## 6. Out of scope

Implementing the planner (2502); freeze proof closeout (2503); pack_context;
STREAM-302; MCP/allowlist; IN/`COUNT` hardening; weakening DECODER-504.
