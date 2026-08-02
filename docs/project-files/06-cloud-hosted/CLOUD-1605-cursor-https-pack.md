# CLOUD-1605 | Cursor Connectivity Pack (HTTPS MCP Bridge + Docs)

**Type:** Cursor connectivity pack  
**Status:** Implemented  
**Epic:** CLOUD-1600  
**Depends on:** CLOUD-1604 secrets/edge allowlist, AUTONOMY-1502 remote MCP / Cursor bridge, CLOUD-1601 ADR (D2/D4/D7)  
**Owner role:** Principal Architect  

---

## 1. Verdict

Cursor can target the hosted Symbotree MCP edge over **HTTPS** using the existing stdio bridge. The bridge now speaks TLS, never retries HTTP **401** (bad/missing Bearer), and retries Cloud Run **cold-start** failures (connect timeouts + HTTP 502/503/504). A local smoke path exercises TLS + auth without requiring a live GCP deploy.

| Surface | Contract |
|---------|----------|
| Example MCP config | `https://<cloud-run-url>` + env Bearer (no live tokens in git) |
| Stdio bridge | TLS via `ssl.create_default_context`; AuthError vs TransientRemoteError |
| Edge allowlist | Unchanged `autonomy-edge` (CLOUD-1604) |
| Auth | Bearer / `X-Symbotree-Token` (ADR D7) |

Aligned with CLOUD-1601 ADR **D2** (topology), **D4** (cold starts / scale-to-zero), **D7** (auth).

---

## 2. Production Cursor MCP config

Copy [`cursor-mcp-cloud-run.json.example`](./cursor-mcp-cloud-run.json.example) into Cursor MCP settings (or merge the `mcpServers` block):

```json
{
  "mcpServers": {
    "symbotree-cloud-run": {
      "command": "python3",
      "args": [
        "/absolute/path/to/symbotree/scripts/cursor_remote_mcp.py",
        "--url",
        "https://<cloud-run-url>"
      ],
      "env": {
        "SYMBOTREE_RPC_TOKEN": "replace-with-mcp-bearer"
      }
    }
  }
}
```

Replace:

- `https://<cloud-run-url>` with the Cloud Run HTTPS hostname (e.g. `https://symbotreed-….a.run.app`)
- `SYMBOTREE_RPC_TOKEN` with the bearer from Secret Manager / local secret store (**never commit**)

Soak HTTP configs under [`../05-autonomy-ops/cursor-mcp.json.example`](../05-autonomy-ops/cursor-mcp.json.example) remain valid for AUTONOMY-1501 runners.

---

## 3. Bridge hardening (TLS + 401 vs cold-start)

`scripts/cursor_remote_mcp.py` (extends AUTONOMY-1502; does not rework auth/allowlist):

| Behavior | Detail |
|----------|--------|
| **TLS** | `https://` uses `ssl.create_default_context()` + SNI (`server_hostname`) |
| **401** | `AuthError` → JSON-RPC `-32001` `unauthorized`; **no retry** |
| **Cold start** | Connect/read timeouts, `OSError`, TLS handshake errors, HTTP **502/503/504** → `TransientRemoteError`; exponential backoff retries |
| **Exhausted retries** | JSON-RPC `-32002` `remote unavailable (cold-start/timeout)` |
| **Knobs** | `--connect-timeout`, `--read-timeout`, `--max-retries`, `--retry-backoff`, `--insecure-tls` (mock only) |

Defaults tolerate multi-second Cloud Run scale-to-zero wakes (ADR D4) without treating a bad token as “try again.”

```bash
export SYMBOTREE_RPC_TOKEN=...   # from secret store
python3 scripts/cursor_remote_mcp.py --url https://<cloud-run-url>
```

---

## 4. Local smoke (staged URL or mock)

No live GCP deploy is required for CLOUD-1605 DoD.

### Offline mock (CI / laptop)

```bash
python3 scripts/smoke_cursor_https_mcp.py --mock
# or:
bash scripts/validate_cursor_https_pack.sh
```

The mock starts a short-lived self-signed HTTPS server that:

1. Returns **401** for bad/missing Bearer (auth path)
2. Returns **503** once on `/rpc` then **200** (cold-start retry path)
3. Serves `initialize` + `tools/list` with `query_ast_node` / `run_sast_scan`

### Operator-provided staged URL

```bash
export SYMBOTREE_RPC_TOKEN=...   # never paste into git/chat/PR
python3 scripts/smoke_cursor_https_mcp.py \
  --url https://<cloud-run-url>
```

Expect: TLS ok, 401 on wrong token, `tools/list` includes edge-safe tools under `autonomy-edge`.

---

## 5. Validation surfaces (no GCP credentials)

| Surface | What it proves |
|---------|----------------|
| `scripts/validate_cursor_https_pack.sh` | Example HTTPS config + bridge TLS/401/cold-start markers + docs + mock smoke + secret hygiene |
| `scripts/smoke_cursor_https_mcp.py --mock` | End-to-end TLS + AuthError + cold-start retry against local HTTPS |
| LangGraph `cursor_https_pack` node | Concurrent structural checks (no live Cloud Run URL) |

```bash
bash scripts/validate_cursor_https_pack.sh
```

---

## 6. Operator notes

1. Point Cursor at the Cloud Run HTTPS URL only after CLOUD-1604 token injection is live.
2. Keep the hosted allowlist at **`autonomy-edge`** (mutators → `-32003`).
3. Cold starts of several seconds are expected with `min-instances=0`; the bridge retries transient failures only.
4. Rotate tokens per CLOUD-1604 runbook; update local Cursor env — never commit the value.
5. Live E2E dress rehearsal (`tools/list` → `query_ast_node` → `run_sast_scan` against production Cloud Run) is **CLOUD-1606**.

---

## 7. Out of scope (this ticket)

- CLOUD-1606 live dress rehearsal / free-tier ops runbook
- Reworking Secret Manager or autonomy-edge allowlist beyond pack needs
- Public unauthenticated MCP
- Replacing AUTONOMY-1501 soak
- Storing DOCKERHUB/GCP/MCP secrets in git
