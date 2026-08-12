# AGENT-3703 — Playbook DAG expansion + J harness CI gate

**Status:** Implemented (Phase-1)  
**Depends on:** AGENT-3702 mission compiler  
**Public surface:** extended `agent_tool_paths` + `mission_compiler` (Rust/Python); reply fields stable  
**MCP:** `mission` still unregistered (`mcp_tools_new=0`)

---

## Assumptions

1. Cost model frozen: \(J=1\cdot T+50\cdot S+200\cdot E\).
2. Expand \(P\) for Nav/Loc/SAST/Heal/Resume initiation; Mut/New/Verify stay `stub_not_yet` (3704–3709).
3. Heavy-roam live \(T=853\) (world.rs) is an outlier row — must not flip suite-median \(\Gamma\).
4. Known `(path,name)` still never lands first; Loc-only is allowed when goal says locate (not edit).

---

## Mechanism

| Piece | Bound | Behavior |
|-------|-------|----------|
| `SelectPlaybook(g)` | \(O(\|P\|)\), \|P\|≤32 | Exact argmin \(\hat J\) over initiation-matching **full** playbooks |
| Phase-1 catalog | \|P\|=14 | 10 full + 4 stubs |
| `harness_optimal_beats_naive` | O(1) tables | Known \(\Gamma\ge 6\); explore \(\Gamma\ge 1.5\); suite-median \(\Gamma\ge 2.0\); land-on-known class caught independently of median |

**Stress-test:** Gaming median with high-Γ rows cannot hide land-on-known (\(\Delta J\ge +1154\)): harness fails known \(\Gamma\ge 6\) / \(J\le J_{\mathrm{naive}}/3\) even while median stays green.

---

## Acceptance (measured)

| Metric | Target | Measured |
|--------|--------|----------|
| Known-symbol Γ | ≥6.0 | 1900/220 ≈ 8.64 |
| Explore Γ | ≥1.5 | ≈1.66 |
| Suite median Γ | ≥2.0 | ≥2.0 (with and without heavy-roam) |
| Heavy-roam T | 853 outlier | Γ≈1.31; does not flip median |
| Land-skip | 1.0 | 1.0 |
| `harness_optimal_beats_naive` | green | green under LOAD=0 |
| mcp_tools_new | 0 | 0 |
| Maturity pin | 5e29a6ec… | unchanged |

---

## Non-goals (held)

No MCP `mission`, no edge widen, no kind-catalog/FileRoot/ast_splice, no L5, no multi-host fake, no hot-path SGD.
