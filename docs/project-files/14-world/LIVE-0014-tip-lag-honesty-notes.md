# LIVE-0014 — Tip-lag honesty on `land` / WorldCommit

**Status:** `unit_proven_redeploy_residual`  
**Evidence:** `docs/project-files/14-world/LIVE-0014-tip-lag-honesty-evidence.json`  
**PR:** https://github.com/RiboRabbit/symbotree/pull/250  
**Branch:** `cursor/live-0014-tip-lag-honesty-761b`

## Assumptions

1. Compare order: agent workspace HEAD (`SYMBOTREE_AGENT_WORKSPACE` / `SYMBOTREE_WORKSPACE`) when resolvable; else `SYMBOTREE_TIP_COMPARE_REF` (default `origin/main`) on the plane root.
2. Tip lag is honesty only — never a sync/RPC/multi-host success signal.
3. `lag_kind` classification is best-effort via `git diff --name-only` (\(O(k)\)); failure → `unknown`.

## What shipped

- `TipLagHonesty` + `compute_tip_lag` / `attach_tip_lag_for_root` in `world_commit.rs`
- Attached after `attach_world_commit` on land (cold + rehydrate), tip-matched sync, evolve, merge
- Unit matrix: match → `present=false`/`none`; mismatch → `present=true` + SHAs; docs_only/code; origin/main fallback; `sync_applied=false`; maturity pin constant held

## Phase 0 live matrix (pre-redeploy)

| Check | Result |
|-------|--------|
| Plane `world_commit.tip_git_sha` | `e3b953e…` (LIVE-0013) |
| Workspace / `origin/main` | `6f6c8c0…` (docs PR #249) |
| Manual lag kind | `docs_only` |
| Live `tip_lag` field | **absent** (plane binary pre-ship) |
| LIVE-0013 empty sources | `probe_sources_absent` |
| LIVE-0007 / 0008 / 0005 | hold |
| Maturity sha256 | `5e29a6ec…` unchanged |
| `mcp_tools_new` / unlock | `0` / absent |

## LIVE-0009 adjacency

`run_closed_loop` dry_run: analyze ok, `ci_gates=[fmt,clippy,test,sast]`, `main_untouched=true`. Residual retained — no CI rewrite epic this ticket.

## Gate / falsifiers

**Achieved (unit):** TipLag fields + O(1) compare + false sync = 0 + LIVE-0013 non-regress + maturity unchanged.  
**Redeploy residual:** live land must show `tip_lag.present=true` while plane tip ≠ workspace/`origin/main`.  
**Not achieved if:** tip mismatch silent; sync/multi-host invented; opaque `-32000` on empty sources returns; maturity silent mutate.
