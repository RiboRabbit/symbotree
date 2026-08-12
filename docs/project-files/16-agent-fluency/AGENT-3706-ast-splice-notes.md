# AGENT-3706 — Novel splice rail `ast_splice_v1`

## Assumptions (locked before coding)

1. **IR schema:** `AstSpliceIr` on `SurgeryOp::AstSpliceV1` — dual-rail beside `Replace{replacement_kind∈K_core}` (no dual-write: templates ignore IR; novel never calls `emit_replacement`).
2. **Admit@k gate:** Wilson score 95% **lower bound ≥ target** (not point-only). N=200, seed=3706.
3. **Languages in N:** rust + python (alternating).
4. **SMT deadline D:** 50 ms (`SMT_TIME_BUDGET`).

## Design answers

### [Systems Architect] IR beside K_core
`SurgeryOp::AstSpliceV1 { ir }` is a third op. MCP `execute_ast_surgery` accepts optional `splice_ir` when `replacement_kind=ast_splice_v1`, or `intent_json` carrying `ast_splice_v1`. No new MCP tool (`mcp_tools_new=0`).

### [Algorithmic Master] Complexity
Materialize/parse/print \(O(n_{\mathrm{span}})\). SMT under \(D=50\mathrm{ms}\) ⇒ Deny. Repair ≤ \(3\cdot(O(n_{\mathrm{span}})+T_{\mathrm{SMT}}(D))\). Space: \(O(n_{\mathrm{span}})\) buffers; DECODER-504 O(1) rollback.

### [Applied Mathematician] Estimation
\(\widehat{\mathrm{Admit}@k}=S_k/N\). Wilson CI; gate = LB ≥ target. Designed mix 160/30/10 (Admit1/repairable/Deny). Independence: IID under fixed generator; timeout plan is explicit (not load-flake).

### [Cognitive Neuroscientist / AI/ML]
Repair≤3 = working-memory attempt budget (generate–verify), not more intelligence. Catastrophic overwrite prevented by O(1) rollback. No online SGD / plasticity for splice ranking.

### [Out-of-the-Box] Template preference
Template (3704) is strictly better when kind ∈ K_core (latency, Admit@1≈1, no SMT D). Encoded in `novel_splice` `refuse_if` + next_calls note: prefer `parameterized_query` for RawSQL.

### [QA trio]
Unit: malformed IR, trivia-only, hash RT. Integration: Deny⇒rollback `applied=0`. Suite N=200 fixed seed. Stress: anchor Deny, deadline Deny, repair exhausted.

## Measured (suite)

| Metric | Target | Measured |
|--------|--------|----------|
| Admit@1 Wilson LB | ≥0.70 | 0.739 (point 0.80) |
| Admit@3 Wilson LB | ≥0.90 | 0.910 (point 0.95) |
| Deny⇒rollback | 1.0 | 1.0 (deny_n=10) |
| applied on Deny/dry_run | 0 | 0 |

## Playbook
- `novel_splice`: **Full** (suite green)
- `mutate_via_template`: stub_not_yet (residual)
- `verify_on_apply`: stub_not_yet → **AGENT-3709** consumer

## Stress-test / limits
- Analogy break: biological working-memory ≠ LLM context; we only borrow the **bounded attempt** property.
- Scales badly if every Mut defaults to novel splice (SMT D tax) — hence template preference.
- Simpler approach that can outperform: for RawSQL→`parameterized_query`, K_core template alone (Admit@1=1, no SMT) beats novel rail.

## Residual roadmap
- **AGENT-3709** Verify bundle fail-closed on durable apply (consumer of this Admit path) — not implemented here.
- Do not start 3707/3708 unless 3706 gates stay green.


## Live post-redeploy (private plane)

Status: `live_proven_post_redeploy`.

| Proof | Result |
|-------|--------|
| Admit dry_run `block_wrap` on `splice_target` | `ok=true`, `decoder_admitted`, `applied=0`, `persisted=false`, `rail=ast_splice_v1` |
| Deny `trivia_only` | `refuse_code=trivia_only_drift`, `applied=0`, `rollback=true`, `baseline_restored=true` |
| Deny `anchor_violating` | `refuse_code=ast_splice_denied`, `applied=0`, rollback honesty |
| Malformed IR (no `splice_ir`) | `refuse_code=malformed_splice_ir`, `applied=0` |
| Template non-regress RawSQL→`parameterized_query` | `ok=true`, `applied=0`, nonempty `modified_source` |
| `mcp_tools_new` | 0 |

AGENT-3709 Verify bundle remains the residual consumer — not implemented here.
