# WORLD-3400 / E1 — Calibrated Intuition (\(\mathbf{w}(C)\) from outcomes)

**Type:** Epic (product-chartered successor to WORLD-3300 E0; WORLD ultimate epoch **E1**)  
**Status:** Phase 29 **closed** (3405 fail-closed on fixture-heavy 3403). Phase 30
**WORLD-3406** matured non-fixture Cal evidence + dry re-eval (re-gate per ADR D4;
load still default-off; E5 still closed).  
**Phase:** 29 (closed) / 30 (3406)  
**Depends on:** WORLD-3300 E0 Complete (3301–3306), WORLD-3304 fixed \(\mathbf{w}(C)\), E4 session FS (`fs_identity=session` or local)  
**Opens:** Phase 29 closed by WORLD-3405. Phase 30 closed by WORLD-3406.
Runtime weights stay **off** by default (`SYMBOTREE_SIGMA_WEIGHTS_LOAD`).
Do **not** claim Cal promote from fixture-heavy 3403 alone. E5 remains
hard-gated on an explicit follow-up ask — do **not** open E5 from 3406.

> **Charter ask (this epic):** Formalize E1 as a **calibration control plane**
> on top of WORLD-3304 — ADR + outcome contract + staged fixtures — **not**
> auto-Dx→Rx (E5) and **not** silent weight drift.

---

## 1. Verdict (baseline)

| Layer | State |
|-------|--------|
| Fixed \(\mathbf{w}(C)\) for `explore\|security\|heal\|latency`, `FEATURE_DIM=10` | Shipped in `ontology.rs` (`online_calibration: false`) |
| \(\sigma=\tanh(w^\top s)\); LAND/ROAM/TRAVEL/QUEST bias \(\beta=0.35\); hunt uses real \(\sigma\) | Shipped (3304) |
| Clinic (3306) | Orchestration-only (`dry_run`); no promote-from-\(\sigma\) learning |
| Live plane | E4 session ON — agent outcome artifacts **can** stage under `.symbotree/**` |
| Heal queue | Empty on cold hatch — bootstrap fixtures before claiming Cal lift |

**Missing piece:** labeled outcome → versioned weights → Cal(\(\sigma\)) gate with
no silent drift.

---

## 2. What E1 must mean

| Must | Must not |
|------|----------|
| Learn \(\mathbf{w}(C)\) from **clinic/soak/verify outcomes** | Silent weight drift without evidence |
| Improve measurable **Cal(\(\sigma\))** vs fixed 3304 baseline | New MCP tool / edge `pack_context` |
| Versioned, rollbackable weight artifacts | L5 merge, STREAM-302 rewrite |
| Honesty: `weight_source`, cal metrics on replies | Training on unlabeled pack traffic alone |

**E5 (attending clinic) depends on E1.** Do not skip to auto-Dx→Rx.

---

## 3. Architecture (normative sketch)

```text
Outcomes (y)          Features s(v)           Weights
clinic/soak/verify  +  ontology FEATURE_DIM →  offline fit ŵ(C)
        │                      │                    │
        └──── Cal(σ) eval ←────┴──── σ=tanh(ŵᵀs) ───┘
                    │
         gate + evidence JSON → runtime load (default=fixed)
```

Normative freeze: [`WORLD-3401-e1-calibration-adr.md`](./WORLD-3401-e1-calibration-adr.md).

---

## 4. Ticket plan (Phase 29)

