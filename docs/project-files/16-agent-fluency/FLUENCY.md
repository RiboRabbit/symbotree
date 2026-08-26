# Fluency

**Product name** for the private-plane agent tool (AGENT-3700 field). Not a Lovable/Bolt clone. Not ragbit.

**Job:** compile a goal into playbook `next_calls[]` and run them on the existing 17 MCP tools so a **full-scale repo** (services, config, tests, PR) is developed under admit/verify.

**Not in scope:** consumer preview iframe, WebContainers, public `pack_context`, daemon merge of `main`, new MCP `mission` tool.

## How to invoke

```text
cargo run -p symbotree-daemon --bin symbotree-mission-compiler -- compile --goal "…"
```

Cursor agents: follow `.cursor/rules/fluency.mdc`.

## Mut rail (AGENT-3715)

`mutate_via_template` is **Full**. Ĵ=270. `next_calls`: `query_ast_node` → `pack_context` edit → `execute_ast_surgery` (K_core `replacement_kind`, `dry_run=true`).

Job A (`edit path::name`, Ĵ=220) is unchanged. Kind tokens must be exact (`parameterized_query`, not the word “parameterize”).

**Comprehend rail:** goals like “understand / explain / how does / what is / use case / benefits” with no `path::name` select `explore_unknown_crate` (land→roam a **file**). A kind token in that wording does **not** steal Mut. Known `path::name` without edit/fix/patch selects `locate_known_symbol` (query → pack comprehend, Ĵ=130) — never land-first, never Job A edit-pack. Job A stays for `edit path::name`.

Live private-plane smoke after PR #308 redeploy: `live_proven_post_redeploy` on tip `85d4728` (lag none). Mut dry_run on `RawSQLExecution` admitted with `applied=0`. See `AGENT-3715-live-mcp-evidence.json`.

Live private-plane smoke after PR #311 MCP redeploy: `live_proven_post_redeploy` on tip `35cd6fe`. `query_ast_node(PLAYBOOKS)` returns `const_item` (not `call_expression`); `SCHEMA_VERSION=8`; comprehend+known compiles to `locate_known_symbol` Ĵ=130. See `AGENT-3700-comprehend-known-live-mcp-evidence.json`.
