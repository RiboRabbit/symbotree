# AGENT-3712 | Unlock grant — `human_unlock_3523_multi_host_soak`

**Status:** `unlock_granted_implementation_landed` (see multi-host fluency notes/evidence)  
**Evidence:** [`AGENT-3712-unlock-grant-evidence.json`](./AGENT-3712-unlock-grant-evidence.json)  
**Implementation:** [`AGENT-3712-multi-host-fluency-notes.md`](./AGENT-3712-multi-host-fluency-notes.md)  
**Live plane second host:** not claimed from this grant alone (`live_multi_host_claimed=false` until plane peers)

## Product grant (this session)

| Field | Value |
|-------|--------|
| unlock_id | `human_unlock_3523_multi_host_soak` |
| authority | product_owner |
| granted_at | 2026-08-12T20:30:00Z |
| grant_text_sha256 | `58a3166dc6e6e6ef031f79b0104b1b4b8aadf562298b932303b16624e927a2e9` |
| env_pin | `SYMBOTREE_HUMAN_UNLOCK_3523_MULTI_HOST_SOAK=granted` |
| artifact | `.symbotree/human_unlock_3523_multi_host_soak.json` (gitignored) |

**Grant text:**  
Product unlock (GRANTED this session): `human_unlock_3523_multi_host_soak` — product owner has authorized live two-host multi-host fluency soak for AGENT-3712.

## Runtime semantics (WORLD-3607 ADR D7)

```text
env SYMBOTREE_HUMAN_UNLOCK_3523_MULTI_HOST_SOAK truthy
  OR .symbotree/human_unlock_3523_multi_host_soak.json
     with unlock_id + status:granted
→ UnlockStatus::Present
else → unlock_absent honesty; multi_host_claimed=false
```

Tip-local resolve after grant write:  
`{"status":"present","source":"artifact:.symbotree/human_unlock_3523_multi_host_soak.json"}`

## Plane FS honesty

Agent-written `.symbotree/` is **not** assumed visible to the private-plane checkout. For live MCP unlock_present, operators must either:

1. place the same artifact on the plane FS, or  
2. set `SYMBOTREE_HUMAN_UNLOCK_3523_MULTI_HOST_SOAK=granted` on the plane / tip-local CLI under the same tip SHA.

Do **not** claim unlock_present from evidence JSON alone.

## What AGENT-3712 may now do

- Run unlock-present soak path (fixture + live two-host when peers exist)
- Claim same-tenant `sync_bit_identical` **or** documented LWW with stated transport
- Prove `cross_tenant_leakage=0`, peer-absent refuse, maturity pin byte-identity
- Keep `mcp_tools_new=0`; reuse WORLD-3607 / 3520 transports — no new MCP tool / pack mode

## What AGENT-3712 must not do

- Fake a second host
- Treat this grant as L5 / maturity-retrain / MCP `mission` unlock
- Start AGENT-3713 / 3714
- Silent maturity overwrite
