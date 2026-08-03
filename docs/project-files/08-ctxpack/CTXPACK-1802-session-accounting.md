# CTXPACK-1802 — Cursor Default-On & Session Token Accounting

**Status:** Implemented  
**Depends on:** CTXPACK-1801 (`pack_context` + budget clamp), STREAM-304
(`approx_cl100k`), CLI-1102 (`symbotreed`)

> **Scope sentinel:** Reduces LLM session tokens via context packing delivery +
> measurement. Does **not** touch heal/promote/release paths, SELFOPT surfaces,
> or the public Cloud Run allowlist.

---

## 1. Default-on Cursor integration

| Artifact | Purpose |
|----------|---------|
| `.cursor/mcp.json` | Local workspace MCP: stdio bridge → `http://127.0.0.1:8741` |
| `cursor-mcp-local.json.example` | Copy-paste twin of the project config |
| `cursor-dashboard-mcp.snippet.md` | Dashboard / absolute-path variant |
| `.cursor/rules/ctxpack-pack-context.mdc` | Always-on agent rules |
| `CTXPACK-1802-agent-prompt-pack.md` | Ready-to-copy operator prompt |

Start local daemon (existing binary; no new gateway; no tunnel):

```bash
# Generate a local token with `openssl rand -hex 24` and export it as
# SYMBOTREE_RPC_TOKEN (never commit or paste the value).
symbotreed --listen 127.0.0.1:8741 --allow-tools autonomy --token "$SYMBOTREE_RPC_TOKEN"
```

Public Cloud Run (`autonomy-edge`) stays inspection-only — `pack_context` is
**not** on the edge allowlist.

---

## 2. Agent rules (summary)

1. Default `pack_context` `mode=comprehend` for any code reading.
2. `mode=edit` only with exactly one `H_node` hash.
3. Never raw-`cat` / `Read` whole files when the tool is available.
4. Once-per-session static schema prefix → later `schema_ref` only.

---

## 3. Session accounting harness

Documented task list: [`benchmark-task-list.md`](./benchmark-task-list.md)
(10 STREAM-304 fixtures under `samples/benchmark/`).

```bash
python3 scripts/session_token_account.py
bash scripts/validate_ctxpack_session_accounting.sh
```

Tokenizer: STREAM-304 `approx_cl100k` (Python port matches
`ApproxCl100kTokenizer::count`; Rust `session_account` module reuses the
crate tokenizer under `cargo test -p symbotree-stream`).

Per-session totals (multi-turn request model):

- system prompt
- MCP tool schemas
- conversation history
- tool replies (raw file body vs packed comprehend stream)
- static schema prefix **once** on the first packed reply

DoD:

| Metric | Gate |
|--------|------|
| `session_reduction_ratio` | ≥ 0.40 |
| `context_loss` | `false` |
| Per-file / suite STREAM-304 reduction | ≥ 0.75 |
| Offline | no GPU / live host / Cloud Run |

---

## 4. LangGraph validation

`session_account_validate` async node (mirrors CTXPACK-1801
`pack_context_validate`): config / prompt-pack contracts, session metrics
smoke, secret hygiene, edge invariants — without requiring a live daemon when
absent.

---

## 5. Edge invariants (unchanged)

- URL: `https://symbotreed-mcp-54204228771.us-central1.run.app`
- Allowlist: `autonomy-edge` only
- Secret id: `symbotree-mcp-rpc-token` → `SYMBOTREE_RPC_TOKEN`
- Never `SYMBOTREE_ALLOW_TOOLS=all` on the edge
- No plaintext tokens in git / PR
