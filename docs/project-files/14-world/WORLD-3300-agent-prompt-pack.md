# WORLD-3300 — Agent prompt pack (Phase 27)

Ready-to-copy prompt after catalog opens WORLD-3300.

```text
You are implementing WORLD-3300 Living World Field (evolve pack_context).

Catalog: agents/tickets.yaml Phase 27; WORLD-3301 implemented.
next_open() / next_open(27) → None. WORLD-3300 Complete (E0 closed by 3306).

Read first:
- docs/project-files/14-world/WORLD-3300-living-world-pack-context.md
- docs/project-files/14-world/WORLD-3300-ultimate-epochs.md
- docs/project-files/14-world/WORLD-3301-living-world-architecture-adr.md

Rules:
1. One MCP tool only — extend pack_context modes; never add pack_repo_context.
2. Public Cloud Run autonomy-edge unchanged; pack_context stays off the edge.
3. Never SYMBOTREE_ALLOW_TOOLS=all on public endpoints.
4. KPI floors: LAND*/B≤0.35, hub_stream_cov≥0.45, mean Travel≤120, η≥10,
   session red≥55%, BE≤3, clamped=0, context_loss=0 on real-repo ratchet.
5. Honesty pattern: 3301 ADR → impl 3302..3305 → 3306 gate.
6. Do NOT implement L5 auto-merge; do NOT reopen cinf/STREAM-302 playground.
7. Ultimate epochs E1–E∞ are charter only until a new product ask.
   E1 Phase 29 (WORLD-3400–3405) is closed: ingest + trainer + load path
   (default-off) + Cal KPI gate landed (`gate_pass: false` /
   `promote_ready: false` on fixture-heavy corpus). Runtime weights remain
   fixed; do **not** open E5 from dry fixture lift.
8. Prefer pack_context / Cargo graph / CTXPACK-2002 numbers over synthetic guesses.

When closing a ticket: mark implemented in agents/tickets.yaml, keep paths[],
notes with measured KPIs, advance next_open(27).
```
