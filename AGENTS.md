# Agent instructions

Repo rules in `.cursor/rules/` always apply. This file is the Cloud Agent
harbor for facts those rules cannot assume from the Cursor tool list.

## Cursor Cloud specific instructions

Cloud Agents load **repo rules** but **not** repo `.cursor/mcp.json`.
Environment **start** (`scripts/cursor_cloud_start.sh`) bakes the local MCP
soak **before** agent handoff: `.symbotree/mcp.sock` (or `SYMBOTREE_MCP_SOCKET`)
is already listening with `pack_context`.

If `pack_context` is already in the Cursor tool list, use it (R1–R7). Else
call the **already-up** soak:

```bash
python3 scripts/cursor_local_mcp.py --rpc tools/call --no-autostart --params '{"name":"pack_context","arguments":{"paths":["<file>"],"mode":"comprehend"}}'
```

Do not autostart from this prompt. Do not start a second daemon. Probe
(`python3 scripts/cursor_local_mcp.py --probe --no-autostart`) is fail-closed
fallback only if the sock is down; it is not the session ritual. If the soak
is unavailable, say once that packed context is unavailable and raw-read.
Never stall. Never ask the user to check the soak.

- Socket: `.symbotree/mcp.sock` (or `SYMBOTREE_MCP_SOCKET`).
- Token, first non-empty: `SYMBOTREE_RPC_TOKEN`, then `.symbotree/rpc-token`,
  then `$CURSOR_ENV_DIR/mcp.bearer`, then
  `/home/runner/work/_temp/cursor-env/mcp.bearer`. Never put the bearer in the
  model prompt.
- Do not widen public `autonomy-edge`. Never set `SYMBOTREE_ALLOW_TOOLS=all`
  on a public endpoint.
