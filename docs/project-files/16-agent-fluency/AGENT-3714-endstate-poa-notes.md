# AGENT-3714 — End-state PoA + Phase 47 close

**Status:** `implemented` (tip-local gate_pass; plane tip lag residual)  
**Epic:** AGENT-3700  
**Measured:** 2026-08-12

## Assumptions (explicit)

1. F1–F14 scored by cite-and-verify against committed 3702–3713 evidence JSON — not by re-soaking every rail.
2. Plane tip at start: `c374454…` (3713 live). Workspace / origin/main tip: `9d186a3…` (merge #288). Tip lag = plane behind workspace; does not invent L5/multi-host pass.
3. Unlock defaults absent on CI/plane: `human_unlock_3710_l5`, `human_unlock_3523_multi_host_soak` (product grant tip-local only), `human_unlock_3702_mcp_mission`.
4. Maturity pin `5e29a6ec…` / content_hash `57319b31…` never overwritten; `mcp_tools_new=0`.
5. \(J=1\cdot T+50\cdot S+200\cdot E\) frozen.

## Formal \(\mathrm{gate\_pass}\)

\[
R=\{F_1,\ldots,F_9,F_{11},F_{12},F_{13},F_{14}\},\quad O=\{F_{10}\}
\]

\[
\begin{aligned}
\mathrm{gate\_pass}
&\iff
(\forall i\in R:\mathrm{status}(F_i)=\mathrm{pass}) \\
&\quad\land\ (\forall i\in O:\mathrm{status}(F_i)\in\{\mathrm{pass},\mathrm{quarantine\_unlock\_absent}\}) \\
&\quad\land\ \mathrm{mcp\_tools\_new}=0 \\
&\quad\land\ \mathrm{maturity\_pin\_ok} \\
&\quad\land\ \mathrm{unlock\_honesty\_ok} \\
&\quad\land\ \neg\mathrm{fixture\_only\_lift}
\end{aligned}
\]

Matches ADR D10 + WORLD-3405: fixture-only evidence cannot lift the gate. Optional unlock rows quarantine rather than red-fail Phase 47 when honesty fields are correct.

**Complexity:** aggregation \(O(1)\) over fixed \(|F|=14\); evidence parse \(O(|E_{\mathrm{files}}|)\); edge allowlist \(O(|E|)\); full-repo pack refused.

## Per-F table (tip-local)

| ID | Status | Evidence class | Citation trail | Metric (measured / target) |
|----|--------|----------------|----------------|----------------------------|
| F1 | pass | ci_harness_non_fixture | 3703/3702 | suite_median_γ ≈ 8.94 ≥ 2.5 |
| F2 | pass | ci_harness_non_fixture | 3702/3703 | follow_rate = 1.0 ≥ 0.95 |
| F3 | pass | ci_harness_non_fixture | 3702/3703 | first_call_optimal = 1.0 ≥ 0.95 |
| F4 | pass | live_proven_post_redeploy | 3704 | Cov_K = 1.0 |
| F5 | pass | suite_wilson_non_fixture | 3706 | Admit@3 Wilson LB ≥ 0.90 |
| F6 | pass | live_proven_post_redeploy | 3705 | greenfield roundtrip = 1.0 |
| F7 | pass | live_proven_post_redeploy | 3707 | lockfile refuse=1.0; adapter Verify≥0.90 |
| F8 | pass | live_proven_post_redeploy | 3708 | cum_hub_cov≥0.45 ≤8 turns |
| F9 | pass | live_proven_post_redeploy | 3709 | verify_fail_applied=0; escape=0 |
| F10 | quarantine_unlock_absent | unlock_gated | 3710 | false_main=0; L5 unlock absent |
| F11 | pass | live_proven_post_redeploy | 3711 | maturity pin unchanged |
| F12 | pass | tip_local_allowlist_scan | allowlist.rs | edge denylist; pack_context off edge |
| F13 | pass | live_proven_post_redeploy | 3713 | Cov_T = 1.0 ≥ 0.95 |
| F14 | pass | live_proven_post_redeploy | 3705/3703 | never_reland on null-delta |

**Optional honesty:** multi-host + MCP-mission → `quarantine_unlock_absent` (plane defaults). `live_multi_host_claimed=false`.

## Unlock posture

| Unlock | Tip-local ENV (CI default) | Plane defaults | Effect on gate |
|--------|----------------------------|----------------|----------------|
| 3710 L5 | absent | absent | F10 quarantine |
| 3523 multi-host | absent (product grant tip-local residual) | absent | optional quarantine; no peer invent |
| 3702 MCP mission | absent | absent | optional quarantine |

## Tip lag

| Field | Value |
|-------|-------|
| workspace / origin/main | `9d186a399c40c52ad8d902e03dbb52274ae319f3` |
| plane tip (land LIVE-0014) | `c37445453baa201c899ced18434f9bba6dbfc296` |
| tip_lag_present | true (`plane_behind_workspace`) |

Post-redeploy: re-run PoA at matched tip; do not invent L5/multi-host pass.

## Catalog

`gate_pass=true` ⇒ set AGENT-3714 `implemented` and `next_open(47)=None`. Residual multi-host claim remains 3712’s problem unless unlock+peers proven on plane.

## Falsifiers

**Phase 47 closed if:** `gate_pass=true` ∧ `next_open(47) is None` ∧ maturity pin unchanged ∧ `mcp_tools_new=0`.

**Not closed if:** any required Fi fail/fixture_only; optional Fi fail (incl. claimed-without-unlock); false main; edge widen; maturity mutate; or omniscience / full-repo pack claim.

## Stress-test

- Cite-and-verify does not re-soak live MCP — tip lag can leave plane evidence older than workspace.
- Unbounded evidence growth would make JSON parse dominate; keep fixed citation set.
- A hand checklist is cheaper for one-off review; aggregator wins on regression + WORLD-3405 fail-closed.

## Deliverables

- `python/.../ultimate_fluency_poa.py` + tests
- `crates/symbotree-daemon/src/ultimate_fluency_poa.rs` + tests
- `AGENT-3714-endstate-poa-evidence.json` (this notes companion)
- Catalog / epic / living-brain / ultimate-epochs honesty updates
