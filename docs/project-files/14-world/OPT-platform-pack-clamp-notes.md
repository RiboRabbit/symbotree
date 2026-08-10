# OPT-platform-pack-clamp

## Status

**live_proven_post_redeploy** (surgical clamp `recovery_hint` honesty). Preferred PackAvoid path already `clamped=false` on live tip under B=8000 (thr≥95 / R3 edit). Forced `budget_tokens=20` on tip `5b0833c` returns `clamped=true` with `recovery_hint.action=narrow_pack_or_r3_edit`, `claim_bound=clamp_truncation_not_full_intent_prefer_R3_edit_or_higher_threshold`, `mcp_tools_new=0`.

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

Prior adjacency measure (attach ok / drain 0/0) left **p95 not instrumented**. That residual is shipped separately as **OPT-ringbuf-drain-observe** (`unit_proven`; live p95 fields need redeploy of that PR). This stamp does **not** claim OPT-ringbuf shipped.

## Non-claims

No multi-host / unlock / L5 / edge widen / maturity mutate / new tool or mode.

## Local CI

Full CircleCI-equivalent local suite run under `LOAD=0` / `SYMBOTREE_SIGMA_WEIGHTS_LOAD=0`:

- `cargo fmt --all -- --check` · `clippy --workspace --all-targets -D warnings` · `test --workspace` · bootstrap ×2 · differential SAST · ruff · pytest unit — **green**
- COGARCH-3522 dry retrain: `committed_sources_only` ingest skips ephemeral `.symbotree/` clinic/trail/live heal so `n_train=125` / pin `57319b31…` bit-reproduces without maturity overwrite
- CircleCI PR checks red with `free-plan-no-credits-available` (jobs never started) — not a code failure; local suite green. Config: serialize gate + medium SAST executor to cut Free-plan burn; restore credits under org Plan then re-run.

Also fixed CI hygiene discovered while running the suite: LIVE-0012 `index_reply_bounded` validator, ruff unused `os`, WORLD-3605/3606 `cal_gate.passed` under LOAD=0 pin.
