# AGENT-3701 | Ultimate Agent Fluency — ADR + gap matrix

**Type:** Architecture Decision Record (ADR)  
**Status:** Accepted (charter freeze — Phase 0 of AGENT-3700)  
**Depends on:** AGENT-3700 epic; COGARCH-3525; WORLD-3600; CTXPACK-1802; proof docket 2026-08-12  
**Invariants preserved:** one `pack_context` read surface; mutators via surgery/closed-loop; off public edge widen; Evict\(_B\) ≻ clamp; no silent maturity overwrite; no omniscience claim  
**Out of scope:** implementing mission/codegen/splice in this ticket; L5; multi-host invent; new MCP tool

---

## 0. Problem statement

Shipped Symbotree already **can** achieve strong path economics (\(J\)) when agents follow COGARCH-3525 opt playbooks (Job A \(\Gamma=8.64\) live). Agents frequently do not: land-first, directory roam, blank `world_id`, and missing codegen templates destroy fluency.

AGENT-3700 levels Symbotree by making near-optimal, admitted, verified actuation the **default agent path** — mission compiler + actuation rails + verify/promote — without removing budget \(B\) or honesty gates.

---

## 1. Decisions

| ID | Decision | Rationale lens |
|----|----------|----------------|
| D1 | Fluency = realize \(J_{\mathrm{opt}}\) + Admit∧Verify under \(\mathcal{T}\), not unbounded write | Out-of-Box / Applied Math |
| D2 | Freeze \(J=\alpha T+\beta S+\gamma E\) with \(\alpha=1,\beta=50,\gamma=200\) until recal evidence | AI/ML / 3525 continuity |
| D3 | Mission ships as **orchestrator + Cursor skill** first; MCP `mission` only under unlock | Systems Architect / 3600 precedent |
| D4 | Dual-rail Mut: templates (\(K\)) + `ast_splice_v1` (grammar+SMT); no freeform file dumps as authority | Senior Dev / Decoder |
| D5 | Greenfield = Inject against synthetic FileRoot/CrateRoot | Algorithmic reduction |
| D6 | Non-AST via adapters; lockfiles refuse mutate | Systems Architect |
| D7 | E∞ floor requires **scheduled** unseen-hub option (live cov stall observed) | QA Engineer / 3514 |
| D8 | Apply fail-closed on Verify bundle; L5 unlock-gated | QA Specialist / 3604 |
| D9 | Offline \(Q\)/σ only; no hot-path SGD | Neuroscientist / 3401 |
| D10 | Phase 47 close only on non-fixture F1–F14 gate_pass | Roadmapper / 3405 |

---

## 2. Gap matrix (F1–F14)

| ID | Need | Today | Owner ticket |
|----|------|-------|--------------|
| F1 | median \(\Gamma\ge 2.5\) | opt paths exist; agents miss them | 3702–3703 |
| F2 | follow-rate \(\ge 0.95\) | no mission façade | 3702 |
| F3 | first-call optimal \(\ge 0.95\) | \(\sim 1/8\) if random among tools | 3702 |
| F4 | \(\mathrm{Cov}_K=1\) | honesty refuse; Rust templates incomplete | 3704 |
| F5 | Admit@3 \(\ge 0.90\) | no novel splice rail | 3706 |
| F6 | greenfield roundtrip | no FileRoot | 3705 |
| F7 | non-AST + lockfile refuse | raw reads only / no adapter Mut | 3707 |
| F8 | cov \(\ge 0.45\) ≤8 turns | land sees 2/12; roam may not lift | 3708 |
| F9 | verify-fail apply \(=0\) | dry_run default; bundle not mandatory | 3709 |
| F10 | false main \(=0\); L5 gated | sandbox only; L5 forbidden | 3710 |
| F11 | maturity pin | 3522 discipline | 3711 hygiene |
| F12 | edge denylist | shipped | regression every ticket |
| F13 | \(\mathrm{Cov}_{\mathcal{T}}\ge 0.95\) | no published \(\mathcal{F}\) | 3713 |
| F14 | null-delta no re-land | evolve `never_reland` live | harness assert |

---

## 3. Measured baselines (do not re-measure to “win”)

| Source | Number |
|--------|--------|
| 3525 Job A | \(J_{\mathrm{naive}}=1900\), \(J_{\mathrm{opt}}=220\), \(\Gamma=8.64\) |
| 3525 explore | \(\Delta J=-1071\), \(\Gamma=1.66\) |
| 3525 navigate refuses | \(\Delta J=-500\), \(E:2\to 0\) |
| Portfolio mix 50/20/15/10/5 | \(\mathbb{E}[\Gamma]\approx 2.65\) |
| CTXPACK-1802 | session_reduction \(0.493\); break-even raw \(2263\) |
| WORLD-3302 | LAND\*/\(B=0.2457\le 0.35\) |
| WORLD-3305 | patch/\(B=0.00125\le 0.05\) |
| Live 2026-08-12 | land \(T=1104\); roam \(T=853\); cum_hub_cov \(0.167\) stall |

---

## 4. Complexity / optimality (normative)

| Component | Time / space | Bound |
|-----------|--------------|-------|
| SelectPlaybook | \(O(\|P\|)\), \(\|P\|\le 32\) | exact on \(\hat J\) tables |
| Evict_B | \(O(n\log n)\) | \(\ge\tfrac12\) OPT fractional if no item \(>B\) |
| Evolve | \(O(n\log n)\) capped | never full re-land |
| Template splice | \(O(n_{\mathrm{span}})\) | Admit@1≈1 when kind exists |
| Novel splice | \(O(n_{\mathrm{span}})\)+SMT\(D\) | Admit@k empirical only |
| Offline Q fit | \(O(nd^2+d^3)\) class | no online regret claim |

---

## 5. Non-goals

- Second MCP “brain” tool by default  
- Widening `autonomy-edge`  
- Omniscient full-repo pack  
- Silent maturity / plastic promote  
- Claiming closed-form Admit rate for novel splice  

---

## 6. Gate to AGENT-3702

This ADR merged; catalog phase 47 lists 3701–3714; epic + prompt pack present; evidence JSON records baseline table above.
