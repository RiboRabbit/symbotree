# AGENT-3717 — Fluency continuation (refuse-as-playbook)

**Status:** Implemented  
**Epic:** AGENT-3700 (follow-on; does **not** reopen `next_open(47)`)  
**Product:** Fluency  
**Depends on:** AGENT-3702/3703 compiler; AGENT-3715 Mut rail  

## Intent

Phase-47 Fluency compiles a **static** `next_calls[]` at t=0. After the first MCP
reply, agents invent recovery: they retry the same payload on `clamped=true`,
reason from `context_loss=true`, and leave `<H_node_from_query>` placeholders
unbound. That is where \(H(a\mid g,R)\) explodes and \(E\) jumps from 0 to 1
(\(+200\) on the frozen \(J\) model).

Out-of-box move: **structured refuse is the next playbook**, not an error.
`compile --last-reply R` emits **one unique** next call. No new MCP tool
(`mcp_tools_new=0`). Catalog \(|P|\le 32\) unchanged. Job A without
`last_reply` stays Ĵ=220 / `land_emitted=false`.

## Mechanism

`MissionGoal.last_reply` / `last_call` → `compile_continuation` (\(O(1)\)
dispatch on honesty fields, then at most one planned-call scan):

| Observation | `continuation_kind` | Next call |
|-------------|---------------------|-----------|
| query `hash`+`node_id` | `bind_edit` | `pack_context` mode=edit with bound selectors |
| pack edit `bytes` + Mut rail | `bind_surgery` | `execute_ast_surgery` dry_run |
| `context_loss=true` | `lower_threshold` | same pack, threshold 80→60→40 |
| `clamped=true` | `narrow_clamp` | first path, or `threshold>=95` |
| `ok=false` + `recovery_hint.next_call` | `recovery_hint` | that MCP call (never `mission_compiler`) |
| fingerprint(last)==fingerprint(next) | `same_payload_retry` | refuse, `next_calls=[]` |
| known `path::name` + land | `land_on_known_symbol` | refuse (ΔJ floor retained) |

Remaining Ĵ after Loc is bound: `CONTINUATION_J_HAT=20` (Read only, \(E=0\)).
Same-payload retry would have been \(T_{\mathrm{last}}+200\).

Product-asks (“improve fluency”) without `last_reply` follow AGENT-3716 explore
initiation. Continuation is the recovery rail after an MCP reply, not a second world.

## Invoke

```text
cargo run -p symbotree-daemon --bin symbotree-mission-compiler -- compile \
  --goal "edit allowlist.rs::from_names" \
  --last-reply '{"ok":true,"hash":"…","node_id":42}'
```

Python: `compile_mission(goal, last_reply=..., last_call=...)`.

## Non-goals

No MCP `mission` tool. No public `autonomy-edge` widen. No L5 flip.
No `SYMBOTREE_ALLOW_TOOLS=all`. No hot-path SGD. Phase 47 stays closed.
