# SELFOPT-1701 | Private Cursor MCP Control Plane (Soak / `autonomy`|`all`)

**Type:** Ops runbook + private control-plane pack  
**Status:** Implemented  
**Epic:** SELFOPT-1700  
**Depends on:** CLOUD-1606 (edge complete), AUTONOMY-1506 (closed-loop), AUTONOMY-1502 (remote MCP + Cursor bridge), CLOUD-1601 ADR (D2/D3/D6/D7)  
**Owner role:** Principal Architect  

---

## 1. Verdict

Cursor Web / Desktop drives platform self-optimize and heal against a **private**
Symbotree MCP control plane (`symbotreed --listen` with default
`--allow-tools autonomy`). The public Cloud Run edge stays
**`autonomy-edge`** (inspection only). Operator-gated `--allow-tools all` is
documented for private hosts only — **never** set `SYMBOTREE_ALLOW_TOOLS=all`
on Cloud Run.

| Surface | Allowlist | Role |
|---------|-----------|------|
| Public Cloud Run edge | `autonomy-edge` | Inspection (`query` / SAST / `list_*`) |
| Private control plane (default) | `autonomy` | Edge + `ingest_heal_queue` + `run_closed_loop` |
| Private control plane (gated) | `all` | Full catalog (surgery / probes) — operator only |

Aligned with CLOUD-1601 ADR **D2** (edge topology), **D3** (soak vs edge),
**D6** (edge allowlist), **D7** (Bearer auth). Reuses AUTONOMY-1502
`scripts/cursor_remote_mcp.py` and AUTONOMY-1501 soak listen patterns.

---

## 2. Topology (edge vs private)

```text
Cursor Web / Desktop Agent
        │
        ├─► Public Cloud Run edge (autonomy-edge)     ← inspection only
        │     https://symbotreed-mcp-54204228771.us-central1.run.app
        │     Secret: symbotree-mcp-rpc-token → SYMBOTREE_RPC_TOKEN
        │     NO surgery, NO ingest_heal_queue, NO run_closed_loop
        │
        └─► Private soak control plane (this ticket)  ← self-opt / heal
              symbotreed --listen 127.0.0.1:8741 --allow-tools autonomy
              (+ optional operator-gated all)
              SSH tunnel / Cloud Shell / laptop / Actions soak tunnel
                    │
                    ▼
              Cursor Command/stdio → scripts/cursor_remote_mcp.py
```

**Invariant:** Public edge allowlist is not widened by this ticket.

---

## 3. Start the private control plane

### Scripted path (preferred)

```bash
# Default: autonomy allowlist on loopback :8741
bash scripts/start_private_mcp_plane.sh

# Explicit listen / artifact dir:
bash scripts/start_private_mcp_plane.sh \
  --listen 127.0.0.1:8741 \
  --artifact-dir artifacts/private-plane

# Operator-gated full catalog (PRIVATE HOST ONLY — threat note below):
bash scripts/start_private_mcp_plane.sh --allow-tools all --i-accept-private-all
```

Artifacts written under the artifact dir:

| File | Purpose |
|------|---------|
| `rpc.token` | High-entropy Bearer (chmod 600; never commit) |
| `remote_mcp.url` | e.g. `http://127.0.0.1:8741` |
| `cursor-mcp.json` | Cursor stdio bridge snippet (split `--url` args) |
| `daemon.log` / `daemon.pid` | Local process bookkeeping |

Equivalent reuse of the soak supervisor (AUTONOMY-1501 listen contract):

```bash
bash scripts/soak_runtime.sh \
  --duration-seconds 3600 \
  --listen 127.0.0.1:8741 \
  --allow-tools autonomy \
  --artifact-dir artifacts/private-plane-soak
```

### Manual daemon

```bash
# Generate offline into a file (do not echo the value into shell history / chat):
openssl rand -hex 32 > /path/to/rpc.token && chmod 600 /path/to/rpc.token
symbotreed \
  --listen 127.0.0.1:8741 \
  --token-file /path/to/rpc.token \
  --allow-tools autonomy
```

Env equivalents: `SYMBOTREE_LISTEN`, `SYMBOTREE_RPC_TOKEN` /
`SYMBOTREE_RPC_TOKEN_FILE`, `SYMBOTREE_ALLOW_TOOLS=autonomy`.

### Operator-gated `all` (threat note)

