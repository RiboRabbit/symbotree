# LIVE-0010 — Rust surgery codegen honesty (`language_unsupported_codegen`)

**Status:** `live_proven_post_redeploy`  
**Deps:** LIVE-0004 / LIVE-0011 `structured_refuse.rs`; decoder `CodegenError::UnsupportedLanguage`  
**Ship PR:** #242 · merged as `535f1f2…`  
**Postdeploy docs PR:** #243  
**Non-goals:** no rust `parameterized_query` template epic; no LIVE-0007/0008 fixture enablement; no new MCP tool/mode; no multi-host unlock invent; no L5; no maturity retrain; no autonomy-edge widen.

## Tip match (post-redeploy)

| Surface | SHA |
|---------|-----|
| `main` / plane `tip_git_sha` | `535f1f2…` (Merge PR #242) |

Live rust dry_run returns `refuse_code=language_unsupported_codegen` + `recovery_hint.next_call` + `applied=0` + `persisted=false`.

## Scope choice

**Chosen:** `refuse_code=language_unsupported_codegen`  
**Rejected:** small rust `parameterized_query` template  

[Systems Architect / Algorithmic Master]: `emit_replacement` maps rust → `heal_off_by_one` only. Refuse is \(T=O(1)\) and stops agent free-text thrash without inventing dishonest SQL codegen on an off-by-one fixture.

## What shipped

- Library: `ClientRefuseCode::LanguageUnsupportedCodegen` + `language_unsupported_codegen_refuse` + Display parser
- Wire: `execute_ast_surgery` decode `Err` → structured refuse when UnsupportedLanguage
- MCP schema **description** only on `replacement_kind`
- Unit + `dispatch_tool` + full local CI green (`LOAD=0`)

## Live post-redeploy payload (exact)

```json
{
  "ok": false,
  "refuse_code": "language_unsupported_codegen",
  "ticket": "LIVE-0010",
  "language": "rust",
  "replacement_kind": "parameterized_query",
  "applied": 0,
  "persisted": false,
  "write_pending": false,
  "mcp_tools_new": 0,
  "world_commit_written": false,
  "recovery_hint": { "action": "retry_with_supported_codegen", "next_call": { "tool": "execute_ast_surgery" } }
}
```

## Non-regress (live)

| Check | Result |
|-------|--------|
| C `raw_sql.c` dry_run | `planned=1`, `applied=0` |
| LIVE-0011 surgery miss | `surgery_target_not_found` |
| LIVE-0005 blank name | `query_name_blank` |
| LIVE-0004 land floor | `land_budget_floor` |
| LIVE-0012 path-only `platform.rs` | density `1.0`, `selector_absent=true` |
| Land envelope | `mcp_tools_new=0`, `promote_ready=false`, `e4_fs_stitch=absent_single_host_poc` |
| Maturity sha256 | `5e29a6ec…` unchanged |

## Complexity

\[
T_{\mathrm{refuse}}=O(1);\quad
\mathrm{ok}=\texttt{false}\ \land\ \exists\,\mathrm{refuse\_code}\ \land\ \mathrm{applied}=0
\]

## Honesty law (unchanged)

\[
\mathrm{human\_unlock\_3523\_multi\_host\_soak}\ \mathrm{absent}
\Rightarrow
\mathrm{multi\_host\_claimed}=0
\land e4\_fs\_stitch=\texttt{absent\_single\_host\_poc}
\land \mathrm{fleet\_posture}=\mathrm{single\_host\_proven}
\]

## Residual (out of scope)

- LIVE-0007/0008 fixture/binary enablement
- Full multi-kind rust codegen epic
- Multi-host unlock / L5 / `promote_ready`
