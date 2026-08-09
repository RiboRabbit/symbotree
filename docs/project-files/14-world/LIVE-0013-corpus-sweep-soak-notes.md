# LIVE-0013 — Batched corpus opportunity sweep + tool performance soak

**Status:** `unit_proven` (ship: `probe_sources_absent`) · live post-redeploy **pending**  
**Evidence:** `docs/project-files/14-world/LIVE-0013-corpus-sweep-soak-evidence.json`  
**Branch:** `cursor/live-0013-corpus-sweep-soak-8420`  
**PR:** https://github.com/RiboRabbit/symbotree/pull/248  
**Ship SHA:** `91cc1d1`

## Assumptions + tip lag + scope

- Ticket id **LIVE-0013** (next after LIVE-0012).
- Plane WorldCommit `tip_git_sha` = `e37bd9f…` (LIVE-0007 PR #246).
- Workspace / `origin/main` = `24e954f…` (PR #247 LIVE-0007 postdeploy **docs**).
- Tip lag called: docs-only lag; LIVE-0007/0008 happy paths still live on plane.
- Unlock absent ⇒ `e4_fs_stitch=absent_single_host_poc`; `mcp_tools_new=0`; maturity pin unchanged.
- Primary deliverable = audit + matrix + ranked backlog; **one** surgical ship justified by matrix G.

## Phase 0 — Tool matrix (summary)

| # | Result |
|---|--------|
| A land | ok; clamped=false; tip `e37bd9f`; plasticity off; schema once |
| B roam(file) | ok; clamped=false |
| C name→edit | hash+node_id echo match |
| D path-only | `selector_absent`; platform.rs density **1.0** (LIVE-0012 hold) |
| E blank name | `query_name_blank` |
| F bpftime fixture | ok attachment_count=7 (LIVE-0007) |
| G miss binary | `probe_binary_not_found` **with** path; **without** path → opaque `-32000` **pre-ship** |
| H USDT | ok + `usdt_source_not_found` miss |
| I SAST | 3 paths ok |
| J heal/promote/telemetry | empty queue; main_untouched; no promote invent |
| K drain | ok drained=0 lock_free |
| L closed_loop dry_run | plan-only; LIVE-0009 adjacency (analyze gates present) |

## Batch schedule + coverage

Planned continents touched: daemon, instrument, decoder, engine, stream, cache, sast (**7/7 planned**).  
File coverage within those crates ≈ **17%** (partial by design). **Clamp rate after narrowing = 0.**  
Do **not** claim whole-repo optimized.

## Top opportunities (ranked)

1. **Shipped:** empty `path`/`sources` → `probe_sources_absent` (kill `-32000`)
2. Tip-lag honesty field on land vs `origin/main`
3. LIVE-0009 CI discovery residual
4. platform.rs pack clamp policy (prefer R3 edit)
5. Ringbuf drain vs attach latency under load
6. Dense PageRank parity / reduction KPI
7. Cold-cache SAST Δ honesty
8. Adaptive τ multi-turn roam
9. Rust codegen template epic (prefer LIVE-0010 refuse)
10. Path-only density only when `named_decl_in_file≥L`
11. Enforce `agent_tool_paths` optimal in prompts

## What changed (code)

- `ClientRefuseCode::ProbeSourcesAbsent` / `probe_sources_absent_refuse`
- `attach_bpftime_probes`: empty sources → `Ok(refuse)` not `Err(PlatformError)`
- MCP schema + allowlist advertisement; unit/dispatch tests
- **Big-O:** refuse \(O(1)\); happy path unchanged

## Proof status

- Unit: `live_00*` 29 passed; `structured_refuse` matched tests green; clippy `-D warnings` on daemon.
- Live: plane still pre-ship for G empty-sources → stamp **`unit_proven`** only until redeploy.

## Non-claims / residual

No multi-host / L5 / edge widen / new tool/mode / maturity mutate / whole-corpus claim.  
Residuals: LIVE-0009; LIVE-0013 post-redeploy; tip docs-lag; unlock absent.
