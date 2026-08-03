# CTXPACK-1802 | Cursor Default-On Integration & Session Token Accounting

**Type:** Cursor default-on packing + offline session accounting  
**Status:** Implemented  
**Epic:** CTXPACK-1800  
**Depends on:** CTXPACK-1801 (`pack_context` + budget clamp), STREAM-304
(`approx_cl100k` + benchmark fixtures), CLI-1102 (`symbotreed`)  
**Owner role:** Principal Architect  

> **Scope sentinel:** Reduces LLM session tokens via context packing delivery
> + measurement. Does **not** touch heal / promote / release paths, SELFOPT
> surfaces, or the public Cloud Run allowlist. "Optimize" = packing, never
> platform self-heal.

---

## 1. Verdict

Cursor Desktop / Web can point at the **local workspace** `symbotreed` over
the existing stdio bridge (`scripts/cursor_remote_mcp.py` →
`http://127.0.0.1:8741`). No tunnel and no new server/gateway process —
reuse CLI-1102 + AUTONOMY-1502 / SELFOPT-1701 patterns. Agent rules + the
prompt pack default every code read to `pack_context` `comprehend`; `edit`
requires a single `H_node`. An offline session accounting harness reuses
the STREAM-304 `approx_cl100k` tokenizer and reports
`session_reduction_ratio ≥ 0.40` with `context_loss=false` over the
documented benchmark task list.

| Surface | Contract |
|---------|----------|
| Local MCP config | `.cursor/mcp.json` + `cursor-mcp-local-pack.json.example` |
| Dashboard snippet | `cursor-mcp-dashboard-local.snippet.json` |
| Agent rules | `.cursor/rules/ctxpack-pack-context.mdc` |
| Prompt pack | `CTXPACK-1802-agent-prompt-pack.md` |
| Session harness | `scripts/session_token_accounting.py` |
| Validate / smoke | `validate_session_accounting.sh` / `smoke_session_accounting.py` |
| Public Cloud Run | `autonomy-edge` unchanged; `pack_context` **absent** from the edge |

---

## 2. Local Cursor MCP config (default-on)

Workspace [`.cursor/mcp.json`](../../../.cursor/mcp.json) points at local
`symbotreed` via the existing stdio bridge (split `--url` argv; token from
env — never committed):

```json
{
  "mcpServers": {
    "symbotree-local-pack": {
      "command": "python3",
      "args": [
        "${workspaceFolder}/scripts/cursor_remote_mcp.py",
        "--url",
        "http://127.0.0.1:8741"
      ],
      "env": {
        "SYMBOTREE_RPC_TOKEN": "${env:SYMBOTREE_RPC_TOKEN}"
      }
    }
  }
}
```

Operator still starts the same daemon binary:

```bash
export SYMBOTREE_RPC_TOKEN=…   # from secret store / token file
symbotreed --listen 127.0.0.1:8741 --allow-tools autonomy
```

Dashboard / Cursor Web: copy
[`cursor-mcp-dashboard-local.snippet.json`](./cursor-mcp-dashboard-local.snippet.json)
and replace the absolute path + token placeholder.

Cloud Run HTTPS remains documented under
[`../06-cloud-hosted/`](../06-cloud-hosted/) — inspection-only
`autonomy-edge`; packing stays off the public edge.

---

## 3. Agent rules & prompt pack

| Artifact | Role |
|----------|------|
| `.cursor/rules/ctxpack-pack-context.mdc` | Always-on Cursor rule: comprehend default; edit = single H_node; no raw-cat; once-per-session `schema_ref` |
| `CTXPACK-1802-agent-prompt-pack.md` | Ready-to-copy operator prompt + tool cheat-sheet |

Contract reminders:

- Prefer `pack_context` `mode=comprehend` for **any** code reading.
- `edit` only with one `hash` (H_node); refuse whole-file dumps.
- First reply may carry `schema_prefix`; later replies use
  `schema_ref=symbotree-stream-schema-v1` — never re-send the static prefix.
- Budget clamp (`DEFAULT_RESPONSE_BUDGET_TOKENS = 8000`) still applies at
  the single dispatch point (CTXPACK-1801).

---

## 4. Benchmark task list (session accounting)

Built on `samples/benchmark/` (STREAM-304 10-repo suite,
`MANIFEST.txt`):

| Task ID | Mode | Path | Intent |
|---------|------|------|--------|
| T00–T09 | comprehend | each MANIFEST fixture | Navigate / understand file structure |
| T-edit | edit (simulated subtree fraction) | `r00_payments_ledger/main.cpp` | Single-span fetch cost vs whole-file raw |

Harness: `python3 scripts/session_token_accounting.py`

Per-session totals (packed run vs raw-read baseline) count:

1. System prompt (packing rules vs raw-read habits)
2. MCP tool schemas (`pack_context` only vs verbose Read-style schema)
3. Conversation history turns (one user turn per task)
4. Tool replies (packed stream / edit subtree vs full raw file bodies)

Tokenizer: faithful Python port of STREAM-304 `ApproxCl100kTokenizer`
(`approx_cl100k_offline`) — **no tokenizer math rework**. File-body
STREAM-304 numbers come from `symbotree stream --benchmark` when a binary
is available; otherwise the harness falls back to an offline compact-body
estimator that preserves the same tokenizer and `context_loss=false`
contract for structural smoke (CI prefers the real CLI path).

DoD metrics:

- `session_reduction_ratio >= 0.40`
- `context_loss == false` for every task
- Per-file STREAM-304 `reduction_ratio >= 0.75` (report measured value)
- Reproducible offline: no GPU, no live private host, no live Cloud Run call

---

## 5. Security & edge invariants

1. Secret masking (CACHE-203) still runs before packed egress (CTXPACK-1801).
2. Public Cloud Run allowlist unchanged (`autonomy-edge`); never
   `SYMBOTREE_ALLOW_TOOLS=all`.
3. No plaintext tokens in git / PR / chat.
4. Z3 / BMC / decoder gates untouched.
5. No new MCP tool, gateway, or server process.

---

## 6. Validation

```bash
bash scripts/validate_session_accounting.sh
python3 scripts/smoke_session_accounting.py --dry-run
python3 scripts/session_token_accounting.py --json
```

LangGraph: `session_accounting_validate` async node fans config / prompt-pack
/ harness / metrics / secret-hygiene / edge-invariant / catalog checks
without requiring a live daemon when absent.

---

## 7. References

- Epic §3 / §5: [`CTXPACK-1800-session-context-packing.md`](./CTXPACK-1800-session-context-packing.md)
- CTXPACK-1801 tool: `crates/symbotree-daemon/src/platform.rs` (`pack_context_*`,
  `apply_response_budget_clamp`, `PACK_SCHEMA_PREFIX_REF`)
- STREAM-304: `crates/symbotree-stream/src/benchmark.rs`
- Catalog: `agents/tickets.yaml` (phase 9)
