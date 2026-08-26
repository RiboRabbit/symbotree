# Fluency

**Product name** for the private-plane agent tool (AGENT-3700 field). Not a Lovable/Bolt clone. Not ragbit.

**Job:** compile a goal into playbook `next_calls[]` and run them on the existing 17 MCP tools so a **full-scale repo** (services, config, tests, PR) is developed under admit/verify.

**Not in scope:** consumer preview iframe, WebContainers, public `pack_context`, daemon merge of `main`, new MCP `mission` tool.

## How to invoke

```text
cargo run -p symbotree-daemon --bin symbotree-mission-compiler -- compile --goal "…"
```

After an MCP reply, recompile so Fluency binds the unique next call (AGENT-3716):

```text
cargo run -p symbotree-daemon --bin symbotree-mission-compiler -- compile --goal "…" --last-reply '<json>'
```

Cursor agents: follow `.cursor/rules/fluency.mdc`.

## Mut rail (AGENT-3715)

`mutate_via_template` is **Full**. Ĵ=270. `next_calls`: `query_ast_node` → `pack_context` edit → `execute_ast_surgery` (K_core `replacement_kind`, `dry_run=true`).

Job A (`edit path::name`, Ĵ=220) is unchanged. Kind tokens must be exact (`parameterized_query`, not the word “parameterize”).

## Continuation rail (AGENT-3716)

Refuse / clamp / context_loss are the next playbook. `--last-reply` emits **one** unique call: bind `hash`+`node_id` into edit, lower threshold on `context_loss`, drop extra paths on `clamped`, or take `recovery_hint.next_call`. Same-payload retry is a structured refuse (`same_payload_retry`). Remaining Ĵ=20. Known `path::name` still never lands. `mcp_tools_new=0`.
