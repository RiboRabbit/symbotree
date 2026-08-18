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
- Fields: `codec_version` (`v0`/`v1`), `schema_prefix_docs_tokens`, `delta_frac`, `card_p95`, `session_reduction_ratio`, `stretch_target_met`, `break_even_turn`, `short_session`, `must_recall`, `unsupported_rate`, `baseline_pages_per_turn`, `meets_session_target`, `dual_baseline_ok`, `tool_schema_delta`, `ttft_raw_us`, `ttft_stream_us`, `thermal_reduction_ratio`, `cite_kv_occupancy`, `vant_hoff_pi`, `kraft_ok`
- Validator script `scripts/validate_symbodoc_session_accounting.sh`

## Math claim

Floor \(\rho\ge 0.40\) always required when Dual-Baseline \(\hat p\ge 2\). Stretch \(\ge 0.70\) for codec=v1. Derived stacked v1 \(\rho\approx 0.915\) at \(\hat p=4\) is a **hypothesis** for the harness to falsify.

v1 one-shot at \(N=1850\) should **prefer pack** if measured \(S+\mathrm{body}<1850\).

## Metrics / acceptance

| Metric | Target |
|--------|-------:|
| \(\rho\) when \(\hat p\ge 2\) | \(\ge 0.40\) (stretch \(\ge 0.70\) v1) |
| Card p95 | \(\le 16\) |
| Docs schema prefix | \(\le 400\) |
| Short-session \(\rho\) | report honestly; v1 may be **positive** |
| MUST recall on \(C_q\) | \(\ge 0.95\) |
| Context_loss silent MUST | \(0\) |
| Clamped replies in suite | \(0\) |
| Flake N=20 | \(\le 1\%\) |

## Gate to 3810

Committed report + validator green in CI.
