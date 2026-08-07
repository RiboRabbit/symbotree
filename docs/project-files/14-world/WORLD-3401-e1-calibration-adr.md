# WORLD-3401 | Architecture ADR — E1 Calibrated Intuition

**Type:** Architecture Decision Record (ADR)  
**Status:** Accepted (design freeze; runtime load remains **off** by default.
WORLD-3405 gate fail-closed on fixture-heavy 3403; WORLD-3406 re-gates on
matured non-fixture held evidence — load still ops opt-in)  
**Epic:** WORLD-3400  
**Priority:** 145  
**Phase:** 29 (ADR) / 30 (3406 maturity)  
**Depends on:** WORLD-3304, WORLD-3306, CLOUD-1609/1610 (session or local FS)  

---

## 1. Intent

Freeze the E1 **calibration control plane** before any daemon weight-load or
offline trainer lands:

1. Durable **outcome contract** \(\{locus, C, s(v), y, source, ts\}\)
2. **Cal(\(\sigma\))** primary + ranking metrics and promotion floors
3. **Drift / rollback** policy (no silent \(w\) mutation)
4. Runtime resolution order and honesty fields (`weight_source`)

WORLD-3402–3405 may implement only after an explicit **“Implement E1”** ask.
This ADR must not be re-litigated for outcome labels, Cal floors, load order,
or edge policy.

---

## 2. Current substrate (E0 / E4 — frozen inputs)

| Locus | Fact |
|-------|------|
| `QuestContext::weights()` | Fixed \(\mathbf{w}(C)\) arrays; comment: no online calibration |
| `FEATURE_DIM` | **10** — feature layout frozen (see §4) |
| `sigma` | \(\sigma=\tanh(w^\top s)\in(-1,1)\) |
| `SIGMA_BIAS_BETA` | \(0.35\) — roam/travel bias; eviction ≻ clamp |
| Clinic 3306 | `dry_run` orchestration only |
| `online_calibration` | `false` in 3304/3306 evidence |
| FS | Session/local allowlist includes `.symbotree/**` writes |

**Implication:** E1 adds an **optional** calibrated artifact path on top of
3304 constants. Default remains fixed \(w(C)\) until gated promote.

---

## 3. Decisions

### D1 — Offline-only learning (never per-pack)

Learner is a **batch** job / LangGraph node. Forbidden: SGD inside
`pack_context`, training on unlabeled pack traffic alone, mutating \(w\) in
the request path.

Start with **ridge / logistic** on frozen \(s(v)\) (no LLM). Cap
\(\|\hat{w}-w_0\|\) so \(\beta\)-bias stays eviction≻clamp-safe.

Emit:

```text
.symbotree/sigma-weights-vN.json   # or docs-staged → session copy
  + content_hash
  + training_report (n, held-out Cal, Δ vs w0, contexts)
```

### D2 — Outcome contract (durable rows)

Each labeled row:

```json
{
  "schema": "symbotree-sigma-outcome-v1",
  "locus": "crates/.../file.rs",
  "path": "crates/.../file.rs",
  "continent": "optional-continent-id",
  "context": "explore|security|heal|latency",
  "features": [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
  "y": "helpful_ranking|heal_locus_correct|false_positive|human_reject|soak_fail",
  "y_signed": 1,
  "source": "fixture|heal_queue|closed_loop_verify|soak_ci|human",
  "world_id": "optional",
  "ts": "2026-08-07T00:00:00Z",
  "notes": "optional"
}
```

| Field | Rule |
|-------|------|
| `y` | Enum above; map to `y_signed` ∈ \(\{-1,+1\}\) (see §5) |
| `features` | Exactly `FEATURE_DIM` floats; must match frozen \(s(v)\) layout |
| `source` | Provenance; fixtures allowed for cold-start |
| Storage | Human/agent labels under `.symbotree/sigma-outcomes/`; fixtures also mirrored under `docs/.../fixtures/sigma-outcomes/` |

Canonical JSON Schema:
`docs/project-files/14-world/fixtures/sigma-outcomes/outcome.schema.json`.

### D3 — Feature freeze (\(s(v)\) layout)

Index order **must** match `ontology::feature_vector` (WORLD-3304):

| \(i\) | Name | Meaning |
|------:|------|---------|
| 0 | `path_libness` | Lib/module prior |
| 1 | `path_testness` | Test prior |
| 2 | `path_security` | Auth/secret/sast/mask prior |
| 3 | `path_heal` | Heal/surgery surface prior |
| 4 | `path_hotpath` | Stream/daemon hot-path prior |
| 5 | `kind_entry` | Lib/module kind bit |
| 6 | `kind_risk` | Secret-bearing / security risk |
| 7 | `mask_secret` | CACHE-203 masked |
| 8 | `sast_risk` | SAST/finding prior |
| 9 | `size_proxy` | \(\ln(\mathrm{tokens}+1)/8\) clamped |

Changing layout requires a new artifact major version + ADR amendment — never
silent reshape under an existing `sigma-weights-vN` hash.

### D4 — Cal(\(\sigma\)) definition (primary + ranking)

**Primary (gate):** binary **log-loss** on signed helpfulness for the active
context \(C\), using \(\hat{p}=(1+\sigma)/2\) vs label \(y\in\{0,1\}\) from
`y_signed`.

**Secondary (gate):** **pairwise accuracy** of quest order vs labels
(equivalent NDCG@k when graded relevance is present; pairwise is the cold-start
floor).

**Floors (promotion):**

