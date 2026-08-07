# CLOUD-1611 | Cloud Symbotree MCP residual fix soak (N1–N6)

**Type:** Fix ticket soak notes  
**Status:** Implemented + **after-deploy live verify PASS** (private plane)  
**Depends on:** session plane-fallback (PR #169)

## Hard denies (unchanged)

- `AUTONOMY_EDGE_TOOLS` not widened; `pack_context` stays off public `autonomy-edge`
- No `SYMBOTREE_ALLOW_TOOLS=all` on public endpoints
- No Cal weights / E5 / Sigma load claims

## Finding → fix → test → live verify

| Finding | Fix | Test | Live private-plane verify |
|---------|-----|------|---------------------------|
| **N3** P1 telemetry drain split-brain | Shared `drain_telemetry_batch`; published-only `pending()`; `with_ring` adopts global sink on install race | `drain_probe_telemetry_via_mcp` (pending→drain→empty) | **PASS** After `trace_object_staleness` on `samples/instrument/exception_leak.cpp`: list `pending=2` → drain `drained=2` → second drain `0`; `list(drain=true)` drains same kinds |
| **N4** P1 surgery apply honesty | MCP `dry_run` default **true**; `apply=true` writes; `applied` only when durable/pending honest | `execute_ast_surgery_via_mcp` | **PASS** default → `applied=0`, `persisted=false`, `dry_run=true`, fixture still has `snprintf`; `apply=true` on samples → `ok=false`, allowlist refuse, `applied=0` |
| **N2** P2 quest low-budget empty loci | Quest refuses `budget < SCHEMA_HEADROOM + MIN_BODY` (same as land, 3400) | `quest_rejects_budget_below_schema_headroom_like_land` | **PASS** budget 1200 → clear error ≥3400; budget 4000 after land → `loci` non-empty |
| **N1** P2 travel empty `dest_hubs` | Seed ≥1 hub from `continent_hub_candidates`; never clear last hub | `travel_dest_hubs_non_empty_when_dest_crate_exists` | **PASS** travel `sast→daemon` → `dest_hubs=[{path: crates/symbotree-daemon/src/main.rs, …}]` |
| **N6** P3 `bytes_source` stamps | SAST / list_probe_targets / trace / list_stale open via `read_source_text` / PathResolver | daemon unit + live stamp check | **PASS** Under `fs_identity=session`, tools stamp `bytes_source=plane_checkout` |
| **N5** P3 schema re-bill per `world_id` | **Choice A** documented in WORLD-3302 §8 | n/a (operator guidance) | **PASS (by design)** new `world_id` → `schema_emitted=true`; reuse same id → `schema_emitted=false` |

## After-deploy live soak (this session)

Recorded against live `symbotree-private-plane` (`fs_identity=session`, `plane_root_redacted=…/tinf/work`):

| Check | Result |
|-------|--------|
| N3 drain honesty | pending 2 → drained 2 → pending 0; list+drain coherent |
| N4 dry_run | `applied=0` / `persisted=false`; edit-pack still shows `snprintf` |
| N4 apply samples | allowlist refuse; `applied=0` |
| N2 / N1 / N6 / N5 | as table above |

### Residuals found on live (post N1–N6)

| ID | Severity | Issue | Disposition |
|----|----------|-------|-------------|
| **R1** | P2 | `quest` under `security` ranked explore-mass hubs first (parser/cli) even when `symbotree-sast` σ≈0.992 was in the horizon — sort used land-time explore `value × e^{βσ_C}`, so `stream_tokens` dominated | **Fixed + live PASS after redeploy:** security quest `loci[0]=symbotree-sast` score 0.992 |
| **R2** | P2 | `run_closed_loop` / `list_promote_status` leaked absolute plane paths (`/home/runner/work/tinf/tinf/work/.symbotree/...`) in `detail` / `status_path` while other tools use `plane_root_redacted` | **Partial:** `status_path` relative; adversarial soak found remaining absolute leaks in `detail` / artifact paths — see [CLOUD-1611-adversarial-soak-p3.md](./CLOUD-1611-adversarial-soak-p3.md) R11 |
| **R3** | P3 UX | Surgery replies can show `replaced=1` / `edited=1` with `applied=0` — easy to misread; `persist_reason` / `persisted` are authoritative | Still open (adversarial confirm) |
| **R4** | P3 | Quest loci inherit the **land** hub set — tight land budgets (e.g. 4000) drop security hubs before quest can re-rank them | Still open; deepened as R12 honesty (continents vs loci) |
| **R5** | P3 | `list_stale_objects` orphan count accumulates across repeated `trace_object_staleness` in the same probe session (fresh report `orphan_count=1`, session list grows) | Still open (adversarial confirm) |
| **R6** | P3 | Missing apply target → opaque `session cache miss (stage via workspace.fs.read)` | Still open (adversarial confirm) |

**Follow-up:** Adversarial soak notes + new findings R8–R14 → [CLOUD-1611-adversarial-soak-p3.md](./CLOUD-1611-adversarial-soak-p3.md)

## Non-goals

- Empty heal queue before bootstrap (soft-ok)
- Sparse telemetry with no probes
- Widening public edge
- Cal / E5 clinic
