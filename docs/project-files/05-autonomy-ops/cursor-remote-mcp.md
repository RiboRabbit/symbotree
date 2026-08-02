# AUTONOMY-1502 — Cursor-Reachable Remote MCP/API Gateway

Expose the CLI-1102 `symbotreed` MCP tool surface beyond the local UNIX socket
so Cursor (and other agents) can call Symbotree against an Actions soak
deployment.

## Surface

| Path | Auth | Purpose |
|------|------|---------|
| `GET /health` | none (liveness only) | Soak probe + gateway metadata |
| `GET /mcp/tools` | Bearer required | Filtered tool catalog |
| `POST /rpc` (also `/`) | Bearer required | JSON-RPC / MCP methods |

**Unauthenticated public exposure is refused.** Missing or invalid tokens
return HTTP `401` with JSON-RPC error code `-32001`.

## Start the remote gateway

```bash
# Alongside the soak UNIX socket (AUTONOMY-1501):
symbotreed \
  --socket "$SOAK_ARTIFACT_DIR/symbotree.sock" \
  --listen 0.0.0.0:8741 \
  --token-file "$SOAK_ARTIFACT_DIR/rpc.token" \
  --allow-tools autonomy
```

Environment equivalents:

- `SYMBOTREE_LISTEN=0.0.0.0:8741`
- `SYMBOTREE_RPC_TOKEN` / `SYMBOTREE_RPC_TOKEN_FILE`
- `SYMBOTREE_ALLOW_TOOLS=autonomy` (default when `--listen` is set)

`scripts/soak_runtime.sh` enables `--listen 127.0.0.1:8741` with the autonomy
allowlist so the soak deployment is Cursor-reachable on the runner host.

## Least-privilege autonomy allowlist

When `--listen` is set and `--allow-tools` is omitted, the daemon defaults to
the **autonomy** preset (analysis + queue + closed-loop sandbox promote):

- `query_ast_node`
- `run_sast_scan`
- `list_probe_targets`
- `list_stale_objects`
- `list_telemetry_events`
- `drain_probe_telemetry`
- `list_heal_queue` / `ingest_heal_queue` (AUTONOMY-1504; queue JSON only)
- `run_closed_loop` / `list_promote_status` (AUTONOMY-1506; dry-run default;
  apply writes sandbox PR artifacts only — never force-pushes `main`)

Mutating tools (`execute_ast_surgery`, probe attach/detach, USDT inject) are
hidden from `tools/list` and rejected on call with JSON-RPC `-32003`.

Widen only with an explicit grant, e.g. `--allow-tools all` or a CSV list.

## Cursor MCP configuration

Cursor speaks MCP over stdio. Use the stdio bridge that forwards to the
authenticated remote HTTP(S) gateway:

Copy [`cursor-mcp.json.example`](./cursor-mcp.json.example) into your Cursor
MCP settings (or merge the `mcpServers` block), then set:

- `SOAK_HOST` / URL to the soak runner (or tunnel) address
- `SYMBOTREE_RPC_TOKEN` to the soak token (`rpc.token` artifact)

Minimal snippet (Actions soak — HTTP):

```json
{
  "mcpServers": {
    "symbotree-soak": {
      "command": "python3",
      "args": [
        "/absolute/path/to/symbotree/scripts/cursor_remote_mcp.py",
        "--url",
        "http://SOAK_HOST:8741"
      ],
      "env": {
        "SYMBOTREE_RPC_TOKEN": "<token from soak rpc.token>"
      }
    }
  }
}
```

### Hosted Cloud Run (HTTPS) — CLOUD-1605

For the Google Cloud Run edge, point the same bridge at an `https://` URL.
See [`../06-cloud-hosted/CLOUD-1605-cursor-https-pack.md`](../06-cloud-hosted/CLOUD-1605-cursor-https-pack.md)
and [`../06-cloud-hosted/cursor-mcp-cloud-run.json.example`](../06-cloud-hosted/cursor-mcp-cloud-run.json.example).

The bridge uses TLS, does **not** retry HTTP `401` (bad/missing Bearer), and
retries cold-start / scale-to-zero failures (connect timeouts + HTTP
502/503/504). Local smoke without a live deploy:

```bash
python3 scripts/smoke_cursor_https_mcp.py --mock
```

### Private Cursor MCP control plane — SELFOPT-1701

For platform self-optimize / heal, Cursor Web must target a **private**
`symbotreed --listen` host with `--allow-tools autonomy` (operator-gated
`all` only on private hosts). Public Cloud Run stays `autonomy-edge`.

See [`../07-selfopt/SELFOPT-1701-private-cursor-mcp-plane.md`](../07-selfopt/SELFOPT-1701-private-cursor-mcp-plane.md)
and [`../07-selfopt/cursor-mcp-private-plane.json.example`](../07-selfopt/cursor-mcp-private-plane.json.example).

Cursor Web **Command** transport args must be **split argv**
(`scripts/cursor_remote_mcp.py`, `--url`, `http://HOST:8741`) with
`SYMBOTREE_RPC_TOKEN` in env only. Structural dry-run:

```bash
python3 scripts/smoke_private_mcp_plane.py --dry-run
bash scripts/validate_private_mcp_plane.sh
```

### DoD smoke from Cursor

1. Connect the `symbotree-soak` MCP server.
2. List tools — expect `query_ast_node` and `run_sast_scan` (not surgery/attach).
3. Call `query_ast_node` with a soak-visible source path.
4. Call `run_sast_scan` (read-only analysis) on the same path.

CLI equivalent (mocked remote client):

```bash
python3 scripts/agent_remote_mcp_client.py \
  --url http://127.0.0.1:8741 \
  --token "$SYMBOTREE_RPC_TOKEN" \
  --query samples/hello/hello.py
```

## Auth headers

Present either:

- `Authorization: Bearer <token>`
- `X-Symbotree-Token: <token>`

Tokens are compared via constant-time domain-separated digests (CLI-1102).

## Closed-loop promote (AUTONOMY-1506)

See [`closed-loop-promote.md`](./closed-loop-promote.md) for the dress
rehearsal: Cursor drives analyze → queue → heal via this gateway, then
`run_closed_loop` promotes through branch/PR/CI only (dry-run plan or apply
sandbox; rollback on regression; never silent `main` mutation).

## Out of scope

- Public unauthenticated exposure
- Unattended force-push to `main`
- Disabling Z3/BMC/decoder gates

See also: `symbotree architect-inventory` (AUTONOMY-1503) for the
machine-readable capability + risk inventory over first-party crates.
