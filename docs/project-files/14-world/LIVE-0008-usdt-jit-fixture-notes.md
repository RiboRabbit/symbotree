# LIVE-0008 — USDT JIT fixture under session allowlist

**Status:** `unit_proven` (awaiting PR merge + redeploy — not `live_proven_post_redeploy`)  
**PR:** https://github.com/RiboRabbit/symbotree/pull/244  
**Branch:** `cursor/live-0008-usdt-jit-fixture-a535`  
**Evidence:** `docs/project-files/14-world/LIVE-0008-usdt-jit-fixture-evidence.json`

## Phase 0 choice

**Chose LIVE-0008** (not LIVE-0007).

| Candidate | Phase 0 finding | Cost to happy path |
|-----------|-----------------|--------------------|
| LIVE-0008 | Missing `.symbotree/**` JIT → opaque `-32000` session-cache-miss; non-JIT refuse already live | Drop JS fixture under `.symbotree/fixtures/` — \(O(\|bytes\|)\) |
| LIVE-0007 | Missing binary → `probe_binary_not_found` (good); `/usr/bin/true` already attaches | Stage allowlisted debug ELF — heavier; left residual |

## What shipped

1. **Fixture:** `.symbotree/fixtures/gc_heavy_app.js` (javascript JIT, high-risk sites for USDT NOP inject)
2. **Refuse:** `usdt_source_not_found` (ticket `LIVE-0008`) when JIT path is missing under session allowlist — not opaque `-32000`
3. **Recovery hint:** LIVE-0011 `usdt_language_unsupported` `next_call.path` → `.symbotree/fixtures/gc_heavy_app.js`
4. **Schema descriptions** on `inject_usdt_markers` / `attach_usdt_probes` (no new tool/mode)
5. **Tests:** unit inject+attach, miss refuse, schema advertise, daemon_rpc MCP smoke

Complexity: inject \(O(|span|)\) AST rewrite; refuse construction \(O(1)\).

## Tip lag (honest) — post MCP redeploy

| Tip | SHA |
|-----|-----|
| origin/main | `b676c15…` (Merge PR #243) |
| Plane `world_commit.tip_git_sha` (post redeploy) | `b676c15…` — **equals main** |
| This branch / PR #244 | unmerged — **OPEN** |

Redeploy closed plane↔main lag. LIVE-0008 still absent: live
`inject_usdt_markers(.symbotree/fixtures/gc_heavy_app.js)` and attach still return
**MCP `-32000` session-cache-miss**. Missing-JIT path also still `-32000`
(`usdt_source_not_found` not live until PR tip).

**Gate for `live_proven_post_redeploy`:** merge PR #244 → redeploy plane on that tip →
expect `ok=true` + `marker_count≥1` on fixture, and miss → `usdt_source_not_found`.

## Non-regress (live on main tip)

- LIVE-0011: `usdt_language_unsupported`, `probe_binary_not_found`
- LIVE-0010: rust `parameterized_query` → `language_unsupported_codegen`
- LIVE-0005: blank name → `query_name_blank`
- LIVE-0012: path-only `selector_absent=true`, `named_decl_density=1.0`
- C surgery dry_run `raw_sql.c` / `RawSQLExecution` → `planned=1`, `applied=0`
- land: `mcp_tools_new=0`, `promote_ready=false`, `e4_fs_stitch=absent_single_host_poc`, maturity cal_gate pass

## Pins / flakiness

`LOAD=0`, `PLASTICITY=0`. Do **not** set `SYMBOTREE_SIGMA_WEIGHTS_LOAD=0` (breaks cal_gate). No `PROMOTE_AUTHORIZE` / `SYNC_*` / `HUMAN_UNLOCK_3523` / maturity retrain. Maturity sha256 `5e29a6ec…` unchanged.

Local CI green. CircleCI statuses on PR (and on main tip) all report failure at t≈0 — treat as project-wide reporting unless a job log shows a LIVE-0008-specific fail.

## Residual

- **Merge + redeploy** for LIVE-0008 live prove
- **LIVE-0007** — bpftime allowlisted debug-binary fixture enablement
- Multi-host unlock still absent

## Explicit non-claims

No live_proven; no LIVE-0007 ship; no multi-host / L5; no edge widen; no `samples/**` write enablement; no new MCP tool/mode; no false USDT success.
