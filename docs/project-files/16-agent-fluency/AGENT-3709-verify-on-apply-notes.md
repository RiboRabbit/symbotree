# AGENT-3709 — Verify bundle fail-closed on apply

## Assumptions (locked before coding)

1. **Stage set by media/language class**
   | Class | Required stages | Skipped |
   |-------|-----------------|---------|
   | Ast (`.rs`/`.py`/…) | `parse`; `compile` when `req.compile` + toolchain | SAST/test unless caller supplies bits |
   | Media (JSON/YAML/MD) | `schema` (adapter verified bit) | rustc / native compile |
   | Greenfield empty module | `parse` | compile |
2. **Timeout policy:** whole-bundle deadline \(D=5000\mathrm{ms}\); any residual exhaustion or `force_verify_timeout` ⇒ Deny (`verify_timeout`), **no soft-admit**.
3. **Escape suite \(N=20\)** fixed fixtures; estimator \(\widehat{E}=E/N\); gate \(E=0\). Flakiness target \(=0\) (deterministic; suite `run_compile=false`).
4. **Playbook id:** `verify_on_apply` → **Full** with \(\hat J=160\) (never steals Job A \(\hat J=220\)).
5. **Surface:** no new MCP tool (`mcp_tools_new=0`); gate sits on existing `execute_ast_surgery` + AUTONOMY-1506 closed-loop.
6. **Maturity pin** `5e29a6ec…` / weight `calibrated:57319b31…` untouched.

## Design answers

### [Systems Architect] Verify interface (no new MCP tool)
`stamp_with_verify_gate` wraps durable persist on every Mut rail (`K_core`, `ast_splice_v1`, media, greenfield):
1. `run_verify_bundle` → honesty fields
2. `dry_run` ⇒ stamp zeros `applied`/`persisted` (never writes)
3. `!verify_passed` ⇒ `refuse_durable_on_verify_fail` (`applied=0`, `persisted=false`, `escape=0`)
4. else ⇒ `stamp_surgery_persist_honesty`

Honesty-visible reply fields: `verify_passed`, `verify_stages`, `verify_timed_out`, `escape`, `verify_media_class`, `verify_refuse_code`, `verify_ticket=AGENT-3709`.

Closed-loop: `escape_rate`, `verify_bundle_ok`, `force_regression_rollback_rate` on `ClosedLoopReport`.

### [Algorithmic Master] Complexity
- Stage loop \(O(S)\), \(S\le 5\); space \(O(S)\).
- Native compile bounded by OS process + residual deadline.
- Timeout ⇒ \(O(1)\) Deny (same class as SMT Deny⇒rollback).
- Escape suite: \(O(N\cdot S)\) with \(N=20\).

### [Applied Mathematician] Escape claim
\[
\Pr[\text{bad on disk}]=p_b\cdot\Pr[\mathrm{Verify\,miss}]\to 0
\]
under fail-closed: \(\Pr[\mathrm{Verify\,miss}\land\mathrm{apply}]=0\) by construction (miss refuses write).  
Suite estimator \(\widehat{E}=E/N\) with \(N=20\); gate \(E=0\). Assumptions: IID fixtures; no wall-clock flake; harness `force_*` covers miss/timeout paths without needing bad bytes on disk.

### [Cognitive Neuroscientist / AI/ML]
Verify = error monitoring / predictive-processing mismatch → withhold action. Not “more intelligence.” No online SGD / plasticity (`LOAD=0` fail-closed unchanged).

### [Out-of-the-Box] When skipping a stage is correct
Media schema-only skips rustc (adapter already verified keys/heading). Greenfield parse-only skips compile for empty modules. Job A known-symbol edits: parse required; compile only when `req.compile` — avoids over-taxing template Mut.

### [QA trio]
| Layer | Cases |
|-------|-------|
| Unit | force_fail / timeout / schema miss / parse ERROR / escape suite |
| Integration | dry_run write=0; Verify-fail apply refuse; playbook Full |
| Closed-loop | `force_regression` rollback=1.0; escape_rate=0 |
| Stress | timeout Deny; concurrent apply race covered by existing DECODER-504 |
| Flakiness | \(=0\) (fixed fixtures / seedless) |

## Measured (local CI)

| Metric | Target | Measured |
|--------|--------|----------|
| Escape rate | \(=0\) | \(0\) (20/20 suite) |
| `force_regression` rollback | \(=1.0\) | closed-loop test |
| `dry_run` write | \(=0\) | unit |
| Verify-fail ⇒ `applied` | \(=0\), `persisted=false` | unit |
| Partial / timeout miss | refuse (no soft-admit) | unit |
| `verify_on_apply` maturity | Full | Full |
| `mcp_tools_new` | \(0\) | \(0\) |
| Maturity pin | unchanged | `5e29a6ec…` |
| Flakiness | \(0\) | deterministic fixtures |

## Stress-test / limits
- Analogy break: biological error monitoring ≠ SMT; we only borrow **mismatch → withhold**.
- Scales badly if every Job A edit forced full `cargo test` — policy keeps compile opt-in via `req.compile`.
- Simpler approach that can outperform: parse-only gate without schema/media class — would over-refuse JSON patches or under-refuse AST.

## Residual roadmap
- **AGENT-3710** L5 promote path (human/PoA unlock-gated) — next consumer; **not implemented here**.
- Leave `mutate_via_template` stub unless Mut wiring proven non-regressive on Job A \(\Gamma\).
- Do not start 3711+ in this ticket.

## Live post-redeploy (proven)

Private-plane MCP redeployed on tip `2165b61`. Live matrix (2026-08-12):

| Case | Tool | Observed |
|------|------|----------|
| dry_run honesty | `execute_ast_surgery` | `verify_ticket=AGENT-3709`, `verify_passed=true`, `escape=0`, `applied=0`, `persisted=false` |
| Verify-fail refuse | `force_verify_fail=true` | `applied=0`, `persisted=false`, `escape=0`, `refuse_code=verify_bundle_denied` |
| Verify timeout Deny | `force_verify_timeout=true` | `refuse_code=verify_timeout`, no soft-admit, `persisted=false` |
| closed-loop dry_run | `run_closed_loop` | `escape_rate=0.0`, `verify_bundle_ok=true` |
| force_regression | `apply=true force_regression=true` | `rolled_back=true`, `force_regression_rollback_rate=1.0`, `main_untouched=true` |

Status: **`live_proven_post_redeploy`**. AGENT-3710 / L5 still not implemented.
