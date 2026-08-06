# PLATOPT-3202 — Agent Prompt Pack (Multi-signal ingest)

Ready-to-copy prompt for Phase 25 after PLATOPT-3201.
`catalog.next_open(25)` → **PLATOPT-3202** until marked implemented.

Drive against the **private** Symbotree MCP plane (`autonomy` or `all`).
Public Cloud Run `autonomy-edge` is inspection-only — never widen it.

---

## Prerequisites (operator)

1. Private plane reachable with `run_sast_scan`, `ingest_heal_queue`,
   `list_heal_queue`, `pack_context`.
2. PLATOPT-3201 inventory evidence present — consume hot paths; do not re-inventory.
3. Branch `cursor/platopt-3202-*-b760` (or continue Phase-25 branch).
4. Read:
   - `docs/project-files/13-platopt/PLATOPT-3200-mcp-strict-platform-self-heal-optimize.md` (§6 PLATOPT-3202)
   - `docs/project-files/13-platopt/PLATOPT-3202-multi-signal-ingest.md`
   - `docs/project-files/13-platopt/PLATOPT-3201-inventory-evidence.json`
5. Honour pack_context R1–R7.

---

## Prompt (copy below)

```text
You are implementing PLATOPT-3202 (Multi-signal ingest matrix) for epic
PLATOPT-3200. You are a Principal Architect agent. Work MCP-strict.

Catalog: agents/tickets.yaml Phase 25; next_open() must be PLATOPT-3202 until
you mark it implemented. PLATOPT-3201 is already implemented — consume its
inventory evidence; do not redo the full crate inventory.

Prerequisite: private plane MCP (symbotree-private-plane) with autonomy tools
including run_sast_scan, ingest_heal_queue, list_heal_queue, pack_context.
If private plane is down: say so once, do not fake MCP-strict DoD, and stop.

## Non-negotiable invariants
- Private plane only for mutators / queue ingest (autonomy or all).
- Public Cloud Run stays autonomy-edge — never widen AUTONOMY_EDGE_TOOLS,
  never SYMBOTREE_ALLOW_TOOLS=all on a public URL.
- Queue JSON only: ingest may persist `.symbotree/heal-queue.json` (or ticket
  queue path). Do NOT mutate durable first-party source.
- Do NOT call run_closed_loop, execute_ast_surgery, or probe attach/detach
  (those are 3203/3204+).
- Do NOT reopen STREAM-302, pack_context schema, or CTXPACK heal-path code
  except as read-only consumers.
- Do NOT force-push main. Prefer sandbox branch + PR.
- Prefer pack_context (R1–R7) for any code comprehension; grep/glob to locate.

## Goal
Turn static + CI-class signals into durable heal-queue items via MCP only:
run_sast_scan → ingest_heal_queue → list_heal_queue. Prove classification
honesty and benign-noise rejection. No surgery. No edge changes.

## Inputs to consume
- docs/project-files/13-platopt/PLATOPT-3200-mcp-strict-platform-self-heal-optimize.md (§6 PLATOPT-3202)
- docs/project-files/13-platopt/PLATOPT-3202-multi-signal-ingest.md
- docs/project-files/13-platopt/PLATOPT-3201-inventory-evidence.json (hot paths / query hits)
- samples/heal-queue/* (sast_findings, soak_failure_summary, ci_flake_report,
  failing_tests, telemetry_anomalies, benign_noise, known_bug.rs, …)

## Execute exactly

1) Orient (MCP-strict)
   - pack_context comprehend on a small set of inventoried hot paths from 3201
     (e.g. injection_suite.c, daemon allowlist/server, decoder rollback) —
     enough to choose SAST targets; do not re-inventory the whole matrix.

2) run_sast_scan
   - Scan inventoried hot paths (at least samples/vuln-patch/injection_suite.c
     plus ≥2 first-party paths from 3201 evidence).
   - Persist/record scan artifacts for ingest (write generated findings under
     .symbotree/ or reuse samples/heal-queue/sast_findings.json as allowed).

3) ingest_heal_queue (MCP)
   - Call ingest_heal_queue with multi-signal inputs, e.g.:
     - ingest_samples=true (samples/heal-queue suite), and/or
     - explicit sast / soak_summary / ci_report / test_report / telemetry paths
   - Use a ticket-scoped queue path (e.g. .symbotree/platopt-3202-heal-queue.json)
     so you do not clobber unrelated state.
   - Do NOT set inject_bug=true unless needed for a controlled fixture demo;
     if used, document that only the sample fixture was touched.

4) list_heal_queue (honesty)
   - list_heal_queue (optionally filter by classification / component).
   - Assert classifications ∈ {bug_fix, performance_optimize, architectural_debt}.
   - Affirm benign_noise stays rejected / not promoted as a heal item.
   - Record owning component on classified items.

5) Evidence (redacted)
   - Write docs/project-files/13-platopt/PLATOPT-3202-ingest-evidence.json with:
     ticket, timestamp, plane_preset, sast_scans[], ingest{}, list{},
     summary {item_counts_by_classification, components, noise_rejected,
     source_mutation=false}.
   - No secrets, tokens, or absolute host home paths.

6) Ticket docs + catalog
   - Update PLATOPT-3202 ticket doc Status → Implemented; check DoD boxes.
   - Mark PLATOPT-3202 status: implemented in agents/tickets.yaml.
   - Leave PLATOPT-3203..3206 pending; next_open(25) → PLATOPT-3203
     (or whichever pending ticket next_open selects — verify).
   - Update orchestrator catalog/graph tests that assert next_open accordingly.
   - Optional: add PLATOPT-3202-agent-prompt-pack.md if missing.

7) Local CI for this surface
   - ruff check + pytest -m "not integration" on python/symbotree_orchestrator.
   - Do not claim full CircleCI green if org infra is red on main.

8) Commit / push / PR
   - Branch cursor/platopt-3202-<short>-b644 (cloud) or continue Phase-25 branch.
   - Commit, push, open/update PR vs main.

## Report back
- Signals ingested (SAST / soak / CI / tests / telemetry / samples)
- Queue item counts by classification + owning components
- Noise rejection proof (benign_noise)
- Evidence path + catalog next_open after change
- Confirm: no surgery, no closed-loop, no probe attach, no edge allowlist diff,
  no STREAM-302 reopen, source_mutation=false (queue JSON only)
```

**Scope boundary:** 3202 is L1 queue ingest only. Live probes = **3203**; closed-loop campaign = **3204**.
