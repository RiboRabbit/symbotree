# COGARCH-3502 | Living-Brain Proof of Arrival Aggregator — ADR

**Type:** Architecture Decision Record (ADR)  
**Status:** Accepted — implemented (cite-and-verify PoA aggregator)  
**Depends on:** COGARCH-3500 Final Phase A–F; COGARCH-3501 Phase 5 soak (`pass: true`); WORLD-3406 Cal gate (`gate_pass: true`, `promote_ready: true`, load default-off); WORLD-3302..3306 KPI evidence  
**Invariants preserved:** C1–C8; one `pack_context` tool; off `autonomy-edge`; eviction ≻ clamp; no silent E2–E∞ / E5 opens; `SYMBOTREE_SIGMA_WEIGHTS_LOAD` default **OFF**  
**Out of scope:** Attending clinic (E5); runtime σ load default-on; second MCP tool; STREAM-302 rewrite; re-executing soaks inside the aggregator; fleet/shared cognition (Phase 7)

---

## 0. Problem statement

COGARCH-3500 §Final Phase names six decidable rows (A–F) that must all hold before Symbotree may be called a **living-brain-equivalent architecture**. Evidence already exists as WORLD / CTXPACK / COGARCH JSON, but there is no single machine-checkable aggregator that:

1. maps each row to cited artifacts,
2. evaluates a predicate \(P_i(e_i)\),
3. fails closed when evidence is missing, mutated, or below floor,
4. refuses to claim `arrival: true` with adjectives.

This ADR freezes the schema, row→artifact map, freshness rule, and falsifiers for that aggregator.

---

## 1. Assumptions