`--allow-tools all` exposes `execute_ast_surgery`, probe attach/detach, and
USDT inject on the private listener. Use only on a host you control, with a
strong Bearer token, preferably bound to loopback + SSH tunnel. **Never** set
`SYMBOTREE_ALLOW_TOOLS=all` on the public Cloud Run service
(`scripts/cloud_run_entrypoint.sh` / `deploy/cloud-run/*` remain
`autonomy-edge`).

---

## 4. Cursor Web / Desktop MCP config (Command / stdio)

Cursor speaks MCP over stdio. Point the AUTONOMY-1502 bridge at the private
plane URL. **Args must be split argv** — never one concatenated string.

Example: [`cursor-mcp-private-plane.json.example`](./cursor-mcp-private-plane.json.example)

```json
{
  "mcpServers": {
    "symbotree-private-plane": {
      "command": "python3",
      "args": [
        "scripts/cursor_remote_mcp.py",
        "--url",
        "http://HOST:8741"
      ],
      "env": {
        "SYMBOTREE_RPC_TOKEN": "<from private-plane rpc.token>"
      }
    }
  }
}
```

| Field | Contract |
|-------|----------|
| `command` | `python3` (or absolute path) |
| `args[0]` | Path to `scripts/cursor_remote_mcp.py` |
| `args[1]` | Literal `--url` |
| `args[2]` | Private plane base URL (`http://…` via tunnel) |
| `env.SYMBOTREE_RPC_TOKEN` | Bearer only — **no secrets in git** |

### Cursor Web (cloud agent) notes

- Project `.cursor/mcp.json` does **not** attach to cloud agents.
- Configure **User MCP Servers** (dashboard) as **Command** transport with the
  split args above.
- Token via env / secret store only; rotate if pasted into chat.

Public Cloud Run clients keep using the CLOUD-1605 HTTPS pack
([`../06-cloud-hosted/cursor-mcp-cloud-run.json.example`](../06-cloud-hosted/cursor-mcp-cloud-run.json.example))
against the edge URL — still `autonomy-edge`.

---

## 5. Operator runbook (reachability)

### A. Local laptop

1. Checkout repo; build/install `symbotreed` (or use release image).
2. `bash scripts/start_private_mcp_plane.sh`
3. Point Cursor Desktop MCP at `http://127.0.0.1:8741` + env token.
4. Smoke: `tools/list` includes `ingest_heal_queue` + `run_closed_loop`.

### B. GCE (recommended private host)

1. Provision a GCE VM; clone/checkout symbotree; install runtime.
2. Start private plane bound to loopback:
   `bash scripts/start_private_mcp_plane.sh --listen 127.0.0.1:8741`
3. From laptop / Cloud Agent host, open an SSH tunnel:

```bash
# See also deploy/private-plane/ssh_tunnel.example.sh
gcloud compute ssh INSTANCE --zone=ZONE -- \
  -L 8741:127.0.0.1:8741 -N
```

4. Cursor bridge `--url http://127.0.0.1:8741` + `SYMBOTREE_RPC_TOKEN`.

### C. Cloud Shell + SSH tunnel

Same loopback listen on a bastion / GCE target; Cloud Shell forwards
`localhost:8741` via `gcloud compute ssh … -L 8741:127.0.0.1:8741 -N`.
Cursor Web Command MCP on a machine that can reach the forwarded port uses
the same split-args bridge.

### D. Actions soak tunnel (optional)

AUTONOMY-1501 `soak-deploy.yml` / `scripts/soak_runtime.sh` already enables
`--listen` with `autonomy`. Operators may tunnel to the runner host (or use a
self-hosted runner with a private endpoint). This path is **optional** and
does not replace the 5h soak contract — it only reuses the listen surface for
Cursor attach during SELFOPT work.

---

## 6. Allowlist contract (prove edge vs private)

### Private `autonomy` (`tools/list` must include)

- `query_ast_node`, `run_sast_scan`
- `list_*` telemetry / queue / promote-status tools
- **`ingest_heal_queue`**
- **`run_closed_loop`**

### Private `all` (operator-gated)

Adds mutators: `execute_ast_surgery`, probe attach/detach, USDT inject.

### Public Cloud Run `autonomy-edge` (unchanged)

Denies with JSON-RPC **`-32003`** (hidden from `tools/list`):

- `ingest_heal_queue`
- `run_closed_loop`
- `execute_ast_surgery` / probe / USDT mutators

See `crates/symbotree-daemon/src/allowlist.rs`
(`AUTONOMY_READONLY_TOOLS` vs `AUTONOMY_EDGE_TOOLS` /
`EDGE_MUTATOR_DENYLIST`) and CLOUD-1604.

