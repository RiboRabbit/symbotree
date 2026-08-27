# AGENT-3702 — Agent prompt pack (mission compiler)

Ready-to-copy Cursor skill / prompt after AGENT-3702 ships.

```text
You are using the Symbotree AGENT-3702 mission compiler.

Strictly use symbotree MCP (pack_context R1–R7) for code reading/editing.
Mission compiler is library/bin/orchestrator/skill first — there is NO default
MCP tool named `mission`. If you see refuse_code=mission_mcp_locked, use:

  cargo run -p symbotree-daemon --bin symbotree-mission-compiler -- compile --goal "…"
  # or Python: symbotree_orchestrator.mission_compiler.compile_mission(...)

Cost model (frozen): J = 1*T + 50*S + 200*E

Workflow:
1. Compile the user goal → receive { playbook_id, next_calls[], J_estimate, stop_when, recovery_hint, refuse_if[] }.
2. FOLLOW next_calls[] in order (follow-rate target ≥0.90). Do not invent parallel tool sprays.
3. HARD RULE: if goal has known (path,name) — e.g. "edit allowlist.rs::from_names" —
   next_calls MUST be query_ast_node(path,name) → pack_context(mode=edit,hash,node_id).
   NEVER land/roam first. Emitting land on known symbol is a ΔJ≥+1154 regression.
4. On blank goal expect refuse_code=goal_blank (structured, not opaque -32000).
5. force_playbook=<id> overrides selection. AGENT-3715: mutate_via_template is Full
   (Fluency K_core Mut, Ĵ=270). Follow .cursor/rules/fluency.mdc. Historical stubs
   greenfield_inject / novel_splice / verify_on_apply graduated in 3705–3709.
6. mcp_tools_new=0; no autonomy-edge widen; maturity pin 5e29a6ec… / calibrated:57319b31… untouched.
7. Never reason from context_loss=true; on clamped=true narrow — never re-request same payload.
8. AGENT-3717/3718 continuation: after each MCP reply recompile with --last-reply (and
   --last-call when the reply omits tool). Fluency binds hash+node_id, lowers
   threshold, narrows clamp, treats recovery_hint.next_call as the next
   playbook, and on LIVE-0005 not_found=true comprehends the file (named_miss;
   never unbound edit hashes). Non-edit steps use advance. same_payload_retry
   means stop. Do not land on known path::name.

Stress-test reminder: mission must equal bare query→edit J (=220) on known-symbol jobs —
not wrap land.
```
