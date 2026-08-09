# WORLD-3604 | World → Repo sync — implementation notes

**Status:** Implemented (PoC)  
**Epic:** WORLD-3600 / Phase 46  
**Depends on:** WORLD-3602, WORLD-3603 (Implemented); AUTONOMY-1506 closed-loop  
**Evidence:** [`WORLD-3604-world-repo-sync-evidence.json`](./WORLD-3604-world-repo-sync-evidence.json)

## Intent

Ship ADR D4 World→Repo: mutations leave the world via lease-scoped surgery /
closed-loop → sandbox branch/PR; after human merge, reuse WORLD-3603
`sync_world_to_tip` so WorldCommit advances. Does **not** re-litigate
3601–3603, leases (3605), orchestrator (3606), or multi-host (3607).

## Shape (minimal honest)

Reuse existing mutators + thin post-merge library/bin — **no new MCP tool /
pack_context mode**:

```text
closed-loop / surgery (dry_run default) → sandbox branch/PR
  → human (or fixture) merge
  → complete_world_to_repo_after_merge → sync_world_to_tip ≤ 1 evolve
```

## Protocol (D4)

```text
1. Agent mutates via closed-loop apply-sandbox (or surgery dry_run)
2. PR artifacts under .symbotree/closed-loop-sandbox/ only — never main
3. Human merges to tracking branch (tip advances)
4. complete_world_to_repo_after_merge(world_id, promote_status):
     - assert W4: main_untouched ∧ false_promote_to_main=0 ∧ ¬force_push_main
     - sync_world_to_tip (3603) ≤ 1 evolve
     - stamp minimal single-agent lease stub on WorldCommit.leases[]
```

## Metric (W4)

\[
\mathrm{false\_promote\_to\_main}=0
\quad\land\quad
\mathrm{main\_untouched}=\mathrm{true}\ \text{(agent path)}
\]

Post-merge (reuse W3):

\[
\mathrm{p95}\bigl(\mathrm{turns}(\mathrm{tip}\to H(S))\bigr)\le 1\ \mathrm{evolve}
\]

## Complexity

| Op | Bound |
|----|-------|
| promote-status check | \(O(1)\) |
| tip compare | \(O(1)\) |
| sync (reuse 3603) | \(O(d\log n + n\log n)\) capped under \(B\) |
| full-repo pack | refused |

## Honesty fields

`world_to_repo_applied`, `sandbox_branch`, `pr_created`, `main_untouched`,
`false_promote_to_main`, `lease_stub`, `post_merge_sync_*`, before/after
`git_sha` + `H(S)`.

## Lease stub (not 3605)

Single-agent `agent-single:write:sandbox` on `WorldCommit.leases[]` after
successful post-merge sync. Full write-isolation matrix = **WORLD-3605**.

## Non-goals (honored)

3605–3608, new MCP tool/mode, edge widen, L5, maturity mutate, multi-host
claim, WorldCommit schema fork, full re-land as sync.

## Next

**WORLD-3605** — Agent leases / write isolation.