| Gate | Floor |
|------|-------|
| Primary Cal | Held-out log-loss **strictly better** than frozen 3304 \(w(C)\) on the same split |
| Secondary | Pairwise accuracy ≥ frozen baseline (tie → no promote) |
| Label count | \(n_{\mathrm{train}}\ge 32\) rows **and** \(n_{\mathrm{held}}\ge 16\) across active \(C\) values used |
| LAND / Travel | No regression vs WORLD-3302/3303 floors (LAND\*/B ≤ 0.35, hub_stream_cov ≥ 0.45, Travel\* ≤ 120, \(\eta\) ≥ 10, Travel/B ≤ 0.05) |
| Unit | σ explore vs security **sign-flip** still holds on secret fixture |
| Edge | `AUTONOMY_EDGE_TOOLS` byte-stable; `pack_context` denied on edge |

### D5 — Runtime weight resolution (default off)

`QuestContext::weights()` resolution order:

1. Explicit override file / env (`SYMBOTREE_SIGMA_WEIGHTS` path) — ops escape
2. Else calibrated artifact under `.symbotree/sigma-weights-vN.json` **only if**
   promotion gate passed and load enabled
3. Else **3304 constants** (default)

Stamp on locus honesty:

```json
{
  "weight_source": "fixed | calibrated:<content_hash> | override:<content_hash>",
  "cal_metrics": { "optional": "when calibrated" }
}
```

Default **`weight_source: fixed`** until WORLD-3405 evidence gate passes.

### D6 — Promotion + rollback

**Promote** requires evidence JSON under `docs/project-files/14-world/` plus:

- Unit sign-flip still green
- Cal floors (§D4)
- 3302/3303 land/travel floors
- Edge allowlist byte-stable

**Rollback** = delete/rename calibrated artifact and/or unset
`SYMBOTREE_SIGMA_WEIGHTS` / load flag → immediate return to fixed \(w(C)\).
No daemon rebuild required for rollback.

### D7 — Drift policy

| Forbidden | Required |
|-----------|----------|
| Silent rewrite of weight file without report hash | Content hash in artifact + honesty `weight_source` |
| Hot-reload mid-session without stamp change | New hash → new `weight_source` string |
| Cross-tenant / cross-plane merge of weights | One artifact per plane/tenant (E3 later) |
| Evaluating Cal under the same \(\sigma\)-biased policy that generated \(y\) without holdout | Hold out by `world_id` and/or time; fixed-policy snapshot for eval |

### D8 — Edge / allowlist (unchanged)

- No new MCP tool; clinic stays existing mutators
- `pack_context` remains off public `autonomy-edge`
- Never `SYMBOTREE_ALLOW_TOOLS=all` on public Cloud Run

---

## 4. Frozen 3304 \(w(C)\) baseline (citation)

From `QuestContext::weights()` (do not edit casually; E1 emits **new**
artifacts instead):

| \(C\) | \(w\) (len 10) |
|-------|----------------|
| explore | `[1.2, 0.4, -0.8, 0.1, 0.2, 0.9, -0.6, -1.0, -0.5, 0.15]` |
| security | `[-0.2, -0.1, 1.5, 0.2, -0.1, -0.2, 1.2, 1.4, 1.0, 0.05]` |
| heal | `[0.1, 0.3, 0.2, 1.5, -0.2, 0.2, 0.3, -0.4, 0.6, 0.1]` |
| latency | `[0.3, -0.4, -0.2, -0.1, 1.4, 0.5, -0.3, -0.2, -0.2, -0.9]` |

---

## 5. Label → signed helpfulness

| `y` | `y_signed` | Notes |
|-----|------------|-------|
| `helpful_ranking` | \(+1\) | Locus/order judged helpful under \(C\) |
| `heal_locus_correct` | \(+1\) | Clinic/closed-loop picked a correct heal locus |
| `false_positive` | \(-1\) | σ/quest over-ranked a bad locus |
| `human_reject` | \(-1\) | Explicit human reject |
| `soak_fail` | \(-1\) | Soak/CI failure attributed to locus/policy |

---

## 6. Non-goals (this ADR / epic sentinels)

| Non-goal | Notes |
|----------|-------|
| Daemon weight load in 3401 | Docs + fixtures only |
| Online calibration | D1 |
| E5 attending clinic / auto-Dx→Rx | Depends on Cal beat; separate ask |
| L5 merge / STREAM-302 rewrite | Forbidden |
| New MCP tool / edge widen | C1 / C6 |
| Unparking 3402–3405 without product ask | Historical; Phase 29 now closed via 3405 |

---

## 7. Acceptance (WORLD-3401)

- [x] ADR committed under `docs/project-files/14-world/`
- [x] Outcome schema + seed fixtures staged
- [x] Cal primary/secondary + floors + drift/rollback frozen
- [x] Runtime load order + `weight_source` honesty specified
- [x] Catalog Phase 29: 3401–3405 `implemented`; `next_open(29)` None (Phase 29 closed)
- [x] No production daemon rewrite in this ticket
- [x] Ultimate-epochs cross-ref updated

---

## 8. References

- `WORLD-3400-e1-calibrated-intuition.md`
- `WORLD-3300-ultimate-epochs.md` (E1 row)
- `WORLD-3304-ontology-contextual-sigma.md`
- `WORLD-3306-clinic-ultimate-scope-gate.md`
- `CLOUD-1609-session-fs-rpc.md` (`.symbotree/**` write allowlist)
- Daemon: `crates/symbotree-daemon/src/ontology.rs`

---

## 9. Status

**WORLD-3401 Accepted** → implementation tickets **parked** until
**“Implement E1 / open Phase 29”**. Next unpark target: WORLD-3402 (outcome ingest).
