# HEAL-refuse-clamp-passthrough

## Status

**live_proven_post_redeploy** (LIVE-AUDIT-20260810b → PR #260 → tip `6d1f928`).

After private-plane MCP redeploy of merged PR #260, live `pack_context mode=land`
with tiny \(B\) keeps LIVE-0004 floor refuse (no PackAvoid rewrite):

| Call | ok | refuse_code | ticket | recovery_hint.action |
|------|----|-------------|--------|----------------------|
| land \(B=20\) | false | **land_budget_floor** | LIVE-0004 | **retry_land** (budget→3600) |
| land \(B=50\) | false | **land_budget_floor** | LIVE-0004 | **retry_land** |
| comprehend \(B=20\) allowlist.rs | true | — | OPT-platform-pack-clamp | narrow_pack_or_r3_edit (non-regress) |

Pre-ship (tip `25150dd`): land \(B=20\) was `ticket=OPT-platform-pack-clamp`, `original_tokens≈247`, recovery_hint→edit — **falsifier closed**.

`claim_bound=structured_refuse_ok_false_not_packavoid_clamped`, `mcp_tools_new=0`.
Plane tip == `origin/main` == `6d1f928` (LIVE-0014 `lag_kind=none`).

## Claim bound

`structured_refuse_ok_false_not_packavoid_clamped`

## What shipped

- `apply_response_budget_clamp`: \(O(1)\) passthrough when `ok=false` ∧ non-empty `refuse_code`
- Unit: synthetic refuse under \(B=20\); dispatch land \(B=20\) → floor
- OPT success PackAvoid non-regress (comprehend \(B=20\))
- MCP pack_context description documents the heal
- No new MCP tool / pack_context mode

## Metric

`land_floor_refuse_survival_rate_under_tiny_B`: baseline \(0.0\) → target \(1.0\) — **met live**.

## Hold non-regress (post-redeploy)

- OPT-platform-pack-clamp: comprehend `budget_tokens=20` → `clamped` + `recovery_hint`
- OPT-ringbuf-drain-observe: empty drain p95 fields present (`drain_latency_p95_ns=701`)
- Maturity pin: content_hash `57319b31…` Cal passed; `maturity_fs_mutated=false`
- Unlock absent; `e4_fs_stitch=absent_single_host_poc`

## Falsifier (would reopen)

`land budget_tokens=20` returns `ticket=OPT-platform-pack-clamp` without `refuse_code=land_budget_floor`.

## Non-claims

No multi-host / L5 / edge widen / maturity mutate / OPT success PackAvoid removed / pagerank rewrite.
