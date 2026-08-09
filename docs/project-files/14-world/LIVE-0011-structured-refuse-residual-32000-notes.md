# LIVE-0011 — Residual agent-error `-32000` → structured refuse

**Status:** `live_proven_post_redeploy`  
**Deps:** LIVE-0004 `structured_refuse.rs`; COGARCH-3525; WORLD-3608 single_host_proven (unlock absent)  
**Ship PR:** #238 · merged as `7798854…`  
**Non-goals:** no LIVE-0012 / LIVE-0010; no LIVE-0007/0008 fixture enablement beyond refuse shape; no new MCP tool/mode; no multi-host unlock invent; no L5; no maturity retrain; no autonomy-edge widen.

## Tip match (post-redeploy)

| Surface | SHA |
|---------|-----|
| `main` / plane `tip_git_sha` | `7798854…` (Merge PR #238) |

Live five-repro matrix: **0/5 opaque `-32000`** — each returns `ok=false` + `refuse_code` + `recovery_hint.next_call` + `world_commit_written=false`.

## What shipped

- Library: extend `crates/symbotree-daemon/src/structured_refuse.rs`
  - Shared `tool_refuse` \(O(1)\) field assembly
  - New codes: `surgery_target_not_found`, `roam_focus_absent`, `probe_binary_not_found`, `usdt_language_unsupported`
  - LIVE-0004 three codes untouched (same strings / recovery shapes)
- Wire `Ok(refuse)` (not `Err` → `-32000`):
  1. `execute_ast_surgery` missing named target
  2. `pack_context` roam missing focus/path/paths (checked **before** prior-land lookup)
  3. `attach_bpftime_probes` missing binary file
  4. `attach_usdt_probes` / `inject_usdt_markers` non-JIT language
- MCP schema **descriptions** only (same tools; no new mode)
- Tests: unit field shape + recovery `next_call` + `dispatch_tool` five-path matrix + allowlist edge non-regress
- Local CI: `cargo fmt --check`; `LOAD=0 cargo clippy --workspace --all-targets -- -D warnings`; `LOAD=0 cargo test --workspace` green (daemon lib 291 passed)

## Refuse codes + recovery playbooks

| `refuse_code` | When | Next call |
|---------------|------|-----------|
| `surgery_target_not_found` | Named AST miss | `query_ast_node(path, name=<existing>)` then retry surgery |
| `roam_focus_absent` | roam with empty focus/path/paths | `pack_context` mode=roam `focus=[<source_file>]` (after land) |
| `probe_binary_not_found` | binary path not a file | retry `attach_bpftime_probes` with existing binary (LIVE-0007 residual to make attach succeed) |
| `usdt_language_unsupported` | rust/c/cpp (etc.) | retry with java/javascript path — prefer `.symbotree/fixtures/gc_heavy_app.js` (LIVE-0008 fixture; PR #244) |

LIVE-0004 playbooks unchanged: `land_budget_floor` / `roam_focus_not_file` / `world_id_blank`.

## Complexity

\[
T_{\mathrm{refuse}}=O(1);\quad
\mathrm{ok}=\texttt{true}\ \text{paths pay zero asymptotic tax}
\]

Proof: fixed-key JSON map insert; no continent discovery / hub pack / Merkle on refuse.

## Metric (post-redeploy)

| Metric | Baseline | Target | Result |
|--------|----------|--------|--------|
| `opaque_32000_rate_on_named_client_errors` | 5/5 | 0/5 | **unit 0/5; live 0/5** |
| LIVE-0004 ×3 | structured | hold | hold (live) |
| LIVE-0005 blank | live | hold | hold |
| `mcp_tools_new` | 0 | 0 | 0 |
| maturity sha256 | `5e29a6ec…` | unchanged | unchanged |
| surgery dry_run happy path | planned≥1 | hold | hold (`planned=1`) |

## Honesty law (unchanged)

\[
\mathrm{human\_unlock\_3523\_multi\_host\_soak}\ \mathrm{absent}
\Rightarrow
\mathrm{multi\_host\_claimed}=0
\land e4\_fs\_stitch=\texttt{absent\_single\_host\_poc}
\land \mathrm{fleet\_posture}=\mathrm{single\_host\_proven}
\]

## Residual (out of scope)

- LIVE-0012 path-only index re-rank
- LIVE-0010 rust surgery codegen
- LIVE-0007 bpftime allowlisted debug-binary fixture enablement (LIVE-0008 USDT allowlisted JIT fixture shipped PR #244; unit_proven / tip-lag)
- Multi-host unlock / L5 / `promote_ready`

## Stress-test

1. Callers that parse `-32000` message strings break until they read `refuse_code` — intentional; recovery is in `recovery_hint.next_call`.
2. Agents that ignore hints and retry the same bad call still thrash — structured refuse cannot force compliance.
3. Checking focus-absent before prior-land means missing-focus without land now returns `roam_focus_absent` (more specific) instead of prior-land `-32000` — a deliberate client-error priority.
4. A one-line string reason would suffice for humans; agents need stable codes.
5. Simpler approach (always `-32000` with better wording) loses machine-readable recovery and reintroduces thrash.
