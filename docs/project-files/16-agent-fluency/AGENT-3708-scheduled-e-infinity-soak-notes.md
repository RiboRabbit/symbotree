# AGENT-3708 — Scheduled E∞ coverage (soak-then-act)

**Status:** `live_proven_post_redeploy` (2026-08-12)  
**Epic:** AGENT-3700 F8  
**Depends:** AGENT-3702, COGARCH-3514, homeostasis  

## Assumptions

| Symbol | Value | Notes |
|--------|-------|-------|
| \(\phi\) | 0.45 | `CUM_HUB_COV_FLOOR` |
| \(\tau_L\) | 1.0 | `TAU_L_SOAK` ≡ homeostasis `L_HARD` |
| Suite \(N\) | 12 | live stall corpus was 9 hubs |
| \(\varepsilon\) | \(k/N\), \(k\ge 1\) | |
| \(p\) | \(\approx 1\) under LOAD=0 | |
| Turn budget | 8 | land + ≤7 force-unseen roams |
| Playbook | `scheduled_e_infinity_soak` | Full; `mcp_tools_new=0` |

## What shipped

1. **Focus token** `soak_force_unseen` on `pack_context` **roam** (sticky-style; **not** a new mode/tool).
2. **Mission playbook** emits land + 7 force-unseen roams; stop early on `meets_floor` or `soak_aborted_overload`.
3. **E∞ envelope** honesty: `soak_force_unseen`, `soak_aborted_overload`, `L_bar`, `tau_L`, `forced_hubs`, `unique_hub_ids`, `meets_floor`, `trajectory`.
4. **Offline gate:** \(N=12\), land 2/12, \(k=1\) ⇒ \(\mathbb{E}[T]\le(\phi-c_0)/\varepsilon\approx 3.4\le 8\).

## Live post-redeploy (2026-08-12)

World `tenant:alpha:prove-3708-20260812`, land@3600 (stall `cum≈0.111`):

1. **Turns 2–5:** `soak_aborted_overload=true`, `meets_floor=false` (honest — land left \(\bar L>\tau_L\))
2. **Turns 6–9:** force-unseen admits unique hubs; trajectory  
   `[0.111, 0.111×4, 0.222, 0.333, 0.444, 0.556]` → `meets_floor=true`
3. Progress turns after \(L\le\tau_L\): **4** (matches \(\lceil(\phi-c_0)/(1/9)\rceil\))
4. Maturity pin / `mcp_tools_new=0` held

Acceptance OR satisfied both ways: honest abort **and** φ reached.

## Residual

- **AGENT-3709** — Verify bundle on apply  
- **AGENT-3710** — L5 unlock-gated promote  
- `mutate_via_template` remains stub
