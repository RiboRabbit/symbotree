# COGARCH-3501 | Phase 5 Homeostasis Controller — ADR

**Type:** Architecture Decision Record (ADR)  
**Status:** Accepted — implemented (Phase 5 controller + soak evidence)  
**Depends on:** COGARCH-3500 (Phase 5 sketch), WORLD-3300 E0 (shipped), WORLD-3400 E1 (promote fail-closed / load default-off), CTXPACK-1801 (dispatch-point clamp), ENGINE-401 (attention + `PagedKvCache`)  
**Invariants preserved:** C1–C8 (WORLD-3301); one `pack_context` tool; off `autonomy-edge`; eviction ≻ clamp; no silent E2–E∞ opens  
**Out of scope:** Implementing E1 weight promote; attending clinic (E5); second MCP tool; rewriting STREAM-302 math; widening `autonomy-edge` / `SYMBOTREE_ALLOW_TOOLS=all`

**Implementation note:** `execute_ast_surgery` admits Rust NodeHash targets but can only materialize `heal_off_by_one` for Rust. Phase 5 shipped as MCP-resolved NodeHash edit-mode patches (`query_ast_node` + `pack_context` edit + narrow source patches) into `homeostasis.rs` / `world.rs`.

---

## 0. Problem statement

COGARCH-3500 named Phase 5 as the remaining cognitive glue: **eviction exists**, but an explicit load \(L_t\), fatigue ladder, and overload soak do **not**. Under sustained offered cost \(> B\), Symbotree must **narrow attention** (shed lowest \(\rho\), raise threshold, shrink hubs, eventually roam-only) rather than mid-stream clamp or hard failure.

This ADR turns that sketch into a buildable controller for the daemon world session.

**Normative system terms (do not invent parallel vocabulary):** Budget \(B\) (default 8000 `approx_cl100k`); horizon \(S_t\); value density \(\rho(v)=u(v)/c_v\); `evict_until_fits` / bank path; world state \(W_t\); modes `land|roam|travel|probe|quest|evolve`; honesty fields `clamped`, `coverage`, `context_loss`, `weight_source`.

---

## 1. Assumptions

### 1.1 Verified in-repo (this session)

| Fact | Locus | How verified |
|------|-------|--------------|
| `WorldState` holds `world_id`, `continents`, `horizon`, `hub_bank`, `h_s`, `candidate_stream_tokens`, `workspace_root`, `active_context` — **no** \(L_t\), fatigue, or shedding policy fields | `crates/symbotree-daemon/src/world.rs` | Field read of struct |
| `value_density` = `value / stream_tokens` (∞ if cost 0) | `value_density` | `pack_context` edit |
| `evict_until_fits` repeatedly drops min-\(\rho\) locus until `estimate_payload_tokens ≤ budget` | `evict_until_fits` | `pack_context` edit |
| `evict_until_fits_with_bank` same loop, then fit-preserving rehydrate from bank by ascending cost | `evict_until_fits_with_bank` | `pack_context` edit |
| Mode handlers: `pack_context_{land,roam,travel,probe,quest,evolve}` | `world.rs` | Symbol search |
| Dispatch routes world modes then attaches schema prefix; **outer** `apply_response_budget_clamp` is last-resort honesty amputation | `platform.rs` `pack_context` / `apply_response_budget_clamp` | Stream + field read |
| \(B\) default = 8000 | `DEFAULT_RESPONSE_BUDGET_TOKENS` | Field read |
| Schema headroom \(H=2200\); land body floor \(M=1400\); `reply_cap ≈ B-H` | `SCHEMA_HEADROOM_TOKENS`, `MIN_LAND_BODY_TOKENS` | Field read |
| ENGINE-401: `symbolic_attention`; `PagedKvCache` + VRAM soft 16 GiB / hard 24 GiB | `attention.rs`, `kv_cache.rs`, `vram.rs` | `pack_context` comprehend |
| Phase 5 status = PARTIAL; targets `clamped_rate≤0.01`, coverage monotone in load, p95 ≤ baseline×1.2 | COGARCH-3500 §Phase 5 | Doc read |
| KPI evidence shape exists under `docs/project-files/14-world/*-kpi-evidence.json` | WORLD-3302..3305 | JSON keys |

### 1.2 Assumptions **not** fully verified (explicit)

