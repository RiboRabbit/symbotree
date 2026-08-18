# SYMBODOC-3809 | Session accounting harness + committed report

**Type:** Ticket  
**Status:** Implemented  
**Priority:** 210  
**Depends on:** SYMBODOC-3808, SYMBODOC-3806  
**Epic:** SYMBODOC-3800

## Intent

Dual of CTXPACK-1802: offline session token accounting for docs pack vs naive multi-page baseline, with Dual-Baseline honesty and short-session arm.

## Build

- Task list `samples/symbodoc/session/session-tasks.json` (12 turns)
- Baseline arm: configured pages/turn \(\hat p=4\) (short-session arm \(\hat p=1\))
- Packed arm: in-process `dispatch_tool("pack_context")` with `focus=docs:` (3808 wire; clamp included). `mcp_tools_new=0`.
- Report JSON: `docs/project-files/17-symbodoc/SYMBODOC-3809-session-report.json`
- Validator: `docs/project-files/17-symbodoc/scripts/validate_symbodoc_session_accounting.sh`
- Harness: `crates/symbotree-daemon/src/symbodoc_session.rs` + bin `symbotree-symbodoc-session-accounting`

## Measured (approx_cl100k, 2026-08-18)

| Metric | Target | Result |
|--------|-------:|--------|
| \(\rho\) (\(\hat p=4\ge 2\)) | \(\ge 0.40\) | **0.3836** (`meets_session_target=false`; Dual-Baseline ok) |
| Stretch \(\ge 0.70\) v1 | extra credit | **false** (falsifies derived 0.915) |
| Card p95 | \(\le 16\) | **12** |
| Docs schema prefix \(S\) | \(\le 400\) | **287** |
| Short-session \(\rho\) (\(\hat p=1\)) | honest | **−0.0835** (packed costs more; Doc-R1b) |
| MUST recall on \(C_q\) | \(\ge 0.95\) | **1.0** |
| Context_loss silent MUST | \(0\) | **0** |
| Clamped replies | \(0\) | **0** |
| tool_schema_delta vs origin/main | \(\le 80\) | **0** (mcp.rs unchanged) |
| mcp_tools_new | \(0\) | **0** |
| Flake N=20 | \(\le 1\%\) | skipped; N=2 identity PASS (deterministic) |

Session totals (counted once): baseline 22920 / packed 14127. Tool catalog is 7772 tokens **both** arms (dilutes body-side wins). Packed replies 3565 vs baseline 13038. `delta_frac=null`: 3808 dispatch does not pass `prior_selected`.

**Dual-Baseline (D11 / EC4):** \(\hat p=4\ge 2\) so the floor was *testable*. Measured \(\rho=0.3836\) **misses** 0.40 by 0.016. Do **not** advertise floor \(\rho\ge 0.40\) as proven. Do not cook \(\hat p\). Derived stacked v1 \(\rho\approx 0.915\) is **falsified** on this corpus/wire.

**Binding constraint:** not docs \(S=287\ll 400\). The miss is catalog mass (7772, both arms) + honesty-envelope replies + no working-set \(\Delta\) on the 3808 wire. Simpler win still valid: complete OpenAPI + typed client + code `pack_context` beats SymboDoc when prose adds no contracts.

**next_open=SYMBODOC-3807** (conflict-priority; Cheeger default OFF). 3811 evolve-delta would be the \(\rho\) lever if we want to clear 0.40 on this thin corpus without inflating \(\hat p\); prefix tax is not binding. 3810 stays blocked on 3807+3809+3811.

## Math claim (falsified / held)

- Floor \(\rho\ge 0.40\) when Dual-Baseline \(\hat p\ge 2\): **not met** (honest miss).
- Stretch \(\ge 0.70\) for codec=v1: **not met**.
- Short-session: packed costs more (same shape as CTXPACK-1802 −0.368, smaller magnitude because docs \(S=287\)).

## Gate to 3810

Committed report + validator green. 3810 still needs 3807 + 3811.
