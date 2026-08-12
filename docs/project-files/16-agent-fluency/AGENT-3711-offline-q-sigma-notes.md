# AGENT-3711 — Offline mission Q / σ tie-break (no hot-path SGD)

**Status:** Implemented (offline-proven; not soak-proven / not `live_proven`)  
**Depends on:** AGENT-3703; COGARCH-3522 pin discipline; plasticity fail-closed defaults  
**Public surface:** mission compiler (Rust + Python) honesty fields; offline trainer script  
**MCP:** `mcp_tools_new=0` (no new tool / no new `pack_context` mode)

---

## 0. Locked assumptions

| # | Assumption | Value |
|---|------------|-------|
| A1 | Near-Ĵ band ε | **absolute ε = 25** Ĵ units |
| A2 | Cost model | \(J=1\cdot T+50\cdot S+200\cdot E\) (frozen) |
| A3 | Trace source | Fixture corpus under `docs/.../AGENT-3711-mission-q-fixture-corpus.jsonl` (held-out protocol + seed); **not** live A/B |
| A4 | σ mechanism | Softmax over near-Ĵ candidates = attention-as-softmax over keys; Cal floors reused from `sigma_cal_gate` (WORLD-3405 / COGARCH stack) — no second Cal metric |
| A5 | Weight artifact | `.symbotree/mission-q-weights-v1.json` (gitignored); **never** overwrites maturity filename |
| A6 | LOAD / PLASTICITY | CI + default runtime fail-closed (`SYMBOTREE_SIGMA_WEIGHTS_LOAD=0`, `SYMBOTREE_PLASTICITY` unset/0); Q opt-in via `SYMBOTREE_MISSION_Q_LOAD=1` |
| A7 | Maturity pin | sha256 `5e29a6ec…` / content `57319b31…` unchanged (no 3522 rotation this ticket) |
| A8 | mcp_tools_new | 0 |
| A9 | Plane honesty | `implemented` / offline-proven only until post-redeploy MCP matrix |

**Additional (stated):** Feature dim \(d\le 40\); ridge closed-form fit; deterministic argmax of softmax (temperature τ=1) — no online SGD / no request-path weight write.

---

## 1. Formal claim

\[
\begin{aligned}
&\text{offline fit } Q(s,o)=\mathbf{w}^\top\phi(s,o);\\
&\text{inference: among } \{p:|\hat J(p)-\hat J^\star|\le\varepsilon\},\\
&\quad p^\star=\arg\max_p \mathrm{softmax}_\sigma\big(Q(s,p)\big);\\
&\Delta\Pr[\text{success}\mid J\text{-budget fixed}]\ge +0.05\text{ on held-out (fixture)};\\
&\textbf{no hot-path SGD};\quad \mathrm{CI}:\mathrm{LOAD}=0,\mathrm{PLASTICITY}=0.
\end{aligned}
\]

### Job A non-steal (proof sketch)

Let \(p_A=\) `locate_edit_known_symbol` with \(\hat J_A=220\), \(\varepsilon=25\).

1. **When \(p_A\) is argmin** among initiation matches: \(\hat J^\star=220\), band \(=[220,245]\). No other Full catalog playbook has \(\hat J\in(220,245]\) (next finite neighbors: `closed_loop_status` 180, `l5_promote_human` 175, `verify_on_apply` 160, `greenfield_inject` 280). Band is a **singleton** ⇒ σ cannot displace \(p_A\).
2. **When gap \(> \varepsilon\):** any competitor with \(|\hat J-\hat J^\star|>\varepsilon\) is excluded from the candidate set by construction — Q never sees it.
3. **Known-symbol hard rule** (3702/3703): even if initiation wording also matches a cheaper promote/status playbook, `compile_mission` restores `locate_edit` when `(path,name)` known and `force_playbook` absent — independent of Q.

Measurable target: Job A known-symbol `j_estimate=220`, `playbook_id=locate_edit_known_symbol`, `q_tiebreak_applied=false` under default pins; under forced near-Ĵ synthetic pair with gap \(>25\), lower-Ĵ argmin retained.

---

## 2. Mechanism (named — no metaphor)

