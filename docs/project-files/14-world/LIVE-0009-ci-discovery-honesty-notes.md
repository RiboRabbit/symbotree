# LIVE-0009 — Closed-loop CI discovery honesty (CiDisc)

**Status:** `live_proven_post_redeploy`  
**Evidence:** `docs/project-files/14-world/LIVE-0009-ci-discovery-honesty-evidence.json`  
**Ship PR:** https://github.com/RiboRabbit/symbotree/pull/252 (merged `99a89f6`)  
**Postdeploy branch:** `cursor/live-0009-postdeploy-evidence-cd28`

## Verdict

Surgical `CiDiscoveryHonesty` on closed-loop analyze — not a CI workflow rewrite. Phase 0 had deterministic gates; honesty was incomplete; post-redeploy flat `ci_discovery` is live on MCP.

Claim bound: `analyze_ci_discovery_O_workflows_not_ci_green_not_promote`.

## Post-redeploy (2026-08-09)

| Check | Live result |
|-------|-------------|
| Flat `ci_discovery` on `run_closed_loop` | **present** (`ticket=LIVE-0009`) |
| \(k=3\) dry_run gates | identical `[fmt,clippy,test,sast]` |
| `ci_discovery_ok` | `true` |
| `promote_ready` / `world_to_repo_applied` | `false` / `false` |
| `claim_bound` | `analyze_ci_discovery_O_workflows_not_ci_green_not_promote` |
| Plane tip / `origin/main` | both `99a89f6` (merged #252) |
| tip_lag (LIVE-0014) | present; `sync_applied=false` |
| LIVE-0013 empty sources | `probe_sources_absent` |
| Maturity pin | `5e29a6ec…` unchanged |
| `mcp_tools_new` / unlock | `0` / absent; `e4_fs_stitch=absent_single_host_poc` |

## Phase 0 (pre-redeploy)

| Check | Result |
|-------|--------|
| \(k=3\) dry_run gates | identical; analyze ok |
| Flat `ci_discovery` | **absent** (plane binary pre-ship) |
| tip_lag / LIVE-0013 / maturity | held |

## What shipped

- `CiDiscoveryHonesty` on `ClosedLoopReport` (+ flat `ci_discovery` on MCP)
- Fail-closed default; never sets promote from analyze
- Unit: \(k=3\) stable + missing-workflows fail-closed

## Complexity

\[
T_{\mathrm{discover}}=O(|W|)\quad(|W|=3\text{ fixed workflows})\qquad\text{full-repo pack refused}
\]

## OPT adjacency (closed — residual=false)

| Card | Result |
|------|--------|
| OPT-platform-pack-clamp | **live_proven_post_redeploy** tip `5b0833c` — residual=false (LIVE-AUDIT-20260810 stamp) |
| OPT-ringbuf-drain-observe | **live_proven_post_redeploy** PR #256 → tip `6ad3c8f`; docs PR #257 → `e029f50` — residual=false |

## Non-claims

No multi-host / unlock / L5 / edge widen / maturity retrain / new tool or `pack_context` mode. OPT-* residual pointers cleared by LIVE-AUDIT-20260810 (do not re-litigate).

## Falsifier

Invent promote from analyze; claim closed without \(k\)-matrix or bound; regress LIVE-0013/0014; silent maturity mutate; opaque `-32000` on empty sources.
