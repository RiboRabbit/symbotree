# LIVE-0010 — Rust surgery codegen honesty (`language_unsupported_codegen`)

**Status:** `unit_proven` (tip lag — do **not** claim `live_proven_post_redeploy`)  
**Deps:** LIVE-0004 / LIVE-0011 `structured_refuse.rs`; decoder `CodegenError::UnsupportedLanguage`  
**Ship PR:** #242 · branch `cursor/live-0010-rust-codegen-honesty-7172`  
**Non-goals:** no rust `parameterized_query` template epic; no LIVE-0007/0008 fixture enablement; no new MCP tool/mode; no multi-host unlock invent; no L5; no maturity retrain; no autonomy-edge widen.

## Scope choice (Phase 0)

**Chosen:** `refuse_code=language_unsupported_codegen`  
**Rejected:** small rust `parameterized_query` template  

[Systems Architect / Algorithmic Master]: `emit_replacement` already maps rust → `heal_off_by_one` only. A parameterized_query emitter does not nearly exist; inventing one is \(O(|span|)\) decoder surface plus maintenance, not a LIVE-0010 honesty fix. Refuse is \(T=O(1)\) fixed-key JSON and stops agent free-text thrash.

## Tip lag (honest)

| Surface | SHA |
|---------|-----|
| Plane `tip_git_sha` | `474181a…` (Merge PR #240 LIVE-0012) |
| `origin/main` | `53e23dd…` (Merge PR #241 docs) |
| This branch HEAD | `75a35dd…` |

Live rust dry_run on plane still returns **free-text-only** `error` (no `refuse_code`). Unit proves the refuse envelope. Redeploy required for `live_proven_post_redeploy`.

## What shipped

- Library: `crates/symbotree-daemon/src/structured_refuse.rs`
  - `ClientRefuseCode::LanguageUnsupportedCodegen` → `language_unsupported_codegen`
  - `language_unsupported_codegen_refuse` (\(O(1)\) `tool_refuse`)
  - `parse_unsupported_codegen_language_kind` for SurgeryError Display
- Wire: `execute_ast_surgery` decode `Err` → structured refuse when UnsupportedLanguage
- MCP schema **description** only on `replacement_kind` (same tool; no new mode)
- Tests: unit field shape + execute_ast_surgery + `dispatch_tool` integration
- Local CI: `cargo fmt --check`; `LOAD=0 cargo clippy --workspace --all-targets -- -D warnings`; `LOAD=0 cargo test --workspace` green

## Field names

| Field | Value |
|-------|-------|
| `refuse_code` | `language_unsupported_codegen` |
| `ticket` | `LIVE-0010` |
| `claim_bound` | `structured_refuse_ok_false_not_success_no_worldcommit_claim` |
| `recovery_hint.action` | `retry_with_supported_codegen` |
| `recovery_hint.next_call.tool` | `execute_ast_surgery` |
| honesty | `applied=0`, `persisted=false`, `write_pending=false`, `mcp_tools_new=0` |

## Complexity

\[
T_{\mathrm{refuse}}=O(1);\quad
\mathrm{ok}=\texttt{false}\ \land\ \exists\,\mathrm{refuse\_code}\ \land\ \mathrm{applied}=0
\]

Proof: Display parse of known `UnsupportedLanguage` marker + fixed-key JSON insert; no span rewrite / FS write on dry_run.

## Metric

| Metric | Baseline | Target | Result |
|--------|----------|--------|--------|
| `rust_codegen_fidelity_or_unsupported_code` | free-text only | `refuse_code=language_unsupported_codegen` | **unit pass**; live tip-lag free-text |
| `applied` / `persisted` dry_run | 0 / false | hold | hold (unit + live) |
| C raw_sql dry_run | planned≥1 | hold | hold (`planned=1` live) |
| LIVE-0011 surgery miss | structured | hold | hold (live) |
| LIVE-0005 blank | structured | hold | hold (live) |
| LIVE-0004 land floor | structured | hold | hold (live) |
| `mcp_tools_new` | 0 | 0 | 0 |
| maturity sha256 | `5e29a6ec…` | unchanged | unchanged |

## Honesty law (unchanged)

\[
\mathrm{human\_unlock\_3523\_multi\_host\_soak}\ \mathrm{absent}
\Rightarrow
\mathrm{multi\_host\_claimed}=0
\land e4\_fs\_stitch=\texttt{absent\_single\_host\_poc}
\land \mathrm{fleet\_posture}=\mathrm{single\_host\_proven}
\]

## Residual (out of scope)

- `live_proven_post_redeploy` after plane tip includes this ship
- LIVE-0007/0008 fixture/binary enablement
- Full multi-kind rust codegen epic
- Multi-host unlock / L5 / `promote_ready`

## Stress-test

- [QA Architect]: Agents that still parse free-text `error` keep working (string retained for log parity) but must migrate to `refuse_code`.
- [Out-of-the-Box]: A one-line rust `parameterized_query` stub would yield `planned≥1` but would lie about SQL-parameterization fidelity on `last_index` (off-by-one fixture, not SQL) — refuse is the honest move.
- [Senior Developer]: If Display text for `UnsupportedLanguage` changes, parser returns `None` and falls back to free-text — unit pins the marker string; prefer structured `SurgeryError` variant in a follow-up if that drifts.
