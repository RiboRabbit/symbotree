# Phase 23 go/no-go — parked heal-path follow-ons (Mode A)

**Type:** Architecture note (strategy only — **not** an epic, **not** a catalog ticket)
**Status:** Ratified recommendation — **opened under product ask** (Mode B)
**Date:** 2026-08-06 (Mode A); epic opened same day after product ask to start
**Owner role:** Principal Architect
**Catalog:** `next_open()` → **CTXPACK-2502** after CTXPACK-2501; phase 23 open
**Depends on (read-only):** CTXPACK-2400 Complete (2401→2403)

> **Scope sentinel:** Mode A ranked parked leftovers and recommended stay-closed
> until product asked. Product then asked to open the next epic; Mode B opened
> **CTXPACK-2500** with **2501 measurement first** (no planner rewrite in that
> PR). This note remains the go/no-go rationale and park list.

---

## 1. Verdict

**Mode A (pre-ask):** Stay closed. Do not invent CTXPACK-2500 by inertia.

**Mode B (after product ask):** Open CTXPACK-2500 with 2501 measurement first —
same honesty gate as 2401. Planner rewrite is **CTXPACK-2502**, not this note.

Epics CTXPACK-1800..2400 are Complete. The heal path steady state before 2502:

- single-target **Replace** → `commit_cache_surgical` → `install_subtree` +
  `update_source_hash`
- everything else (multi-intent / Excise / Inject / root / F1–F6) → honest
  `upsert_parse` fallback (never abort approved heal)
- Stage-4 Deny → `cache_untouched` / ≤5ms
- freeze suites green (fidelity, merkle, DECODER-504, MVCC CAS, subtree/topo,
  2103 prepare hoist)

The three parked items are **three different products with different risk**, not
one ticket. Opening a “2500” shell without product pull invites folding planner +
SQL micro-opt + freeze into one PR — the opposite of the honesty pattern that
made 2301→2303 and 2401→2403 trustworthy.

---

## 2. What is actually parked (ranked)

| Rank | Parked item | What it really is | Binding fact from 2400–2403 | ROI today |
|------|-------------|-------------------|-----------------------------|-----------|
| **1 (primary leftover)** | Excise / Inject / LCA install planner | Extend L3 beyond single-target **Replace** | 2402 legal surface = Replace only; multi-intent → **1 upsert (F2)**; Excise/Inject still upsert | Medium–high invasiveness; **no product traffic proof** that multi-op upserts matter |
| **2 (optional micro-opt)** | IN-list / `COUNT(*)` hardening inside `install_subtree` | O(subtree ids) SQL churn, not O(file) | Identity counterfactual: IN deletes=**3**, COUNT=**1**, ancestors=**1** — **never measured as a win** | Low invasiveness; easy merkle/delete regression; **park unless profiled** |
| **3 (name only)** | “CTXPACK-2500+” epic shell | Empty phase-23 brand | Explicitly forbidden in 2403; open only if product asks | Naming without pull = scope creep (pack_context reopen, allowlist widen) |

Honesty pattern already proven twice: **architecture → impl → freeze**. Any next
epic must repeat that — not fold planner + SQL churn + freeze into one PR.

---

## 3. Binding measured facts (non-negotiable)

Verified against `CTXPACK-2401` / `2402` / `2403` and live `commit_cache_surgical`
(F2 gate: `pins==1 && edits==1 && replaced==1 && injected==0 && excised==0`).

| # | Fact |
|---|------|
| 1 | **2402 shipped surface:** single-target **Replace** → `install_subtree` + `update_source_hash`; F1–F6 → `upsert_parse` (never abort approved heal). |
| 2 | **After-state (must not regress):** raw_sql Replace → install=**1**, upsert=**0**, deleted=**56**, inserted=**42**; multi-intent Replace+Inject → **1 upsert (F2)**; Stage-4 Deny → `cache_untouched` / ≤5ms. |
| 3 | **2401 L3 (not fully shipped):** installable set = single \| N× disjoint non-overlapping \| one LCA covering the batch. Only **single** is live. |
| 4 | **IN/`COUNT` counterfactual:** identity install on `RawSQLExecution` → IN deletes=**3**, COUNT(*)=**1**, ancestors=**1**. Not a proven win; not DoD. |
| 5 | **Freeze pins (2403 ratified):** fidelity, merkle, DECODER-504, MVCC CAS, subtree/topo, 2103 prepare hoist — must stay green under any new planner. |
| 6 | **Catalog:** `next_open()` is **None**; no phase-23 tickets exist. |

### Defect shape that remains (correctness-safe)

Approved multi-op heals still pay whole-file `upsert_parse` (raw_sql Replace+Inject
baseline deleted=**197**). That is F2 by design — asymptotic gap for multi-intent /
Excise / Inject, not a freeze regression.

---

## 4. Value vs invasiveness

### A. Excise / Inject / LCA planner (rank 1)

**Why it exists:** 2401 L3 already named three installable shapes; 2402 shipped
only the first.

**Hard parts (not cosmetic):**

- Ancestor-overlap detection and topo order (must not corrupt ordinals)
- Excise/Inject span locate + id remap (Replace already remaps pre-edit `node_id`)
- LCA cover vs N× install policy under MVCC CAS
- Keep F1–F6 fallback — never abort approved heal
- Freeze must re-prove fidelity / merkle / DECODER-504 / MVCC under *new* shapes

**Invasiveness:** Medium–high on decoder commit helper + tests. Cache
`install_subtree` API can stay. MCP schema / allowlists stay closed.

