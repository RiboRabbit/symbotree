# LIVE-0004 — Structured refuse channel (notes)

**Status:** `structured_refuse_live_proven_post_redeploy`  
**Deps:** COGARCH-3525 tool-use standard; WORLD-3608 single_host_proven (unlock absent)  
**Merged:** PR #233 → tip `55e5c34…`; live private-plane reconfirm 2026-08-09  
**Non-goals:** no multi-host invent; no WorldCommit/fleet redesign; no new MCP tool/mode; no L5; no maturity retrain; no LIVE-0005..0010 sweep.

## What shipped

- Library: `crates/symbotree-daemon/src/structured_refuse.rs` — \(O(1)\) field assembly
- Wired into existing `pack_context` land / roam / `resolve_world_id` refuse paths
- Codes (Phase 0–proven only):
  - `land_budget_floor` — raise `budget_tokens` ≥ 3600
  - `roam_focus_not_file` — swap directory focus → source **file**
  - `world_id_blank` — supply non-empty `world_id`
- MCP schema copy updated (still one tool; no new mode)
- Tests: unit field shape + recovery next-call + allowlist edge non-regress
- Local CI: `cargo fmt --check`, `LOAD=0 cargo clippy --workspace --all-targets -- -D warnings`, `LOAD=0 cargo test --workspace` green

## Agent recovery playbooks (1–3)

1. **Land floor:** on `refuse_code=land_budget_floor`, re-call `pack_context` mode=land with `budget_tokens` from `recovery_hint.next_call` (≥3600).
2. **Dir focus:** on `refuse_code=roam_focus_not_file`, re-call roam with `focus=[<source_file>]` (e.g. a land hub path).
3. **Blank world_id:** on `refuse_code=world_id_blank`, re-call with a non-whitespace stable `world_id` (or omit to default).

## Honesty law (unchanged)

\[
\mathrm{human\_unlock\_3523\_multi\_host\_soak}\ \mathrm{absent}
\Rightarrow
\mathrm{multi\_host\_claimed}=0
\land e4\_fs\_stitch=\texttt{absent\_single\_host\_poc}
\land \mathrm{fleet\_posture}=\mathrm{single\_host\_proven}
\]

## Post-redeploy live (tip `55e5c34`)

- All three refuses return `ok=false` + `refuse_code` + `recovery_hint` (not opaque `-32000`)
- Hinted next-calls succeed: land@4000, roam file focus, nonempty `world_id`
- `structured_refuse.rs` query ok; daemon continent files=43
- Cal on \(H'\); sticky `absent_single_host_poc`; empty-lease `lease_refuse`; maturity `5e29a6ec…` unchanged
- unlock absent; `multi_host_claimed=false`; `promote_ready=false`

## Residual (out of scope)

- LIVE-0005..0010
- Multi-host unlock (`human_unlock_3523_multi_host_soak`)
- L5 / `promote_ready`

## Stress-test

1. Happy-path land/roam pay a few extra JSON keys only on refuse — zero tax when `ok=true`.
2. A one-line string reason would have sufficed for humans; agents need `refuse_code` + `recovery_hint.next_call` to avoid `-32000` thrash.
3. Agents that ignore hints and retry the same bad call still thrash — structured refuse cannot force compliance.
