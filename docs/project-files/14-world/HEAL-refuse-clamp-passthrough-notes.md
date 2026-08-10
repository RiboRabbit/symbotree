# HEAL-refuse-clamp-passthrough

**Status:** `shipped_local_awaiting_redeploy`  
**Parent audit:** LIVE-AUDIT-20260810b  
**Evidence:** `docs/project-files/14-world/HEAL-refuse-clamp-passthrough-evidence.json`  
**claim_bound:** `structured_refuse_ok_false_not_packavoid_clamped`

## Problem

`apply_response_budget_clamp` PackAvoid-rewrote structured client refuses when \(|R| > B\).

Live pre-ship (plane tip `25150dd`):

| call | observed |
|------|----------|
| `land` \(B=20\) | `ticket=OPT-platform-pack-clamp`, `original_tokens≈247`, recovery_hint→edit — **no** `refuse_code` |
| `land` \(B=500\) / \(B=2000\) | `refuse_code=land_budget_floor` (correct) |

LIVE-0004 floor refuse is ≈247 tokens; tiny forced budgets used for OPT reconfirm destroyed it.

## Fix

\(O(1)\) early return in `apply_response_budget_clamp` when `ok=false` ∧ non-empty `refuse_code`. Success PackAvoid path unchanged.

\[
\forall B\ge 1:\ C_B(R)=R \text{ when refuse}.
\]

## Acceptance

- Unit: synthetic refuse under \(B=20\) identity-equal; dispatch `land` \(B=20\) → `land_budget_floor`
- Unit: comprehend / oversized success still PackAvoid
- Live post-redeploy: `land` \(B=20\) → `refuse_code=land_budget_floor` (not OPT ticket)
- `mcp_tools_new=0`; maturity pin unchanged

## Falsifier

After redeploy, `land` `budget_tokens=20` still returns `ticket=OPT-platform-pack-clamp` without `refuse_code=land_budget_floor`.
