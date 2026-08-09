# LIVE-0008 — USDT JIT fixture under session allowlist

**Status:** `live_proven_post_redeploy`  
**Ship PR:** https://github.com/RiboRabbit/symbotree/pull/244 (merged → tip `41155c4…`)  
**Postdeploy docs PR:** https://github.com/RiboRabbit/symbotree/pull/245  
**Evidence:** `docs/project-files/14-world/LIVE-0008-usdt-jit-fixture-evidence.json`

## Phase 0 choice

**Chose LIVE-0008** (not LIVE-0007).

| Candidate | Phase 0 finding | Cost to happy path |
|-----------|-----------------|--------------------|
| LIVE-0008 | Missing `.symbotree/**` JIT → opaque `-32000` session-cache-miss; non-JIT refuse already live | Drop JS fixture under `.symbotree/fixtures/` — \(O(\|bytes\|)\) |
| LIVE-0007 | Missing binary → `probe_binary_not_found` (good); `/usr/bin/true` already attaches | Stage allowlisted debug ELF — heavier; left residual |

## What shipped

1. **Fixture:** `.symbotree/fixtures/gc_heavy_app.js`
2. **Refuse:** `usdt_source_not_found` (ticket `LIVE-0008`) for missing allowlisted JIT — not opaque `-32000`
3. **Recovery hint:** LIVE-0011 `usdt_language_unsupported` → fixture path
4. Schema descriptions + unit/daemon_rpc tests

Complexity: inject \(O(|span|)\); refuse \(O(1)\).

## Live prove (post merge + redeploy)

| Tip | SHA |
|-----|-----|
| origin/main | `41155c4…` (Merge PR #244) |
| Plane `world_commit.tip_git_sha` | `41155c4…` — **equals main** |

| Call | Result |
|------|--------|
| `inject_usdt_markers` `.symbotree/fixtures/gc_heavy_app.js` | `ok=true` `marker_count=3` `wrote=false` |
| `attach_usdt_probes` same path | `ok=true` `attach_mode=usdt_marker` `attachment_count=3` |
| Missing allowlisted JIT | `ok=false` `refuse_code=usdt_source_not_found` (not `-32000`) |
| Non-JIT `raw_sql.c` | `usdt_language_unsupported`; recovery points at fixture |

## Non-regress (live)

- LIVE-0011: `usdt_language_unsupported`, `probe_binary_not_found`
- LIVE-0010: `language_unsupported_codegen`
- LIVE-0005: `query_name_blank`
- LIVE-0012: `selector_absent=true`, `named_decl_density=1.0`
- C surgery dry_run: `planned=1`, `applied=0`
- land: `mcp_tools_new=0`, `promote_ready=false`, `e4_fs_stitch=absent_single_host_poc`, maturity cal_gate pass / sha256 `5e29a6ec…`

## Residual

- **LIVE-0007** — bpftime allowlisted debug-binary fixture enablement
- Multi-host unlock still absent

## Explicit non-claims

No LIVE-0007 ship; no multi-host / L5; no edge widen; no `samples/**` write enablement; no new MCP tool/mode; no false USDT success.
