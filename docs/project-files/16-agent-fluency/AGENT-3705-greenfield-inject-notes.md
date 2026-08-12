# AGENT-3705 — Greenfield FileRoot / CrateRoot Inject

**Status:** Implemented (CI green)  
**Depends on:** AGENT-3704 Cov_K=1 templates  
**Public surface:** decoder `greenfield` + `execute_ast_surgery` FileRoot path; WorldCommit `created_paths`; mission `greenfield_inject` Full  
**MCP:** `mission` still unregistered (`mcp_tools_new=0`)

## Assumptions

1. \(\mathrm{New}\equiv\mathrm{Inject}(H_{\mathrm{file}})\) with synthetic \(H_{\mathrm{file}}=\mathrm{structural\_hash}(\mathtt{FileRoot},[])\) (likewise CrateRoot).
2. Empty module always materializes named `greenfield_anchor` so create→query→edit is falsifiable.
3. Create of a missing path does not require a lease; overwrite of an existing path without lease refuses with WORLD-3605 shape.
4. Cost model frozen: \(J=1\cdot T+50\cdot S+200\cdot E\). Greenfield \(\hat J=280\) (synthetic; no Job table row).

## Mechanism

| Piece | Bound | Behavior |
|-------|-------|----------|
| `emit_empty_module` | \(O(1)\) | Fixed templates per language |
| `resolve_under_root` | \(O(\|\mathrm{comp}\|)\) | Relative `..` leave-root refuse; absolute sandbox OK without `..` |
| `record_created_path` | \(O(\|c\|)\) | Append to WorldCommit; persist preserves across land/evolve |
| evolve Added | C5 exception | Pending `created_paths` ∩ watch → `delta_kinds.added≥1`; then consume |
| overwrite refuse | 3605 shape | `mode=lease_refuse`, `applied=0`, no silent write |

**Stress A:** Raw `fs::write` without Inject leaves `created_paths` empty → evolve `added=0` (CI catches false Added).  
**Stress B:** Path escape / lease-less overwrite cannot return `applied=true` or empty success.

## Acceptance (measured)

| Metric | Target | Measured |
|--------|--------|----------|
| create→query→edit | 1.0 | 1.0 (N=1 fixture method) |
| evolve `added` | ≥1 | ≥1; `never_reland=true` |
| path escape refuse | 1.0 | 1.0 |
| overwrite w/o lease | 3605 refuse | pass |
| dry_run applied | 0 | pass |
| AGENT-3703 harness | Γ≥6 / median≥2 / land-skip=1 | non-regress |
| mcp_tools_new | 0 | 0 |
| Maturity pin | 5e29a6ec… | unchanged |
| `greenfield_inject` | Full | Full |
| `mutate_via_template` | stub residual | stub |

## Residual

- `mutate_via_template` Full (wire Mut next_calls without Job A regress)
- AGENT-3706 `ast_splice_v1`
- No MCP `mission`; no autonomy-edge widen