Public edge URL (inspection only; do not widen):

`https://symbotreed-mcp-54204228771.us-central1.run.app`

Secret id (name only): `symbotree-mcp-rpc-token` → `SYMBOTREE_RPC_TOKEN`.

---

## 7. Validation surfaces (no private host required)

| Surface | What it proves |
|---------|----------------|
| `scripts/smoke_private_mcp_plane.py --dry-run` | Mock private plane: `tools/list` includes ingest + closed-loop; edge denylist markers |
| `scripts/validate_private_mcp_plane.sh` | Docs + Cursor Web split-args example + soak listen reuse + allowlist markers + dry-run + secret hygiene |
| LangGraph `private_mcp_plane` node | Concurrent structural checks (no live private host) |
| Optional live | `SYMBOTREE_REMOTE_URL` + `SYMBOTREE_RPC_TOKEN` pointing at the **private** plane |

```bash
# Structural (CI / agents without private host):
python3 scripts/smoke_private_mcp_plane.py --dry-run
bash scripts/validate_private_mcp_plane.sh

# Operator live (private plane only — never paste tokens):
export SYMBOTREE_REMOTE_URL="http://127.0.0.1:8741"
export SYMBOTREE_RPC_TOKEN="…"   # from artifacts/private-plane/rpc.token
python3 scripts/smoke_private_mcp_plane.py
# or:
bash scripts/validate_private_mcp_plane.sh --live
```

Live asserts:

1. `tools/list` includes `ingest_heal_queue` + `run_closed_loop`
2. Auth required (`401` / `-32001` on bad Bearer)
3. Report marks `private_plane_smoke` (not Cloud Run edge dress rehearsal)

---

## 8. Secret hygiene

1. Never commit `rpc.token`, MCP/GCP/Docker secrets, or paste them into PRs/chat.
2. Private-plane tokens are high-entropy (`openssl rand -hex 32`); rotate on leak.
3. Cursor env holds `SYMBOTREE_RPC_TOKEN` only — not in git examples as real values.
4. Public edge continues to inject via Secret Manager
   (`symbotree-mcp-rpc-token`) per CLOUD-1604; this ticket does not rewire it.

---

## 9. Out of scope

- SELFOPT-1702 source mount / fixture pack
- SELFOPT-1703 MCP gap tools (architect-inventory / self-optimize / host-parse)
- SELFOPT-1704 full heal iteration
- SELFOPT-1705 / 1706 gates / rc3
- Widening public Cloud Run to `all` or `autonomy`
- Replacing AUTONOMY-1501 soak
- Changing CLOUD-1601 ADR decisions
- Storing secrets in git

---

## 10. Acceptance (DoD)

- [x] Documented/scripted private Cursor MCP control plane (`autonomy` default; gated `all`)
- [x] Cursor Web Command MCP config contract (split args + env token)
- [x] Structural dry-run validation without private host
- [x] Optional live smoke when env points at private plane
- [x] Public Cloud Run `autonomy-edge` invariants unchanged
- [x] Contract: private autonomy `tools/list` includes `ingest_heal_queue` + `run_closed_loop`; edge still denies them (`-32003`)
- [x] LangGraph `private_mcp_plane` async validation node (docs / allowlist / stdio split / edge-vs-private)

---

## 11. References

- Epic: [`SELFOPT-1700-cursor-platform-self-optimize.md`](./SELFOPT-1700-cursor-platform-self-optimize.md)
- Remote MCP: [`../05-autonomy-ops/cursor-remote-mcp.md`](../05-autonomy-ops/cursor-remote-mcp.md)
- Closed-loop: [`../05-autonomy-ops/closed-loop-promote.md`](../05-autonomy-ops/closed-loop-promote.md)
- ADR: [`../06-cloud-hosted/CLOUD-1601-hosted-mcp-adr.md`](../06-cloud-hosted/CLOUD-1601-hosted-mcp-adr.md)
- Edge secrets: [`../06-cloud-hosted/CLOUD-1604-secrets-edge-allowlist.md`](../06-cloud-hosted/CLOUD-1604-secrets-edge-allowlist.md)
- Allowlists: `crates/symbotree-daemon/src/allowlist.rs`
- Bridge: `scripts/cursor_remote_mcp.py`
- Soak listen: `scripts/soak_runtime.sh`
- Start script: `scripts/start_private_mcp_plane.sh`
- Tunnel helper: `deploy/private-plane/ssh_tunnel.example.sh`
