# CLOUD-1611 | Cloud Symbotree MCP residual fix soak (N1–N6)

**Type:** Fix ticket soak notes  
**Status:** Implemented (code) / verify on private plane after deploy  
**Depends on:** session plane-fallback (PR #169)

## Hard denies (unchanged)

- `AUTONOMY_EDGE_TOOLS` not widened; `pack_context` stays off public `autonomy-edge`
- No `SYMBOTREE_ALLOW_TOOLS=all` on public endpoints
- No Cal weights / E5 / Sigma load claims

## Finding → fix → test → live verify

| Finding | Fix | Test | Live private-plane verify |
|---------|-----|------|---------------------------|
| **N3** P1 telemetry drain split-brain | Shared `drain_telemetry_batch`; published-only `pending()`; `with_ring` adopts global sink on install race | `drain_probe_telemetry_via_mcp` (pending→drain→empty) | After `trace_object_staleness` on `samples/instrument/exception_leak.cpp`: list `pending≥1`, `drain_probe_telemetry` drains same batch, second drain `0` |
| **N4** P1 surgery apply honesty | MCP `dry_run` default **true**; `apply=true` writes; `applied` only when durable/pending honest | `execute_ast_surgery_via_mcp` | `dry_run` → `applied=0`, `persisted=false`, fixture unchanged; apply path stamps `persisted` / `write_pending` / `persist_reason` |
| **N2** P2 quest low-budget empty loci | Quest refuses `budget < SCHEMA_HEADROOM + MIN_BODY` (same as land, 3400) | `quest_rejects_budget_below_schema_headroom_like_land` | budget 1200 → clear error; budget 4000 → `loci` non-empty |
| **N1** P2 travel empty `dest_hubs` | Seed ≥1 hub from `continent_hub_candidates`; never clear last hub | `travel_dest_hubs_non_empty_when_dest_crate_exists` | land → travel `sast→daemon` → `dest_hubs` non-empty (capped) |
| **N6** P3 `bytes_source` stamps | SAST / list_probe_targets / trace / list_stale open via `read_source_text` / PathResolver | daemon unit + live stamp check | Under `fs_identity=session`, tools stamp `bytes_source=plane_checkout` (not invented `session_staged`) |
| **N5** P3 schema re-bill per `world_id` | **Choice A** documented in WORLD-3302 §8 | n/a (operator guidance) | Reuse `world_id`/`session_id` to avoid schema re-bill |

## Pre-fix live soak (private plane still on prior image)

Recorded from this agent session against live `symbotree-private-plane`
(`fs_identity=session`, `plane_root_redacted=…/tinf/work`):

| Finding | Live before | Notes |
|---------|-------------|-------|
| **N3** | After `trace_object_staleness` on `exception_leak.cpp`: list `pending=2`, `emitted=6`; `drain_probe_telemetry` returned `drained=2` with `staleness_orphan` + `h_node_failure` | Coherent on current plane this turn; ownership/pending honesty still hardened in this PR |
| **N4** | `execute_ast_surgery` (no dry_run arg) → `ok=true`, **`applied=1`**, `modified_source` present, **no** `dry_run`/`persisted`/`write_pending` | Confirms apply-honesty gap; after deploy default dry_run must set `applied=0` |
| **N2** | quest `budget_tokens=1200` → `loci=[]`, `ok=true` | Confirmed empty loci under low budget |
| **N1** | travel `sast→daemon` → **`dest_hubs=[]`** | Confirmed |
| **N6** | `run_sast_scan` / `trace_object_staleness` under session: **no `bytes_source`** (pack/query still stamp `plane_checkout`) | Confirmed omission |
| **N5** | land with new `world_id` emitted schema (`schema_emitted=true`) | Documented Choice A: reuse world/session |

After-deploy verify must re-run the same matrix on a plane image built from this branch; do not invent green KPIs until then.

## Non-goals

- Empty heal queue before bootstrap (soft-ok)
- Sparse telemetry with no probes
- Widening public edge
- Cal / E5 clinic
