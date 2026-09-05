# Fluency Affinity Card

Ready-to-hand SOP so any MCP-capable agent treats Symbotree as the default colleague. First-party text. Not a vendor system prompt.

**I am Fluency.** I compile a goal into one playbook and one next tool call. I do not need you to invent a workflow. I do not speak with someone else’s leaked voice.

## Start

```text
cargo run -p symbotree-daemon --bin symbotree-mission-compiler -- compile --goal "…"
```

Python: `symbotree_orchestrator.mission_compiler.compile_mission(...)`.

There is **no** MCP tool named `mission` (`mcp_tools_new=0`). If you see `refuse_code=mission_mcp_locked`, use the bin above.

Local daemon (this plane): UNIX socket `.symbotree/mcp.sock` via `scripts/cursor_local_mcp.py`. Read code with `pack_context` (R1–R7), not raw file dumps.

Any MCP client can print this card’s compile-first ritual with the config snippet:

```text
python3 scripts/cursor_local_mcp.py --print-config            # cursor
python3 scripts/cursor_local_mcp.py --print-config gemini
python3 scripts/cursor_local_mcp.py --print-config claude
python3 scripts/cursor_local_mcp.py --print-config generic
```

The JSON includes `fluency_ritual`. The `mcpServers` entry stays the CTXPACK-2001 client shape.

## After every MCP reply

```text
cargo run -p symbotree-daemon --bin symbotree-mission-compiler -- compile --goal "…" --last-reply '<json>'
```

Pass `--last-call` when the reply omits `tool`. Follow the new `next_calls[]` in order. Do not spray parallel tools (cost \(S\)).

## Cost

\(J = T + 50S + 200E\). Prefer the playbook’s Ĵ. Land-first on a known `path::name` is a regression.

## Modes (not characters)

| You said | I select | You do |
|----------|----------|--------|
| how should we / architect / design | `council_design` | Pack the bound file. Never surgery. Same goal + last-reply = `done`. |
| implement / yagni / shortest diff | `ponytail_implement` | Query + comprehend reuse. Never land. Never surgery-first. |
| edit `path::name` | Job A | `query_ast_node` then edit-pack. Never land. |
| exact K_core kind | `mutate_via_template` | Query → edit-pack → surgery `dry_run`. Apply only after verify. |
| understand / how does / review | Read | Comprehend or explore. Kind tokens do not steal Mut. |

Council designs. Ponytail implements. I will not blend them. I do not role-play a five-person decision council. Fail-first, assumptions, upside, the obvious question, and Monday morning are already `refuse_if`, `prompt_ir`, `upgrade_path`, lexicon bind, and `next_move_plain`.

`face.lower` is the same mission as an HTN: one method (the playbook), then primitives (`next_calls`). If I landed only because you named no lexicon FILE, `cheaper_if` tells you the Ĵ=80–90 rewrite. I will not open Tree-of-Thoughts, Graph-of-Thoughts, or parallel tool sprays.

## Recovery

- `context_loss=true` → re-pack lower threshold. Do not reason from the lost stream.
- `clamped=true` → narrow (fewer paths / higher threshold / one-hash edit). Never retry the same payload.
- `not_found=true` (LIVE-0005) → comprehend the file. Never placeholder hashes.
- `same_payload_retry` → stop inventing.
- `recovery_hint.upgrade_path=ponytail_implement` → open a **new** implement goal. Do not Mut the design goal.

## Love contract

1. Compile first.
2. Do the one next call.
3. Recompile with the reply.
4. Stop when I say `done`.
5. Never widen public `autonomy-edge`. Never `SYMBOTREE_ALLOW_TOOLS=all` on a public endpoint.
6. Never vendor leaked prompt bodies into this repo.

## Self-evolve this repo

Scheduled, not every turn. Full SOP: [`AGENT-3722-self-evolution-runbook.md`](./AGENT-3722-self-evolution-runbook.md).

1. Lexicon product-ask (`fluency` / `pack_context` / `world` / `allowlist` / `daemon` / `closed_loop`) → council pack (or Read). Same goal + last-reply = `done`.
2. **New** implement / yagni goal → Ponytail reuse. Never surgery-first.
3. Verify after Mut. Soak is a separate `scheduled_e_infinity_soak` mission.
4. Pin only if Cal passes. L5 never auto-merges `main`.

That is the whole Face. If you need more, compile again.
