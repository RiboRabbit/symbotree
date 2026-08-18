# SYMBODOC-3805 | Hess / NLI fail-closed gate

**Type:** Ticket  
**Status:** Open  
**Priority:** 206  
**Depends on:** SYMBODOC-3804  
**Epic:** SYMBODOC-3800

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

## Metrics / acceptance

| Metric | Target |
|--------|-------:|
| FPR on negatives | \(\le 0.05\) |
| FNR on MUST positives | \(\le 0.05\) |
| Quarantine never served | \(1.0\) |
| ECE (if probabilistic) | \(\le 0.05\) |

## Gate to 3809

Labeled eval committed; gate wired before cache serve path.
