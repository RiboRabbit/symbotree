# WORLD-3607 | Multi-host WorldCommit soak — implementation notes

**Status:** `unlock_absent_honesty_shipped_live_proven_post_redeploy` (absorbs COGARCH-3523; live multi-host **not** claimed on plane sticky alone)  
**Evidence:** [`WORLD-3607-multi-host-soak-evidence.json`](./WORLD-3607-multi-host-soak-evidence.json)  
**Does not re-litigate:** WORLD-3601..3606  
**AGENT-3712:** fluency thin glue reuses this library under granted unlock — see
`docs/project-files/16-agent-fluency/AGENT-3712-multi-host-fluency-evidence.json`.
Tip-local two-host `sync_bit_identical` proven; `live_multi_host_claimed` remains
false until plane ENV/artifact + real peers (do not fake).

## Ship shape

**Library + thin bin/CI helper** — no new MCP tool / `pack_context` mode.

| Piece | Path |
|-------|------|
| Unlock gate + soak | `crates/symbotree-daemon/src/multi_host_soak.rs` |
| Thin bin | `symbotree-multi-host-soak` |
| Integration | `crates/symbotree-daemon/tests/world_3607_multi_host_soak.rs` |
| Python mirror | `python/symbotree_orchestrator/.../multi_host_soak.py` |

## Unlock discipline (ADR D7)

```text
human_unlock_3523_multi_host_soak (env or .symbotree artifact) MUST be present
  else → unlock_absent honesty; multi_host_claimed=false;
         e4_fs_stitch stays absent_single_host_poc
```

Live Phase 0 + post-redeploy historically: unlock **absent** → honesty path only.
**AGENT-3712 unlock grant (2026-08-12):** product_owner GRANTED
`human_unlock_3523_multi_host_soak` (see
`docs/project-files/16-agent-fluency/AGENT-3712-unlock-grant-evidence.json`).
Runtime still needs env or gitignored artifact; plane FS isolation applies.
Fixture/unit paths may set `SYMBOTREE_HUMAN_UNLOCK_3523_MULTI_HOST_SOAK=granted`
under `ENV_LOCK` to prove bit-identity / LWW / peer-absent / cross-tenant refuse.
Live two-host claim only after AGENT-3712 evidence — **do not fake**.

## Complexity

| Op | Bound |
|----|-------|
| Unlock resolve | \(O(1)\) |
| Tenant check | \(O(1)\) |
| Hash compare | \(O(\|h\|)\) |
| Plastic LWW | \(O(d)\) |
| Full-repo pack | **refused** |

## Handoff

**WORLD-3608** next (fleet KPI / PoA). Historical unlock-absent → **single-host proven**.
With product unlock **GRANTED** for AGENT-3712, live two-host is authorized when
runtime env/artifact is present and two real hosts exist — do not fake.
Residual: LIVE-0004..0010; L5 still separately gated.

## Stress-test (honest limits)

1. Two-host sync thrash can exceed single-host sticky cost under high write rate.
2. LWW can hide divergence if operators only watch `e4_fs_stitch`.
3. `shared_fs` can look identical while FS identity lies — require stated transport.
4. Marking 3607 `implemented` without unlock+two-host would be a false claim.

## Post-deploy live reconfirm (2026-08-09)

Private-plane tip `b23fa35…` (merge of PR #229). `multi_host_soak.rs` roam-hit;
`resolve_unlock` query ok; empty-lease apply → `mode=lease_refuse` /
`empty_lease_set`; Cal on \(H'\); maturity sha256 `5e29a6ec…` unchanged;
`mcp_tools_new=0`; sticky still `e4_fs_stitch=absent_single_host_poc`; unlock absent.