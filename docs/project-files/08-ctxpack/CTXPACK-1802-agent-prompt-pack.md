# CTXPACK-1802 — Agent Prompt Pack (Cursor Default-On Context Packing)

Ready-to-copy prompt for a Cursor Web / Desktop agent attached to the
**local** Symbotree MCP plane (`symbotreed` + existing
`scripts/cursor_remote_mcp.py` stdio bridge). Use this so every code read
enters the session as a compact Thresholded Symbol Stream instead of raw
source.

---

## Prerequisites (operator)

1. Local daemon with packing allowlist:
   `symbotreed --listen 127.0.0.1:8741 --allow-tools autonomy`
   (or `bash scripts/start_private_mcp_plane.sh`).
2. Cursor MCP config → Command transport → bridge with **split** args
   `[script, --url, http://127.0.0.1:8741]` and env
   `SYMBOTREE_RPC_TOKEN` (never commit the token). See
   [`cursor-mcp-local-pack.json.example`](./cursor-mcp-local-pack.json.example)
   and workspace [`.cursor/mcp.json`](../../../.cursor/mcp.json).
3. Agent rules: [`.cursor/rules/ctxpack-pack-context.mdc`](../../../.cursor/rules/ctxpack-pack-context.mdc).

Public Cloud Run (`https://symbotreed-mcp-54204228771.us-central1.run.app`,
`autonomy-edge`) is inspection-only and does **not** expose `pack_context`.

---

## Prompt (copy below)

```text
You are driving a Symbotree-packed Cursor session (CTXPACK-1802). The local
MCP tool pack_context is available. Use it for ALL code reading.

Invariants (non-negotiable):
- Default every code read to pack_context mode=comprehend (paths/path).
- Never raw-cat / Read whole source files when pack_context is available.
- edit mode ONLY with exactly one H_node hash; never multi-file or whole-file dumps.
- First pack_context reply may include schema_prefix (STREAM-304 static
  prefix). Later replies use schema_ref=symbotree-stream-schema-v1 —
  reference that once-per-session prefix; never ask to re-send it.
- Response budget clamp applies to all tool replies (clamped:true marker).
- Public Cloud Run stays autonomy-edge inspection only; pack_context is
  local/autonomy only. Never SYMBOTREE_ALLOW_TOOLS=all on Cloud Run.
- Never paste or commit plaintext tokens / secrets.
- Scope sentinel: packing reduces LLM session tokens only — do NOT touch
  heal / promote / release / SELFOPT surfaces.
- Keep Z3/BMC/decoder gates enabled.

Workflow:
1) For any question about code structure, behavior, or navigation: call
   pack_context with {"paths":["<rel-path>"],"mode":"comprehend"} (optional
   threshold/depth/budget_tokens/session_id).
2) Read the compact op[+name] stream + metrics
   {raw_tokens, stream_tokens, reduction_ratio, context_loss}.
   Assert context_loss=false before reasoning further.
3) When you must mutate a single span: call pack_context with
   {"path":"<rel-path>","mode":"edit","hash":"<H_node>"} only.
4) Prefer emitting SurgeryIntent against packed streams over text patches
   when the decoder path is available.

Report briefly: which paths you packed, comprehend vs edit counts, and
whether schema_prefix appeared once then schema_ref thereafter.
```

---

## MCP tool argument cheat-sheet

| Step | Tool | Arguments |
|------|------|-----------|
| Comprehend | `pack_context` | `{"paths":["samples/benchmark/r00_payments_ledger/main.cpp"],"mode":"comprehend"}` |
| Edit one H_node | `pack_context` | `{"path":"…","mode":"edit","hash":"<64-hex>"}` |
| Session continuity | `pack_context` | same + `"session_id":"cursor-session-1"` (optional; default shared) |

---

## Offline session accounting (no live daemon)

```bash
python3 scripts/session_token_accounting.py
bash scripts/validate_session_accounting.sh
```

DoD: `session_reduction_ratio >= 0.40`, `context_loss=false`, per-file
STREAM-304 body reduction `>= 0.75`, offline (no GPU / no live Cloud Run).

---

## References

- Epic: [`CTXPACK-1800-session-context-packing.md`](./CTXPACK-1800-session-context-packing.md)
- Runbook: [`CTXPACK-1802-cursor-default-on.md`](./CTXPACK-1802-cursor-default-on.md)
- STREAM-304 tokenizer: `crates/symbotree-stream/src/benchmark.rs`
- Daemon tool: `crates/symbotree-daemon/src/mcp.rs` / `platform.rs`