| ID | Title | Status | Notes |
|----|-------|--------|-------|
| **WORLD-3400** | Epic charter (this doc) | chartered | Docs only |
| **WORLD-3401** | ADR: outcome schema, Cal(\(\sigma\)) floors, drift, rollback | **implemented** (charter) | Design freeze |
| **WORLD-3402** | Outcome ingest (heal/closed-loop/soak + session paths) | **implemented** | Ingest report green; floors numeric only |
| **WORLD-3403** | Offline trainer → versioned weight artifact | **implemented** | Ridge/logistic; `promote_ready: false` |
| **WORLD-3404** | Daemon load path + honesty + feature freeze tests | **implemented** | Default = fixed \(w(C)\); `SYMBOTREE_SIGMA_WEIGHTS_LOAD` off |
| **WORLD-3405** | KPI gate, evidence, `next_open` close; **not** E5 | **implemented** | `gate_pass: false` on fixture-heavy 3403; load stays off |
| **WORLD-3406** | Non-fixture corpus maturity + dry re-eval; **not** E5 | **implemented** | Fixture share < 0.40; re-gate; load stays off |

Invasive surface (when unparked): mostly `ontology.rs` + small `world.rs`
honesty; new offline script/crate; **no** allowlist widen.

---

## 5. Hard denies

- No `AUTONOMY_EDGE_TOOLS` / public edge `pack_context`
- No per-`pack_context` online SGD / silent \(w\) mutation
- No training on unlabeled pack traffic alone
- No L5 auto-merge; no E5 attending clinic in this epic
- No STREAM-302 rewrite; no second MCP tool
- No cross-tenant weight merge (E3 later)

---

## 6. Staging shipped with this charter

| Artifact | Path |
|----------|------|
| ADR | `docs/project-files/14-world/WORLD-3401-e1-calibration-adr.md` |
| Outcome JSON Schema | `docs/project-files/14-world/fixtures/sigma-outcomes/outcome.schema.json` |
| Seed + bootstrap corpus | `docs/project-files/14-world/fixtures/sigma-outcomes/*.jsonl` |
| Session stage pointer | `.symbotree/sigma-outcomes/README.md` (allowlisted write root) |
| Ingest CLI / module | `scripts/sigma_outcome_ingest.py`, `sigma_outcome_ingest.py` |
| Ingest report | `docs/project-files/14-world/WORLD-3402-ingest-report.json` |
| Offline trainer | `scripts/sigma_weight_train.py`, `sigma_weight_trainer.py` |
| Weight artifact (runtime, gitignored) | `.symbotree/sigma-weights-v1.json` |
| Training report | `docs/project-files/14-world/WORLD-3403-training-report.json` |
| Daemon load evidence | `docs/project-files/14-world/WORLD-3404-load-path-evidence.json` |
| Cal KPI gate evidence | `docs/project-files/14-world/WORLD-3405-cal-kpi-gate-evidence.json` |
| Maturity corpus | `docs/project-files/14-world/fixtures/sigma-outcomes/maturity-3406-corpus.jsonl` |
| Maturity + dry re-eval | `docs/project-files/14-world/WORLD-3406-*.json` |
| Charter evidence | `docs/project-files/14-world/WORLD-3401-charter-evidence.json` |
| Agent pack | `docs/project-files/14-world/WORLD-3400-agent-prompt-pack.md` |

---

## 7. Prerequisites before unparking 3402–3405

1. Explicit product ask: **“Implement E1 / open Phase 29”**
2. ADR floors remain frozen (primary Cal metric + min label count)
3. Seed corpus present (fixtures + optional closed-loop dry_run trail)
4. Keep E4 session (or local) ON for artifact I/O

---

## 8. Risks (design for)

| Risk | Mitigation |
|------|------------|
| Sparse labels / empty heal queue | Fixture + soak bootstrap before claiming Cal lift |
| Feedback loop (\(\sigma\) biases travel → biased \(y\)) | Hold out by `world_id`/time; eval with fixed-policy snapshot |
| Session miss on path packs | Bridge staging; outcomes under `.symbotree/**` only |
| Multi-client | One weight artifact per plane/tenant; no cross-tenant merge |

---

## 9. Bottom line

E1 is a **calibration control plane** on top of 3304, not a new world mode.
Charter ADR + outcome pipeline first; ship runtime weights only behind an
evidence gate; leave E5 parked until Cal(\(\sigma\)) beats the fixed baseline.
