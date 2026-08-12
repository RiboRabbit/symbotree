# AGENT-3708 — Scheduled E∞ coverage (soak-then-act)

**Status:** implemented locally (`implemented_local`); live MCP post-redeploy pending  
**Epic:** AGENT-3700 F8  
**Depends:** AGENT-3702, COGARCH-3514, homeostasis  

## Assumptions

| Symbol | Value | Notes |
|--------|-------|-------|
| \(\phi\) | 0.45 | `CUM_HUB_COV_FLOOR` |
| \(\tau_L\) | 1.0 | `TAU_L_SOAK` ≡ homeostasis `L_HARD` |
| \(\varepsilon\) | \(k/N\) | \(k\ge 1\) unseen hubs admitted per success |
| \(p\) | \(\approx 1\) | suite assumes reliable admit under LOAD=0 |
| Suite \(N\) | 12 | live tip may be 13 hubs |
| Turn budget | 8 | land + ≤7 force-unseen roams |
| Playbook | `scheduled_e_infinity_soak` | Full; `mcp_tools_new=0` |

## What shipped

1. **Focus token** `soak_force_unseen` on `pack_context` **roam** (sticky-style; **not** a new mode/tool).
2. **Mission playbook** emits land + 7 force-unseen roams; stop early on `meets_floor` or `soak_aborted_overload`.
3. **E∞ envelope** honesty: `soak_force_unseen`, `soak_aborted_overload`, `L_bar`, `tau_L`, `forced_hubs`, `unique_hub_ids`, `meets_floor`, `trajectory`.
4. **Offline gate:** \(N=12\), land 2/12, \(k=1\) ⇒ \(\mathbb{E}[T]\le(\phi-c_0)/\varepsilon\approx 3.4\le 8\).

## Non-goals held

- No MCP `mission` tool; no edge widen; maturity pin untouched; 3709/3710 not implemented; `mutate_via_template` stays stub.

## Residual

- **AGENT-3709** — Verify bundle on apply  
- **AGENT-3710** — L5 unlock-gated promote  
- Live post-redeploy soak trajectory before `live_proven`
