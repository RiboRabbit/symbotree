# AGENT-3713 — Task algebra suite \(\mathcal{F}\) + \(\mathrm{Cov}_{\mathcal{T}}\)

**Status:** `live_proven_post_redeploy` (PR #287 on plane tip `c374454`; unlocks absent on plane defaults)  
**Epic:** AGENT-3700 / ADR F13  
**Depends on:** AGENT-3702…3709 (3710/3712 optional unlock-gated rows only)

---

## Post-redeploy (2026-08-12)

Private-plane tip `c374454` (merge PR #287) — `tip_lag.kind=none` vs `origin/main` (LIVE-0014).  
`task_algebra_suite.rs` comprehend-hit on plane (`published_f` / `run_suite` / `Cov` symbols present).  
Tip-local remeasure under `LOAD=0` unlock-absent: \(\lvert\mathcal{F}\rvert=146\), \(\mathrm{Cov}_{\mathcal{T}}=1.0\), quarantine=13, \(\hat f=0\).  
`list_promote_status`: `l5_unlock_present=false` (`l5_status_absent`).  
Sticky `e4_fs_stitch=absent_single_host_poc`; **`live_multi_host_claimed=false`** — suite only references quarantined multi-host rows (3712 residual).  
`mcp_tools_new=0`; maturity pin untouched; plasticity disabled on plane land envelope.

---

## Assumptions (locked before coding)

1. Extend 3702 `SelectPlaybook` + 3703 harness — no parallel mission universe.
2. Cost model frozen: \(J=1\cdot T+50\cdot S+200\cdot E\).
3. Unlock rows resolve via **ENV only** (no unlock artifact files in the workspace tree).
4. Maturity pin `5e29a6ec…` / content `57319b31…` untouched; `LOAD=0`; plasticity unset/0.
5. `mcp_tools_new=0`; no new MCP tool / mission MCP registration.
6. Do **not** set `next_open(47)=None` (AGENT-3714).

---

## Formal \(\mathrm{Cov}_{\mathcal{T}}\) [Applied Math / QA Architect]

\[
\mathrm{Cov}_{\mathcal{T}}
  = 1 - \frac{|U|}{|\mathcal{F}_{\mathrm{run}}|}
  = \frac{|\{g\in\mathcal{F}_{\mathrm{run}}:\mathrm{covered}(g)\}|}
         {|\mathcal{F}_{\mathrm{run}}|}
\]

- \(\mathcal{F}_{\mathrm{run}}\) = rows with effective status `run` (excludes `quarantine_unlock_absent`, `skip_fixture_only`).
- \(\mathrm{covered}(g)\): **playbook-reach + harness-pass** —
  - expect-ok: `compile_mission` ok ∧ `playbook_id` ∧ \(J\) match ∧ (¬known ∨ ¬land);
  - expect-refuse: `refuse_code` match (land-on-known / stub honesty).

**Why \(\ge 0.95\) with \(|\mathcal{F}|\ge 100\):** blocks tiny-\(\mathcal{F}\) overfitting; leaves \(\le 5\%\) residual; epic FAIL if agents hand-author \(>20\%\) of \(\mathcal{F}\) aligns as a 0.80 floor — fluency bar is 0.95.

---

## Mechanism [Systems Architect / Algorithmic Master]

| Piece | Bound | Behavior |
|-------|-------|----------|
| `published_f()` | \(|\mathcal{F}|\ge 100\) | Code-owned goals spanning 8 atoms |
| `SelectPlaybook` | \(O(\|P\|)\), \(\|P\|\le 32\) | Inherited from 3702/3703 |
| Suite eval | \(O(\|\mathcal{F}\|\cdot\|P\|)=O(\|\mathcal{F}\|)\) | Streaming row JSON |
| Quarantine | \(O(1)\) ENV check | L5 / multi-host / MCP mission unlocks |
| Flakiness | \(N=100\), seed `3713` | \(\hat f=\mathrm{flips}/(N\cdot\|\mathcal{F}_{\mathrm{run}}\|)\) vs baseline |

**Portfolio stress [3703 continuity]:** land-on-known \(\Delta J\ge +1154\) hard-fail row must stay covered as refuse even if median Γ stays green; heavy-roam \(T=853\) is included but Cov is a fraction — cannot median-game it.

---

## Quarantine enum

| Status | Meaning |
|--------|---------|
| `run` | Evaluated; counts in Cov |
| `quarantine_unlock_absent` | Unlock ENV absent → skipped + counted separately; never CI-red |
| `skip_fixture_only` | Reserved |

Unlocks: `human_unlock_3710_l5`, `human_unlock_3523_multi_host_soak`, `human_unlock_3702_mcp_mission`.

---

## Acceptance (measured under LOAD=0, unlocks absent)

| Metric | Target | Measured |
|--------|--------|----------|
| \(\|\mathcal{F}\|\) | ≥100 | 146 |
| Atom span (primary) | all 8 | Nav 39, Loc 31, Read 20, Mut 9, New 10, NonAst 10, Ver 10, Prom 17 |
| \(\mathrm{Cov}_{\mathcal{T}}\) | ≥0.95 | 1.0 (133/133 runnable) |
| Quarantined | counted separately | 13 |
| Land-on-known catch | true | true |
| Flakiness \(\hat f\) | ≤0.01 | 0.0 (N=100, seed=3713) |
| `mcp_tools_new` | 0 | 0 |
| Maturity pin | 5e29a6ec… | unchanged |
| Harness 3703 | green | green |

---

## Deliverables

- Rust: `crates/symbotree-daemon/src/task_algebra_suite.rs` + `tests/agent_3713_task_algebra_suite.rs`
- Python: `symbotree_orchestrator/task_algebra_suite.py` + `tests/test_agent_3713_task_algebra_suite.py`
- Published suite: `docs/.../AGENT-3713-task-algebra-suite.json` (dump of code-owned `published_f`)
- Evidence: `AGENT-3713-task-algebra-suite-evidence.json`

---

## Stress-test / limits

- Analogy break: “task completeness” ≠ omniscience over natural language — Cov is relative to published \(\mathcal{F}\).
- Scales badly if every goal required live MCP plane time — suite is fixture/compile-mission tables under LOAD=0.
- Simpler approach that can outperform: hand-curated 20 golden goals — would pass Cov≥0.95 while failing the \(|\mathcal{F}|\ge 100\) anti-overfit gate.

## Residual

- AGENT-3714 owns PoA / Phase-47 close / `next_open(47)=None`.
- Live multi-host claim remains 3712 residual unless plane peers + ENV present.
- `mutate_via_template` graduated **Full** in AGENT-3715 (Fluency Mut rail; Ĵ=270). Historical suite row `f-mut-template-stub-00` is now `f-mut-template-00` (`expect_ok=true`). Frozen 3704–3709 evidence JSON still records the stub-era claim.
