# Pulse — Python → native C++ via Symbotree

**Pulse** is a tiny café energy-momentum research script. Symbotree QUANT-901
parses the Pandas/NumPy prototype into the unified ASG, emits typed C++, and
QUANT-902 lifts it into a locality-/branch-optimized native module linked with
`g++ -O3`.

## Assumptions

1. Supported kernel shape = MA crossover (`rolling().mean()` + `np.where` /
   `ma_short`/`ma_long` compare) tagged `@QuantKernel` (QUANT-901 discovery).
2. Native language = C++ (the QUANT emit target); not Rust/Go.
3. Warm-up parity: Pandas NaN vs C++ `0.0` may diverge for
   \(i < \texttt{long\_window}-1\); claim is exact signal match for
   \(i \ge \texttt{long\_window}-1\).

## Layout

| Path | Role |
|------|------|
| `pulse_momentum.py` | Python research prototype |
| `pulse_momentum.translated.cpp` | QUANT-901 typed translation |
| `pulse_momentum.module.cpp` | QUANT-902 optimized execution module |
| `bin/pulse_momentum_exec` | Linked native binary (regenerate; not required in git) |
| `evidence/PULSE-py-to-cpp-evidence.json` | CLI metrics from this conversion |

## Quick start

```bash
# Python demo
python3 samples/pulse/pulse_momentum.py

# QUANT-901: Python → C++ translation (+ H_node_py/H_node_cpp cache pairs)
cargo run -p symbotree-cli -- translate samples/pulse/pulse_momentum.py --write --validate-math false

# QUANT-902: native module + linked binary (skip ≥10× bench if no soak needed)
cargo run -p symbotree-cli -- generate-module samples/pulse/pulse_momentum.py \
  --write --benchmark false --binary-dir samples/pulse/bin
```

## Observed conversion (this session)

| Metric | Target | Observed |
|--------|--------|----------|
| `translate.ok` | true | true |
| ASG `translates_to` | Python(@QuantKernel)→C++(@NativeKernel) | `pulse_moving_average_crossover` → `moving_average_crossover` |
| Mapped ops | includes `moving_average_crossover` | dataframe, rolling_mean, crossover_signal, vector_compare, … |
| Translation pairs | ≥1 | 7 |
| `generate-module.compiled` | true | true |
| `llm_syntax_bypassed` | true | true |
| Warm-up-aligned signal match | 8/8 for \(i\ge7\) | 8/8 |

## Complexity

- Python / C++ signal: \(O(n)\) over series length; fixed windows \(W_s, W_l\).
- QUANT-902 module uses prefix sums: still \(O(n)\) time, \(O(n)\) extra space —
  same asymptotic class as naïve rolling, better constant factors (sequential
  loads + branchless `+1/-1`).
- Discovery walk: \(O(|AST|)\) over the Python tree.

## Why this is not "LLM rewrites my script"

The decoder emits SurgeryIntents / canned native kernels against discovered
`QuantOpKind`s. `llm_syntax_bypassed=true` on the module report — the model is
not the codegen path.
