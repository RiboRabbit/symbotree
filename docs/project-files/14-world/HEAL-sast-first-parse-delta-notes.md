# HEAL-sast-first-parse-delta

## Status

**live_proven_post_redeploy** (LIVE-AUDIT-20260810 → PR #258 → tip `25150dd`).

After private-plane MCP redeploy of merged PR #258, live `run_sast_scan`
stamps cold/warm honesty:

| Case | was_cached | changed | cold_cache | content_change | cold_cache_files | content_change_files |
|------|------------|---------|------------|----------------|------------------|----------------------|
| Cold (`refresh=true`, fresh sqlite) | false | true | **true** | **false** | 1 | 0 |
| Warm (same cache, `refresh=false`) | true | false | **false** | **false** | 0 | 0 |

`claim_bound=cold_cache_full_tree_added_not_content_delta`, `ticket=HEAL-sast-first-parse-delta`,
`mcp_tools_new=0`. Plane tip == `origin/main` == `25150dd` (LIVE-0014 `lag_kind=none`).

## Claim bound

`cold_cache_full_tree_added_not_content_delta`

## What shipped

- `CacheDiff::is_content_change` / `is_cold_cache` (\(O(1)\)).
- MCP `run_sast_scan` per-row + aggregate honesty:
  `content_change`, `cold_cache`, `content_change_files`, `cold_cache_files`,
  `claim_bound`, `ticket`, `mcp_tools_new=0`.
- `SastScanReport` mirrors the same booleans.
- CACHE-202 `changed=!is_unchanged()` preserved (cold = full-tree Added work sizing).
- No new MCP tool / pack_context mode.

## Metric

Target: false_full_tree_delta_implication_rate_on_cold_cache = 0 — **met live**.

## Hold non-regress (post-redeploy)

- OPT-platform-pack-clamp: `budget_tokens=20` → `clamped` + `recovery_hint`
- OPT-ringbuf-drain-observe: empty drain p95 fields present
- Maturity pin: content_hash `57319b31…` Cal passed; `maturity_fs_mutated=false`

## Falsifier (would reopen)

Cold `run_sast_scan` lacks `content_change=false` / `cold_cache=true` while `changed=true`.

## Non-claims

No multi-host / L5 / edge widen / maturity mutate / OPT re-open / pagerank rewrite.
