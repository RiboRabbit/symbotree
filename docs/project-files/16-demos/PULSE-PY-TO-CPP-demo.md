# PULSE — Python → native C++ with Symbotree QUANT-901/902

**Type:** Live CLI conversion demo  
**Date:** 2026-08-10  
**Branch:** `cursor/pulse-py-to-cpp-b7d1`

## Assumptions

1. The Python app uses a QUANT-901-discoverable MA-crossover shape (`@QuantKernel`,
   `DataFrame` + `.rolling().mean()`, `np.where` / `ma_short`/`ma_long`).
2. "Native language" means C++ as emitted by `symbotree-quant` (not a general
   Python→Rust transpiler).
3. Parity is claimed after rolling warm-up (\(i \ge W_l - 1\)).

## Pipeline (mechanism, not metaphor)

**[Systems Architect]** Two stages with a clean interface: QUANT-901 produces a
typed translation TU + `translates_to` ASG edge; QUANT-902 consumes that edge’s
kernel, runs local AST surgery / emit, and links a binary. Failure isolation:
translate can succeed while module link fails (and vice versa).

**[Algorithmic Master]** Discovery is an \(O(|AST|)\) walk. Signal compute is
\(O(n)\). The module’s prefix-sum rolling is still \(O(n)\) time / \(O(n)\) space —
same complexity class; gains are constant-factor (sequential loads, branchless
`signal = (gt<<1)-1`).

**[Applied Mathematician]** Let \(W_l=8\). For \(i \ge W_l-1\), both Pandas
`rolling.mean` and C++ window sums are defined over a full window. On the demo
series of length 15, exact match count was \(8/8\) on that suffix. Early indices
may diverge because Pandas yields NaN (np.where → false path) while C++ uses
`0.0` fillers — stated explicitly, not papered over.

**[AI/ML Specialist]** `llm_syntax_bypassed=true`: the conversion does not ask a
model to emit C++. Credit assignment goes to op discovery + canned native
kernels + decoder admit.

**[QA Engineer]** Concrete cases: demo series energies; warm-up boundary
\(i=6\) vs \(i=7\); empty series / zero windows handled in module early-return.

## Observed metrics

| Metric | Target | Observed |
|--------|--------|----------|
| translate.ok | true | true |
| translation_pairs | ≥1 | 7 |
| translates_to edge | present | QuantKernel → NativeKernel |
| module compiled | true | true |
| llm_syntax_bypassed | true | true |
| warm-up parity | 8/8 | 8/8 |

## Roadmap

### Phase 0 (this PR)
- Ship `pulse_momentum.py` + generated `.translated.cpp` / `.module.cpp` + evidence
- Gate: acceptance block all true; `make test-python` / CLI translate+module green

### Phase 1 — Plane-visible fixture
- Mirror under `.symbotree/fixtures/pulse/` so private-plane MCP can
  `pack_context` after tip catch-up
- Gate: no session cache miss on fixture path

### Phase 2 — ≥10× latency bench
- `generate-module --benchmark true` with pandas installed; claim speedup ≥10×
  vs Python baseline on fixed \(n\)
- Metric: `bench.speedup >= 10`; method: QUANT-902 harness wall time
- Gate: speedup DoD met or honest skip with reason

### Phase 3 — SMT risk gate on execution path
- `generate-module --smt-gate` when OrderExecution path is added
- Gate: admit only if RiskCheckPassed; inject_risk_bypass → reject

### End-state falsifier
**Achieved if:** tip-merged fixture translates under CLI+MCP, warm-up parity holds,
module links, `llm_syntax_bypassed` stays true.  
**Not achieved if:** any acceptance falsifier fires on a clean main tip.

## Stress-test

1. **Shape lock-in:** Only MA / Black-Scholes shapes emit real kernels; a random
   Python web app becomes `quant_empty_translation()` — Symbotree is not a
   general transpiler.
2. **Simpler approach wins** when you can write the C++ kernel by hand once; the
   platform value is *repeatable, hashed, ASG-linked* conversion with cache
   pairs — not beating a one-off rewrite on a 30-line file.
3. **Scale:** discovery \(O(|AST|)\) is fine per file; whole-monorepo Python→C++
   needs batching + ranking, not one CLI invoke per path without a budget.

## Evidence

[`samples/pulse/evidence/PULSE-py-to-cpp-evidence.json`](../../samples/pulse/evidence/PULSE-py-to-cpp-evidence.json)