1. **[Senior Developer]:** Per-turn offered cost for soak will be synthesized by constructing oversized `focus` / hub sets whose pre-eviction \(\sum c_v \approx 1.5 B\), not by mutating live CACHE structure mid-soak. (Harness design choice; not present as a binary today.)
2. **[Systems Architect]:** World-mode replies already set `clamped: false` internally when eviction succeeds; outer clamp only fires when body planning fails. Soak must assert **both** inner honesty and outer `clamped` after dispatch.
3. **[Algorithmic Master]:** Horizon cardinality \(|S|\) in production world sessions stays \(\lesssim 10^2\) loci (measured land hubs ≈13 on Symbotree workspace). Complexity claims below treat \(n=|S|\) in that band.
4. **[AI/ML Specialist]:** E1 \(\sigma\) weights remain default-off during Phase 5 soak (`policy=fast`, fixed \(w_0\)) so overload behavior is not confounded by hunt bias. (COGARCH-3500 §3.3 recommendation.)
5. **[Master Roadmapper]:** Catalog / `next_open` wiring for COGARCH tickets follows the WORLD-330x pattern; exact catalog file path may differ — implement ticket must locate the live catalog before flipping status.
6. **[Cognitive Neuroscientist]:** “Fatigue” here is **allostatic load + attentional tunneling**, not sleep pressure or metabolic ATP. No claim of biological equivalence.

---

## 2. Mechanism selection (narrow — overload only)

Pick **three** mechanisms. Map each to one Symbotree control variable. No new MCP tool. No edge allowlist widen.

| # | Mechanism (named) | Biological / control property borrowed | Symbotree control variable | Explicitly **not** borrowed |
|---|-------------------|----------------------------------------|----------------------------|-----------------------------|
| M1 | **Allostatic load** | Cumulative cost of defending a set-point under sustained demand (McEwen); engineering: a scalar that drives policy **before** hard failure | Instantaneous load \(L_t = C^{\mathrm{off}}_t / B\) and EMA \(\bar{L}_t\) | Glucocorticoid cascades, organ pathology |
| M2 | **Attentional tunneling** | Under stress, peripheral cues drop; fovea narrows (Easterbrook / arousal–attention) | Fatigue ladder actions: raise STREAM `threshold`, shrink hub \(K\), force `policy→fast`, refuse new continents | Affective valence, panic |
| M3 | **Set-point negative feedback** | Homeostat compares error \(e = C-B\) and actuates shedding until \(e\le 0\) | `evict_until_fits` / bank path as the actuator; controller **orders** when to also escalate ladder rungs | Continuous analog physiology |

**[Out-of-the-Box Thinker]:** The hard budget \(B\) is the feature, not a bug. The controller’s job is to make **coverage drop honestly** under overload so agents re-query, not to invent more tokens.

**Rejected mechanisms (Phase 5):**

- Online TD / STDP in the pack path (would couple to E1 online — forbidden by WORLD-3401 D1).
- Second “brain” MCP tool (breaks C1).
- Process kill / `PlatformError` as primary overload response (breaks graceful degradation contract C in COGARCH-3500 PoA).
- Global threshold raise **without** eviction (fails C2 eviction≻clamp).

---

## 3. Controller design

### 3.1 State variables

Extend world-session state (same `WorldState` / registry keyed by `world_id`) with a `HomeostasisState` sub-object:

| Symbol | Type | Meaning |
|--------|------|---------|
| \(L_t\) | `f64` | Instantaneous offered load \(C^{\mathrm{off}}_t / B\) **before** shedding completes |
| \(\bar{L}_t\) | `f64` | EMA: \(\bar{L}_t = (1-\alpha_L)\bar{L}_{t-1} + \alpha_L L_t\), default \(\alpha_L=0.3\) |
| \(F_t\) | enum | Fatigue level — see §3.2 |
| \(k_t\) | `u32` | Consecutive turns with post-eviction residual demand still \(\ge B\) **or** \(L_t > 1\) after shed attempt |
| \(\theta_t\) | `f64` | Effective STREAM threshold percentile (starts at request/default; ladder may raise) |
| \(K_t\) | `usize` | Effective hub / locus cap for this turn |
| \(\pi_t\) | policy | Effective travel/roam policy (`fast` under fatigue) |
| `shedding` | struct | Last-turn counters: `evicted_count`, `bank_rehydrate`, `threshold_delta`, `continents_refused` |
| `admit_new_continents` | `bool` | Cleared in `RoamOnly` |

**Honesty additions (C4 — additive fields, do not remove existing):**

```text
homeostasis: {
  L_t, L_bar, fatigue, overload_streak_k,
  offered_tokens, retained_tokens, evicted_count,
  threshold_effective, hub_cap_effective,
  policy_effective, admit_new_continents
}
```

