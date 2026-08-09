# WORLD-3603 | Repo → World tip sync — implementation notes

**Status:** Implemented (PoC)  
**Epic:** WORLD-3600 / Phase 46  
**Depends on:** WORLD-3602 (Implemented; schema freeze)  
**Evidence:** [`WORLD-3603-repo-world-sync-evidence.json`](./WORLD-3603-repo-world-sync-evidence.json)

## Intent

Automate ADR D3 Repo→World tip sync. Does **not** re-litigate WORLD-3601/3602 schema.

## Shape (minimal honest)

Library entrypoint + CI/agent bin — **no new MCP tool / pack_context mode**:

```text
sync_world_to_tip(world_id) / symbotree-sync-world-to-tip
```

## Protocol (D3)

```text
on new git_sha (hook / CI / agent step):
  1. load WorldCommit (or cold land if absent/corrupt)
  2. if commit.git_sha == tip: no-op
  3. else: evolve(since=H(S)) → write WorldCommit{git_sha=tip, H(S)=…}
```

## Metric (W3)

\[
\mathrm{p95}\bigl(\mathrm{turns}(\mathrm{tip}\to H(S))\bigr) \le 1\ \mathrm{evolve}
\]

with 3305 bound \(\mathrm{patch}/B \le 0.05\) and `context_loss=0` on retained hubs’ CACHE roots (or honest refuse when clamp).

## Complexity

| Op | Bound |
|----|-------|
| tip compare | \(O(1)\) |
| evolve | \(O(d\log n + n\log n)\) capped under \(B\) |
| load / persist | \(O(\|S\|)\) |

## Honesty fields

`world_sync_applied`, `world_sync_lag_evolves`, `world_sync_reason`, before/after `git_sha` + `H(S)`, `never_reland`, `patch_over_B`.

## Non-goals (honored)

3604–3608, new MCP tool/mode, edge widen, L5, maturity mutate, multi-host claim, full re-land as sync.

## Next

**WORLD-3604** — World → Repo lease-scoped surgery/PR.
