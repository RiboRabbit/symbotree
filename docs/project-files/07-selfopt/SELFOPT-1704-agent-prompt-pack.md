# SELFOPT-1704 — Agent Prompt Pack (One Full Cursor Self-Heal Iteration)

Ready-to-copy prompt for a Cursor Web / Desktop agent attached to the
**private** Symbotree MCP control plane (SELFOPT-1701 stdio bridge). Do **not**
use public Cloud Run for ingest or closed-loop apply.

---

## Prerequisites (operator)

1. Private plane up: `bash scripts/start_private_mcp_plane.sh` (allowlist `autonomy`).
2. Source mount verified: `bash scripts/prepare_private_plane_source_mount.sh`.
3. Cursor User MCP → Command transport → `scripts/cursor_remote_mcp.py` with
   **split** args `[script, --url, http://HOST:8741]` and env
   `SYMBOTREE_RPC_TOKEN` (never commit the token).
4. Optional: SELFOPT-1703 CLI bridge available on the private workspace PATH.

Public Cloud Run (`https://symbotreed-mcp-54204228771.us-central1.run.app`,
`autonomy-edge`) is inspection-only.

---

## Prompt (copy below)

```text
You are driving ONE Symbotree self-heal iteration (SELFOPT-1704) against the
PRIVATE Symbotree MCP control plane. Public Cloud Run is autonomy-edge
inspection only — never call ingest_heal_queue or run_closed_loop apply there.

Invariants (non-negotiable):
- Private plane = mutation/heal surface; public edge stays autonomy-edge.
- Never set SYMBOTREE_ALLOW_TOOLS=all on Cloud Run.
- Never force-push or silently mutate main.
- Never paste or commit plaintext tokens / secrets.
- Keep Z3/BMC/decoder gates enabled (do not disable).
- Durable fixtures samples/heal-queue/poisoned_bug.c and
  samples/heal-queue/known_bug.rs must remain byte-identical after the loop.
- Sandbox artifacts only under .symbotree/closed-loop-sandbox/ (or an explicit
  sandbox_dir under a throwaway artifact root for CLI rehearsal).
- Out of scope: SELFOPT-1705 gate evidence pack, SELFOPT-1706 rc3 cut.

Execute exactly this loop:

0) Optional analyze (private plane + optional SELFOPT-1703 CLI):
   - Shell (optional): symbotree --format json architect-inventory --root .
     and/or host-parse --parity true on a fixture subset.
   - MCP: query_ast_node and run_sast_scan on
     samples/heal-queue/known_bug.rs (and optionally
     crates/symbotree-daemon/src/allowlist.rs).

1) MCP ingest_heal_queue with arguments:
   {"root":".","ingest_samples":true,"inject_bug":true,"persist":true}
   Then list_heal_queue and confirm classified items exist.

2) MCP run_closed_loop dry-run:
   {"demo":true,"dry_run":true,"apply":false}
   Expect mode=dry-run, main_untouched=true, force_push_main=false,
   plan.json written, no branches/ materialization.

3) MCP run_closed_loop apply sandbox:
   {"demo":true,"apply":true,"dry_run":false}
   Expect sandbox branch under .symbotree/closed-loop-sandbox/branches/,
   PR_METADATA.json present, main_untouched=true, force_push_main=false,
   durable heal fixtures byte-identical to pre-loop bytes.

4) MCP list_promote_status:
   {}
   Expect status showing sandbox branch / mode with main_untouched=true and
   force_push_main=false. Do NOT merge. Do NOT force-push main.

Report a short summary: queue item_count, dry-run ok, apply sandbox path,
list_promote_status main_untouched, and confirm durable fixtures unchanged.
If the private plane is unreachable, stop and tell the operator to start
SELFOPT-1701 — do not fall back to public Cloud Run mutators.
```

---

## MCP tool argument cheat-sheet

| Step | Tool | Arguments |
|------|------|-----------|
| Ingest | `ingest_heal_queue` | `{"root":".","ingest_samples":true,"inject_bug":true,"persist":true}` |
| List queue | `list_heal_queue` | `{"root":"."}` |
| Dry-run | `run_closed_loop` | `{"demo":true,"dry_run":true,"apply":false}` |
| Apply sandbox | `run_closed_loop` | `{"demo":true,"apply":true,"dry_run":false}` |
| Promote status | `list_promote_status` | `{}` |

---

## CLI rehearsal (optional; no private MCP host)

When validating offline with a built `symbotree` binary:

```bash
bash scripts/run_full_heal_iteration.sh --with-cli
```

This mirrors the MCP loop via `heal-queue` + `closed-loop` CLI and asserts
`main_untouched` / sandbox artifacts without touching public Cloud Run.

---

## References

- Iteration runbook: [`SELFOPT-1704-one-full-cursor-self-heal-iteration.md`](./SELFOPT-1704-one-full-cursor-self-heal-iteration.md)
- Closed-loop ops: [`../05-autonomy-ops/closed-loop-promote.md`](../05-autonomy-ops/closed-loop-promote.md)
- Gap bridge: [`SELFOPT-1703-mcp-gap-bridge.md`](./SELFOPT-1703-mcp-gap-bridge.md)
- Manifest: `deploy/private-plane/full-heal-iteration.manifest.json`
