# LIVE-0005 — query_ast_node empty-name / selector honesty

**Status:** `unit_proven` (awaiting MCP redeploy for `live_proven_post_redeploy`)  
**Scope:** LIVE-0005 only. No multi-host invent; no LIVE-0004 redesign; no new MCP tool/mode.

## Policy (chosen)

| Case | Shape |
|------|--------|
| Empty / whitespace `name` (no hash/node_id) | `ok=false`, `refuse_code=query_name_blank`, `recovery_hint`, ticket `LIVE-0005` |
| Path-only | unchanged 3525: `selector_absent=true`, `path_policy=suboptimal_index_dump` |
| Named zero-match | `ok=true`, `not_found=true`, `match_count=0`, `recovery_hint` |

**Why ok=true on miss:** [Senior Developer / QA Architect] transport/search completed; miss ≠ refuse. Agents distinguish via `not_found` or `match_count==0`. Stricter `ok=false` on miss would break clients that treat `ok=false` as hard error and retry forever.

**Complexity:** blank refuse \(O(1)\) before parse; miss stamp \(O(1)\) field insert. Never \(\Theta(N)\) full-repo pack.

## Recovery playbooks

1. **Blank name:** read `recovery_hint.next_call` → supply non-empty `name` → `pack_context edit` with returned hash+node_id.
2. **Named miss:** treat `not_found` / `match_count=0` as miss → correct name or `land→roam(file)`; do not edit.

## Tests

- Unit: `live_0005_*` in `platform.rs` + allowlist edge non-regress
- Integration: fail-closed CI defaults (`LOAD=0`)
- Live: Phase 0 baseline captured; post-impl live shape requires private-plane redeploy

## Non-regress

LIVE-0004 structured refuse; WORLD-3608 unlock-absent / `single_host_proven`; 3508–3525 envelopes; maturity sha256 `5e29a6ec…`.

## Residuals (not this ticket)

LIVE-0007..0010; L5 forbidden; multi-host remains unlock-gated.

## Stress-test

1. Stricter `ok=false` on zero-match breaks legit search-miss clients that branch on `ok` alone.
2. A one-line `reason` without `refuse_code` would have sufficed for humans but not for machine recovery.
3. Agents that ignore `selector_absent` still thrash on index dumps — 3525 docs + fields remain; LIVE-0005 does not fix willful ignore.
