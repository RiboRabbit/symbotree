# LIVE-0007 — bpftime allowlisted debug-binary attach fixture

**Status:** `live_proven_post_redeploy`  
**Ship PR:** https://github.com/RiboRabbit/symbotree/pull/246 (merged → tip `e37bd9f…`)  
**Postdeploy docs PR:** https://github.com/RiboRabbit/symbotree/pull/247  
**Evidence:** `docs/project-files/14-world/LIVE-0007-bpftime-allowlisted-binary-evidence.json`

## Tip lag call (closed)

| Ref | SHA |
|-----|-----|
| `origin/main` | `e37bd9f…` (Merge PR #246) |
| Plane `world_commit.tip_git_sha` | `e37bd9f…` — **equals main** |

## Live prove (post merge + redeploy)

| Call | Result |
|------|--------|
| `attach_bpftime_probes` binary=`.symbotree/fixtures/bpftime_attach_victim` path=`raw_sql.c` | `ok=true` `attachment_count=7` `rootless=true` |
| Missing binary | `ok=false` `refuse_code=probe_binary_not_found`; recovery → allowlisted ELF |
| LIVE-0008 USDT fixture attach | `ok=true` `attachment_count=3` |
| LIVE-0005 blank name | `query_name_blank` |
| LIVE-0012 path-only `platform.rs` | `selector_absent=true` `named_decl_density=1.0` |
| land | `mcp_tools_new=0` `promote_ready=false` `e4_fs_stitch=absent_single_host_poc` maturity cal_gate pass |

## What shipped (PR #246)

1. **Binary:** `.symbotree/fixtures/bpftime_attach_victim` (ELF64 x86-64, `gcc -O0 -g`)
2. **Source:** `.symbotree/fixtures/bpftime_attach_victim.c`
3. **Attach source:** `.symbotree/fixtures/raw_sql.c`
4. LIVE-0011 refuse shape held; recovery points at allowlisted ELF
5. Unit + daemon_rpc + schema tests; full local Rust CI green

Complexity: attach \(O(|targets|)\); fixture staging \(O(|bytes|)\); refuse \(O(1)\).

## Explicit non-claims

No multi-host / L5 / edge widen / maturity mutate / new tool/mode / `samples/**` write enablement.  
`/usr/bin/true` alone ≠ LIVE-0007 done (partial smoke only).

## Residual

- **LIVE-0009** — closed-loop CI discovery
- Multi-host unlock still absent