1. **[Systems Architect]:** Cite-and-verify over committed JSON is the isolation boundary — the aggregator must not re-run overload soaks or Cal retrain in CI (those couple unrelated phases and flake).
2. **[Senior Developer]:** Historical `pass: true` can lie after regressions. Freshness is enforced by **pinned SHA-256 of cited evidence bytes** (see §4). Pins do not detect code regressions that leave old JSON untouched; unit/integration tests remain the regression detectors.
3. **[Algorithmic Master]:** Aggregation is \(O(R + B)\) where \(R=\#\text{rows}=6\) and \(B=\sum |e_i|\) bytes parsed — pure JSON load + constant-time field checks + one SHA-256 per cited path.
4. **[Applied Mathematician]:** Each row is a decidable predicate over finite JSON; no probabilistic claim is asserted beyond thresholds already measured in cited evidence.
5. **[Master Roadmapper]:** Gaps (if any) surface as `arrival: false` + `blocking_rows`; they do **not** auto-open E5. Follow-on tickets close B/D holes separately.
6. **[Out-of-the-Box]:** If `arrival` cannot be made falsifiable in CI, ship markdown checklist + schema only and block 3502-1 — do not fake green.

---

## 2. Output schema (normative)

Path: `docs/project-files/15-cognitive/COGARCH-3502-proof-of-arrival.json`

```json
{
  "ticket": "COGARCH-3502",
  "epic": "COGARCH-3500",
  "phase": 32,
  "arrival": false,
  "blocking_rows": ["B"],
  "freshness_rule": "sha256_pin",
  "rows": {
    "A": {
      "pass": true,
      "metric": { "...": "..." },
      "target": { "...": "..." },
      "source_path": ["..."],
      "source_sha256": { "...": "..." },
      "falsification": "..."
    }
  },
  "constraints_respected": {
    "e5_closed": true,
    "load_enabled_default": false,
    "mcp_tools_new": 0,
    "autonomy_edge_pack_context": false
  }
}
```

**Honesty:** `arrival ≡ ⋀_{r∈{A..F}} rows[r].pass`. Missing artifact, pin mismatch, or failed predicate ⇒ that row `pass=false` ⇒ `arrival=false`.

---

## 3. Row → artifact map + predicates

| Row | Meaning | Primary sources | Predicate \(P_i\) (decidable) | Falsification |
|-----|---------|-----------------|------------------------------|---------------|
| **A** | Adaptive attention | `WORLD-3406-cal-kpi-gate-evidence.json`; travel η via `land_travel_floors` / `WORLD-3303-kpi-evidence.json` | `gate_pass=true` ∧ `cal_floors.primary.pass=true` ∧ `fixture_heavy=false` ∧ `mean_eta ≥ 10` ∧ `load_enabled_default=false` | Cal regress vs \(w_0\) or η < 10 or fixture-heavy promote claim |
| **B** | Working-memory discipline | `WORLD-3305-kpi-evidence.json` `session_envelope` + `real_repo_ratchet_vs_ctxpack_2002` | `session_reduction_ratio ≥ 0.55` ∧ `break_even_turn ≤ 3` ∧ `clamped_count=0` ∧ `context_loss_count=0` ∧ envelope `pass` | Any clamp / context_loss on happy-path world session |
| **C** | Graceful degradation | `COGARCH-3501-overload-soak-evidence.json` | `soak.pass=true` ∧ `clamped_rate ≤ 0.01` ∧ `offered_load_over_B ≥ 1.5` ∧ `coverage_monotone_vs_load=true` ∧ `eviction_dominant=true` | Crash / hang / clamp-without-eviction dominant |
| **D** | Consolidation | `WORLD-3305-kpi-evidence.json` `evolve` | `never_reland=true` ∧ `patch_tokens/LAND_tokens ≤ 0.25` ∧ fixture `pass` | Full re-land required for routine edits |
| **E** | Coupling | `WORLD-3302/3305/3306` allowlist + live `AUTONOMY_EDGE_TOOLS` pin | autonomy allows `pack_context` ∧ edge denies it ∧ edge tool set == frozen pin ∧ no second brain MCP tool claimed | Parallel brain-themed tools or edge `pack_context` |
| **F** | Honesty | `WORLD-3304` honesty_fields; `WORLD-3404` markers; `COGARCH-3501` homeostasis; source marker scan | `score_axes` listed ∧ `has_weight_source` ∧ soak documents homeostasis ∧ source contains `attach_homeostasis` + `weight_source` + `clamped`/`coverage` stamps | Missing honesty fields on world modes |

**Non-claim:** Biological consciousness. Arrival means engineered mechanisms with measured contracts under \(W_t\).

---

## 4. Freshness rule (chosen) + failure mode

**Rule:** `sha256_pin` — each cited evidence path has an expected SHA-256 of file bytes, declared in `proof_of_arrival.py` as `EVIDENCE_PINS`. Evaluation:

1. File missing → row fails (`missing_artifact`).
2. `sha256(bytes) ≠ pin` → row fails (`stale_or_mutated_evidence`).
3. Hash matches → evaluate \(P_i\).

**Intentional refresh:** re-run the owning soak/gate ticket, update the JSON, update the pin in the **same** commit, re-emit PoA JSON. For COGARCH-3501 overload soak, set `SYMBOTREE_WRITE_SOAK_EVIDENCE=1` when refreshing — default `cargo test` asserts the soak but does **not** rewrite committed latency floats (host jitter would otherwise break pins every CI run).

**Failure mode (stated plainly):** Pins do **not** notice a code regression that leaves old green JSON untouched. That class of lie is owned by the originating unit/soak tests (WORLD-330x, COGARCH-3501, Cal gate). PoA answers “do the **committed** receipts still say A–F?” — not “re-prove the physics live.”

**CI coexistence:** Sibling sigma `write_evidence` tests may rewrite WORLD-340x JSON in the working tree. PoA unit tests restore pinned paths via `git checkout --` before assert. Default `cargo test` does not rewrite COGARCH-3501 soak latency floats (opt-in `SYMBOTREE_WRITE_SOAK_EVIDENCE=1`). Do not commit incidental WORLD-340x churn from test runs.

**Rejected alternative:** Re-executing soaks inside the aggregator — [Systems Architect] flakes CI and couples Phase 5 / E1 / CTXPACK economics into one job.

**Rejected alternative:** Markdown checklist only — acceptable only if predicates cannot be made falsifiable; they can, so the checker ships.

---

## 5. Complexity

Let \(R=6\) rows and \(B\) total cited JSON bytes (+ allowlist / ontology source for E/F marker scans).

\[
T = O(R + B),\qquad S = O(B_{\max})
\]

No retrain, no soak loop, no PageRank. SHA-256 is \(O(B)\) and dominates parse cost in practice.

---

## 6. Stress-test (required)

- **[Systems Architect]:** Cite-and-verify preferred; soak re-exec rejected (§4).
- **[Senior Developer]:** Stale green JSON → pin mismatch fails closed; code-only regression → pins silent (documented).
- **[Out-of-the-Box]:** A one-page markdown checklist outperforms a half-broken aggregator. Because every \(P_i\) is a JSON field check + hash pin, the aggregator is falsifiable in CI — ship the checker, not a fake-green stub.
- **Where this breaks:** Multi-megabyte evidence dumps would make \(B\) painful; keep evidence compact (current suite ≪ 50 KB total). Simpler approach that can outperform: if only one human needs a status glance, reading the six JSON `pass` fields is faster than running the module — the aggregator’s value is CI + `arrival` honesty, not interactive UX.

---

## 7. Build sequence (executed)

| ID | Build | Gate |
|----|-------|------|
| **3502-0** | This ADR | Schema + map review |
| **3502-1** | `proof_of_arrival.py` + unit tests / fixture goldens | Checker green |
| **3502-2** | Emit live `COGARCH-3502-proof-of-arrival.json` | JSON committed; truth table honest |
| **3502-3** | Catalog phase 32; update COGARCH-3500 §6 | `next_open(32)=None`; E5 closed |

---

## 8. Final-phase falsification of the end-state goal

**Arrival achieved** iff committed PoA JSON has `arrival: true` with all rows A–F `pass: true` under current pins, and catalog phase 32 tickets are `implemented`, and edge pin tests still deny `pack_context`.

**Arrival not achieved** iff any row fails, any pin mismatches, any cited artifact is absent, or constraints show `e5` opened / load default-on / edge `pack_context` — then `arrival` must be `false` and `blocking_rows` non-empty.