plus existing `clamped`, `coverage`, `context_loss`, `weight_source`.

### 3.2 Fatigue ladder (state machine)

```text
                    L≤0.85 ∧ k=0
         ┌──────────────────────────────────┐
         ▼                                  │
     ┌────────┐   0.85<L≤1.0 or residual>0  │
     │ Normal │ ──────────────────────────► │
     └────────┘                             │
         ▲                                  ▼
         │                            ┌──────────┐
         │   recover: L≤0.70 for      │ Shedding │  (always run ρ-eviction)
         │   r=2 turns                │  (ρ)     │
         │                            └────┬─────┘
         │                                 │ still over after eviction
         │                                 ▼
         │                            ┌──────────────┐
         │   recover                  │ ThresholdUp  │  θ↑, K↓, coverage honesty
         │                            └──────┬───────┘
         │                                   │ k ≥ k* (default k*=3) sustained
         │                                   ▼
         │                            ┌──────────────┐
         └────────────────────────────│  RoamOnly    │  refuse new continents;
                                      │              │  land→atlas-only / error-soft;
                                      └──────────────┘  roam/evolve on S_t only
```

**Normative thresholds (freeze in evidence JSON; retune only with soak re-run):**

| Symbol | Default | Role |
|--------|--------:|------|
| \(L_{\mathrm{soft}}\) | 0.85 | Enter Shedding |
| \(L_{\mathrm{hard}}\) | 1.00 | Escalate toward ThresholdUp if still over after eviction |
| \(L_{\mathrm{recover}}\) | 0.70 | Hysteresis floor to leave fatigue (prevents chatter) |
| \(r\) | 2 | Consecutive under-recover turns to step down one rung |
| \(k^\star\) | 3 | Sustained overload turns → `RoamOnly` |
| \(\Delta\theta\) | +5.0 | Threshold raise per ThresholdUp entry (cap 99) |
| \(K\) shrink | \(\lfloor 0.7 K\rfloor\) (min 1) | Hub/locus cap under ThresholdUp/RoamOnly |
| \(\alpha_L\) | 0.3 | EMA for soak diagnostics / chatter damping |

**[Cognitive Neuroscientist]:** Hysteresis (\(L_{\mathrm{recover}} < L_{\mathrm{soft}}\)) is the engineering stand-in for allostatic **inertia** — systems do not flip arousal every sample.

### 3.3 Update equations

Let \(B\) = `effective_budget(req)`, \(C^{\mathrm{off}}_t = \sum_{v\in S^{\mathrm{off}}_t} c_v\) (or `estimate_payload_tokens` of pre-eviction rebuild), \(C^{\mathrm{ret}}_t\) post-controller.

\[
L_t = \frac{C^{\mathrm{off}}_t}{B},\qquad
\bar{L}_t = (1-\alpha_L)\bar{L}_{t-1}+\alpha_L L_t
\]

**Shedding policy \(\Pi\) (ordered actuators):**

1. **Density eviction:** while \(C > \texttt{reply\_cap}\) and \(|S|>0\): drop \(\arg\min_v \rho(v)\). Prefer bank path on land (`evict_until_fits_with_bank`).
2. **If still over OR \(L_t > L_{\mathrm{hard}}\) after step 1:** enter/stay `ThresholdUp`: \(\theta \leftarrow \min(99,\theta+\Delta\theta)\); \(K\leftarrow\max(1,\lfloor 0.7K\rfloor)\); rebuild hubs at new \(\theta\) **once** (bounded), then re-evict.
3. **If \(k_t \ge k^\star\):** enter `RoamOnly`: `admit_new_continents=false`; `land` returns atlas-only (no new hub expansion) or soft refuse with honesty; `travel`/`quest` that would expand continents are narrowed to loci already in \(S_t\) / bank; `policy_effective=fast`.
4. **Never** rely on `apply_response_budget_clamp` for world happy-path. Clamp remains last-resort honesty (C2).

**Coverage:**

\[
\mathrm{Cov}_t = \frac{C^{\mathrm{ret}}_t}{C^{\mathrm{off}}_t}
\quad\text{(define 1 if }C^{\mathrm{off}}=0\text{)}
\]

Under pure shedding with no rebuild inflation, \(\mathrm{Cov}_t \le 1\) and decreases as offered load rises (monotone target for soak).

**Streak:**

\[
k_{t+1}=\begin{cases}
k_t+1 & L_t>1 \lor C^{\mathrm{ret}}_t>\texttt{reply\_cap}\\
0 & L_t\le L_{\mathrm{recover}}\\
k_t & \text{else (hysteresis band)}
\end{cases}
\]

