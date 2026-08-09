# LIVE-0012 — Path-only `query_ast_node` named-decl index re-rank

**Status:** `live_proven_post_redeploy`  
**Deps:** CTXPACK-1903 \(L=100\); COGARCH-3525 `selector_absent`; LIVE-0005 path_policy  
**Ship PR:** #240 · merged as `474181a…`  
**Non-goals:** no LIVE-0010 / LIVE-0007/0008; no new MCP tool/mode; no multi-host unlock invent; no L5; no maturity retrain; no autonomy-edge widen; do not clear `selector_absent`; do not raise \(L\).

## Tip match (post-redeploy)

| Surface | SHA |
|---------|-----|
| `main` / plane `tip_git_sha` | `474181a…` (Merge PR #240) |

Live path-only on `platform.rs`: **`named_decl_in_page=100`**, **`named_decl_density=1.0`**, **`comment_in_page=0`**, with `index_rank=named_decl_priority` and `selector_absent=true`.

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
| Unit | **100 / 100** | **1.0** | **0** |
| Live post-redeploy | **100 / 100** | **1.0** | **0** |
| File totals | named_in_file=153, comment_in_file=2094 | — | — |

Target \(\mathrm{density}\ge 0.8\) **met unit + live**.

## Complexity

\[
T_{\mathrm{path\_only}}=O(N)\ \mathrm{scan}+O(L)\ \mathrm{emit},\quad L=100\ \mathrm{fixed};\quad
\mathrm{space}=O(N)\ \mathrm{partition}
\]

Named / hash / node_id selectors bypass this path (zero asymptotic tax).

## Post-redeploy non-regress

| Check | Result |
|-------|--------|
| LIVE-0005 blank | `ok=false` `refuse_code=query_name_blank` |
| LIVE-0005 path-only hello | `selector_absent=true` + `index_rank` stamped; `function_definition` first |
| LIVE-0011 roam no-focus | `refuse_code=roam_focus_absent` structured |
| LIVE-0004 land budget floor | `ok=false` structured (clamped preview) |
| `mcp_tools_new` | 0 |
| maturity `5e29a6ec…` | unchanged |
| `e4_fs_stitch` | `absent_single_host_poc` |
| `promote_ready` | false |

## Residual (out of scope)

- LIVE-0010 rust surgery codegen — **live_proven_post_redeploy** (PR #242 → tip `535f1f2…`)
- LIVE-0007/0008 env/fixture enablement
- Multi-host unlock / L5 / `promote_ready`

## Stress-test

1. Agents that ignore `selector_absent` and treat the dump as locate still thrash — re-rank only reduces comment poison; R3 name→edit remains required.
2. Tiny files (\(N\le L\)): full page returned; rank still applies; density may be \(<0.8\) if the file has few decls — honesty fields still stamp.
3. Comment-only files: page may still be comment-dominated; `kinds_filter` documents the policy; falsifier requires ≥90% comments **without** that honesty.
4. Hard-filter drop comments rejected (`hard_filter=false`).
5. Raising \(L\) rejected.
