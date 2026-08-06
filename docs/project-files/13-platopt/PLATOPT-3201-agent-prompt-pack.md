# PLATOPT-3201 — Agent Prompt Pack (Architect MCP Inventory)

Ready-to-copy prompt for the **next open ticket** after PLATOPT-3200 epic open.
`catalog.next_open()` → **PLATOPT-3201**.

Drive against the **private** Symbotree MCP plane (`autonomy` or `all`).
Public Cloud Run `autonomy-edge` is inspection-only — do **not** use it for
this ticket’s inventory evidence (and never for mutators).

---

## Prerequisites (operator)

1. Private plane reachable with `pack_context` available (`autonomy` minimum).
2. Workspace is the Symbotree monorepo root (crates + `python/symbotree_orchestrator`).
3. Branch from `main` or continue `cursor/platopt-3200-platform-self-heal-930b`
   / a fresh `cursor/platopt-3201-*-930b` feature branch.
4. Read first:
   - `docs/project-files/13-platopt/PLATOPT-3200-mcp-strict-platform-self-heal-optimize.md`
   - `docs/project-files/13-platopt/PLATOPT-3201-architect-mcp-inventory.md`
5. Honour pack_context R1–R7 (`.cursor/rules/symbotree-pack-context.mdc`).

---

## Prompt (copy below)

```text
You are implementing PLATOPT-3201 (Architect MCP inventory playbook) for epic
PLATOPT-3200. You are a Principal Architect agent. Work MCP-strict.

Catalog: agents/tickets.yaml Phase 25; next_open() must be PLATOPT-3201 until
you mark it implemented.

## Non-negotiable invariants
- Private plane only for pack_context evidence (autonomy or all).
- Public Cloud Run stays autonomy-edge — never widen AUTONOMY_EDGE_TOOLS,
  never SYMBOTREE_ALLOW_TOOLS=all on a public URL.
- Do NOT call ingest_heal_queue, run_closed_loop, execute_ast_surgery, or
  probe attach/detach in this ticket (those are 3202+).
- Do NOT reopen STREAM-302 ranking math, pack_context schema prefix, or
  CTXPACK-1800..2600 heal-path code except as read-only consumers.
- Do NOT force-push main. Prefer sandbox branch + PR.
- If pack_context / private plane is unavailable: say so once, do not fake
  MCP-strict DoD, and stop (or document blockers) — no silent raw-read close.

## Goal
MCP-strict L0 inventory of the entire first-party platform (§2.4 of
PLATOPT-3200). Produce durable redacted evidence JSON. No surgery. No edge
changes.

## Component matrix (every row must appear in evidence)
- crates/symbotree-core
- crates/symbotree-parser
- crates/symbotree-cache
- crates/symbotree-stream
- crates/symbotree-engine
- crates/symbotree-decoder
- crates/symbotree-daemon
- crates/symbotree-cli
- crates/symbotree-instrument
- crates/symbotree-sast
- crates/symbotree-bootstrap
- crates/symbotree-quant
- python/symbotree_orchestrator (key modules only; packable .py files)

## Execute exactly

1) Discover entrypoints
   - Prefer each crate’s src/lib.rs plus critical modules already named in the
     epic (e.g. daemon allowlist.rs, engine prefill.rs, decoder lib, stream
     rank/serialize, cache lib). Use grep/glob ONLY to locate paths; read code
     via pack_context (R2).

2) Batch pack_context (comprehend)
   - Call pack_context with mode=comprehend, threshold=80, batched paths
     (respect response budget; if clamped:true, split batches — do not
     re-request the same oversized payload).
   - Record per-file: path, language, raw_tokens, stream_tokens,
     reduction_ratio, context_loss, retained_symbols.

3) Honour context_loss (R4b)
   - For any file with context_loss=true, re-pack at threshold=60, then 40,
     until context_loss=false OR document as irreducible with evidence.

4) Targeted query_ast_node
   - On relevant paths, resolve hotspots by name where present, e.g.:
     RawSQLExecution, rpc_handler, ToolAllowlist / autonomy_edge,
     simulate_ttft_us, decode_locally / decode_with_rollback,
     commit_cache_surgical (if named), high-risk alloc symbols if found.
   - Record node_id, hash (H_node), kind, name, path.

5) Write evidence (redacted)
   - Create docs/project-files/13-platopt/PLATOPT-3201-inventory-evidence.json
     with: ticket, timestamp, plane_preset, schema_ref, files[], queries[],
     summary {component_coverage, mean_reduction_ratio, context_loss_remaining,
     clamped_batches}.
   - No secrets, tokens, or absolute host home paths.

6) Ticket docs + catalog
   - Update PLATOPT-3201 ticket doc Status → Implemented; check DoD boxes.
   - Mark PLATOPT-3201 status: implemented in agents/tickets.yaml.
   - Leave PLATOPT-3202..3206 pending; next_open(25) → PLATOPT-3202.
   - Update orchestrator catalog/graph tests that assert next_open accordingly.
   - Optional: add LangGraph/planner hints already present for 3201; do not
     implement 3206 gate yet.

7) Local CI for this surface
   - ruff check + pytest -m "not integration" on
     python/symbotree_orchestrator (and any new tests you add).
   - Do not claim full CircleCI green if org infra is red on main.

8) Commit / push / PR
   - Branch cursor/platopt-3201-<short>-930b (or continue the Phase-25 branch
     if already registered). Commit, push, open/update PR vs main.

## Report back
- Components covered / any gaps
- Aggregate reduction_ratio and remaining context_loss files
- query_ast_node hit list (name → path/node_id)
- Evidence path + catalog next_open after change
- Confirm: no surgery, no edge allowlist diff, no STREAM-302 reopen
```

---

## MCP cheat-sheet

| Step | Tool | Example args |
|------|------|----------------|
| Pack batch | `pack_context` | `{"mode":"comprehend","threshold":80,"paths":["crates/symbotree-daemon/src/lib.rs", "..."]}` |
| Loss ladder | `pack_context` | same path(s), `threshold`: 60 then 40 |
| Hotspot | `query_ast_node` | `{"path":"samples/vuln-patch/injection_suite.c","name":"RawSQLExecution"}` |
| Hotspot | `query_ast_node` | `{"path":"crates/symbotree-daemon/src/server.rs","name":"rpc_handler"}` |

## Forbidden this ticket

- `ingest_heal_queue`, `run_closed_loop`, `execute_ast_surgery`
- `attach_bpftime_probes`, `attach_usdt_probes`, `inject_usdt_markers`
- Widening `crates/symbotree-daemon/src/allowlist.rs` edge lists
- Implementing PLATOPT-3202..3206 in the same PR unless product explicitly expands scope
