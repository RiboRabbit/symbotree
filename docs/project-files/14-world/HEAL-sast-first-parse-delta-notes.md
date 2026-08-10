# HEAL-sast-first-parse-delta

## Status

**unit_proven** (LIVE-AUDIT-20260810). Live MCP honesty fields require private-plane
redeploy of this PR; pre-redeploy live cold path on tip `6ad3c8f` still omits
`content_change` / `cold_cache` (gap that motivated the ship).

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

| Case | was_cached | changed | cold_cache | content_change |
|------|------------|---------|------------|----------------|
| Cold first touch | false | true | true | false |
| Warm identical | true | false | false | false |
| Warm real edit | true | true | false | true |

Target: false_full_tree_delta_implication_rate_on_cold_cache = 0.

## Falsifier

After redeploy, cold `run_sast_scan` still lacks `content_change=false` /
`cold_cache=true` while `changed=true`.

## Non-claims

No multi-host / L5 / edge widen / maturity mutate / OPT re-open / pagerank rewrite.
