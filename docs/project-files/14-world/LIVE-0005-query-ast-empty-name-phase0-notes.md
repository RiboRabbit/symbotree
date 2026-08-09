# LIVE-0005 Phase 0 — live baseline notes

**Ticket:** LIVE-0005 only.  
**Tip:** workspace `6f2606c…` (≥ `55e5c34…` LIVE-0004 merge).  
**Unlock:** `human_unlock_3523_multi_host_soak` **absent** → `fleet_posture=single_host_proven`, `e4_fs_stitch=absent_single_host_poc`, `multi_host_claimed=false`.  
**Maturity:** sha256 `5e29a6ec…` unchanged; Cal on \(H'\).

## Envelope reconfirm (3508–3525 + 3608 + LIVE-0004)

| Check | Result |
|-------|--------|
| land → WorldCommit write | ok; sticky `e4_fs_stitch=absent_single_host_poc` |
| roam dir focus | `refuse_code=roam_focus_not_file` (LIVE-0004) |
| roam file focus recovery | ok |
| evolve | ok; never re-land |
| land budget low | `refuse_code=land_budget_floor` |
| blank world_id | `refuse_code=world_id_blank` |
| promote | `main_untouched`; `promote_ready` not set |
| mcp_tools_new | 0 |

## `query_ast_node` before (path=`platform.rs`)

1. **`name=""`** — `ok=false` via accidental `source.contains("")` (always true) labeled `masked_parse=true`. **Not** an honest blank-name contract (no `refuse_code` / `recovery_hint`).
2. **`name="   "`** — same accident when source contains spaces.
3. **path-only** — `selector_absent=true` / `path_policy=suboptimal_index_dump` (3525) — keep.
4. **`name=does_not_exist_xyzzy`** — `ok=true`, `match_count=0`, no `not_found` / recovery.

## Policy chosen (for impl)

| Case | Policy |
|------|--------|
| Empty / whitespace name (no hash/node_id) | `ok=false` + `refuse_code=query_name_blank` + `recovery_hint` |
| Path-only | keep 3525 `selector_absent` |
| Named zero-match | `ok=true` + `not_found=true` + `match_count=0` + `recovery_hint` (miss ≠ transport fail) |

**Complexity:** honesty \(O(1)\); never \(\Theta(N)\) full-repo pack.

## Non-goals (unchanged)

No multi-host invent; no LIVE-0004 redesign; no new MCP tool/mode; no L5; no maturity retrain; no edge widen.
