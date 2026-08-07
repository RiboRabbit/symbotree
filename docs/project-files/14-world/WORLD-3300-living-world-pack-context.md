# WORLD-3300 | Living World Field — Evolve `pack_context` to Glory

**Type:** Epic (post–CTXPACK-1800..2600 / post–PLATOPT-3200 / post–TINF-3200)  
**Status:** Complete (E0 closed by WORLD-3306; E1–E∞ charter only)  
**Owner role:** Principal Architect  
**Phase:** 27  
**Depends on:** CTXPACK-1801..1804 (`pack_context` + budget + rules), CTXPACK-1900..2300 (coverage, economics, pack-path), STREAM-301..304, CACHE-201..204, CLOUD-1601 (edge vs private), measured real-repo baseline CTXPACK-2002  
**Outcomes:** Evolve the **one** read-only MCP tool `pack_context` into a **Living World Field**: agents land on a complete compressed atlas, roam by attention, travel least-cost paths, probe cones, score contextual good/bad, and differentially evolve a budgeted horizon forever — under measured KPI contracts — without a second MCP tool and without widening public `autonomy-edge`.

> **Scope sentinel:** This epic evolves **context packing / world navigation**.
> It does **not** reopen STREAM-302 math as a playground, does **not** add a
> second MCP tool/gateway, does **not** widen `AUTONOMY_EDGE_TOOLS` / set
> `SYMBOTREE_ALLOW_TOOLS=all` on public Cloud Run, does **not** implement L5
> unattended merge, and does **not** reopen cinf/CIOPS. Heal/promote mutators
> stay existing tools; clinic mode **orchestrates**, it does not bypass C7.

> **Product ask:** Catalog was empty after Phase 25/26. Opening Phase 27 is an
> explicit architect/product request (not inertia). Prior “do not invent Phase
> 27” gates are updated to allow **only** `WORLD-3300` as the successor.

---

## 1. Verdict (architecture)

**Yes — strategically required**, and distinct from prior packing epics:

| Prior epic | What it proved | What it did *not* deliver |
|------------|----------------|---------------------------|
| **CTXPACK-1800** | One tool + session ≥40% reduction | Repo-scale atlas / travel |
| **CTXPACK-1900..2000** | TS coverage, economics, multi-client, real-repo ratchet | Continuous stitch / world session |
| **CTXPACK-2100..2300** | Pack-path latency / dense PageRank | Observer pathfinding |
| **CTXPACK-2400..2600** | Heal-path surgical cache install | Not `pack_context` surface |
| **PLATOPT-3200** | L4 self-heal cadence | Agent *world* for understanding |

**WORLD-3300** is the packing glory path: turn `pack_context` into the agent’s
**open-world substrate** (geography + ontology + valuation + travel), scored by
evolutionary value \(\mathcal{E}\), with **ultimate follow-on epochs** parked
honestly beyond this epic’s DoD.

### Critical topology (non-negotiable)

```text
Agent / Cursor
    │
    ├─► Public Cloud Run (autonomy-edge)     ← pack_context STAYS OFF
    │     query / SAST / list_* only
    │
    └─► Local stdio / private autonomy       ← WORLD execution surface
          pack_context modes:
            land | roam | travel | probe | edit | quest | evolve
                │
                ▼
          Atlas 𝒜 + horizon S (≤ B) + H(S) patches
                │
                ▼
          KPI ratchet on real-repo corpus (CTXPACK-2002 lineage)
```

**Invariant:** One MCP tool. Eviction ≻ silent clamp. Every actionable locus
remains \((H_{\mathrm{node}}, node\_id)\)-addressable. `main` untouched.

---

## 2. North star (ultimate evolution — does not stop at this epic)

Symbotree’s packed world becomes a **Living World Field** \(W_t\):

\[
W_t=\bigl(G_t,\mathcal{A}_t,\kappa,\Phi,\alpha,\sigma,\pi,u,S_t,H(S_t),\mathcal{K}_t\bigr)
\]

**Agent loop:** LAND → ROAM → TRAVEL → PROBE → (optional CLINIC via existing
mutators) → EVOLVE → maximize \(\mathcal{E}\).

### Ultimate epoch roadmap (beyond WORLD-3300 DoD — parked, product-gated)

| Epoch | Capability | Opens when |
|------:|------------|------------|
| **E0** (this epic) | World session, land/roam/travel/probe/evolve, KPI ratchet | Now |
| **E1** | Full ontology \(\kappa/\Phi/\alpha\) + calibrated \(\sigma\) from outcomes | After 3304 baseline |
| **E2** | Structural quotient \(m^\star\!\ge\!3.18\) single-reply archetype atlas | Measured multiplicity |
| **E3** | Multi-agent shared \(H(S)\) / forkable worlds | Multi-client demand |
| **E4** | CLOUD-1607 FS identity for remote plane stitch | ADR accepted + impl |
| **E5** | Clinic auto-Dx→Rx proposals (still sandbox; human merge) | After σ calibration |
| **E6** | Fleet worlds / sticky-host shared atlas | After E3+E4 |
| **E∞** | \(\mathrm{Cov}\to 1\) while \(\|S\|_c\le B\) forever | Continuous |

