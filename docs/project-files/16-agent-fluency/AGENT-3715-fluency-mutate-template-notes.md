# AGENT-3715 — Fluency Mut playbook Full (`mutate_via_template`)

**Status:** Implemented  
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

| Metric | Target |
|--------|--------|
| force_playbook Mut | ok, maturity=full, surgery in next_calls, dry_run |
| auto kind | `parameterized_query` → mutate_via_template |
| Job A | `edit allowlist.rs::from_names` → locate_edit, Ĵ=220 |
| SQL helper fixture | `parameterize SQL helper` + path::name → locate_edit |
| land on Mut | false |
| suite Cov_T | uncovered_count=0 |
