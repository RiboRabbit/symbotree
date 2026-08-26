# AGENT-3715 — Fluency Mut playbook Full (`mutate_via_template`)

**Status:** `live_proven_post_redeploy` (PR #308 tip `85d4728`; private-plane MCP lag_kind=none vs `origin/main`)  
**Epic:** AGENT-3700  
**Depends on:** AGENT-3704 Cov_K=1; AGENT-3702/3703 compiler; Job A \(\Gamma\) harness  

## Intent

Graduate `mutate_via_template` from `stub_not_yet` to **Full** and name the surface **Fluency**. Wire `next_calls` to `execute_ast_surgery` K_core without stealing Job A.

## Mechanism

- Initiation: exact K_core kind tokens or “mutate via template” / `mutate_via_template`.
- Ĵ=270 (Loc+Read+Mut). Cheaper than `novel_splice` (520); dearer than Job A (220).
- Known `path::name` + kind **keeps** Mut (whitelist). Bare `edit path::name` still locate_edit.
- `locate_edit` initiation excludes Mut-kind goals so argmin cannot pick 220 over 270.
- `mcp_tools_new=0`. No edge widen. No L5 flip.

## Gates

| Metric | Target | Measured |
|--------|--------|----------|
| force_playbook Mut | ok, maturity=full, surgery in next_calls, dry_run | ok / full / Ĵ=270 / dry_run |
| auto kind | `parameterized_query` → mutate_via_template | pass |
| Job A | `edit allowlist.rs::from_names` → locate_edit, Ĵ=220 | pass (Γ=8.64) |
| SQL helper fixture | `parameterize SQL helper` + path::name → locate_edit | pass |
| `heal_off_by_one` | Mut, not heal_queue_drain | pass |
| land on Mut | false | false |
| suite Cov_T | uncovered_count=0 | 0 (cov_t=1.0, \|F\|=146) |
| mcp_tools_new | 0 | 0 |
| live Mut dry_run | applied=0 persisted=false verify_passed | pass (`samples/intent/raw_sql.rs`) |
| live Job A | query→edit, no land | pass (`allowlist.rs::from_names`) |
| live tip_lag | none vs origin/main | `85d4728` = `origin/main` |

Live matrix: [`AGENT-3715-live-mcp-evidence.json`](./AGENT-3715-live-mcp-evidence.json).
