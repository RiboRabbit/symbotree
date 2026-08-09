# WORLD-3605 | Agent leases (same-host) — implementation notes

**Status:** Implemented (PoC)  
**Epic:** WORLD-3600 / Phase 46  
**Depends on:** WORLD-3602 (leases[]), WORLD-3604 (stub upgrade), COGARCH-3512 merge  
**Evidence:** [`WORLD-3605-agent-leases-evidence.json`](./WORLD-3605-agent-leases-evidence.json)

## Intent

Ship ADR D5 same-host agent leases: write admission is lease-scoped;
out-of-lease writes refuse; read may be wider; overlapping write refuses by
default (horizon-only CRDT via 3512 is an explicit alternate — never maturity).
Cross-tenant leakage \(=0\). Does **not** implement 3606 orchestrator / 3607
multi-host / 3603–3604 redesign.

## Shape (minimal honest)

Extend frozen `WorldCommit.leases[]` / `LeaseRecord` + library helpers — **no
new MCP tool / pack_context mode**:

```text
acquire / release / refresh  →  WorldCommit.leases[]
admit_write(a, ℓ)            →  O(1) expected HashMap index
gate_durable_mutator_write   →  surgery apply + closed-loop apply
symbotree-agent-lease bin    →  CI/agent thin helper
```

Overlap policy default = **Refuse**. `OverlapPolicy::HorizonCrdt` documents the
3512 alternate for non-source horizon loci only.

## Normative law (W5)

\[
\mathrm{Write}(a,\ell)\ \text{admitted}\iff
\exists L\in\mathrm{leases}:\
L.\mathrm{agent}=a \land \ell\in\mathrm{scope}(L) \land L.\mathrm{mode}=\mathrm{write}
\]

\[
\mathrm{lease\_violation\_refuse\_rate}=1
\quad\land\quad
\mathrm{cross\_tenant\_leakage}=0
\]

## Complexity

| Op | Bound |
|----|-------|
| index build | \(O(\|L\|)\) |
| admit / acquire overlap probe | \(O(1)\) expected |
| merge reuse 3512 | \(O(\|S_a\|+\|S_b\|)\) when HorizonCrdt |
| full-repo pack | refused |

## Honesty fields

`lease_violation_refuse`, `cross_tenant_leakage`, `lease_admit`,
`lease_gate`, `lease_stub` (W4-compatible string), `mcp_tools_new=0`.

## 3604 stub upgrade

`stamp_lease_stub` now delegates to real acquire (`scope=sandbox` legacy
preserved for W4 honesty `agent-single:write:sandbox`).

## Non-goals (honored)

3606–3608, new MCP tool/mode, edge widen, L5, maturity mutate, multi-host
claim, WorldCommit schema fork, full re-land as sync.

## Next

**WORLD-3606** — Coordinated task split orchestrator (K-agent eval).

## Post-redeploy live (2026-08-09)

Private-plane tip `c5696bf…` (merge of PR #225). `agent_leases.rs` roam-hit;
`execute_ast_surgery` / `run_closed_loop` apply with `world_id`+`agent_id` and
empty leases → `mode=lease_refuse`, `refuse_reason=empty_lease_set`,
`lease_violation_refuse=true`, `cross_tenant_leakage=0`. Maturity sha256
`5e29a6ec…` unchanged; `mcp_tools_new=0`.
