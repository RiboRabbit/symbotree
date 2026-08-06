# WORLD-3303 | Hierarchical Travel + Corridor Probe

**Type:** Implementation ticket  
**Status:** Pending  
**Epic:** WORLD-3300  
**Priority:** 137  
**Depends on:** WORLD-3302  

---

## 1. Intent

Bake **optimized pathfinding** into `pack_context` (`mode=travel` / `probe`):
agents must not Brownian-walk the atlas.

## 2. Behavior

- Meta-graph from crate/`Cargo.toml` edges (+ documented bridges e.g.
  orchestrator↔daemon); optional ASG import edges when cheap.
- Dijkstra / A\* with policy weights:
  - `fast`: prefer token + hop cost
  - `safe`: upweight risk
  - `hunt`: upweight benefit toward low-\(\sigma\) (3304 may stub σ)
- Reply = waypoints + destination top hubs; **corridor probe** expands k-hop
  tube around path only (`k` default 1).

## 3. DoD / KPIs (real corpus)

- [ ] Mean travel tokens ≤ 120 on all-pairs continent sample
- [ ] Mean η = dest_continent_stream / travel_tokens ≥ 10
- [ ] Example paths daemon→cache, sast→daemon, orch→stream succeed
- [ ] Travel/B ≤ 0.05 on representative paths
- [ ] Tests + evidence JSON; catalog → WORLD-3304

## 4. Out of scope

Full ontology (3304); multi-goal orienteering beyond K≤5 stretch; remote FS.
