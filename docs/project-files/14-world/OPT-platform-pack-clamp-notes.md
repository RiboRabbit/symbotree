# OPT-platform-pack-clamp

## Status

**unit_proven** (surgical clamp `recovery_hint` honesty). Preferred PackAvoid path already `clamped=false` on live tip `97b54b1` (k≥3 thr=95; thr=80/default also unclamped under B=8000). Live `recovery_hint` on forced clamp needs private-plane redeploy → then `live_proven_post_redeploy`.

## Claim bound

`clamp_truncation_not_full_intent_prefer_R3_edit_or_higher_threshold`

## What shipped

- `apply_response_budget_clamp` stamps `recovery_hint` / `claim_bound` / `ticket` / `mcp_tools_new=0` when truncating.
- Unit tests cover forced clamp honesty + passthrough.
- `pack_context` MCP description mentions OPT-platform-pack-clamp.
- Catalog pointers: WORLD-3600 / WORLD-3608.

## PackAvoid (agents)

1. Prefer `query_ast_node(path, name)` → `pack_context(mode=edit, hash, node_id)`.
2. Else whole-file comprehend with `threshold >= 95` on mega files (`platform.rs`).
3. On `clamped=true`: follow `recovery_hint` — never re-request the same payload (R5).

## OPT-ringbuf

Measured only: attach ok (7), drain ok (0/0 dropped). **p95 not instrumented** — residual card remains.

## Non-claims

No multi-host / unlock / L5 / edge widen / maturity mutate / new tool or mode.
