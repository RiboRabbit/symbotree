# CIOPS-2701 | Capacity governor for local CI

**Type:** Implementation  
**Status:** Implemented  
**Epic:** CIOPS-2700  
**Depends on:** CIOPS-2604  
**Owner role:** Principal Architect  

---

## 1. Problem (measured)

Without a capacity gate, concurrent `act` runs on the finite `cinf` Linux
host can OOM or thrash the MCP session. Need deterministic
`max_concurrent` from host signals and **strict** refuse when at capacity.

## 2. Fix

- Module [`crates/symbotree-daemon/src/local_ci_capacity.rs`](../../../crates/symbotree-daemon/src/local_ci_capacity.rs):
  `compute_capacity`, `admit`, meminfo parse, env config, live probe.
- Epic doc + README + catalog phase 16 scaffolding.
- Pinning unit tests with fixture host resources.

Formula: `max_concurrent = max(0, min(mem_slots, cpu_slots) - HEADROOM)` with
optional `SYMBOTREE_LOCAL_CI_MAX_CONCURRENT` ceiling. Admit iff
`active < max_concurrent`.

## 3. Acceptance

- [x] Fixture 16 GiB / 8 CPUs → `max_concurrent == 6` (raw 7, headroom 1).
- [x] `admit(..., active=max)` returns `capacity_exceeded` with snapshot JSON.
- [x] `admit(..., active=max-1)` succeeds.
- [x] `max_concurrent < raw_capacity` when headroom ≥ 1 and raw > 0.
- [x] Epic + phase 16 catalog entries present; CIOPS-2600 untouched.

## 4. Out of scope

- Workspace sync, `act` spawn, MCP tools (CIOPS-2702..2704).
- `cinf` YAML changes (CIOPS-2705).
- Widening `autonomy-edge`.

## 5. Depends on

CIOPS-2604 (epic CIOPS-2600 complete).
