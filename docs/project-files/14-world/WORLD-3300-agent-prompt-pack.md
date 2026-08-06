# WORLD-3300 — Agent prompt pack (Phase 27)

Ready-to-copy prompt for the next open ticket. **MCP-strict:** all code
comprehension and AST work MUST go through Symbotree MCP tools on the
**private** plane (`autonomy` or gated `all`). Public Cloud Run
`autonomy-edge` is inspection-only and does **not** expose `pack_context`.

`catalog.next_open()` / `next_open(27)` → **WORLD-3301** until implemented.

---

## Prerequisites (operator)

1. Private Symbotree MCP plane reachable with **`pack_context` available**
   (`SYMBOTREE_ALLOW_TOOLS=autonomy` minimum). Confirm `tools/list` includes
   `pack_context` and `query_ast_node`.
2. Workspace = Symbotree monorepo root.
3. Branch: continue `cursor/world-3300-living-world-pack-bbe3` (PR #149) or
   `cursor/world-3301-living-world-adr-bbe3` off `main`.
4. Read first:
   - `docs/project-files/14-world/WORLD-3300-living-world-pack-context.md`
   - `docs/project-files/14-world/WORLD-3300-ultimate-epochs.md`
   - `docs/project-files/14-world/WORLD-3301-living-world-architecture-adr.md`
   - `.cursor/rules/symbotree-pack-context.mdc` (R1–R7)

---

## Prompt (copy below)

```text
You are a Symbotree principal-architect agent implementing WORLD-3301
(Architecture ADR — Living World Field + KPI contracts) for epic WORLD-3300.
Work MCP-STRICT. Close 3301 only unless the user explicitly asks to continue.

## Catalog
- agents/tickets.yaml Phase 27
- next_open() / next_open(27) MUST be WORLD-3301 until you mark it implemented
- After close: next_open(27) → WORLD-3302; leave 3302..3306 pending

## MCP plane (mandatory)
- Use the Symbotree private-plane MCP server only (autonomy or gated all).
- REQUIRED tools for this ticket’s code work:
  - pack_context (default code reading — R1 comprehend)
  - query_ast_node (resolve H_node / node_id / name before any edit-mode pack)
  - run_sast_scan (optional, only if ADR cites security/surface facts)
- Allowed read-only helpers if needed: list_heal_queue, list_promote_status,
  list_probe_targets, list_telemetry_events (do not attach probes).
- FORBIDDEN in WORLD-3301: execute_ast_surgery, ingest_heal_queue,
  run_closed_loop (apply or dry_run), attach_bpftime_probes,
  detach_bpftime_probes, inject_usdt_markers, attach_usdt_probes,
  drain_probe_telemetry (mutator/side-effect path).
- NEVER use public Cloud Run autonomy-edge for pack_context evidence
  (pack_context is deliberately absent there — R7).
- NEVER set SYMBOTREE_ALLOW_TOOLS=all on a public endpoint.
- NEVER widen AUTONOMY_EDGE_TOOLS.

## Pack_context discipline (R1–R7 — non-negotiable)
1. R1: For ANY code reading (how pack_context / allowlist / session accounting
   / daemon MCP dispatch works), call pack_context mode=comprehend; batch paths.
2. R1b: Single small-file carve-out only if truly one-and-done under ~2300 tokens.
3. R2: Do NOT cat/head/tail/sed/whole-file Read source that pack_context can pack.
   Grep/glob to LOCATE files is OK; then pack_context what you found.
4. R3: If you need verbatim bytes, query_ast_node first, then pack_context
   mode=edit with hash + node_id. No ambiguous-hash retries.
5. R4: Schema prefix once; later schema_ref only — do not re-ask or paste prefix.
6. R4b: If context_loss:true, re-pack at threshold 60 then 40 until false.
7. R5: If clamped:true, narrow (fewer paths / higher threshold) — do not
   re-request the same payload.
8. R6: Reason structurally from markers; do not regenerate source from streams.
9. R7: pack_context is read-only; private/autonomy only.

If pack_context is unavailable in your tool list: say so ONCE, do not fake
MCP-strict DoD, and stop or document the blocker — no silent raw-read close
of WORLD-3301 architecture that depends on unread daemon internals.

## Allowed non-MCP reads (text only)
Markdown / JSON / YAML planning artifacts and reports, e.g.:
- docs/project-files/14-world/*
- docs/project-files/08-ctxpack/CTXPACK-2002-real-repo-report.json
- docs/project-files/08-ctxpack/CTXPACK-1802-session-report.json
- docs/project-files/06-cloud-hosted/CLOUD-1601-hosted-mcp-adr.md
- agents/tickets.yaml
These are not pack_context languages; Read is OK.

## WORLD-3301 goal
Freeze the Living World Field ADR BEFORE any daemon feature rewrite.
Docs/catalog only for production behavior — but any code you INSPECT to write
the ADR must be inspected via Symbotree MCP tools above.

## Execute exactly
1) Locate (grep/glob OK):
   - crates/symbotree-daemon/src/mcp.rs (or pack_context handler)
   - crates/symbotree-daemon/src/allowlist.rs
   - crates/symbotree-daemon/src/session_accounting.rs / platform.rs
   - crates/symbotree-stream relevant rank/serialize entrypoints if cited
2) Batch pack_context comprehend on those paths (split if clamped).
3) query_ast_node for any named symbols you cite (e.g. allowlist presets,
   pack_context dispatch).
4) Expand WORLD-3301 ADR to freeze:
   - Modes: comprehend|edit|land|roam|travel|probe|quest|evolve
   - W_t state + ∑c_v ≤ B
   - C1–C8
   - KPI floors with REAL citations (RepoFitRatio≈3.180; LAND*/B≤0.35;
     hub_stream_cov≥0.45; Travel≤120; η≥10; session red≥55%; BE≤3; clamp/loss=0)
   - pack_context API sketch (world_id, since/H(S), focus, policy, budget_tokens)
   - E1–E∞ product-gated only
   - Non-goals: no second MCP tool; no edge pack_context; no L5; no STREAM-302
     playground; no CLOUD-1607 impl; no daemon rewrite in 3301
5) Mark WORLD-3301 implemented in agents/tickets.yaml; notes must mention
   MCP tools used (pack_context / query_ast_node) and next_open(27)→WORLD-3302.
6) Update WORLD-3300 status line if needed (3301 done / 3302 next).
7) Commit, push, update PR #149 (or open cursor/world-3301-*-bbe3 PR).

## Hard denies
- Raw-reading packable .rs/.py when pack_context is available
- Adding pack_repo_context or any new MCP tool/server/gateway
- Implementing land/roam/travel in code (3302/3303)
- Mutator MCP tools listed forbidden above
- Widening autonomy-edge / ALLOW_TOOLS=all on public URL
- Reopening cinf, L5, STREAM-302 playground, heal-path CTXPACK-2400..2600
- Inventing Phase 28+ or implementing E1–E∞

## Done means
- WORLD-3301 status=implemented
- next_open(27)==WORLD-3302
- ADR detailed enough for 3302 without re-litigating architecture
- Evidence in ticket notes that pack_context (and query_ast_node as needed)
  were used for code comprehension
```
