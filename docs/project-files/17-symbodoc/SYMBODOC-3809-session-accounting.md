# SYMBODOC-3809 | Session accounting harness + committed report

**Type:** Ticket  
**Status:** Open  
**Priority:** 210  
**Depends on:** SYMBODOC-3808, SYMBODOC-3806  
**Epic:** SYMBODOC-3800

## Intent

Dual of CTXPACK-1802: offline session token accounting for docs pack vs naive multi-page baseline, with Dual-Baseline honesty and short-session arm.

## Build

- Task list `samples/symbodoc/session/session-tasks.json` (12 turns)
- Baseline arm: configured pages/turn \(\hat p\)
- Packed arm: docs modes + schema/rules premiums
- Report JSON: `SYMBODOC-3809-session-report.json`
- Fields: `session_reduction_ratio`, `break_even_turn`, `short_session`, `must_recall`, `unsupported_rate`, `baseline_pages_per_turn`, `meets_session_target`, `dual_baseline_ok`
- Validator script `scripts/validate_symbodoc_session_accounting.sh`

## Math claim

Report \(\rho\ge 0.40\) **only if** `dual_baseline_ok` (\(\hat p\ge 2\)). If \(\hat p=1\), derived \(\rho\approx 0.10\) — harness must mark `meets_session_target=false` even if someone raises \(B\) games.

## Metrics / acceptance

| Metric | Target |
|--------|-------:|
| \(\rho\) when \(\hat p\ge 2\) | \(\ge 0.40\) |
| Short-session \(\rho\) for tiny \(N\) | \(<0\) |
| MUST recall | \(\ge 0.95\) |
| Context_loss silent MUST | \(0\) |
| Clamped replies in suite | \(0\) (or explained splits) |
| Flake over N=20 harness runs | \(\le 1\%\) |

## Gate to 3810

Committed report + validator green in CI.