(Implementation may clamp \(k\) increment to turns that actually executed shedding/ThresholdUp.)

### 3.4 Hook in the land→roam→…→evolve loop

```text
pack_context(mode)  [platform.rs]
  └─ pack_context_{mode}  [world.rs]
       1. resolve WorldState W_t
       2. Homeostasis::pre_admit(W_t, mode)     // RoamOnly gates continent expansion
       3. score / pack candidates → S^off       // existing PPR / hubs / travel
       4. measure C^off, L_t
       5. Homeostasis::apply_ladder(W_t)        // θ, K, policy
       6. evict_until_fits(_with_bank)          // existing actuator
       7. Homeostasis::post_update(...)         // k, F, shedding counters
       8. emit honesty + homeostasis object
  └─ attach_world_schema_prefix
dispatch → apply_response_budget_clamp          // must almost never trip for world modes
```

**Mode-specific notes:**

| Mode | Controller role |
|------|-----------------|
| `land` | Measure LAND\* offered; bank eviction; under `RoamOnly` skip hub expansion / refuse new continents |
| `roam` | Primary overload path — focus arrivals are the soak driver |
| `travel`/`probe` | Cap waypoints/loci via \(K_t\); force `fast` under fatigue; still evict corridor loci |
| `quest` | Same as land/roam with σ tint; soak pins \(w_0\) / `fast` |
| `evolve` | Evict after merge; fatigue does **not** force full re-land (C5) |
| `comprehend`/`edit` | **Out of Phase 5 world controller.** Existing threshold fallback + clamp remain; do not invent a second ladder here |

### 3.5 Failure isolation vs SMT / GPU attention

**[Systems Architect]:**

| Path | Isolation rule |
|------|----------------|
| Homeostasis controller | Pure CPU, in `world.rs` (+ tiny helpers). No Z3, no GPU. Failures degrade to shedding / soft refuse, never panic the daemon |
| SMT / decoder (`execute_ast_surgery`, closed-loop) | Separate tools; CPU pool; **must not** share the homeostasis mutex / world lock beyond read of `world_id` metadata. Validation backlog must not block pack reply construction |
| ENGINE-401 `symbolic_attention` + `PagedKvCache` | Orthogonal VRAM soft-target governor (16 GiB soft / 24 GiB hard). Phase 5 **does not** reimplement KV LRU; optional future coupling = when `F_t ≥ ThresholdUp`, prefer dropping non-focus KV pins — **stub only** in Phase 5 (document hook, no requirement for soak gate) |

Invariant: a stuck SMT solver cannot starve the set-point loop; a stuck pack rebuild cannot call into SMT.

### 3.6 Data structures + Big-O (hot path)

| Structure | Representation | Ops |
|-----------|----------------|-----|
| Horizon \(S\) | `Vec<HorizonLocus>` (existing) | — |
| Density order | Binary heap / sorted index by \(\rho\) ascending for eviction | Prefer **one** \(O(n\log n)\) sort then pop, vs current per-victim \(O(n)\) scan |
| HomeostasisState | Struct on `WorldState` | \(O(1)\) update |
| Shedding counters | Plain integers on reply | \(O(1)\) |

**[Algorithmic Master] — complexity:**

| Step | Current / proposed | Bound |
|------|--------------------|-------|
| Measure \(L_t\) | Token estimate of rebuild or \(\sum c_v\) | \(O(n)\) or \(O(\|JSON\|)\) tokenize — same class as today |
| Eviction (current `evict_until_fits`) | Up to \(n\) victim scans × rebuild | \(O(n^2\cdot R)\) where \(R=\) rebuild/tokenize cost — acceptable for \(n\lesssim 10^2\), **not** asymptotic-optimal |
| Eviction (Phase 5 preferred) | Sort by \(\rho\) once + pop while over | \(O(n\log n + n\cdot R_{\mathrm{cheap}})\) if rebuild is incremental; else \(O(n\log n + n\cdot R)\) still better constant than repeated min scans |
| Ladder apply | Scalar updates | \(O(1)\) |
| Threshold rebuild (at most once per turn) | Re-pack ≤ \(K\) hubs | \(O(K\cdot P)\) pack cost; **cap one** rebuild/turn to bound thrash |
| Space | State on session | \(O(1)\) extra + existing \(O(n)\) horizon |

