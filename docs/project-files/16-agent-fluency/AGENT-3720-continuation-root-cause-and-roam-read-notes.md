# AGENT-3720 — Continuation root-cause fix: real MCP replies + the missing roam→Read step

**Status:** Implemented
**Epic:** AGENT-3700 (follow-on to AGENT-3717/3718; does not reopen `next_open(47)`)
**Product:** Fluency
**Depends on:** AGENT-3717 continuation rail; AGENT-3718 named-miss continuation

## How this was found

A symbotree-MCP-strict audit (`pack_context` comprehend → `query_ast_node` →
`pack_context` edit, per `.cursor/rules/symbotree-pack-context.mdc`) of
`compile_continuation` in `crates/symbotree-daemon/src/mission_compiler.rs`
turned up four compounding bugs, all in the AGENT-3717/3718 continuation state
machine that `--last-reply` drives. `cargo check`/`cargo test -p
symbotree-daemon` confirmed each one reproduces on the tip this repo actually
ships (no partial-merge artifact — the code compiled and its existing test
suite passed *without* the missing behavior, i.e. this was a real gap, not a
broken edit).

## Bug 1 (root cause) — `infer_last_call` discarded every real MCP reply

`infer_last_call` treated the mere presence of a `"tool"` field as proof the
JSON already had all it needed, and returned early with an **empty**
`ToolCall { arguments: {} }` whenever `"arguments"` was absent:

```rust
if let Some(tool) = last.get("tool").and_then(|t| t.as_str()) {
    if tool != "mission_compiler" && !tool.is_empty() {
        let args = last.get("arguments").cloned().unwrap_or_else(|| json!({}));
        return Some(ToolCall { tool: tool.into(), arguments: args });
    }
}
```

Every real `pack_context` / `query_ast_node` daemon reply carries `"tool"`
**and** flattens `mode`/`path`/`focus`/`threshold` at the top level — it never
nests a synthetic `"arguments"` object (only hand-written test JSON happened
to do that). So on any real `--last-reply`, this branch fired first and threw
away `mode`/`path`/`focus`/`threshold`/`hash`/`node_id`, downstream breaking:

- `planned_index` (`call_mode(prev)` was always `None` → matched the *first*
  `pack_context` entry in the playbook regardless of which call actually ran),
- `call_fingerprint` (fingerprinted every reply as `"pack_context:{}"`, so
  `same_payload_retry` could never distinguish two different real calls),
- `narrow_clamp` / `lower_threshold` (rebuilt a call missing its own `mode`).

**Fix:** only take the bare `tool`+`arguments` shortcut when there is nothing
flattened to rebuild (`nested_empty && !can_rebuild`); otherwise fall through
to the existing `matches`/`hash` and `mode` reconstruction, which already knew
how to read flattened fields. Added `budget_tokens` to the copied key list so
land/roam's own budget survives a rebuild too.

## Bug 2 — `clamped` on land/roam mis-narrowed via `threshold`

`narrow_clamp` only trims `paths` or raises `threshold`; land/roam/travel/
probe/quest/evolve/merge carry `focus`/`budget_tokens` and never `paths`/
`threshold`. Unguarded, a clamped land/roam reply got `threshold: 95` stapled
onto the *next* land/roam call — a value that mode ignores — so the daemon
would clamp again on the next round for no functional reason. **Fix:** added
`is_world_nav_mode` and skip the `narrow_clamp` branch when the clamped
call was a world-navigation mode; fall through to the ordinary advance path,
which (with Bug 1 fixed) now correctly re-binds a bounded roam instead.

## Bug 3 — the promised `Read` step never fired after `roam`

`explore_unknown_crate` / `heavy_roam_explore` / `world_navigate`'s
`body_steps` are `[Nav, Loc, Read]`, but `emit_calls_for` can only ship the
static `land` + `roam` calls in `next_calls[]` — the file to *Read* is not
known until `roam` names a hub. Once `planned` was exhausted after `roam`,
`compile_continuation` returned `continuation_kind="done"` and stopped, one
call short of ever reading the code the playbook was built to comprehend.
**Fix:** added `hub_file_from_reply` (checks `hubs[0].path`, then
`e_infinity.unique_hub_ids`, then `evolve`'s `patch[0].path`, then falls back
to the roam call's own `focus[0]`) and `comprehend_hub_file`; when the
exhausted call was `roam`, emit `pack_context mode=comprehend` on the
discovered file instead of stopping.

## Bug 4 — placeholder `focus` never got bound outside `edit` mode

`bind_placeholders` only ran inside the `call_mode(&next) == Some("edit")`
branch, so `world_navigate`'s second call (`roam`, shipped as
`focus: ["<source_FILE>"]`) advanced with the literal placeholder string
still in it — which the daemon would refuse
(`roam_focus_not_file`/`roam_focus_absent`). **Fix:** `bind_placeholders` now
also resolves a hub file into a placeholder/empty `focus` (via
`hub_file_from_reply`, skipping the AGENT-3708 `SOAK_FORCE_UNSEEN_FOCUS`
token), and is called for every advancing call, not only `edit`.

## Regression coverage

Five new `mission_compiler::tests` cases lock this in:
`fluency_mcp_roam_advances_to_comprehend_read`,
`fluency_mcp_roam_advances_to_comprehend_read_via_own_focus_fallback`,
`fluency_mcp_land_clamped_advances_to_bound_roam_not_threshold_only`,
`fluency_mcp_world_navigate_binds_roam_focus_from_land_hub`. All 497
pre-existing `symbotree-daemon --lib` tests plus the `agent_3702`/`agent_3712`/
`agent_3714`/`agent_3717`/`agent_3718`/`world_4005` integration suites stay
green.

## Non-goals

No MCP `mission` tool. No public `autonomy-edge` widen. No L5 flip. No
`SYMBOTREE_ALLOW_TOOLS=all`. `world_navigate`'s `travel`/`probe` steps still
ship `<from>`/`<to>` placeholders unbound — binding those needs a
continent/hub-id resolver this ticket does not add; tracked as follow-on.
`mcp_tools_new=0`.
