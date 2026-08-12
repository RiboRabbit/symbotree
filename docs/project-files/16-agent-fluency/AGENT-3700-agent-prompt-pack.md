# AGENT-3700 — Agent prompt pack (Phase 47)

Ready-to-copy prompt after catalog opens AGENT-3700 / Phase 47.

```text
You are implementing AGENT-3700 Ultimate Agent Fluency Field.

Strictly use symbotree MCP (pack_context R1–R7).
Read first:
- docs/project-files/16-agent-fluency/AGENT-3700-ultimate-fluency-epic.md
- docs/project-files/16-agent-fluency/AGENT-3701-ultimate-fluency-adr.md
- docs/project-files/15-cognitive/COGARCH-3525-agent-tool-use-standard-adr.md
- docs/project-files/14-world/WORLD-3600-world-repo-multi-agent-epic.md

Cost model (frozen): J = 1*T + 50*S + 200*E
Fluency = realize J_opt + Admit∧Verify under task algebra T — not unbounded writes.

Hard non-goals:
- No new MCP tool / no new pack_context mode by default
  (mission = orchestrator + Cursor skill first; MCP mission only with human_unlock_3702_mcp_mission)
- No autonomy-edge widen / no SYMBOTREE_ALLOW_TOOLS=all on public
- No L5 auto-merge without human_unlock_3710_l5
- No fake multi-host without WORLD-3607 / AGENT-3712 unlock
- No silent maturity overwrite (pin discipline from COGARCH-3522)
- No reasoning from context_loss=true; no full-repo omniscience claims

Build order: 3701 → 3702 → 3703 → 3704 → 3705 → 3706 → 3707 → 3708 → 3709 → 3710(unlock) → 3711 → 3712(unlock) → 3713 → 3714

Start with AGENT-3701 only unless ticket says otherwise.
Known (path,name) MUST short-circuit to query_ast_node → pack_context edit — never land-first.
Restore maturity pin byte-identity if tests mutate it.
```
