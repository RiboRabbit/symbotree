# PLATOPT-3204 — Agent Prompt Pack (Component-wise closed-loop campaign)

Ready-to-copy prompt for Phase 25 after PLATOPT-3203.
`catalog.next_open(25)` → **PLATOPT-3204** until marked implemented.

Drive against the **private** Symbotree MCP plane with preset **`all`**
so `run_closed_loop` / `list_promote_status` (and optional surgery) are available.
Public Cloud Run `autonomy-edge` is inspection-only — never widen it.

---

## Prerequisites (operator)

1. Private plane reachable with closed-loop tools (`all`).
2. PLATOPT-3201..3203 evidence present — consume; do not redo inventory/ingest/probe.
3. Branch `cursor/platopt-3204-*-89e6` (or continue Phase-25 branch).
4. Read:
   - `docs/project-files/13-platopt/PLATOPT-3200-mcp-strict-platform-self-heal-optimize.md` (§6 PLATOPT-3204)
   - `docs/project-files/13-platopt/PLATOPT-3204-component-closed-loop-campaign.md`
   - Prior evidence JSONs under `docs/project-files/13-platopt/`
5. Honour pack_context R1–R7.

---

## Prompt (copy below)

```text
You are implementing PLATOPT-3204 (Component-wise closed-loop campaign)
for epic PLATOPT-3200. You are a Principal Architect agent. Work MCP-strict.

Catalog: agents/tickets.yaml Phase 25; next_open() must be PLATOPT-3204 until
you mark it implemented. PLATOPT-3201..3203 are already implemented — consume
their evidence; do not re-inventory crates, redo the static ingest matrix, or
re-run the full probe→telemetry campaign unless a queue is missing/stale.

Prerequisite: private plane MCP (symbotree-private-plane) with preset **all**
so run_closed_loop / list_promote_status (and optional execute_ast_surgery) are
available. If private plane is down: say so once with honesty, do not fake
MCP-strict DoD, and stop (honesty-closed path is valid).

## Architect proposed plan (this run)
1. Unlock private-plane closed-loop tools (`all`). Never touch public autonomy-edge.
2. Orient from prior evidence only (3201 inventory / 3202 queue / 3203 probe soft).
3. Demo mode: run_closed_loop {demo:true, dry_run:true} → list_promote_status
   → apply sandbox → list_promote_status.
4. Platform mode: ticket-scoped .symbotree/platopt-3204-heal-queue.json covering
   ≥3 first-party crates; dry_run → apply sandbox; never clobber 3202/3203.
5. Prefer closed-loop forever. Optional execute_ast_surgery only if needed.
6. Prove: demo green AND platform ≥3 crates AND main_untouched=true /
   force_push_main=false AND CI gates listed.

## Non-negotiable invariants
- Private plane only (`all`). Public Cloud Run stays autonomy-edge.
- Sandbox / shadow artifacts only. Never force-push main.
- Queue JSON / promote-status / sandbox dirs only for durable side effects.
- Do NOT reopen STREAM-302 / pack_context schema.
- Blast radius ≤ small crate set (≥3). Policy governor is 3205.

## Goal
list_heal_queue → run_closed_loop (dry_run) → list_promote_status →
run_closed_loop (apply sandbox) → list_promote_status.
Demo path green + platform path ≥3 crates. No edge changes. No L5 merge.

## Report back
- Campaign target crates (≥3) and queues used
- Demo + platform dry_run/apply + promote_status asserts
- Optional surgery yes/no
- Evidence path + catalog next_open (expect PLATOPT-3205)
```

---

## Successor

After implement: `catalog.next_open(25)` → **PLATOPT-3205** (blast-radius & heal policy governor).
