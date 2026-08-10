# WORLD-3608 — Fleet KPI gate + PoA slice (notes)

**Status:** `single_host_proven_gate_pass_live_proven_post_redeploy`  
**Deps:** WORLD-3601..3607 (3607 unlock absent → single-host posture)  
**Merged:** PR #231 → tip `e5227ff…`; live private-plane reconfirm 2026-08-09  
**Non-goals:** no 3602–3607 rewrite; no multi-host invent; no new MCP tool; no L5; no maturity retrain; no fixture-only `gate_pass`.

## What shipped

- Library: `crates/symbotree-daemon/src/fleet_kpi_gate.rs`
- Bin: `symbotree-fleet-kpi-gate` (`ci-gate` / `evaluate` / `unlock-status`)
- Python mirror: `python/symbotree_orchestrator/symbotree_orchestrator/fleet_kpi_gate.py`
- Tests: unit + `tests/world_3608_fleet_kpi_gate.rs` + Python

## Post-redeploy live (tip `e5227ff`)

- roam-hit `fleet_kpi_gate.rs`; `evaluate_fleet_gate` query ok
- empty_lease_set lease_refuse; Cal on \(H'\); sticky `absent_single_host_poc`
- unlock absent; `multi_host_claimed=false`; maturity `5e29a6ec…` unchanged
- daemon continent files=42 (was 39 pre-3608)

## Honesty law (normative)

\[
\mathrm{unlock}=0 \Rightarrow \mathrm{fleet\_posture}=\mathrm{single\_host\_proven}
\land \mathrm{multi\_host\_claimed}=0
\land e4\_fs\_stitch=\texttt{absent\_single\_host\_poc}
\]

\[
\mathrm{fixture\_only}=1 \lor \mathrm{live\_envelope}=0 \Rightarrow \mathrm{gate\_pass}=0
\]

(WORLD-3405 lesson.)

## Complexity

Aggregate \(O(|W|)\) with fixed \(|W|=8\). Unlock resolve \(O(1)\). Never \(\Theta(N)\) full-repo pack.

## Deferred

- Multi-host / full E4 soak (WORLD-3607 unlock + two-host evidence)
- L5 / `promote_ready` for main merge
- LIVE-0004 structured refuse — **live_proven_post_redeploy** (PR #233 → tip `55e5c34…`)
- LIVE-0005 empty-name / miss honesty — **live_proven_post_redeploy** (PR #235 → tip `bc9c106…`)
- LIVE-0011 residual `-32000` structured refuse — **live_proven_post_redeploy** (PR #238 → tip `7798854…`)
- LIVE-0009 closed-loop CI discovery honesty — **live_proven_post_redeploy** (PR #252 → tip `99a89f6…`); LIVE-0014 tip-lag honesty on land/WorldCommit — **live_proven_post_redeploy** (PR #250 → tip `ab481b2…`); LIVE-0013 corpus sweep + `probe_sources_absent` — **live_proven_post_redeploy** (PR #248 → tip `e3b953e…`); LIVE-0007 **live_proven_post_redeploy** (PR #246 → tip `e37bd9f…`); LIVE-0008 **live_proven**; LIVE-0010 **live_proven**; LIVE-0012 **live_proven_post_redeploy** (PR #240 → tip `474181a…`). OPT-platform-pack-clamp — **live_proven_post_redeploy** (forced budget_tokens=20 recovery_hint on tip `5b0833c`; residual=false; reconfirm via comprehend). OPT-ringbuf-drain-observe — **live_proven_post_redeploy** (PR #256 → tip `6ad3c8f`; residual=false). HEAL-sast-first-parse-delta — **live_proven_post_redeploy** (PR #258 → tip `25150dd`; cold_cache/content_change honesty live). HEAL-refuse-clamp-passthrough — **live_proven_post_redeploy** (PR #260 → tip `6d1f928`; land \(B=20\) → `land_budget_floor`). OPT-pagerank-dense green_document_not_ship (\(\bar{r}=0.9708\)).

## Do not re-litigate

WORLD-3601..3607 schema, leases, orchestrator, unlock-absent soak — already frozen/shipped.
