# WORLD-3305 | Diff Evolve + Merkle H(S) + Real-Repo KPI Ratchet

**Type:** Implementation ticket  
**Status:** Pending  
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

`mode=evolve` accepts `since=H(S_t)` and returns a **patch**, not a full re-land.

## 2. Behavior

- \(\Delta_t\) from CACHE structural diff (changed subtree roots only).
- Patch token cost target: \(O(|R|\bar{c})\) with \(|R|\) small.
- Extend session accounting harness: LAND + N travels/evolves vs raw / vs
  today’s pack; publish evidence JSON on CTXPACK-2002 corpus + 1802 envelope.
- Pyramid/PPR/knapsack parameters frozen from measurement or ADR defaults.

## 3. DoD / KPIs

- [ ] evolve patch for |R|≤5 costs ≪ LAND* (assert patch/B ≤ 0.05)
- [ ] 12-turn projected or measured session reduction ≥ 55% vs raw envelope
- [ ] Break-even ≤ 3 under measured RAW_T01 economics
- [ ] Ratchet test: RepoFitRatio reported; Travel mandatory flag when >1
- [ ] clamped_count=0, context_loss_count=0 on ratchet pack
- [ ] Catalog → WORLD-3306

## 4. Out of scope

Multi-agent shared H(S) (E3); CLOUD-1607 (E4).
