# WORLD-3300 — Ultimate evolution epochs (beyond E0)

**Status:** Frozen charter (E0 closed by WORLD-3306; **E1** WORLD-3400–3405
implemented — Cal KPI gate fail-closed / runtime weights still default-off;
E2–E∞ charter opened by COGARCH-3505–3507 product ask; Phase 0 isolation shipped;
**WORLD-3600** product ask 2026-08-09 opens the **E3+E4+E6 completion path**
as World↔Repo Multi-Agent Field — see
[WORLD-3600](./WORLD-3600-world-repo-multi-agent-epic.md);
**AGENT-3700** product ask 2026-08-12 opens **Ultimate Agent Fluency** (Phase 47)
— mission compiler + actuation rails + verify/promote under task algebra
\(\mathcal{T}\) — see
[AGENT-3700](../16-agent-fluency/AGENT-3700-ultimate-fluency-epic.md))  
**Parent:** WORLD-3300 Living World Field  

This epic’s DoD ships **E0** only (now Complete). Evolution **must not stop**;
later epochs open only via explicit product ask + new catalog phase.

| Epoch | Name | Capability | Depends | Forbidden without ask |
|------:|------|------------|---------|------------------------|
| **E0** | Living World MVP | land/roam/travel/probe/evolve + σ baseline + KPI ratchet | WORLD-3301..3306 | — |
| **E1** | Calibrated intuition | Learn \(\mathbf{w}(C)\) from clinic/soak outcomes; improve Cal(\(\sigma\)) | E0 | Silent weight drift without evidence; see [WORLD-3400](./WORLD-3400-e1-calibrated-intuition.md) / [WORLD-3401 ADR](./WORLD-3401-e1-calibration-adr.md) / [WORLD-3405 gate](./WORLD-3405-cal-kpi-gate-evidence.json) (promote still false) |
| **E2** | Quotient cosmos | Archetype atlas with \(m\ge m^\star\approx 3.18\) fitting one reply | E0 | STREAM-302 math rewrite |
| **E3** | Shared worlds | Multi-agent fork/merge of \(H(S)\); CRDT-ish patches | E0 + multi-client | Cross-tenant leakage — **completion via WORLD-3605/3606** (3512 PoC shipped) |
| **E4** | True remote stitch | CLOUD-1607 FS identity so remote plane packs agent bytes | CLOUD-1607 ADR (**Accepted**; Phase 28 open) | Pretend remote saw local bytes — **PoC COGARCH-3520; soak WORLD-3607 (unlock-absent honesty; two-host still unlock-gated)** |
| **E5** | Attending clinic | Stronger auto-Dx→Rx proposals; still sandbox + human merge | E1 | L5 auto-merge to main |
| **E6** | Fleet atlas | Sticky-host / multi-host shared atlas + blast-radius | E3+E4 | Public edge mutators — **PoC 3513; fleet path WORLD-3602..3608 (`single_host_proven` arrived; multi-host deferred)** |
| **E∞** | Infinite horizon | \(\mathrm{Cov}\to 1\) while \(\|S\|_c\le B\) continuously | All prior | Dropping honesty / budget laws — **PoC 3514; Cov soak continues under WORLD-3603 evolve sync** |

## Invariants that survive every epoch

1. One MCP tool (`pack_context`) — no sibling tool for schema-tax reasons  
2. \(B\)-bounded horizon; eviction ≻ clamp  
3. \(H_{\mathrm{node}}\) addressability  
4. `pack_context` off `autonomy-edge`  
5. No force-push `main`; L5 needs OVERSEER + org RBAC  

## Opening rule

A future agent **must not** invent Phase 28+ unless the user/product asks.
When asked, seed the next epic from this table (do not skip honesty gates).

**E1 / Phase 29–30:** Charter + ADR Accepted; WORLD-3402–3406 implemented.
WORLD-3405 Cal KPI gate is **fail-closed** on the fixture-heavy 3403 corpus
(`gate_pass: false`, `promote_ready: false`; load flag default off). WORLD-3406
matures non-fixture labels and re-gates; load stays default-off. Do **not**
open E5 from fixture-heavy dry lift — only after non-fixture `gate_pass` **and**
an explicit E5 ask.

**WORLD-3600 / Phase 46:** Explicit product ask (2026-08-09) to plan/achieve
durable world↔repo sync + multi-agent leased coordination. Child tickets
WORLD-3601..3608 are the E3+E4+E6 **completion** path (not a new pack tool).
**WORLD-3601 ADR Accepted** (2026-08-09) — freezes WorldCommit / sync / leases /
W1–W8. **WORLD-3602..3606 Implemented**. **WORLD-3607** unlock-absent honesty
shipped (live multi-host not claimed). **WORLD-3608** fleet KPI gate:
`gate_pass=true` under **`fleet_posture=single_host_proven`** (unlock still
absent; `e4_fs_stitch=absent_single_host_poc`; multi-host / full E4 deferred).
L5 remains forbidden. Do **not** claim multi-host / E4 two-host from single-host
sticky PoC.

**AGENT-3700 / Phase 47:** Explicit product ask (2026-08-12) to level Symbotree
into **Ultimate Agent Fluency** — realize near-optimal \(J\) paths effortless for
agents (mission compiler + kind catalog + greenfield + novel splice + non-AST
adapters + scheduled E∞ coverage + verify-on-apply + unlock-gated L5/fleet).
Child tickets AGENT-3701..3714. **AGENT-3714 PoA closed Phase 47** with
`gate_pass=true` on non-fixture F1–F14 cite-and-verify (`next_open(47)=None`);
F10 / multi-host / MCP-mission remain `quarantine_unlock_absent` on plane
defaults; `live_multi_host_claimed=false` (3712 residual). Does **not** replace
WORLD-3600; does **not** widen edge; default `mcp_tools_new=0`. See
[AGENT-3700 epic](../16-agent-fluency/AGENT-3700-ultimate-fluency-epic.md) and
[AGENT-3714 evidence](../16-agent-fluency/AGENT-3714-endstate-poa-evidence.json).
Not a claim of biological consciousness or omniscient full-repo pack.

**WORLD-4000 / Phase 51:** Explicit product ask (2026-08-28) to convert a repo
into a **budgeted dual** for AI / multi-agent teams with site-local Merkle
trails and prediction-error coordination (not chat, not whole-repo pack).
**WORLD-4001 ADR Accepted** + Phase 0 estimator. Child tickets WORLD-4002..4008
pending. Does **not** replace WORLD-3600; does **not** add an MCP tool; L5
forbidden. See
[WORLD-4000 epic](./WORLD-4000-budgeted-repo-engram-field-epic.md).
