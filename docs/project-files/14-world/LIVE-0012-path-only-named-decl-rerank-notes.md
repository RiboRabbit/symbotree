# LIVE-0012 — Path-only `query_ast_node` named-decl index re-rank

**Status:** `unit_proven` (tip lag — **not** `live_proven_post_redeploy`)  
**Deps:** CTXPACK-1903 \(L=100\); COGARCH-3525 `selector_absent`; LIVE-0005 path_policy  
**Ship PR:** #240 · branch `cursor/live-0012-path-only-rerank-464b`  
**Non-goals:** no LIVE-0010 / LIVE-0007/0008; no new MCP tool/mode; no multi-host unlock invent; no L5; no maturity retrain; no autonomy-edge widen; do not clear `selector_absent`; do not raise \(L\).

## Tip lag (honest)

| Surface | SHA |
|---------|-----|
| Workspace / PR branch | `65354aa…` (LIVE-0012) |
| `main` at branch base | `910f883…` (docs PR #239 after LIVE-0011) |
| Plane `tip_git_sha` | `7798854…` (Merge PR #238 LIVE-0011) |

Live path-only on `platform.rs` still comment-dominated (no `index_rank` field). Unit proves density; live prove waits for redeploy.

## Rank policy

Priority classes (stable within class):

1. **named_decl** — Rust: `function_item` | `struct_item` | `enum_item` | `impl_item` | `mod_item` | `trait_item` | `type_item` | `const_item` | `static_item` (+ `macro_definition` | `union_item`); language-equivalents for Python/JS/TS/Go/Java/Kotlin/C/C++ fixtures
2. **other** — everything else (identifiers, punctuation, control-flow, …)
3. **comment** — `line_comment` | `block_comment` | `doc_comment` | `comment` | doc markers | `//` | any kind containing `comment`

Emit top \(L=100\). Honesty stamps (never a locate):

- `index_rank=named_decl_priority`
- `path_only_ticket=LIVE-0012`
- `kinds_filter={policy, hard_filter:false, comment_kinds_deferred:true, page_size_fixed:100}`
- `named_decl_in_page` / `named_decl_density` / `comment_in_page`

`selector_absent=true` ∧ `path_policy=suboptimal_index_dump` ∧ `toolstd_ticket=COGARCH-3525` unchanged.

## Density numbers

| Surface | named / L | density | comments in page |
|---------|-----------|---------|------------------|
| Phase 0 live baseline | ≈0 / 100 | ≈0 | ~99 (comment-dominated) |
| Unit (post-ship) | **100 / 100** | **1.0** | **0** |
| File totals (unit) | named_in_file=153, comment_in_file=2094 | — | — |
| Live plane (tip lag) | still comment-dominated | — | no `index_rank` |

Target \(\mathrm{density}\ge 0.8\) **met in unit**.

## Complexity

\[
T_{\mathrm{path\_only}}=O(N)\ \mathrm{scan}+O(L)\ \mathrm{emit},\quad L=100\ \mathrm{fixed};\quad
\mathrm{space}=O(N)\ \mathrm{partition}
\]

Named / hash / node_id selectors bypass this path (zero asymptotic tax).

## What is given up

Path-only remains suboptimal vs R3 name→edit. Comment spans may fall off the first page (still findable via name/hash/node_id).

## CI / regression

- `cargo fmt --check`; `LOAD=0 cargo clippy --workspace --all-targets -- -D warnings`; `LOAD=0 cargo test --workspace` green
- LIVE-0005 blank/miss/path-only/edit hold
- LIVE-0011 five structured refuses hold
- LIVE-0004 allowlist + live sample hold
- allowlist: still 8 edge tools; `pack_context` off edge; `mcp_tools_new=0`
- Pins: `LOAD=0`, `PLASTICITY=0`; no `PROMOTE_AUTHORIZE` / `SYNC_*` / `HUMAN_UNLOCK_3523`; maturity `5e29a6ec…` frozen

## Residual (out of scope)

- LIVE-0010 rust surgery codegen
- LIVE-0007/0008 env/fixture enablement
- Multi-host unlock / L5 / `promote_ready`
- `live_proven_post_redeploy` until plane tip matches ship

## Stress-test

1. Agents that ignore `selector_absent` and treat the dump as locate still thrash — re-rank only reduces comment poison; R3 name→edit remains required.
2. Tiny files (\(N\le L\)): full page returned; rank still applies; density may be \(<0.8\) if the file has few decls — honesty fields still stamp.
3. Comment-only files: page may still be comment-dominated; `kinds_filter` documents the policy; falsifier requires ≥90% comments **without** that honesty.
4. Simpler approach (hard-filter drop comments): would hide comment spans entirely and look more like a locate filter — rejected; we re-rank with `hard_filter=false`.
5. Raising \(L\) to “fix” density would amplify waste — rejected.
