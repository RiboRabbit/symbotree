# AGENT-3704 — Kind catalog completeness (\(\mathrm{Cov}_K=1\))

**Status:** Live-proven post-redeploy  
**Depends on:** AGENT-3701 ADR; LIVE-0010 refuse honesty  
**Public surface:** `symbotree-decoder` codegen (`K_CORE` × `L_CORE`); MCP `execute_ast_surgery` unchanged (no new tool)  
**MCP:** `mission` still unregistered (`mcp_tools_new=0`)

### Live post-redeploy (private plane)

| Call | Result |
|------|--------|
| Rust `raw_sql.rs` × `parameterized_query` dry_run | `ok=true`, non-empty `modified_source`, `id=?`, `applied=0`, `persisted=false` |
| Rust `known_bug.rs` × `quant_execution_module` | `ok=false`, `refuse_code=language_unsupported_codegen`, `applied=0` |
| C `raw_sql.c` non-regress | `ok=true`, `planned=1`, `applied=0` |

---

## Assumptions

1. \(L=\{c,cpp,java,js,python,rust\}\); `.c`/`.cpp` share `Language::Cpp` (parser grammar). Cov_K counts both display rows against the same emitter.
2. \(K_{\mathrm{core}}=\{\mathtt{parameterized\_query},\mathtt{secure\_copy},\mathtt{secure\_alloc},\mathtt{risk\_guard},\mathtt{secure\_node},\mathtt{heal\_off\_by\_one\}\}\). Specialty kinds (`quant_execution_module`, `pandas_to_native`, `self_hosted_*`, `secure_order_gate`, …) stay language-scoped.
3. Cost model frozen: \(J=1\cdot T+50\cdot S+200\cdot E\). AGENT-3703 harness non-regress.
4. `mutate_via_template` stays `stub_not_yet`: templates+Admit@1 proven on decoder matrix; Mut playbook `next_calls` wiring deferred (residual).

---

## Mechanism

| Piece | Bound | Behavior |
|-------|-------|----------|
| `emit_replacement` | \(O(\|\mathrm{span}\|)\) splice | Deterministic local templates; LLM never writes syntax |
| `cov_k_core()` | \(O(\|L\|\cdot\|K\|)\) | Probes every display×kind cell; missing → list |
| Unsupported pair | \(T=O(1)\) | `CodegenError::UnsupportedLanguage` → `language_unsupported_codegen`; `applied=0`; `persisted=false` |
| Fidelity | sibling byte-exact | Existing DECODER-502 path unchanged |

**Stress A:** A thin fixture matrix that omits `rust×parameterized_query` cannot report \(\mathrm{Cov}_K=1\) — `cov_k_core()` and CI assert that cell explicitly.

**Stress B:** `typescript×parameterized_query` and `rust×quant_execution_module` cannot emit Ok / cannot claim applied success; MCP dry_run refuse keeps `applied=0`.

---

## Acceptance (measured)

| Metric | Target | Measured |
|--------|--------|----------|
| Cov_K | 1.0 | 36/36 = 1.0 |
| Admit@1 | ≥0.99 | 1.0 (N=36 emit; ε=0) |
| Golden compile | ≥0.99 | ≥0.99 on toolchain-present fixtures |
| Unsupported refuse | `language_unsupported_codegen` | pass |
| dry_run applied | 0 | pass |
| AGENT-3703 harness | Γ≥6 / median≥2 / land-skip=1 | non-regress |
| mcp_tools_new | 0 | 0 |
| Maturity pin | 5e29a6ec… | unchanged |
| Mut playbook | optional Full | **stub residual** (documented) |

---

## Residual

- `mutate_via_template` Full graduation (wire Mut → `execute_ast_surgery` next_calls without stealing Job A)
- Specialty kinds outside \(K_{\mathrm{core}}\) remain refuse-only on unsupported languages (LIVE-0010 shape)
- No MCP `mission`; no autonomy-edge widen; no FileRoot / `ast_splice_v1`