### B. IN / `COUNT(*)` hardening (rank 2)

**Why parked:** 2103 already hoisted prepares; remaining string-built `IN (...)`
and one `COUNT(*)` are O(subtree ids), not O(file).

**When worth it:** Only if a profile shows SQLite statement compile or
`node_count` refresh on **large** subtrees — not on the 56-node raw_sql fixture.

**Invasiveness:** Low in `symbotree-cache`, but easy to regress merkle / delete
correctness. Treat as a *sub-ticket with measured before/after*, never as epic DoD.

### C. Opening “2500” as a name (rank 3)

Empty catalog means a new **phase 23** epic. Naming without product pull invites
scope creep. Prefer product traffic data before inventing work.

---

## 5. Go / no-go criteria for phase 23

```text
Product asks for multi-op surgical heals?
  │
  ├─ NO  → stay closed. Heal path is Replace-surgical + honest upsert fallback.
  │         Prefer product traffic data before inventing work.
  │
  └─ YES → open CTXPACK-2500 (phase 23) with 2301/2401 honesty:
            2501 architecture + before-state (multi-intent / Excise / Inject counters)
            2502 install planner (disjoint N× and/or LCA; keep F1–F6)
            2503 freeze + LangGraph hard + next_open(23) None
            IN/COUNT only if 2501 measures a real hot spot — else stay parked
```

### Decision rules

1. **Replace-dominant heal traffic** → leave catalog empty; ROI of planner is low.
2. **Multi-intent / Excise / Inject common on approved commits** → open 2500; first
   ticket is *measurement*, not rewrite.
3. **Never** put IN/`COUNT` in the same PR as the planner unless freeze forces a
   minimal fix.
4. **Never** reopen STREAM-302 / pack_context / public allowlists under a heal-path
   epic.
5. If CI regresses a 2403 pin, fix on the surgical path / cherry-pick — do **not**
   invent 2500 to paper over.

### Quantitative go thresholds (suggested — product may tighten)

Open phase 23 only when **at least one** holds on production or staging heal
telemetry (or an explicit product mandate that overrides measurement):

| Signal | Suggested go threshold |
|--------|------------------------|
| Share of approved commits that hit F2 multi-intent / Excise / Inject | ≥ **~20%** of successful heal commits over a representative window |
| Mean `nodes_deleted` on those F2 paths vs surgical candidate size | Waste ratio consistently **≫ 3×** (raw_sql multi-intent still deletes whole file ≈197) |
| Latency / lock contention attributable to full upsert on multi-op heals | Profiled hot spot that product names as a blocker |
| Explicit product ask | Overrides counters; still start at **2501 measurement**, not rewrite |

Otherwise: **no-go**. Steady state is good enough forever until traffic says otherwise.

---

## 6. Explicit park list (do not sneak in)

| Topic | Status |
|-------|--------|
| Excise / Inject / LCA multi-install planner | Parked until product ask + 2501 measurement |
| IN-list / `COUNT(*)` hardening | Parked unless measured hot spot |
| CTXPACK-2500 epic / phase 23 catalog | **Not opened** by this note |
| CTXPACK-2600+ | Not invented here |
| pack_context / STREAM-302 / 1800–2300 reopen | Forbidden |
| Public Cloud Run allowlist widen / `SYMBOTREE_ALLOW_TOOLS=all` | Forbidden (R7) |
| MCP `execute_ast_surgery` schema change | Forbidden under heal-path follow-on |

---

## 7. If Mode B is later authorized (shape only — not opened)

Mirror 2401→2403. First PR is **2501 only** (architecture + before-state + legality
extension + freeze draft). No planner rewrite in the same PR.

| ID | Intent |
|----|--------|
| **CTXPACK-2501** | Architecture + before-state for Excise / Inject / multi-intent / LCA vs N× disjoint; extend legality matrix; draft freeze; **no rewrite** |
| **CTXPACK-2502** | Implement planner behind `commit_cache_surgical`; prefer N× or LCA when L3 holds; keep Replace path; fall back F1–F6 |
| **CTXPACK-2503** | Freeze suites + after-state counters + hard LangGraph; epic Complete; `next_open(23)` → None |

Discipline if opened: docs under `docs/project-files/08-ctxpack/`; branch
`cursor/ctxpack-250N-…`; commits named `CTXPACK-250N`; LangGraph chunk pattern
mirror `heal_path_surgery_install` (soft until freeze).

---

## 8. Starting pointers (for the agent that opens 2500 — later)

- Legality L3 / F2: `CTXPACK-2401-heal-loop-architecture.md` §2
- Shipped surface + after-state: `CTXPACK-2402-surgical-commit-impl.md`,
  `crates/symbotree-decoder/tests/ctxpack_2402_after_state.rs`
- Freeze ratified: `CTXPACK-2403-surgical-commit-freeze.md`
- Helper: `commit_cache_surgical` in `crates/symbotree-decoder/src/rollback.rs`
  (F2 refuses multi-intent / Excise / Inject today)
- Prior honesty: CTXPACK-2301→2303 and CTXPACK-2401→2403

---

## 9. Deliverables of this Mode A pass

- [x] Short verdict: **stay closed** (open 2500 only on product ask + measurement)
- [x] Parked ranking + go/no-go criteria (traffic / counter thresholds)
- [x] No catalog change; no rewrite; no CTXPACK-2500 tickets
- [x] Explicit park list: IN/`COUNT`, pack_context, allowlists, 2600+
