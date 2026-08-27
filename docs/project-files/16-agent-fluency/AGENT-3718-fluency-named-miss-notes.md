# AGENT-3718 — Fluency named-miss continuation

**Status:** Implemented (`live_proven_post_redeploy` after PR #314)  
**Epic:** AGENT-3700 (follow-on; does **not** reopen `next_open(47)`)  
**Product:** Fluency  
**Depends on:** AGENT-3717 continuation rail; LIVE-0005 named-miss honesty  

## Intent

AGENT-3717 continuation treats a query hit (`hash`+`node_id`) as `bind_edit`.
A LIVE-0005 named zero-match is **`ok=true` + `not_found=true` + `match_count=0`**,
not `ok=false`. After `heal_off_by_one samples/heal-queue/known_bug.rs` queried
the Mut default `RawSQLExecution`, `--last-reply` advanced to
`pack_context` mode=edit with unbound `<H_node_from_query>` placeholders and
labeled that step `bind_edit`. That is \(E=1\) (\(+200\) on the frozen \(J\)
model): the agent either retries the same miss or invents land/roam.

Out-of-box move: **named miss is the next playbook**. Comprehend the file
(`pack_context` mode=comprehend on `last.path`). Never emit placeholder hashes.
Non-edit playbook steps (e.g. `list_promote_status` → `run_closed_loop`) use
`continuation_kind=advance`, not `bind_edit`. `mcp_tools_new=0`. Catalog
\(|P|\le 32\) unchanged. Job A with a real hash still binds edit Ĵ=20.

## Mechanism

`compile_continuation` after hash-bind, before planned-call advance:

| Observation | `continuation_kind` | Next call |
|-------------|---------------------|-----------|
| `not_found=true` or `match_count=0` with `name` | `named_miss` | `pack_context` mode=comprehend on `path` |
| planned next is edit but hash/node_id still `<…>` | `named_miss` | same comprehend (never placeholders) |
| planned next is not edit | `advance` | that unique playbook call |
| query `hash`+`node_id` (3717) | `bind_edit` | bound `pack_context` mode=edit |

Remaining Ĵ stays `CONTINUATION_J_HAT=20` (Read, \(E=0\)). Placeholder edit
would have been \(T_{\mathrm{last}}+200\).

## Invoke

```text
cargo run -p symbotree-daemon --bin symbotree-mission-compiler -- compile \
  --goal "heal_off_by_one samples/heal-queue/known_bug.rs" \
  --last-reply '{"ok":true,"not_found":true,"match_count":0,"name":"RawSQLExecution","path":"samples/heal-queue/known_bug.rs"}' \
  --last-call '{"tool":"query_ast_node","arguments":{"name":"RawSQLExecution","path":"samples/heal-queue/known_bug.rs"}}'
```

Python: `compile_mission(goal, last_reply=..., last_call=...)`.

## Non-goals

No MCP `mission` tool. No public `autonomy-edge` widen. No L5 flip.
No `SYMBOTREE_ALLOW_TOOLS=all`. No land on named miss. Phase 47 stays closed.
Does not change Mut's first-call default `RawSQLExecution` (named_miss recovers).

## Live MCP (post-redeploy)

After private-plane redeploy of `origin/main` (PR #314 / `06b724e`, LIVE-0014 `lag_kind=none`): named-miss query + comprehend + `last_index` dry_run `verify_passed=true` `applied=0`. See [`AGENT-3718-live-mcp-evidence.json`](./AGENT-3718-live-mcp-evidence.json).
