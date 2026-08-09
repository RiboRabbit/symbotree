# WORLD-3606 | Coordinated task-split orchestrator — implementation notes

**Status:** Implemented (same-host; LOAD=0 fixture eval)  
**Evidence:** [`WORLD-3606-orchestrator-evidence.json`](./WORLD-3606-orchestrator-evidence.json)  
**Does not re-litigate:** WORLD-3601..3605 (schema, sync, leases)

## Ship shape

**Library + thin bin/CI helper** — no new MCP tool / `pack_context` mode.

| Piece | Path |
|-------|------|
| Planner + \(J\)/wall-clock harness | `crates/symbotree-daemon/src/task_orchestrator.rs` |
| Thin bin | `symbotree-task-orchestrator` |
| Integration | `crates/symbotree-daemon/tests/world_3606_orchestrator.rs` |
| Python surface | `python/symbotree_orchestrator/.../task_orchestrator.py` |
| Lease acquire (reuse) | WORLD-3605 `acquire_lease` |
| Playbooks / \(J\) | COGARCH-3525 `agent_tool_paths` |

## Normative law (ADR D6)

```text
Planner assigns leases from quest / σ(v|C) / continent scores
Agents follow COGARCH-3525 playbooks on their lease
Disjoint write leases ⇒ expected wall-clock ≈ solo/K until contention
Overlapping assignment ⇒ refuse at plan time (reuse 3605 overlap refuse)
Cross-tenant ⇒ refuse; leakage = 0
Never silent last-writer on maturity
Never claim multi-host (3607)
```

## Complexity

| Op | Bound |
|----|-------|
| Assignment (sort continents) | \(O(C\log C)\) |
| Overlap check | \(O(K^2)\) with \(K\le 4\) |
| Lease acquire | \(O(1)\) expected (3605) |
| Full-repo pack | **refused** |

## W6 metric (stated assumptions)

Fixture work units: equal per continent; solo = sequential sum; leased wall-clock = max (plus optional straggler delay).  
\(J=\alpha T+\beta S+\gamma E\) with \(\alpha{=}1,\beta{=}50,\gamma{=}200\).  
Leased path = 3525 `optimal_cost`; naive = land-everything (`naive_cost(ExploreUnknownCrate)`).

## Stress-test (honest limits)

1. **Orchestration overhead > gain:** tiny repos / always-overlapping work → single global lock or solo agent with 3525 playbooks wins.
2. **Chaotic K-swarm:** without disjoint leases, wall-clock can exceed solo (contention + refuse churn).
3. **Unequal work:** if one continent holds \(\ge\) solo\(\times 0.6\), the \(0.6K\) bound fails even with perfect parallelism — partition differently or reduce \(K\).

## Next

**WORLD-3607** unlock-gated multi-host soak (do not fake). Then **WORLD-3608** fleet KPI.

## Post-deploy live reconfirm (2026-08-09)

Private-plane tip `3d93ea9…` (merge of PR #227). `task_orchestrator.rs` roam-hit;
`plan_disjoint_assignments` query ok; empty-lease apply → `mode=lease_refuse` /
`empty_lease_set`; Cal on \(H'\); maturity sha256 `5e29a6ec…` unchanged;
`mcp_tools_new=0`.
