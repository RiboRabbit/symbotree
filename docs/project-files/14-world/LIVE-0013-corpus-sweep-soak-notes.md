# LIVE-0013 — Batched corpus opportunity sweep + tool performance soak

**Status:** `live_proven_post_redeploy` (ship: `probe_sources_absent`)  
**Evidence:** `docs/project-files/14-world/LIVE-0013-corpus-sweep-soak-evidence.json`  
**Ship PR:** https://github.com/RiboRabbit/symbotree/pull/248 (merged `e3b953e`)  
**Postdeploy PR:** https://github.com/RiboRabbit/symbotree/pull/249  
**Postdeploy branch:** `cursor/live-0013-postdeploy-evidence-8420`

## Post-redeploy (2026-08-09)

| Check | Live result |
|-------|-------------|
| Plane tip vs `origin/main` | both `e3b953e` — tip lag **closed** |
| Empty sources attach | `ok=false` `refuse_code=probe_sources_absent` (no `-32000`) |
| LIVE-0007 bpftime fixture | `ok=true` attachment_count=7 |
| LIVE-0011 missing binary | `probe_binary_not_found` |
| LIVE-0008 USDT fixture | `ok=true` attachment_count=3 |
| LIVE-0005 blank name | `query_name_blank` |
| Maturity pin | `5e29a6ec…` unchanged |
| `mcp_tools_new` / unlock | `0` / absent; `e4_fs_stitch=absent_single_host_poc` |

## What shipped (recap)

Empty `attach_bpftime_probes` path/sources → structured refuse instead of opaque MCP `-32000`.  
Sweep evidence + ranked backlog remain; remaining backlog items are **not** claimed done.

## Residuals

- LIVE-0014 tip-lag honesty — **unit_proven_redeploy_residual** (PR #250); live land field pending plane redeploy
- LIVE-0009 CI discovery
- Ranked backlog (platform pack policy, ringbuf soak, …)
- Multi-host unlock still absent
