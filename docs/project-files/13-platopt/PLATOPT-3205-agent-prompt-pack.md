# PLATOPT-3205 — Agent Prompt Pack (Blast-radius & heal policy governor)

Ready-to-copy prompt for Phase 25 after PLATOPT-3204.
`catalog.next_open(25)` → **PLATOPT-3205** until marked implemented.
Leave **PLATOPT-3206** pending (epic gate). Phase 26 / TINF-3200 is Complete —
do not reopen sticky-host work.

---

## Prerequisites (operator)

1. PLATOPT-3201..3204 Implemented — consume inventory / ingest / probe / campaign
   evidence; do not redo those campaigns.
2. Branch `cursor/platopt-3205-*-2a07` (or continue Phase-25 branch).
3. Read:
   - `docs/project-files/13-platopt/PLATOPT-3205-blast-radius-policy.md`
   - `docs/project-files/13-platopt/PLATOPT-3200-mcp-strict-platform-self-heal-optimize.md`
     (§PLATOPT-3205 + L4/L5 + out-of-scope)
4. Honour pack_context R1–R7 when reading code. No public-edge widen.

---

## Prompt (copy below)

```text
You are implementing PLATOPT-3205 (Blast-radius & heal policy governor) for
epic PLATOPT-3200. You are a Principal Architect agent.

Catalog: agents/tickets.yaml Phase 25; next_open() / next_open(25) must be
PLATOPT-3205 until you mark it implemented. Leave PLATOPT-3206 pending.
Phase 26 / TINF-3200 is Complete — do not reopen sticky-host work.

## Architect proposed plan
1. Expand the 3205 brief into a real policy spec (caps, components, hard denies,
   classification routing, run_closed_loop operator notes).
2. Commit machine-readable `.symbotree/platopt-policy.json`.
3. Implement loader/check in orchestrator (no new MCP tool unless required).
4. Deny-case tests + catalog: after 3205, next_open(25) → PLATOPT-3206.
5. Do not mark 3206 implemented; no edge/STREAM-302/cinf reopen; no L5 merge.

## Non-negotiable invariants
- Private plane only for --allow-tools all. Never widen AUTONOMY_EDGE_TOOLS.
- Do NOT implement L5 unattended merge to main.
- Do NOT reopen STREAM-302 / pack_context ranking math; consume pack only.
- Do NOT steal or close PLATOPT-3206.

## Goal
Ship a tested blast-radius policy governor so 3204-style campaigns cannot
exceed file/intent/component caps or hard forbids.
```

---

## Successor

After implement: `catalog.next_open(25)` → **PLATOPT-3206** (cadence + catalog /
LangGraph evidence gate). Epic remains open until 3206 closes.
