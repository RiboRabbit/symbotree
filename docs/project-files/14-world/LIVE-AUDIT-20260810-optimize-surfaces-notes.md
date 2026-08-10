# LIVE-AUDIT-20260810 — Optimize surfaces re-rank + HEAL-sast-first-parse-delta

**Status:** `shipped_unit_proven` (HEAL-sast-first-parse-delta); live MCP fields need plane redeploy  
**Workspace tip:** `e029f50…` (PR #257 OPT-ringbuf docs stamp on `origin/main`)  
**Plane WorldCommit tip observed:** `6ad3c8f…` (PR #256 OPT-ringbuf code) — **docs-only lag** vs workspace  
**Evidence:** `docs/project-files/14-world/LIVE-AUDIT-20260810-optimize-surfaces-evidence.json`  
**Non-goals held:** `mcp_tools_new=0`; no multi-host / COGARCH-3523 unlock / L5 / `promote_ready`; no edge widen; maturity pin bit-identity held.

## Assumptions

1. Primary ship = fresh live audit on tip lineage including `e029f50`, then ship ranked #1 iff ≤surgical.
2. Phase 0 stamps stale OPT residual pointers in LIVE-0009 / LIVE-0014 to `residual=false` (do not re-ship OPT code).
3. OPT-ringbuf / OPT-clamp are closed hold-table non-regress only.
4. Unlock-gated / epic cards stay ranked, not shipped.
5. LIVE-0013 ranks 6–7 are hypotheses; live re-measure reordered the field.
6. Docs-only residual-pointer cleanup alone would falsify stale-backlog risk but would not discover the next shippable defect — live matrix still required (and was run).

## Council design (condensed)

### Systems Architect — honesty gaps vs capacity epics

After OPT closeout, live surfaces that still lie (or under-specify) to agents are honesty gaps. Capacity/epic work (multi-host soak, rust codegen template, homeostasis τ retune) is not a honesty bug. This audit’s only ≤surgical honesty gap is cold-cache SAST full-tree Δ implication.

### Algorithmic Master — \(T_{\mathrm{cold}}\) vs \(T_{\Delta}\)

\[
T_{\mathrm{cold}}=O(N)\ \text{(first parse + full-tree Added)},\qquad
T_{\Delta}=O(|\Delta|)\ \text{when cached}.
\]

Disambiguation without \(\Theta(N)\) false-Δ inference:

\[
\mathrm{content\_change}\iff\mathrm{was\_cached}\land\mathrm{changes}\neq\emptyset,\qquad
\mathrm{cold\_cache}\iff\neg\mathrm{was\_cached}.
\]

Both predicates are \(O(1)\) on an already-built `CacheDiff`. Keeping CACHE-202 `changed=!is_unchanged()` preserves work-sizing (cold = redo whole file); agents key off `content_change`.

### Applied Mathematician — OPT-pagerank-dense falsifiers

Target \(\bar{r}\ge 0.75\), \(\mathrm{context\_loss}=0\). Live STREAM-304 batch \(n=4\) paths:

| path | \(r\) | context_loss |
|------|------:|:------------:|
| stream/lib.rs | 0.980 | false |
| sast/lib.rs | 0.987 | false |
| allowlist.rs | 0.981 | false |
| cache/lib.rs | 0.966 | false |

\[
\bar{r}=0.9708\ge 0.75,\quad \widehat{\mathrm{Var}}(r)\ \text{not needed for DoD pass}.
\]

**Verdict:** OPT-pagerank-dense **green — document, do not ship.**

### QA Architect / Engineer / Specialist — live matrix

Land (platform-clamped with OPT recovery_hint) → roam file → travel/probe → LIVE-0004×3 → LIVE-0005 blank → LIVE-0011 refuses → LIVE-0013 empty sources → drain observe → PackAvoid B=20 → cold/warm SAST → PageRank batch → path-only density → closed-loop analyze → evolve tip_lag → promote status. Acceptance = ranked ≥8 + claim_bound if shipping.

### Master Roadmapper

| Phase | Build | Gate |
|-------|-------|------|
| 0 | Tip sync + OPT residual=false stamps + hold table | tip known; OPT citations |
| 1 | Live matrix + ranked backlog | ≥8 candidates / no-anomaly |
| 2 | Ship #1 HEAL-sast iff ≤surgical | unit cold/warm/Δ matrix green |
| N | Falsifiable closeout | see evidence JSON |

## Hold table (non-regress)

| Surface | Result |
|---------|--------|
| OPT-platform-pack-clamp | `budget_tokens=20` → `clamped=true` + `recovery_hint` + ticket |
| OPT-ringbuf-drain-observe | empty drain ok; p95 fields present; `mcp_tools_new=0` |
| LIVE-0004 | land_budget_floor / roam_focus_not_file / world_id_blank structured |
| LIVE-0005 | query_name_blank |
| LIVE-0010 | language_unsupported_codegen |
| LIVE-0011 | roam_focus_absent / probe_binary_not_found / usdt_language_unsupported / surgery_target_not_found |
| LIVE-0012 | named_decl_density=1.0 on platform.rs; selector_absent |
| LIVE-0013 | probe_sources_absent |
| LIVE-0009 | ci_discovery_ok; promote_ready=false |
| LIVE-0014 | tip_lag field present; plane vs workspace docs-only lag |
| maturity | sha256 `5e29a6ec…` / content_hash `57319b31…` |
| unlock | absent; e4 single-host PoC; no multi_host claim |
| mcp_tools_new | 0 |

## Ranked #1 shipped — HEAL-sast-first-parse-delta

**claim_bound:** `cold_cache_full_tree_added_not_content_delta`

- `CacheDiff::is_content_change` / `is_cold_cache`
- MCP `run_sast_scan` row + aggregate honesty (`content_change`, `cold_cache`, `content_change_files`, `cold_cache_files`, ticket, claim_bound, `mcp_tools_new=0`)
- `SastScanReport` fields mirrored
- Unit: cold / warm / real Δ

**Pre-redeploy live gap (plane tip `6ad3c8f`):** cold allowlist → `was_cached=false`, `changed=true`, `changed_node_count=8256` with **no** `content_change` field. Warm after refresh → `changed=false`. Post-redeploy must stamp the new fields.

## Local CI (LOAD=0)

Full CircleCI-equivalent under `LOAD=0` / `SYMBOTREE_SIGMA_WEIGHTS_LOAD=0`:

- `cargo fmt --all -- --check` · `clippy --workspace --all-targets -D warnings` · `test --workspace` · bootstrap ×2 · differential SAST on touched sources (0 findings) · ruff · pytest unit (**580 passed**, 18 integration deselected) — **green**
- CircleCI remote not claimed green (credits may be absent).

## Explicit non-claims

No multi-host / unlock invent; no L5 / `promote_ready`; no edge widen / `SYMBOTREE_ALLOW_TOOLS=all`; no maturity silent mutate; no new MCP tool/mode; OPT-pagerank-dense not re-implemented; CircleCI remote not claimed green (credits may be absent) — local LOAD=0 is the gate.

## Stress-test

- **Breaks down:** Agents that already branch on `was_cached` alone do not need `content_change`; field is redundant for them.
- **Scales badly:** Emitting full `changed_node_ids` on cold trees remains CTXPACK-1905-bounded; honesty fields are \(O(1)\) and do not worsen that.
- **Simpler outperforms:** Docs-only “cold ≠ Δ” playbook is cheaper than code — but automated agents that only read `changed` still thrash heal/Δ pipelines without the field. Docs-only residual-pointer cleanup (OPT residual=false) was still done; it does not replace the live matrix.