**Optimality:** Value-density greedy is the classic fractional-knapsack heuristic; for indivisible items it is within factor \(1/2\) of OPT when no single item exceeds capacity (standard proof). Exact 0-1 knapsack \(O(nB)\) is unnecessary at \(n\sim 10^2\), \(B=8000\) token units if \(c_v\) are coarse — **not claimed as Phase 5 requirement**. Bank path handles the “one expensive hub” case (CLOUD-1611).

**Distance to theoretical bound:** Feasibility (\(\sum c\le B\)) is exact by construction after eviction. Utility optimality gap vs OPT knapsack is **not** closed-form under Approx-PPR noise; soak gates feasibility + coverage monotonicity, not OPT gap.

---

## 4. Formal claims

### 4.1 Feasibility invariant

**Claim F1.** After `Homeostasis::apply` + `evict_until_fits(_with_bank)` return, for world modes:

\[
\texttt{estimate\_payload\_tokens}(\mathrm{payload}) \le \texttt{reply\_cap}(B) \le B
\]

when a feasible subset exists (including empty horizon / atlas-only). Schema prefix tokens remain subject to existing R8 / CLOUD-1611 exemption on the **outer** clamp (`effective_budget = B + schema_exempt` when `schema_emitted`).

**Proof sketch.** Eviction loop continues while estimate \(>\) budget and horizon non-empty, removing one locus per iteration. Finite \(n\) ⇒ termination. If every singleton exceeds budget, bank path clears horizon and rebuilds empty (or land fails closed below advertised floor — existing land min-budget checks). Empty payload estimate \(\le\) budget by construction of reply envelope. Therefore post-controller body planning does not require outer amputation for feasibility.

**Corollary F1′.** Outer `clamped=true` on world-mode soak turns is an **honesty failure** of the controller (or harness mismeasure), not a success mode.

### 4.2 Expected coverage / overflow bound

**Arrival model (stated):** Each turn, roam-like offered cost \(C^{\mathrm{off}}_t\) is drawn i.i.d. from a distribution with mean \(\lambda\bar{c}\) (fluid: treat as continuous mass). Shedding retains mass \(\min(C^{\mathrm{off}}, B)\).

**Claim C1 (fluid).** Overflow after shedding is \(0\) almost surely under the feasibility loop. Expected coverage:

\[
\mathbb{E}[\mathrm{Cov}] \ge 1 - \frac{(\lambda\bar{c}-B)_+}{\lambda\bar{c}}
\]

when item costs are uniform (or in the fluid limit where fragmentation is ignored). At offered load \(1.5 B\): \(\mathbb{E}[\mathrm{Cov}] \ge 1 - 0.5/1.5 = \tfrac{2}{3}\).

**Claim C2 (exact stochastic knapsack expectation).** **Not closed-form** under heterogeneous \(c_v\), Approx-PPR reordering, and discrete rebuild quantization.

### 4.3 Simulation protocol (when closed form fails)

| Parameter | Value |
|-----------|------:|
| Turns \(N\) | \(\ge 10^4\) for CI; soak gate may use \(N=20\) **functional** + \(N=200\) **stress** in CI time budget |
| Offered load | Fixed \(1.5 B\) arm; optional sweep \(\{0.7,1.0,1.2,1.5,2.0\}\times B\) for monotonicity |
| Item costs | Empirical hub `stream_tokens` resampled with replacement from a land bank snapshot; or synthetic i.i.d. \(\mathrm{LogNormal}(\mu,\sigma)\) fitted to that bank |
| Values \(u\) | Fixed random \(\rho\) ranks **or** Approx-PPR once per world_id (pin seed) |
| Assumptions | Independent turns given fixed bank; no CACHE mutation; `policy=fast`; E1 weights off; single `world_id` |
| Estimators | \(\widehat{\mathrm{clamped\_rate}}\), mean/p50/p95 \(\mathrm{Cov}\), Spearman corr(\(\mathrm{load},\mathrm{Cov}\)) ≤ 0, p95 wall time |
| CI assert | `clamped_rate ≤ 0.01`; no panic; `coverage` non-increasing in load sweep within ε=0.05 noise; p95 latency ≤ `baseline_p95 * 1.2` |

**[Applied Mathematician]:** Report bootstrap 95% CI on \(\widehat{\mathrm{clamped\_rate}}\) for the \(N=10^4\) offline sim; CI job may assert point estimates on the smaller \(N\).

---

## 5. Metrics & overload soak harness

### 5.1 Synthetic load recipe

**Illustrative (normative parameters, not a claim that this binary exists yet):**

