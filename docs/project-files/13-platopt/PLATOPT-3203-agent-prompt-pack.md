# PLATOPT-3203 — Agent Prompt Pack (Live probe → telemetry → heal-queue)

Ready-to-copy prompt for Phase 25 after PLATOPT-3202.
`catalog.next_open(25)` → **PLATOPT-3203** until marked implemented.

Drive against the **private** Symbotree MCP plane with preset **`all`**
(or TINF-3100 live) so attach/detach/drain are available.
Public Cloud Run `autonomy-edge` is inspection-only — never widen it.

---

## Prerequisites (operator)

1. Private plane reachable with probe + queue tools (`all` / TINF).
2. PLATOPT-3201 inventory + PLATOPT-3202 ingest evidence present — consume; do not redo.
3. Branch `cursor/platopt-3203-*-35b3` (or continue Phase-25 branch).
4. Read:
   - `docs/project-files/13-platopt/PLATOPT-3200-mcp-strict-platform-self-heal-optimize.md` (§6 PLATOPT-3203)
   - `docs/project-files/13-platopt/PLATOPT-3203-probe-telemetry-ingest.md`
   - `docs/project-files/13-platopt/PLATOPT-3201-inventory-evidence.json`
   - `docs/project-files/13-platopt/PLATOPT-3202-ingest-evidence.json`
5. Honour pack_context R1–R7. Preserve MCPOPS-3004 honesty.

---

## Prompt (copy below)

```text
You are implementing PLATOPT-3203 (Live probe → telemetry → heal-queue feedback)
for epic PLATOPT-3200. You are a Principal Architect agent. Work MCP-strict.

Catalog: agents/tickets.yaml Phase 25; next_open() must be PLATOPT-3203 until
you mark it implemented. PLATOPT-3201 and PLATOPT-3202 are already implemented —
consume their evidence; do not re-inventory the whole crate matrix or redo the
static multi-signal ingest matrix.

Prerequisite: private plane MCP (symbotree-private-plane) with probe + queue tools.
Prefer allow-tools **all** (or TINF-3100 live) so attach/detach/drain are available.
If private plane is down OR bpftime/CLI is unavailable: say so once with explicit
honesty (live=false / bpftime_available=false), do not fake MCP-strict DoD, and
stop (honesty-closed path is valid — never claim live when missing).

## Architect proposed plan (this run)
1. Unlock private-plane probe tools (`all` / TINF). Never touch public autonomy-edge.
2. Build a **required target set** (multi-file OK) from:
   - PLATOPT-3201 inventory hot paths / query hits
   - PLATOPT-3202 queue components that look runtime-relevant (daemon, engine,
     instrument, decoder, …)
   - Any additional first-party or sample paths the architect judges required
3. MCP may be given that full required set for discovery/attach scoping — this is
   “access to the files we need,” NOT “instrument the entire product.”
4. Operate: list_probe_targets → selective attach → brief exercise → drain/list
   telemetry → ingest actionable events (ticket-scoped queue) → ALWAYS detach.
5. Prove either (A) live=true + bpftime_available=true with telemetry and/or a
   queue item, or (B) explicit idle/unavailable honesty. Selective-only forever.

## Non-negotiable invariants
- Private plane only for probes / queue ingest (all or TINF). Public Cloud Run
  stays autonomy-edge — never widen AUTONOMY_EDGE_TOOLS, never
  SYMBOTREE_ALLOW_TOOLS=all on a public URL.
- Target any required Symbotree paths via MCP `path`/`sources`, but attach only
  selective high-risk AST hashes. NO full-binary instrumentation.
- Queue JSON only for durable side effects (e.g. .symbotree/platopt-3203-heal-queue.json).
  Do NOT mutate durable first-party source.
- Do NOT call run_closed_loop or execute_ast_surgery (3204+).
- Do NOT reopen STREAM-302 / pack_context schema / CTXPACK heal-path code except
  as read-only consumers.
- Always detach on success and failure paths.
- Do NOT force-push main. Prefer sandbox branch + PR.
- Prefer pack_context (R1–R7) for comprehension; grep/glob to locate.
- Preserve MCPOPS-3004 honesty.

## Goal
Close the runtime feedback loop via MCP only:
list_probe_targets → selective attach → exercise → drain/list telemetry →
map actionable events into heal-queue → detach.
No surgery. No closed-loop campaign. No edge changes.

## Execute exactly
1) Orient — pack_context comprehend on required target set; short required_targets list.
2) Discover — list_probe_targets; selective hashes only.
3) Attach — attach_bpftime_probes (selective, multi-file OK); capture honesty.
4) Exercise + drain — document command; list_telemetry_events / drain_probe_telemetry.
5) Map → queue — ingest_heal_queue into .symbotree/platopt-3203-heal-queue.json;
   list_heal_queue; inject_bug=false unless documented sample demo.
6) Detach — always.
7) Evidence — PLATOPT-3203-probe-evidence.json with summary invariants.
8) Ticket docs + catalog — mark implemented; leave 3204..3206 pending;
   verify next_open(25) → PLATOPT-3204.
9) Local CI — ruff + pytest -m "not integration"; prefer cargo fmt/clippy/test.
10) Commit / push / PR vs main.

## Report back
- Required target set; honesty; selective hashes; telemetry; queue; detach;
  evidence path; next_open; confirm no surgery/closed-loop/edge/STREAM-302,
  source_mutation=false, selective_only=true, detached=true
```

## Scope boundary

3203 = L2 live probe feedback only (MCP-operated, multi-file selective).
Closed-loop heal campaign = **3204**. Policy governor = **3205**.
