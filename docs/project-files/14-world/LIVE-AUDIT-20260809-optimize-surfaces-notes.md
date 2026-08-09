# LIVE-AUDIT-20260809 — Optimize / enhance / evolve / fix / heal surface ranking

**Status:** `discovery_complete_docs_only`  
**Plane tip:** `bc9c106…` (LIVE-0005 code) · **Workspace tip:** `31c8d06…` (docs PR #236 ahead — **docs-only lag**)  
**Evidence:** `docs/project-files/14-world/LIVE-AUDIT-20260809-optimize-surfaces-evidence.json`  
**PR:** https://github.com/RiboRabbit/symbotree/pull/237  
**Non-goals held:** no multi-host invent; no L5; no edge widen; no maturity retrain; no new MCP tool/mode; no full-repo pack-as-proof.

## Assumptions + tip lag

- Default pins: plasticity disabled; Cal on \(H'=57319b31…\); unlock **absent**.
- Plane `tip_git_sha` from land WorldCommit = `bc9c106` ⊂ workspace `31c8d06` (PR #236 LIVE-0005 postdeploy docs only).
- LIVE-0004 / LIVE-0005 honesty shapes are **live on plane** — not blocked by docs lag.

## Phase 0 envelope (fields)

| Field | Observed |
|-------|----------|
| sticky `e4_fs_stitch` | `absent_single_host_poc` |
| plasticity Cal | passed on maturity content_hash |
| `mcp_tools_new` | `0` |
| `promote_ready` | `false` |
| WorldCommit write | `true` |
| roam file focus | ok; schema_ref only |
| evolve | `never_reland=true`; empty patch; H(S) stable |
| LIVE-0004 ×3 | structured `ok=false` (not `-32000`) |
| `list_promote_status` | `main_untouched=true` |
| maturity sha256 | `5e29a6ec…` unchanged |

## Top findings

1. **LIVE-0011 (ship_now)** — Residual agent-error paths still opaque `-32000`: surgery missing `target_name`, roam missing focus, bpftime missing binary, USDT wrong language / samples deny. LIVE-0004 library exists; wire the same \(O(1)\) refuse envelope.
2. **LIVE-0012 (ship_now)** — Path-only `query_ast_node` on `platform.rs` returns 100 rows dominated by comment preamble despite `selector_absent`. Re-rank emit toward named decls; keep suboptimal honesty.
3. **LIVE-0010 (ship_now)** — Rust `parameterized_query` codegen miss is already `ok=false` (honest). Next: `language_unsupported_codegen` refuse_code **or** rust template — prefer refuse_code if template epic is large.
4. **LIVE-0009** — Closed-loop CI gates **present** this env (analyze stage). Downgrade residual; keep regression pin.
5. **LIVE-0007/0008** — Env/charter; absorb refuse **shape** into LIVE-0011; fixture/binary enablement stays residual.
6. **LIVE-0004/0005** — Reconfirmed live; no regression.

## Next 1–3 tickets

| # | Id | Gate to start |
|---|----|---------------|
| 1 | LIVE-0011 | Extend `structured_refuse.rs`; unit + live five-probe matrix |
| 2 | LIVE-0012 | Path-only kind re-rank; density metric ≥80/100 named decls |
| 3 | LIVE-0010 | refuse_code **or** rust template; C raw_sql dry_run non-regress |

### LIVE-0011 acceptance (falsifiable)

- Five named client-error repros → `ok=false` + `refuse_code` + `recovery_hint.next_call`
- LIVE-0004 three codes non-regress; maturity pin unchanged; `mcp_tools_new=0`
- **Fail if** any of the five still only `-32000` after redeploy

### Minimal test matrix

- Unit / integration / live MCP (see evidence JSON)
- Regression: 3508–3525 envelopes + WORLD-3608 unlock-absent + LIVE-0004/0005
- Flakiness pins: `LOAD=0` `PLASTICITY=0`; no `PROMOTE_AUTHORIZE` / sync / unlock; maturity sha256 `5e29a6ec…`

## Explicit non-claims

\[
\mathrm{human\_unlock\_3523\_multi\_host\_soak}\ \mathrm{absent}
\Rightarrow
\mathrm{multi\_host\_claimed}=0
\land e4\_fs\_stitch=\texttt{absent\_single\_host\_poc}
\land \mathrm{fleet\_posture}=\texttt{single\_host\_proven}
\]

No L5 / `promote_ready` / edge widen / `SYMBOTREE_ALLOW_TOOLS=all` on public / maturity silent mutate.

## Stress-test

- If agents always pass focus + intent_json, LIVE-0011 value shrinks to probe/USDT.
- LIVE-0012 is moot when agents obey R3 name→edit.
- A docs-only playbook is cheaper than LIVE-0011 but does not stop automated `-32000` thrash.