1. Land once at \(B=8000\), `threshold=90`, capture `hub_bank` + continent atlas (`world_id=cogarch-3501-soak`).
2. For each turn \(t=1..T\) (\(T=20\) gate / \(T=200\) stress):
   - Construct roam `focus` / candidate set whose pre-eviction offered stream mass \(C^{\mathrm{off}} \approx 1.5 B\) (duplicate/reweight bank hubs or inject synthetic loci with measured token sizes).
   - Call `pack_context` `roam` (and a minority mix of `travel`/`evolve` if time allows) through the **same dispatch path** as MCP (so outer clamp is visible).
3. Record per-turn: `L_t`, `fatigue`, `evicted_count`, `coverage`, `clamped` (inner+outer), wall ms, `context_loss`.

**Baseline latency:** Same harness at offered load \(0.7 B\) (no shedding expected); p95 of that arm is `baseline_p95`.

### 5.2 Targets (from COGARCH-3500 Phase 5)

| Metric | Target | How measured |
|--------|--------|--------------|
| `clamped_rate` | \(\le 0.01\) | `#turns with outer or inner clamped=true / T` at 1.5×\(B\) |
| Coverage vs load | Monotone non-increasing (Spearman ≤ 0 within ε) | Sweep arms §4.3 |
| p95 pack reply latency | \(\le\) baseline_p95 × 1.2 | Wall clock in harness; same machine class |
| Daemon health | 0 panics / hangs | Process exit 0; timeout watchdog |
| Eviction dominance | `evicted_count > 0` on majority of overloaded turns | Counters; falsifies “clamp-only” |
| `context_loss` | Prefer false; if true, threshold fallback already exists — count must not exceed baseline arm | Honesty field |

### 5.3 Evidence JSON

**Path:** `docs/project-files/15-cognitive/COGARCH-3501-overload-soak-evidence.json`

(Optional mirror / aggregator reference under `docs/project-files/14-world/` only if catalog convention requires world-folder evidence — prefer 15-cognitive for Phase 5 cognitive glue.)

**Schema sketch:**

```json
{
  "ticket": "COGARCH-3501",
  "title": "Phase 5 homeostatic overload controller — soak evidence",
  "measured_at": "YYYY-MM-DD",
  "workspace": "symbotree",
  "budget_B": 8000,
  "controller": {
    "L_soft": 0.85,
    "L_hard": 1.0,
    "L_recover": 0.70,
    "k_star": 3,
    "alpha_L": 0.3,
    "delta_theta": 5.0,
    "hub_shrink": 0.7
  },
  "soak": {
    "offered_load_over_B": 1.5,
    "turns_T": 20,
    "clamped_rate": 0.0,
    "clamped_rate_max": 0.01,
    "mean_coverage": 0.0,
    "coverage_monotone_vs_load": true,
    "p95_latency_ms": 0.0,
    "baseline_p95_latency_ms": 0.0,
    "p95_over_baseline_max": 1.2,
    "eviction_dominant": true,
    "panic_count": 0,
    "pass": false
  },
  "references": {
    "cogarch_3500": "docs/project-files/15-cognitive/COGARCH-3500-living-brain-architecture.md",
    "world_3302_kpi": "docs/project-files/14-world/WORLD-3302-kpi-evidence.json",
    "world_3305_kpi": "docs/project-files/14-world/WORLD-3305-kpi-evidence.json",
    "ctxpack_1802": "docs/project-files/08-ctxpack/CTXPACK-1802-session-report.json"
  },
  "allowlist": {
    "autonomy_allows_pack_context": true,
    "autonomy_edge_allows_pack_context": false
  },
  "mcp_tools_used": ["pack_context", "query_ast_node"],
  "out_of_scope_respected": {
    "e5_clinic": false,
    "e1_promote_implemented_here": false,
    "second_mcp_tool": false,
    "stream_302_rewrite": false
  }
}
```

### 5.4 Gate: “Phase 5 done” vs “still only clamp”

| Condition | Phase 5 **done** | Still **only clamp** |
|-----------|------------------|----------------------|
| Explicit \(L_t\) + fatigue enum on world replies | Present | Absent |
| Ladder actuators beyond eviction (threshold/K/RoamOnly) | Wired + tested | Eviction-only |
| Soak evidence JSON `pass:true` | Yes | Missing / fail |
| At 1.5×\(B\), clamp rare and eviction dominant | `clamped_rate≤0.01` ∧ eviction majority | p95 still `clamped=true` with `coverage≈1` and `evicted_count=0` (COGARCH-3500 §3.1 falsification) |
| Edge allowlist unchanged | Bit-stable | Widened |

---

## 6. Ticket breakdown (Master Roadmapper)

