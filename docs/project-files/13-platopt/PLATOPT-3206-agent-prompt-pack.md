# PLATOPT-3206 — Agent Prompt Pack (Cadence + catalog / LangGraph gate)

Ready-to-copy prompt for Phase 25 after PLATOPT-3205.
`catalog.next_open(25)` → **PLATOPT-3206** until marked implemented; after
close, `next_open(25) is None` and epic PLATOPT-3200 is Complete.
Phase 26 / TINF-3200 stays Complete — do not reopen sticky-host work.

---

## Prerequisites (operator)

1. PLATOPT-3201..3205 Implemented — consume evidence; do not redo campaigns
   or redesign `.symbotree/platopt-policy.json`.
2. Branch `cursor/platopt-3206-*-c8db` (or continue Phase-25 branch).
3. Read:
   - `docs/project-files/13-platopt/PLATOPT-3206-cadence-catalog-gate.md`
   - `docs/project-files/13-platopt/PLATOPT-3200-mcp-strict-platform-self-heal-optimize.md`
     (§PLATOPT-3206 + §9 epic DoD + L4/L5 + out-of-scope)
4. Mirror gate patterns: MCPOPS-3005 / TINF-3205 (do not reopen those epics).
5. Honour pack_context R1–R7 when reading code. No public-edge widen.

---

## Prompt (copy below)

```text
You are implementing PLATOPT-3206 (Continuous cadence + catalog / LangGraph
evidence gate) for epic PLATOPT-3200. You are a Principal Architect agent.

Catalog: agents/tickets.yaml Phase 25; next_open() / next_open(25) must be
PLATOPT-3206 until you mark it implemented and close the phase
(next_open(25) is None). PLATOPT-3201..3205 are Implemented — consume their
evidence; do not redo inventory / ingest / probe / closed-loop campaign /
policy. Phase 26 / TINF-3200 is Complete — do not reopen sticky-host work.

## Architect proposed plan
1. Expand the 3206 brief into an L4 cadence runbook (schedule + triage;
   human merge only; L5 out; prefer agent-local MCP).
2. Redacted attestation index pointing at 3201..3205 evidence.
3. platopt_validate LangGraph chunks + validate_platopt_cadence_gate.sh
   (mirror MCPOPS-3005 / TINF-3205).
4. Catalog: 3206 Implemented; epic Complete; next_open(25) None;
   update warm_sticky expectations so Phase 25 empties cleanly.
5. Do not invent unrelated Phase 28+; Phase 27 WORLD-3300 is the product-asked
   successor. No edge/STREAM/cinf reopen; no L5 merge.

## Non-negotiable invariants
- Private plane only for --allow-tools all. Never widen AUTONOMY_EDGE_TOOLS.
- Do NOT implement L5 unattended merge to main.
- Do NOT redesign PLATOPT-3205 policy; do NOT redo 3201..3204.
- Do NOT reopen TINF-3200 / Phase 26.

## Goal
Close PLATOPT-3200 at L4: cadence runbook + LangGraph/catalog evidence gate
so Phase 25 next_open is empty, public edge unchanged, and L5 stays parked.
```

---

## Successor

After implement: `catalog.next_open(25)` → **None**; global `next_open()` →
**None** (Phase 26 already closed; no Phase 27 invented). L5 / fleet PLATOPT /
proof-carrying promote remain vision-only (§11 of epic brief).
