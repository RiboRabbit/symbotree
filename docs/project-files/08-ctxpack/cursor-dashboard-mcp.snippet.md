# CTXPACK-1802 — Cursor Dashboard / Desktop MCP Snippet

Ready-to-copy MCP server entry for **local workspace** `symbotreed`
(stdio bridge → loopback HTTP). No tunnel. No new gateway process —
reuse the existing CLI-1102 daemon + AUTONOMY-1502 /
`scripts/cursor_remote_mcp.py` bridge.

## Prerequisites

1. Build/install `symbotreed` (same binary as CLI-1102).
2. Start the local daemon with the **autonomy** allowlist (includes
   `pack_context`; never `SYMBOTREE_ALLOW_TOOLS=all` on public Cloud Run):

```bash
# Export SYMBOTREE_RPC_TOKEN from a local `openssl rand -hex 24` value
# (local only; never commit or paste the token).
symbotreed \
  --listen 127.0.0.1:8741 \
  --allow-tools autonomy \
  --token "$SYMBOTREE_RPC_TOKEN"
```

3. Point Cursor at the bridge (project `.cursor/mcp.json` or dashboard
   stdio MCP). Token via env — never paste into git / chat / PR.

## Dashboard / settings JSON

```json
{
  "mcpServers": {
    "symbotree-local": {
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

Absolute-path variant (dashboard when `${workspaceFolder}` is unavailable):

```json
{
  "mcpServers": {
    "symbotree-local": {
      "command": "python3",
      "args": [
        "/absolute/path/to/symbotree/scripts/cursor_remote_mcp.py",
        "--url",
        "http://127.0.0.1:8741"
      ],
      "env": {
        "SYMBOTREE_RPC_TOKEN": "replace-with-local-rpc-token"
      }
    }
  }
}
```

## Public Cloud Run (unchanged; inspection only)

`pack_context` is **absent** from the public edge (`autonomy-edge`). Do not
point this default-on packing config at
`https://symbotreed-mcp-54204228771.us-central1.run.app`. Edge inspection
configs remain under `docs/project-files/06-cloud-hosted/`.

| Surface | Allowlist | `pack_context` |
|---------|-----------|----------------|
| Local / private (`127.0.0.1:8741`, autonomy) | autonomy | yes |
| Public Cloud Run | autonomy-edge | **no** |

Secret id (edge): `symbotree-mcp-rpc-token` → `SYMBOTREE_RPC_TOKEN`.
