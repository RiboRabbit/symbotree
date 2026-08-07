# WORLD-3305 | Diff Evolve + Merkle H(S) + Real-Repo KPI Ratchet

**Type:** Implementation ticket  
**Status:** Implemented  
**Epic:** WORLD-3300  
**Priority:** 139  
**Depends on:** WORLD-3304  

---

## 1. Intent

Make the world **evolve infinitely under finite B**:

\[
S_{t+1}=\mathrm{Evict}_B\bigl(\mathrm{Merge}(S_t,\mathrm{Pack}(\Delta_t))\bigr),\quad
H_{t+1}=\mathrm{Merkle}(S_{t+1}).
\]

`mode=evolve` accepts `since=H(S_t)` (or the `"H(S)"` alias) and returns a
**patch**, not a full re-land.

## 2. Behavior

- \(\Delta_t\) from CACHE structural diff (`HashMode::Structural`, changed
  subtree roots only — C5). Cold/uncached paths are not evolve fuel (warm via
  land/roam/travel first).
- Pack only Δ loci → Merge into horizon → `Evict_B` by value density (σ-biased
  from 3304 stays passive honesty on loci) → write Merkle \(H(S)_{t+1}\).
- Reply: `patch`, `patch_tokens`, `patch_over_B`, `prior_H(S)`, `H(S)`,
  added/removed/retained, `changed_subtree_roots`, `clamped=false` happy path.
- Schema prefix once (R4): land already claimed → evolve `schema_emitted=false`.
- Session accounting extension: LAND + N travel/evolve vs raw / vs today’s
  comprehend pack (`project_world_session_envelope`).
- Real-repo ratchet: `RepoFitRatio = stream/B`; Travel mandatory when >1;
  clamp/loss hold CTXPACK-2002 zeros.
- Pyramid/PPR/knapsack params frozen in evidence JSON (α*=0.5623, θ=0.10, β=0.35).

## 3. DoD / KPIs

- [x] evolve patch for |R|≤5 costs ≪ LAND* (measured patch/B=0.00125 ≤ 0.05)
- [x] 12-turn projected session reduction ≥ 55% vs raw (measured ≈0.580)
- [x] Break-even ≤ 3 under measured RAW_T01 economics (BE=3)
- [x] Ratchet test: RepoFitRatio≈3.180; Travel mandatory true; clamp/loss=0
- [x] Catalog → WORLD-3306

Evidence: [`WORLD-3305-kpi-evidence.json`](WORLD-3305-kpi-evidence.json).

## 4. Out of scope

Multi-agent shared H(S) (E3); CLOUD-1607 (E4); clinic bridge (3306); online
w(C) learning (E1).

## 5. Status

**WORLD-3305 done** → **WORLD-3306 done** (clinic bridge + ultimate-scope gate; epic Complete).

MCP tools used: `pack_context` (comprehend + edit), `query_ast_node`. Forbidden
mutators unused. `AUTONOMY_EDGE_TOOLS` byte-stable.