| Borrow | Mechanism | Engineering property |
|--------|-----------|----------------------|
| Attention as scarce resource | Softmax over ≤\|P\|≤32 near-Ĵ keys | Credit assignment among cost-equivalent playbooks only |
| Offline systems consolidation | Batch ridge on fixture traces | Updates Q artifact offline; land/mission path never runs SGD |
| Eval freeze / fail-closed | LOAD=0 / PLASTICITY=0 / MISSION_Q_LOAD default off | Train≠default inference; CI never enables Q |
| Cal gate (existing) | `sigma_cal_gate.evaluate_cal_floors` / decide | Refuse Q apply when Cal fails (`mission_q_cal_refuse`) |
| Homeostatic pin | Maturity sha256 byte-identity | Q file is separate; maturity untouched |

### Complexity

| Step | Bound |
|------|-------|
| Offline ridge fit | \(O(nd^2+d^3)\), \(d\le 40\), \(n=\) corpus rows |
| Inference feature + score | \(O(d)\) per candidate |
| Select + band filter | \(O(\|P\|)\), \|P\|≤32 |
| Softmax over band | \(O(k)\), \(k\le\|P\|\) |

---

## 3. Honesty fields (mission reply)

| Field | Default (fail-closed) | Meaning |
|-------|----------------------|---------|
| `q_tiebreak_applied` | `false` | True only when LOAD/Q-load + Cal + ≥2 band candidates + scores applied |
| `candidates` | `[]` | `{id,j_hat,q,p_sigma}` for near-Ĵ band |
| `cal_ok` | `false` | Cal floors pass for Q apply |
| `load_source` | `fail_closed` | `fail_closed` \| `env_mission_q` \| `absent_artifact` \| `cal_refuse` |
| `maturity_pin_sha256` | `5e29a6ec…` | Echo pin (unchanged) |
| `maturity_pin_content_hash` | `57319b31…` | Echo content hash |
| `q_refuse_code` | `null` | e.g. `mission_q_cal_refuse`, `mission_q_load_absent` |

---

## 4. Phased delivery

### Phase 0 — assumptions + design (this doc)
**Gate:** ε=25 locked; Job A non-steal proof written.

### Phase 1 — offline trainer + fixture corpus
**Build:** `mission_q_trainer.py`, fixture JSONL, held-out metric.  
**Claim:** ridge \(Q\) fits offline; held-out Δ success ≥ +5pp **on fixture** (honesty: not soak-proven).  
**Metric:** `held_delta_success_pp ≥ 5`; complexity documented.  
**Gate:** unit tests green under LOAD=0.

### Phase 2 — inference wire (default-off)
**Build:** near-Ĵ σ tie-break in Rust + Python `select_playbook`; honesty fields.  
**Claim:** default pins ⇒ argmin-Ĵ only; opt-in load applies Q when Cal ok.  
**Metric:** Job A non-steal; `q_tiebreak_applied=false` in CI.  
**Gate:** integration tests + fail-closed pins.

### Phase 3 — evidence + catalog
**Build:** evidence JSON; tickets.yaml → implemented.  
**Gate:** full local CI green; maturity pin unchanged.

### Final falsifier
**Achieved if:** offline fit + inference path exist; Job A non-steal proven; fixture held-out +5pp **or** explicit fixture honesty; CI fail-closed; maturity pin byte-identical; `mcp_tools_new=0`; 3703/3710 non-regress.  
**Not achieved if:** hot-path SGD; Job A stolen via tie-break when gap>\ε; silent maturity drift; L5 unlock weakened; live A/B claimed without redeploy; new MCP tool.

---

## 5. Stress-test (where this loses)

| Break | Why / mitigation |
|-------|------------------|
| Softmax near-Ĵ when band is singleton | No-op; argmin equals Q pick — honesty `q_tiebreak_applied=false` |
| Mis-specified Q (overfit fixture) | Held-out split + seed; claim stays fixture-only |
| ε too large | Could admit greenfield (280) next to Job A (220) if ε≥60 — **ε=25** chosen so Job A neighbors stay out |
| **Simpler wins** | Pure argmin-Ĵ already optimal when band size=1 (common); Q only helps multi-candidate near-Ĵ ties |
| Scale \(n,d\) | Closed-form ridge fine for \(n\sim10^3,d\le40\); beyond that use SGD **offline only** (still never hot-path) |

**Residual (out of scope):** AGENT-3712 multi-host fluency soak.

## Live post-redeploy (2026-08-12)

Status: `live_proven_post_redeploy` on tip `41a086a` (PR #282). MCP tools=17 (`mission` absent). Plasticity fail-closed on land; L5 unlock-absent retained; tip-local Job A `q_tiebreak_applied=false` / `j_estimate=220`. Residual: AGENT-3712.
