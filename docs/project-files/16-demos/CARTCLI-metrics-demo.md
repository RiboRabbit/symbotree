# CARTCLI — register / login / cart + Symbotree token & perf metrics

**Type:** Sample CLI app + STREAM-304 metrics evidence  
**Date:** 2026-08-10

## Assumptions

1. “Add to card” = add to **cart**.
2. Python CLI; JSON persistence; demo password hashing (SHA-256), not production auth.
3. Symbotree MCP `pack_context` was **unavailable** this session (`symbotree-private-plane` discovery error). Metrics measured with local `symbotree stream --benchmark` (same STREAM-304 token/TTFT accounting).

## App design (brief)

**[Systems Architect]** State machine `ANON → AUTH → cart ops → ANON`; persistence isolated behind `Store.save/load`.

**[Algorithmic Master]** Users map \(O(1)\) login; cart line scan \(O(k)\); full rewrite persist \(O(|U|+|L|)\).

**[Cognitive Neuroscientist]** Menu is the attention bottleneck — one verb per turn (working-memory: hold sku + qty only).

**[QA Engineer]** Cases: empty name, short password, duplicate register, bad login, add without login, unknown SKU, qty merge, persistence reload.

## Token savings (proof sketch)

Let \(S\) = approx_cl100k source tokens, \(T\) = ranked stream tokens after threshold \(\tau\).

\[
R = 1 - \frac{T}{S},\qquad \mathrm{saved} = S - T
\]

**Observed (faithful, `context_loss=false`):**

| Batch | \(\tau\) | \(S\) | \(T\) | saved | \(R\) |
|-------|----------|-------|-------|-------|-------|
| `cartcli.py` | 80 | 2069 | 86 | 1983 | 0.9584 |
| `cartcli.py`+`test_cartcli.py` | 40 | 2722 | 403 | 2319 | 0.8519 |

At \(\tau=80\) the **test** file alone set `context_loss=true` (R4b). Lowering to \(\tau=40\) cleared loss; we **do not** claim the thr=80 dual-file \(R\approx0.95\) as faithful.

**Prompt-cache note (R1b):** first reply also bills static prefix \(\approx 1941\) tokens. Body savings are real; one-shot single-file sessions can still lose on *full prompt* cost until prefix amortizes.

## Performance metrics

| Metric | Target | Observed | Method |
|--------|--------|----------|--------|
| Unit tests | 8 pass | 8 pass in 3.4 ms | `unittest` |
| 100 user cycles | ≤5 ms/user | ≈1.0 ms/user | `perf_counter` |
| Simulated TTFT speedup (`cartcli.py`) | ≥2× | ≈19.56× | STREAM-304 `--benchmark` |
| Thermal reduction (sim) | >0 | ≈0.998 | same report |
| Stream wall (`cartcli.py` bench) | — | ≈0.28 s | wall clock |

TTFT model is **simulated** when `local_llm_available=false` — not a GPU measurement.

## Roadmap

### Phase 0 (this PR)
- CartCLI + tests + evidence JSON
- Gate: tests green; cartcli thr=80 `context_loss=false`; saved ≥1500

### Phase 1 — MCP pack_context parity
- Depends: private-plane MCP healthy
- Claim: `pack_context` comprehend metrics match CLI \(R\) within 5% relative
- Gate: MCP `ok=true`, same paths

### Phase 2 — Session-plane fixture
- Mirror already under `.symbotree/fixtures/cartcli/`; tip catch-up after merge
- Gate: no session cache miss

### End-state falsifier
**Achieved if:** MCP+CLI both report `context_loss=false` and \(R\ge0.75\) on `cartcli.py` @ thr=80; tests pass.  
**Not achieved if:** MCP still error, or thr=80 shows `context_loss=true` on the main app file, or tests fail.

## Stress-test

1. SHA-256 unsalted passwords are **not** secure — fine for a market-booth demo, wrong for production.
2. Full JSON rewrite per mutation is \(O(n)\) I/O; a simpler SQLite upsert would outperform under large carts.
3. STREAM reduction does not speed up the CLI shop itself — it speeds **agent/LLM prefill** when reading the code.

## Evidence

`samples/cartcli/evidence/CARTCLI-metrics-evidence.json`
