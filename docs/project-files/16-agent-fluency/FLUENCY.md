# Fluency

**Product name** for the private-plane agent tool (AGENT-3700 field). Not a Lovable/Bolt clone. Not ragbit.

**Job:** compile a goal into playbook `next_calls[]` and run them on the existing 17 MCP tools so a **full-scale repo** (services, config, tests, PR) is developed under admit/verify.

**Not in scope:** consumer preview iframe, WebContainers, public `pack_context`, daemon merge of `main`, new MCP `mission` tool.

## How to invoke

```text
cargo run -p symbotree-daemon --bin symbotree-mission-compiler -- compile --goal "…"
```

After an MCP reply, recompile so Fluency binds the unique next call (AGENT-3717):

```text
cargo run -p symbotree-daemon --bin symbotree-mission-compiler -- compile --goal "…" --last-reply '<json>'
```

Cursor agents: follow `.cursor/rules/fluency.mdc`.

## Mut rail (AGENT-3715)

`mutate_via_template` is **Full**. Ĵ=270. `next_calls`: `query_ast_node` → `pack_context` edit → `execute_ast_surgery` (K_core `replacement_kind`, `dry_run=true`).

Job A (`edit path::name`, Ĵ=220) is unchanged. Kind tokens must be exact (`parameterized_query`, not the word “parameterize”).

**Comprehend rail (AGENT-3716):** goals like “understand / explain / how does / what is / use case / benefits / review / read / compare” with no `path::name` select `explore_unknown_crate` (land→roam a **file**). Product-asks (“improve / optimize fluency”) also explore — they no longer `no_matching_playbook`. A kind token in Read wording does **not** steal Mut. Known `path::name` without edit/fix/patch/improve selects `locate_known_symbol` (query → pack comprehend, Ĵ=130) — never land-first, never Job A edit-pack. A source **FILE** without `::name` selects `comprehend_known_file` (Ĵ=80): `pack_context` mode=comprehend on that path; never land because the goal mentioned `crates/`. Job A stays for `edit path::name` (and `improve path::name`).

**Ponytail rail (AGENT-3719):** `ponytail` / `yagni` / `shortest diff` / `implement` selects `ponytail_implement` (Ĵ=240). `next_calls`: `query_ast_node` → `pack_context` comprehend. Never land; never surgery-first. Job A (`edit path::name`), Mut (K_core), product-ask explore, and Read (`benefits`) are unchanged. After the reuse pack the agent climbs YAGNI → in-tree → stdlib → installed dep → one line → minimum code.

Live private-plane smoke after PR #308 redeploy: `live_proven_post_redeploy` on tip `85d4728` (lag none). Mut dry_run on `RawSQLExecution` admitted with `applied=0`. See `AGENT-3715-live-mcp-evidence.json`.

Live private-plane smoke after PR #314 redeploy: `live_proven_post_redeploy` on tip `06b724e` (lag none). Named-miss LIVE-0005 → comprehend; `heal_off_by_one` dry_run on `last_index` `applied=0`. See `AGENT-3718-live-mcp-evidence.json`.

## Continuation rail (AGENT-3717 / AGENT-3718)

Refuse / clamp / context_loss / **named miss** are the next playbook. `--last-reply` emits **one** unique call: bind `hash`+`node_id` into edit, lower threshold on `context_loss`, drop extra paths on `clamped`, take `recovery_hint.next_call` on `ok=false`, or **comprehend the file** on LIVE-0005 `not_found=true` (never `<H_node_from_query>` placeholders). Non-edit playbook steps use `advance`, not a fake `bind_edit`. Same-payload retry is a structured refuse (`same_payload_retry`). Remaining Ĵ=20. Known `path::name` still never lands. `mcp_tools_new=0`.

## Continuation root-cause fix + roam→Read completion (AGENT-3720)

`infer_last_call` was discarding the flattened `mode`/`path`/`focus`/`threshold`
fields of every *real* MCP reply (it only trusted a synthetic nested
`"arguments"` object), which made `--last-reply` silently reconstruct an empty
call after any genuine `pack_context`/`query_ast_node` round trip — `clamped`
on land/roam mis-fired `narrow_clamp`'s `threshold=95` (land/roam ignore
`threshold`), and once `explore_unknown_crate`/`heavy_roam_explore`/
`world_navigate` exhausted their static `land`+`roam` `next_calls[]`, the
promised `Read` step (`body_steps: [Nav, Loc, Read]`) never fired — the agent
landed, roamed, and stopped one call short of ever reading the code it found.
Fixed: real replies now rebuild correctly, land/roam clamping advances instead
of re-narrowing a meaningless `threshold`, `roam`'s hub (or its own `focus`)
now binds into the next placeholder `focus` for any mode (not just `edit`),
and playbook exhaustion after `roam` completes the `Read` via
`pack_context mode=comprehend` on the discovered hub. See
[`AGENT-3720-continuation-root-cause-and-roam-read-notes.md`](./AGENT-3720-continuation-root-cause-and-roam-read-notes.md).