| ID | Phase | Build | Hard dependencies | Math claim + proof | Metric + target | Gate to next |
|----|-------|-------|-------------------|--------------------|-----------------|--------------|
| **3501-0** | Phase 0 stub | `HomeostasisState` on `WorldState` (defaults: `Normal`, \(k=0\)); reply field `homeostasis` always present; **no behavior change**; unit test JSON shape | WORLD-3302 session registry | F1 holds vacuously (existing eviction) | Existing world tests green; field present | Stub merged |
| **3501-1** | Instrument \(L_t\) | Compute \(C^{\mathrm{off}}\), \(L_t\), \(\bar{L}_t\), `evicted_count` around existing eviction | 3501-0 | F1 still by eviction construction | Counters match manual \(\sum c/B\) ± tokenize ε | Visible load on roam overload fixture |
| **3501-2** | Ladder implement | State machine §3.2; threshold/K/policy actuators; `RoamOnly` continent gate; prefer \(O(n\log n)\) eviction sort | 3501-1; must **not** open E5/E2 | F1 + fluid C1 sketch | Unit tests per rung; hysteresis no chatter on square-wave L | Ladder tests green |
| **3501-3** | Soak harness | Synthetic 1.5×\(B\) recipe; baseline arm; evidence JSON writer | 3501-2; dispatch-path invocation | Sim protocol §4.3 | `clamped_rate≤0.01`; monotone Cov; p95≤1.2× | Evidence `pass:true` |
| **3501-4** | Catalog gate | Mark Phase 5 complete in cognitive/world catalog; link soak JSON; **do not** flip E5 | 3501-3 | PoA checklist §8 | Catalog points at evidence; allowlist tests still pin edge | Phase 5 **done** |

**Parallel (not this ADR’s implement ask):** Mature E1 promote (non-fixture Cal) — hard-depends before E5 clinic, **independent** of 3501-3 soak. Proof-of-Arrival aggregator ticket may reference 3501 evidence + WORLD/CTXPACK JSON — out of scope to implement here.

**Forbidden in all 3501-x tickets:** second MCP tool; `AUTONOMY_EDGE_TOOLS` widen; STREAM-302 math rewrite; silent E2–E∞.

---

## 7. Stress test (own output)

### 7.1 Where the homeostasis metaphor breaks

| Metaphor | Break |
|----------|-------|
| Allostasis as whole-organism defense | We only defend **reply token budget** (+ optional VRAM stub). Disk, CPU, and SMT queues are ungoverned by \(F_t\) |
| Fatigue as recovery needing sleep | `RoamOnly` clears on load hysteresis, not on an offline consolidation window (E1 batch is separate) |
| Tunneling as continuous arousal | Discrete enum rungs + fixed \(\Delta\theta\); no analog gain schedule |
| Predictive processing | Not part of Phase 5 — σ remains optional tint, pinned off in soak |

### 7.2 Where this controller scales badly

- **[Algorithmic Master]:** If \(|S|\) grows to \(10^4+\) loci with full JSON rebuild each eviction, \(O(n^2\cdot R)\) (current) or even \(O(n\cdot R)\) thrash dominates; p95 latency target fails before clamp does. Mitigation: incremental token accounting without full `serde_json` rebuild each pop; hard \(K\) caps.
- **Multi-tenant worlds:** Per-`world_id` state is fine; a global process-wide load signal is **not** designed — thundering herd of agents can still OOM elsewhere.
- **Threshold rebuild every turn under permanent 2× load:** Amortized pack cost rises; soak’s 1.2× latency gate catches this — if it fails, prefer refuse/`RoamOnly` earlier over repeated re-pack.

### 7.3 When simpler beats the ladder

**[Senior Developer] + [Ultra-Realistic Creative] (illustrative):**

An agent that already knows it must read one file (`crates/symbotree-daemon/src/world.rs`) under a 2k budget should call `comprehend`/`edit` with that path — or the daemon should **refuse** an oversized multi-focus roam with `PlatformError` / soft `ok:false` — rather than climb ThresholdUp→RoamOnly. For single-shot CI fixtures with deterministic paths, **raise `threshold` globally once** (CTXPACK-1904 style) or **reject the call** is cheaper and more debuggable than a fatigue EMA.

Similarly, if offered load is a single hub with \(c_v > B\), bank rehydrate-or-empty already handles it; the fatigue ladder adds no value.

---

## 8. Proof of Arrival — Phase 5 only

Symbotree may claim **Phase 5 homeostasis complete** iff **all** hold. This is **not** the full living-brain PoA (COGARCH-3500 Final Phase).

