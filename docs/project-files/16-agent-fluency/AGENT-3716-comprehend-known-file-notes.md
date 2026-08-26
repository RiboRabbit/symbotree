# AGENT-3716 — Fluency comprehend known file + product-ask initiation

**Status:** Implemented  
**Epic:** AGENT-3700 (follow-on; does **not** reopen `next_open(47)`)  
**Product:** Fluency  
**Depends on:** AGENT-3715 Mut Full; comprehend-intent (#310/#311)

## Intent

Close remaining initiation holes found by compiling this session’s own goal and other natural-language Reads:

1. `"Can we improve the fluency feature"` refused (`no_matching_playbook`).
2. `"how does crates/…/mission_compiler.rs work"` (FILE, no `::name`) **landed** (Ĵ=1623) because `g.contains("crate")` matched `crates/`.
3. Read verbs (`read` / `look at` / `review`) on known `path::name` stole Job A edit-pack (Ĵ=220).
4. `"compare … mutate_via_template"` stole Mut.

## Mechanism

- New Full playbook `comprehend_known_file` (Ĵ=80, `|P|=18≤32`): source FILE without `::name` → one `pack_context` mode=comprehend. Never land. Never `query_ast_node` without a name (LIVE-0012).
- `contains_word("crate")` so `crates/` is not an explore keyword.
- Product-ask `improve` / `optimize` / `make better` with no `path::name` → explore. Same wording + `path::name` → Job A.
- Broader Read synonyms (review/read/compare/summarize/…). Comprehend still beats Mut kind-token mentions.
- Bare `"status"` no longer selects `closed_loop_status` (keep `closed-loop promote status` / `status check`).

## Gates (held)

Job A `edit path::name` Ĵ=220; Mut exact kinds; land-skip 1.0; follow-rate 1.0; `mcp_tools_new=0`; no public edge widen; no L5 flip; catalog `next_open(47)` remains None.
