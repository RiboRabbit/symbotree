# LIVE-0009 — Closed-loop CI discovery honesty (CiDisc)

## Verdict

**unit_proven.** Phase 0 live \(k=3\) dry-runs under `LOAD=0` already returned identical `ci_gates=[fmt,clippy,test,sast]` with `false_promote=0`. Honesty was incomplete (no `ci_discovery_*` envelope), so we shipped a surgical `CiDiscoveryHonesty` stamp — not a CI workflow rewrite.

Claim bound: `analyze_ci_discovery_O_workflows_not_ci_green_not_promote`.

## Phase 0

| Check | Result |
|-------|--------|
| `land` tip_lag (LIVE-0014) | present; `sync_applied=false`; `e4_fs_stitch=absent_single_host_poc` |
| \(k=3\) `run_closed_loop` dry_run | identical gates; analyze ok |
| LIVE-0013 empty sources | `probe_sources_absent` |
| LIVE-0005 blank name | `query_name_blank` |
| Maturity sha256 | `5e29a6ec…` unchanged |

Locate: `query_ast_node(check_ci_gate_surface)` → edit hash `db0125df…` / node_id `2384`.

## What changed

- `CiDiscoveryHonesty` on `ClosedLoopReport` (+ flat `ci_discovery` on MCP `run_closed_loop`)
- Fail-closed default; success path never sets `world_to_repo_applied` / `promote_ready`
- Unit: stable gates across \(k=3\); missing workflows → `ci_discovery_ok=false`

## Complexity

\[
T_{\mathrm{discover}}=O(|W|)\quad(|W|=3\text{ fixed workflows})\qquad\text{full-repo pack refused}
\]

## OPT adjacency (measure only)

| Card | Result |
|------|--------|
| OPT-platform-pack-clamp | `platform.rs` raw≈56k tok; thr=95 → 380 stream; **not clamped**. Residual: prefer R3 edit / high threshold. |
| OPT-ringbuf-drain-observe | attach ok (7) under concurrent drain; 0 dropped. p95 not instrumented — residual. |

## Non-claims

No multi-host / unlock / L5 / edge widen / maturity retrain / new tool or `pack_context` mode. Flat live MCP field awaits plane redeploy (`live_proven_post_redeploy` is a follow-up ops card).

## Falsifier

Invent promote from analyze; claim closed without \(k\)-matrix or bound; regress LIVE-0013/0014; silent maturity mutate; opaque `-32000` on empty sources.
