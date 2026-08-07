# WORLD-3300 — Ultimate evolution epochs (beyond E0)

**Status:** Frozen charter (E0 closed by WORLD-3306; **E1** WORLD-3400/3401
chartered + **WORLD-3402 ingest** + **WORLD-3403 offline trainer** implemented;
3404–3405 parked; E2–E∞ still product-gated)  
**Parent:** WORLD-3300 Living World Field  

This epic’s DoD ships **E0** only (now Complete). Evolution **must not stop**;
later epochs open only via explicit product ask + new catalog phase.

| Epoch | Name | Capability | Depends | Forbidden without ask |
|------:|------|------------|---------|------------------------|
| **E0** | Living World MVP | land/roam/travel/probe/evolve + σ baseline + KPI ratchet | WORLD-3301..3306 | — |
| **E1** | Calibrated intuition | Learn \(\mathbf{w}(C)\) from clinic/soak outcomes; improve Cal(\(\sigma\)) | E0 | Silent weight drift without evidence; see [WORLD-3400](./WORLD-3400-e1-calibrated-intuition.md) / [WORLD-3401 ADR](./WORLD-3401-e1-calibration-adr.md) / [WORLD-3402 ingest](./WORLD-3402-ingest-report.json) / [WORLD-3403 training](./WORLD-3403-training-report.json) (3404–3405 parked) |
| **E2** | Quotient cosmos | Archetype atlas with \(m\ge m^\star\approx 3.18\) fitting one reply | E0 | STREAM-302 math rewrite |
| **E3** | Shared worlds | Multi-agent fork/merge of \(H(S)\); CRDT-ish patches | E0 + multi-client | Cross-tenant leakage |
| **E4** | True remote stitch | CLOUD-1607 FS identity so remote plane packs agent bytes | CLOUD-1607 ADR (**Accepted**; Phase 28 open) | Pretend remote saw local bytes |
| **E5** | Attending clinic | Stronger auto-Dx→Rx proposals; still sandbox + human merge | E1 | L5 auto-merge to main |
| **E6** | Fleet atlas | Sticky-host / multi-host shared atlas + blast-radius | E3+E4 | Public edge mutators |
| **E∞** | Infinite horizon | \(\mathrm{Cov}\to 1\) while \(\|S\|_c\le B\) continuously | All prior | Dropping honesty / budget laws |

## Invariants that survive every epoch

1. One MCP tool (`pack_context`) — no sibling tool for schema-tax reasons  
2. \(B\)-bounded horizon; eviction ≻ clamp  
3. \(H_{\mathrm{node}}\) addressability  
4. `pack_context` off `autonomy-edge`  
5. No force-push `main`; L5 needs OVERSEER + org RBAC  

## Opening rule

A future agent **must not** invent Phase 28+ unless the user/product asks.
When asked, seed the next epic from this table (do not skip honesty gates).

**E1 / Phase 29:** Charter + ADR Accepted; **WORLD-3402** outcome ingest +
**WORLD-3403** offline trainer implemented (training report green;
`promote_ready: false`; runtime weights still off). Catalog 3404–3405 stay
`parked` until an explicit unpark ask — training alone is not permission to ship
calibrated runtime weights or open E5.
