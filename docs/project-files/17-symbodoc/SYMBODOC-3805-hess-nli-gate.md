# SYMBODOC-3805 | Hess / NLI fail-closed gate

**Type:** Ticket  
**Status:** Implemented (OpenAPI / hash equality only; neural NLI not shipped)  
**Priority:** 206  
**Depends on:** SYMBODOC-3804  
**Epic:** SYMBODOC-3800
**Gate to 3808:** OpenAPI Hess tests green; `mcp_tools_new=0`; no new mode enum. Neural FPR/FNR/ECE skipped honestly.

## Intent

Admit claims to the serving cache only when evidence entails the claim (fail-closed). Borrow predictive-processing **precision weighting** as engineering: low-entailment claims get zero precision (excluded), not soft rank boosts.

## Build

- Gate interface: `entails(claim, evidence) -> {support, contradict, unknown, score}`
- Default backend: local/small NLI or rules for OpenAPI (exact); pluggable
- On `unknown`/`contradict`: quarantine; never serve in `docs_comprehend`
- Calibration harness: labeled pairs under `samples/symbodoc/nli/`

## Complexity

- \(O(|C|)\) model calls cold; warm skip on unchanged `content_hash`  
- Trade: exact human judgment → model FPR/FNR; quantify on labels

## Math claim

Unsupported model used in design:  
\(\mathrm{U}\approx h_0(1-R_e)+0.25\cdot\mathrm{FPR}\) with \(h_0=0.18\) **assumed** until measured.  
**Gate:** measured FPR/FNR on labels; require \(\mathrm{U}\le 0.05\) under measured params before 3809 can claim unsupported target.

**Clocks (do not mix):** `SMT_TIME_BUDGET=50ms` is ENGINE-403. Default Hess for
OpenAPI is exact schema/hash match inside that envelope. Neural NLI is
**opt-in** with its own p95 (200 ms) and never claims the SMT 50 ms figure.

**Boltzmann stress:** evaluate ECE at `HALLUCINATION_STRESS_TEMPERATURE=1.5`.
Logistic gap-2: \(P(1.0)=0.881\), \(P(1.5)=0.791\) (−10.2%). ECE \(\le 0.05\)
at \(T=1.5\) or stay fail-closed.

## Metrics / acceptance

| Metric | Target |
|--------|-------:|
| FPR on negatives | \(\le 0.05\) |
| FNR on MUST positives | \(\le 0.05\) |
| Quarantine never served | \(1.0\) |
| ECE (if probabilistic) | \(\le 0.05\) |

## Gate to 3809

Labeled neural eval is **not** committed this turn (FPR/FNR/ECE skipped).
Exact-hash / OpenAPI Hess is wired as `entails` + `docs_pack_gated`;
quarantine never served. Neural NLI remains opt-in and must not claim
the 50 ms SMT envelope.

## Implementation (3805)

`crates/symbotree-decoder/src/symbodoc/hess.rs` + `samples/symbodoc/nli/`.

| Test | Result |
|------|--------|
| `exact_hash_match_is_support` | PASS |
| `hash_mismatch_is_unknown_fail_closed` | PASS |
| `openapi_wrong_method_is_contradict` | PASS |
| `quarantine_never_served_in_pack` | PASS |
| `hash_equality_inside_smt_50ms_envelope` | PASS (256 hashes ≪ 50 ms) |

FPR/FNR/ECE: skipped (no neural labels). Exact-hash FPR on negatives = 0
by construction. `mcp_tools_new=0`; no mode enum values added.