This epic **ships E0** and **documents E1–E∞** so evolution does not stop here.

---

## 3. Optimized KPI contracts (real corpus baselines)

Measured on CTXPACK-2002 (270 files, 715,115 source tok, 25,438 stream tok) and
CTXPACK-1802 session envelope (\(B=8000\)):

| KPI | Contract (DoD floor) | Real baseline / target |
|-----|----------------------|------------------------|
| `RepoFitRatio` = stream/\(B\) | Report; Travel mandatory if \(>1\) | **3.180** → Travel required |
| `LAND*/B` | \(\le 0.35\) with 100% continent atlas | **≤ 2800 tok**; hubs \(K^\star\) max under φ |
| `hub_stream_cov` @ LAND* | \(\ge 0.45\) | Real opt ≈ **0.50** @ \(K=31\) |
| Mean `Travel*` tok | \(\le 120\) on Cargo meta-graph | Real ≈ **75–79** |
| `TravelEfficiency` \(\eta\) | Mean \(\ge 10\times\) vs dumping dest continent stream | Real ≈ **24×** |
| Session reduction (12-turn envelope) | \(\ge\) today’s **49.31%** | Target **≥ 55%** with REAL land+travels |
| Break-even turn | \(\le\) today’s **4** | Target **≤ 3** |
| `clamped_count` / `context_loss` | **0** on ratchet corpus (evict, don’t amputate) | Hold 2002 zeros |
| Public edge | Unchanged `autonomy-edge`; no `pack_context` on edge | Hard deny |

Fractional knapsack / PPR / pyramid \(\alpha^\star=0.5623\) (\(L=4,\theta=0.1\))
are implementation guidance inside tickets — freeze measured values in evidence JSON.

---

## 4. Ticket plan

| ID | Title | Priority | Status | Intent |
|----|-------|----------|--------|--------|
| **WORLD-3301** | Architecture ADR — Living World Field + KPI contracts | 135 | implemented | Freeze modes, constraints C1–C8, KPI table, ultimate epoch map; **no daemon rewrite** |
| **WORLD-3302** | World session + `land` / `roam` modes on `pack_context` | 136 | implemented | Session-scoped atlas + horizon under \(B\); schema prefix unchanged |
| **WORLD-3303** | Hierarchical Travel (meta-graph A*) + corridor probe | 137 | implemented | Cargo/ASG continents; least-cost paths; \(\eta\) ratchet |
| **WORLD-3304** | Ontology kinds/properties/affordances + contextual \(\sigma\) | 138 | implemented | Out-of-box intuition; quest-weighted scores; honesty fields |
| **WORLD-3305** | Diff evolve patches + Merkle \(H(S)\) + real-repo KPI ratchet | 139 | implemented | CACHE \(\Delta\) patches; session accounting extension; LangGraph validate |
| **WORLD-3306** | Clinic bridge + ultimate-scope gate (catalog / edge / epochs) | 140 | implemented | Clinic dry_run orchestration; validate_world_living_field; next_open(27) None; epic Complete |

Honesty pattern: **3301 architecture → 3302..3305 impl slices → 3306 gate/freeze**.

---

## 5. Constraints (physics)

| ID | Law |
|----|-----|
| C1 | One MCP tool — extend `pack_context`, never mint `pack_repo_context` |
| C2 | Every reply \(\le B\) (default 8000); eviction by value density ≻ clamp |
| C3 | Addressability: \((H_{\mathrm{node}}, node\_id)\) on actionable loci |
| C4 | Honesty: `context_loss`, coverage, \(\sigma\) axes, `clamped` explicit |
| C5 | Diff fuel: CACHE changed subtree roots only for evolve |
| C6 | `pack_context` local/`autonomy` only; off public edge |
| C7 | Clinic never force-pushes `main`; SMT + blast-radius admit |
| C8 | Prefer co-located daemon; remote stitch needs CLOUD-1607 (E4) |

---

## 6. Acceptance (epic DoD)

- [x] WORLD-3301..3306 Implemented (or cancelled with reason)
- [x] `catalog.next_open(27) is None` at close; global next may open **only** a
      product-asked E1+ epic (not silent heal/STREAM reopen)
- [x] KPI evidence JSON on real-repo corpus meets §3 floors
- [x] R1–R7 delivery channels regenerated if rules change
      (no change required — world modes on MCP schema; clinic is orchestration)
- [x] Public `autonomy-edge` / `AUTONOMY_EDGE_TOOLS` byte-stable
- [x] Ultimate epoch map (E1–E∞) committed; no fake “done forever”

---

## 7. References

- CTXPACK-1800 epic; CTXPACK-2002 real-repo report  
- CLOUD-1601 threat model; CLOUD-1607 FS bridge (proposed, E4)  
- PLATOPT-3200 L4/L5 split (L5 remains parked)  
- Catalog: `agents/tickets.yaml` Phase 27  
