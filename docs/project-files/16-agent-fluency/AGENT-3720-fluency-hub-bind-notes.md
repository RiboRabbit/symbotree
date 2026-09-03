# AGENT-3720 — Fluency land→roam→read continuation (LangGraph catalog)

**Status:** Implemented  
**Epic:** AGENT-3700 (follow-on; does **not** reopen `next_open(47/48/49/50)`)  
**Product:** Fluency  
**Depends on:** AGENT-3718 named-miss continuation  

Tickets live in `agents/tickets.yaml` and are consumed by the LangGraph
orchestrator (`python/symbotree_orchestrator`), not GitHub Issues.

## Intent

AGENT-3717/3718 continuation treats `clamped=true` as `narrow_clamp` and treats
playbook exhaustion as `done`. Live MCP `pack_context` replies flatten
`mode`/`path`/`focus`/`hubs` at the JSON root (no nested `arguments`). That
made `infer_last_call` emit empty `{}`, so:

- clamped **land** became `{threshold: 95}` (would re-land)
- roam `focus` stayed `<source_FILE_not_directory>`
- after roam, Fluency said `done` even though `body_steps` still include READ
- `"How are you using …"` missed `comprehend_intent` (`how does` / `how do `
  only)

Out-of-box move: **land hub bind is the next playbook**. Reconstruct flattened
MCP fields; skip `narrow_clamp` for world-nav modes; bind roam `focus` from
`hubs[0].path` / `e_infinity.unique_hub_ids` / `patch[0].path`; emit
`pack_context` mode=comprehend after roam. Init still emits
`<source_FILE_not_directory>` so WORLD-4005 PEG can bind a lease FILE.
`mcp_tools_new=0`. Catalog `|P|≤32` unchanged. Job A bind_edit with a real hash
still Ĵ=20.

Catalog id is **3720** (not 3719): ponytail already shipped as AGENT-3719 in
code without a yaml row.

## Mechanism

`compile_continuation` after hash-bind / named-miss, on planned-call advance:

| Observation | `continuation_kind` | Next call |
|-------------|---------------------|-----------|
| `clamped=true` on land/roam/travel/probe/quest/evolve/merge | `advance` (not `narrow_clamp`) | planned roam, `focus` bound to hub FILE |
| roam reply + playbook exhausted | `advance` | `pack_context` mode=comprehend on that FILE |
| `"How …"` Read wording | initiation `explore_unknown_crate` | land→roam (PEG placeholder until a hub binds) |

Remaining Ĵ stays `CONTINUATION_J_HAT=20` (Read, \(E=0\)). Re-landing would
have been \(T_{\mathrm{last}}+200\).

Python `mission_compiler.py` is the LangGraph / Cursor-skill fallback and must
match the Rust bin.

## Invoke

```text
cargo run -p symbotree-daemon --bin symbotree-mission-compiler -- compile --goal "explain how fluency uses pack_context" --last-reply '{"tool":"pack_context","mode":"land","ok":true,"clamped":true,"world_id":"mission-3702","hubs":[{"path":"crates/symbotree-daemon/src/mission_compiler.rs"}]}'
```

LangGraph: `load_catalog` → `select_next` sees `AGENT-3720` as `implemented`
so `next_open(50)` stays `None`.
