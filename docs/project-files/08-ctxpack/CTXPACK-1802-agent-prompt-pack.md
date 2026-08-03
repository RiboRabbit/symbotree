# CTXPACK-1802 — Agent Prompt Pack (Cursor Default-On Packing)

Ready-to-copy prompt for a Cursor Desktop / Web operator agent after
CTXPACK-1801 merges. Focus is **default-on `pack_context` delivery** and
**offline session token accounting** — never heal / promote / release, and
never widen public Cloud Run.

---

## Prerequisites (operator)

1. CTXPACK-1801 implemented (`pack_context` + response budget clamp in
   `symbotreed`; autonomy allowlist; edge unchanged).
2. Local daemon (no tunnel):

```bash
# Export SYMBOTREE_RPC_TOKEN from a local `openssl rand -hex 24` value
# (never commit or paste the token).
symbotreed --listen 127.0.0.1:8741 --allow-tools autonomy --token "$SYMBOTREE_RPC_TOKEN"
```

3. Cursor MCP: project `.cursor/mcp.json` or
   `docs/project-files/08-ctxpack/cursor-mcp-local.json.example` (stdio bridge
   → `http://127.0.0.1:8741`).
4. Public Cloud Run
   (`https://symbotreed-mcp-54204228771.us-central1.run.app`, `autonomy-edge`)
   remains inspection-only — `pack_context` is **absent** there.
5. Secret id (edge): `symbotree-mcp-rpc-token` → `SYMBOTREE_RPC_TOKEN`
   (never paste token values).

---

## Agent rules (non-negotiable)

1. Default to `pack_context` `mode=comprehend` for **any** code reading.
2. `mode=edit` only with exactly one `H_node` `hash` (no whole-file dumps).
3. Never raw-`cat` / `Read` whole files when `pack_context` is available.
4. Reference the once-per-session static schema prefix
   (`schema_ref=symbotree-stream-schema-v1`); do not re-send prefix bytes.
5. Scope sentinel: packing only — never heal/promote/release paths; never
   `SYMBOTREE_ALLOW_TOOLS=all` on Cloud Run; never force-push `main`.

---

## Prompt (copy below)

```text
You are executing CTXPACK-1802 Cursor Default-On Integration & Session Token
Accounting for Symbotree. Do NOT touch heal/promote/release paths. Do NOT
widen public Cloud Run. Do NOT rework STREAM-301..304 tokenizer math or the
CTXPACK-1801 pack_context tool internals. "Optimize" means context packing
only — never platform self-heal.

Invariants (non-negotiable):
- Local default-on: .cursor/mcp.json → stdio bridge → 127.0.0.1:8741
  (existing symbotreed; no new gateway; no tunnel for the local case).
- pack_context mode=comprehend for ANY code reading.
- pack_context mode=edit only with exactly one H_node hash.
- Never raw-cat / Read whole files when pack_context is available.
- Once-per-session schema prefix: first reply may emit it; later replies
  use schema_ref=symbotree-stream-schema-v1 only.
- Public Cloud Run stays autonomy-edge (pack_context absent); never
  SYMBOTREE_ALLOW_TOOLS=all on the edge.
- Never paste or commit plaintext tokens / secrets.
- Keep Z3/BMC/decoder gates enabled.
- Prior EPIC-000 + AUTONOMY-1501..1506 + CLOUD-1601..1606 +
  SELFOPT-1701..1706 + CTXPACK-1801 invariants remain intact.

Execute exactly this validate loop:

0) Confirm CTXPACK-1801 is implemented and these surfaces exist:
   - .cursor/mcp.json (local 127.0.0.1:8741 via cursor_remote_mcp.py)
   - .cursor/rules/ctxpack-pack-context.mdc
   - docs/project-files/08-ctxpack/CTXPACK-1802-*.md
   - docs/project-files/08-ctxpack/cursor-mcp-local.json.example
   - docs/project-files/08-ctxpack/benchmark-task-list.md

1) Offline session accounting (always; no GPU / live host / Cloud Run):
   - python3 scripts/session_token_account.py
   - bash scripts/validate_ctxpack_session_accounting.sh
   Expect ok=true, session_reduction_ratio >= 0.40, context_loss=false,
   file-body reduction_ratio >= 0.75 (STREAM-304),
   public_edge_allow_tools=autonomy-edge, widens_public_cloud_run=false,
   requires_live_daemon=false.

2) Agent rules / prompt pack:
   - Confirm comprehend-default + single-hash edit + never-raw-cat rules.
   - Confirm once-per-session schema_ref discipline is documented.

3) Edge invariant spot-check (static):
   - AUTONOMY_EDGE_TOOLS unchanged; pack_context not listed.
   - .cursor/mcp.json must NOT point the default packing server at the
     public Cloud Run URL.

4) Catalog closure:
   - Mark CTXPACK-1802 implemented in agents/tickets.yaml when DoD met.
   - Confirm no pending CTXPACK tickets remain; catalog next-open = none
     (CTXPACK-1800 complete).

Report: session_reduction_ratio (and per-file STREAM-304 reduction),
context_loss=false, edge unchanged, catalog next-open / CTXPACK-1800 complete.
```

---

## Evidence cheat-sheet

| Step | Surface | Expect |
|------|---------|--------|
| Session account | `session_token_account.py` | `session_reduction_ratio >= 0.40` |
| Validate | `validate_ctxpack_session_accounting.sh` | `CTXPACK-1802 validation OK` |
| File-body | STREAM-304 suite | `reduction_ratio >= 0.75` |
| Edge | `allowlist.rs` | `pack_context` ∉ `AUTONOMY_EDGE_TOOLS` |
| Catalog | `agents/tickets.yaml` | 1802 implemented; next-open none |

---

## Out of scope reminder

- Reworking CTXPACK-1801 tool internals or STREAM-301..304 / tokenizer math
- New gateway/server processes or a second MCP tool
- Widening public Cloud Run; SELFOPT heal/promote/release surfaces
- GPU-dependent TTFT; storing secrets in git
- Session token optimization for non-code context (docs/chat rewriting)
