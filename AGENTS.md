# Agent instructions

Repo rules in `.cursor/rules/` always apply. This file is the Cloud Agent
harbor for facts those rules cannot assume from the Cursor tool list.

## Cursor Cloud specific instructions

Cloud Agents load **repo rules** but **not** repo `.cursor/mcp.json`.
`pack_context` is therefore often missing from the Cursor tool list even when
the **local MCP soak** is already up on this VM.

**Before the first source read**, if `pack_context` is not already in your
tool list, probe once:

```bash
python3 scripts/cursor_local_mcp.py --probe --no-autostart
```

Do not ask the user to check the local soak. Do not re-probe later in the
same session.

- Socket: `.symbotree/mcp.sock` (or `SYMBOTREE_MCP_SOCKET`).
- Token, first non-empty: `SYMBOTREE_RPC_TOKEN`, then `.symbotree/rpc-token`,
  then `$CURSOR_ENV_DIR/mcp.bearer`, then
  `/home/runner/work/_temp/cursor-env/mcp.bearer`.
- If the JSON has `"pack_context": true`, use that daemon for the rest of
  the session (R1–R7). Call tools with:

```bash
python3 scripts/cursor_local_mcp.py --rpc tools/call --no-autostart --params '{"name":"pack_context","arguments":{"paths":["<file>"],"mode":"comprehend"}}'
```

- If the probe fails (`ok` is false, or `pack_context` is false), say once
  that packed context is unavailable and raw-read. Never stall.
- Do not start a second daemon. Do not widen public `autonomy-edge`. Never
  set `SYMBOTREE_ALLOW_TOOLS=all` on a public endpoint.