| # | Checklist item | Pass evidence | Falsification |
|---|----------------|---------------|---------------|
| P5-A | Explicit \(L_t\), fatigue enum, shedding counters on world-mode replies | Reply schema + unit tests | Fields missing or always-default under overload |
| P5-B | Ladder actuators: eviction + threshold/K + `RoamOnly` continent refuse | Code paths + rung tests | Eviction-only; no rung above Shedding |
| P5-C | Feasibility invariant F1 on soak turns | `estimate ≤ reply_cap`; outer `clamped_rate≤0.01` at 1.5×\(B\) | Clamp-dominant or budget violations |
| P5-D | Coverage drops as load rises | Sweep monotone (Spearman ≤ 0 within ε) | Coverage stuck ≈1 while clamped |
| P5-E | Latency non-thrash | p95 ≤ baseline×1.2 | Shedding thrash / repeated full re-pack |
| P5-F | Isolation & scope | No new MCP tool; edge allowlist bit-stable; SMT/GPU paths untouched; E5 not opened | Allowlist widen, second tool, or clinic auto-open |
| P5-G | Evidence artifact | `COGARCH-3501-overload-soak-evidence.json` with `soak.pass=true` | Missing JSON or `pass:false` |

**Non-claim:** Biological consciousness; E1 promote maturity; attending clinic (E5); full COGARCH-3500 Final Phase A–F.

---

## 9. Decisions (normative)

| ID | Decision |
|----|----------|
| D1 | Phase 5 controller lives in the world session (`WorldState` / `world.rs`), not a new tool |
| D2 | Actuator order: density eviction → threshold/K raise (≤1 rebuild/turn) → `RoamOnly` |
| D3 | Hysteresis: \(L_{\mathrm{recover}}=0.70 < L_{\mathrm{soft}}=0.85\); \(k^\star=3\) |
| D4 | Outer clamp remains last resort; soak treats clamp as failure signal |
| D5 | ENGINE-401 KV soft-target coupling is stub/documentation only for Phase 5 gate |
| D6 | Soak pins `policy=fast`, E1 weights off |
| D7 | Evidence lands at `docs/project-files/15-cognitive/COGARCH-3501-overload-soak-evidence.json` |
| D8 | No E2–E∞ / E5 open from this ADR or its implement tickets |

---

## 10. Acceptance (this ADR ticket)

- [x] Assumptions separated into verified vs unverified
- [x] Narrow mechanism map (M1–M3) with control variables
- [x] State, equations, state machine, loop hooks, isolation, Big-O
- [x] Feasibility + coverage claims; simulation protocol where closed form fails
- [x] Soak recipe, metrics, evidence schema path, done-vs-clamp gate
- [x] Ticket table 3501-0…3501-4 with dependencies
- [x] Stress test + Phase 5 Proof of Arrival
- [x] No daemon implementation in this ticket (wait for explicit implement ask)

---

## 11. References (in-repo)

- `docs/project-files/15-cognitive/COGARCH-3500-living-brain-architecture.md` — Phase 5 sketch + PoA C
- `docs/project-files/14-world/WORLD-3301-living-world-architecture-adr.md` — C1–C8, eviction≻clamp
- `docs/project-files/14-world/WORLD-3302-kpi-evidence.json` … `WORLD-3305-kpi-evidence.json` — evidence shape lineage
- `crates/symbotree-daemon/src/world.rs` — horizon, eviction, modes
- `crates/symbotree-daemon/src/platform.rs` — dispatch + `apply_response_budget_clamp`
- `crates/symbotree-engine/src/{attention,kv_cache,vram}.rs` — ENGINE-401 attention / soft target

---

## Appendix A — Short ticket table (copy-paste)

| Ticket | Title | Depends | Deliverable |
|--------|-------|---------|-------------|
| COGARCH-3501 | ADR (this doc) | COGARCH-3500 | Design freeze for Phase 5 controller |
| COGARCH-3501-0 | Homeostasis stub fields | 3501 ADR accept | `HomeostasisState` + reply JSON; behavior-noop |
| COGARCH-3501-1 | Instrument \(L_t\) / eviction counters | 3501-0 | Load + shedding honesty |
| COGARCH-3501-2 | Fatigue ladder + RoamOnly gate | 3501-1 | Full actuator chain |
| COGARCH-3501-3 | Overload soak + evidence JSON | 3501-2 | `COGARCH-3501-overload-soak-evidence.json` pass |
| COGARCH-3501-4 | Catalog Phase 5 complete | 3501-3 | Catalog gate; E5 still closed |
