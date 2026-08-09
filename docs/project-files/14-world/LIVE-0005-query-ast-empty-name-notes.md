# LIVE-0005 — query_ast_node empty-name / selector honesty

**Status:** `live_proven_post_redeploy`  
**Scope:** LIVE-0005 only. No multi-host invent; no LIVE-0004 redesign; no new MCP tool/mode.  
**Merged:** PR #235 → tip `bc9c106…`; live private-plane reconfirm 2026-08-09

## Policy (chosen; not re-litigated)

| Case | Shape |
|------|--------|
| Empty / whitespace `name` (no hash/node_id) | `ok=false`, `refuse_code=query_name_blank`, `recovery_hint`, ticket `LIVE-0005` |
| Path-only | unchanged 3525: `selector_absent=true`, `path_policy=suboptimal_index_dump` |
| Named zero-match (name absent from source text) | `ok=true`, `not_found=true`, `match_count=0`, `recovery_hint` |
| Name present in raw text but not AST | `ok=false`, `masked_parse=true` (honest CACHE-203 path; not blank-name accident) |

**Why ok=true on miss:** [Senior Developer / QA Architect] transport/search completed; miss ≠ refuse. Agents distinguish via `not_found` or `match_count==0`.

**Complexity:** blank refuse \(O(1)\) before parse; miss stamp \(O(1)\) field insert. Never \(\Theta(N)\) full-repo pack.

## Recovery playbooks

1. **Blank name:** read `recovery_hint.next_call` → supply non-empty `name` → `pack_context edit` with returned hash+node_id.
2. **Named miss:** treat `not_found` / `match_count=0` as miss → correct name or `land→roam(file)`; do not edit.
3. **masked_parse substring:** name exists in raw source but not AST → narrow with hash/node_id after staging; do not treat as locate success.

## Post-redeploy live (tip `bc9c106`)

- Plane tip == workspace tip (`bc9c106` = PR #235 merge); **no lag**
- Empty / whitespace → `ok=false` + `refuse_code=query_name_blank` + `recovery_hint` (not opaque `-32000`)
- Path-only → `selector_absent` + `path_policy=suboptimal_index_dump` (3525 non-regress)
- Named miss with source-absent name → `ok=true` + `not_found=true` + `match_count=0`
- Recovery blank→`query_ast_node`→edit(`hash`,`node_id`) succeeds (`hash_match_count=1`)
- LIVE-0004 refuses still green (`land_budget_floor` / `roam_focus_not_file` / `world_id_blank`)
- Cal on \(H'\); sticky `e4_fs_stitch=absent_single_host_poc`; `promote_ready=false`; maturity `5e29a6ec…` unchanged
- Unlock absent; `multi_host_claimed=false`; fleet posture `single_host_proven`

**Probe note:** Phase 0 used `does_not_exist_xyzzy`; that literal now lives in the LIVE-0005 unit test inside `platform.rs`, so live calls hit the honest `masked_parse` substring branch. A3 live proof uses a source-absent name (`TotallyAbsentSymbolQqqq999`).

## Tests

- Unit: `live_0005_*` in `platform.rs` + allowlist edge non-regress (PR #235)
- Live: Phase 0 baseline + post-redeploy matrix on tip `bc9c106`
- Docs stamp: this PR (mirror LIVE-0004 PR #234)

## Non-regress

LIVE-0004 structured refuse; WORLD-3608 unlock-absent / `single_host_proven`; 3508–3525 envelopes; maturity sha256 `5e29a6ec…`.

## Residuals (not this ticket)

LIVE-0007..0010; L5 forbidden; multi-host remains unlock-gated.

## Stress-test

1. Redeploy lag false-positive “proven” — claim only when plane tip includes PR #235 shapes (this run: tip match).
2. Agents ignoring `not_found` still thrash into edit on miss.
3. Blank refuse without `recovery_hint` would regress machine recovery.
4. Stricter `ok=false` on zero-match breaks legit search-miss clients that branch on `ok` alone.
