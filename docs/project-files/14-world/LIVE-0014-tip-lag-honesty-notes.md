# LIVE-0014 — Tip-lag honesty on `land` / WorldCommit

**Status:** `live_proven_post_redeploy`  
**Evidence:** `docs/project-files/14-world/LIVE-0014-tip-lag-honesty-evidence.json`  
**Ship PR:** https://github.com/RiboRabbit/symbotree/pull/250 (merged `ab481b2`)  
**Postdeploy branch:** `cursor/live-0014-postdeploy-evidence-761b`

## Assumptions

1. Compare order: agent workspace HEAD (`SYMBOTREE_AGENT_WORKSPACE` / `SYMBOTREE_WORKSPACE`) when resolvable; else `SYMBOTREE_TIP_COMPARE_REF` (default `origin/main`) on the plane root.
2. Tip lag is honesty only — never a sync/RPC/multi-host success signal.
3. `lag_kind` classification is best-effort via `git diff --name-only` (\(O(k)\)); failure → `unknown`.

## What shipped

- `TipLagHonesty` + `compute_tip_lag` / `attach_tip_lag_for_root` in `world_commit.rs`
- Attached after `attach_world_commit` on land (cold + rehydrate), tip-matched sync, evolve, merge
- Unit matrix: match → `present=false`/`none`; mismatch → `present=true` + SHAs; docs_only/code; origin/main fallback; `sync_applied=false`; maturity pin constant held

## Post-redeploy (2026-08-09)

| Check | Live result |
|-------|-------------|
| `tip_lag` field on land | **present** (`ticket=LIVE-0014`) |
| Plane tip vs `origin/main` | both `ab481b2` → `present=false` / `lag_kind=none` |
| `tip_lag.sync_applied` | `false` |
| `claim_bound` | `tip_compare_O1_not_sync_success` |
| LIVE-0013 empty sources | `probe_sources_absent` |
| LIVE-0007 bpftime fixture | `ok=true` attachment_count=7 |
| LIVE-0008 USDT fixture | `ok=true` marker_count=3 |
| LIVE-0005 blank name | `query_name_blank` |
| Maturity pin | `5e29a6ec…` unchanged |
| `mcp_tools_new` / unlock | `0` / absent; `e4_fs_stitch=absent_single_host_poc` |

Match-path live: equal tips correctly yield `present=false` (no false “in sync” invent).  
Mismatch-path: unit suite + Phase 0 pre-ship observation (`e3b953e` vs `6f6c8c0` docs_only).

## Phase 0 live matrix (pre-redeploy)

| Check | Result |
|-------|--------|
| Plane `world_commit.tip_git_sha` | `e3b953e…` (LIVE-0013) |
| Workspace / `origin/main` | `6f6c8c0…` (docs PR #249) |
| Manual lag kind | `docs_only` |
| Live `tip_lag` field | **absent** (plane binary pre-ship) |

## LIVE-0009 adjacency

`run_closed_loop` dry_run: analyze ok, `ci_gates=[fmt,clippy,test,sast]`, `main_untouched=true`. Residual retained — no CI rewrite epic this ticket.

## Gate / falsifiers

**Achieved:** TipLag honesty live on land ∧ unit mismatch coverage ∧ LIVE-0013 non-regress ∧ unlock honesty intact ∧ no new tool/mode ∧ maturity unchanged ∧ `false_success_sync=0`.  
**Not achieved if:** tip mismatch silent; sync/multi-host invented; opaque `-32000` on empty sources returns; maturity silent mutate.
