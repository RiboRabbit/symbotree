# AGENT-3734 | cloud_agent_pack_harbor

**Status:** pending  
**Epic:** AGENT-3730  
**mcp_tools_new:** 0  
**Depends on:** AGENT-3730

---

## Aim

Cloud Agents load repo rules but not `.cursor/mcp.json`. Packing only works if `.symbotree/mcp.sock` is already up. Smallest contract: environment start/image bakes the local soak **before** agent handoff. Token stays in a file the daemon reads (`SYMBOTREE_RPC_TOKEN` / `.symbotree/rpc-token`). Never put the bearer in the model prompt. Do not start a second daemon. Do not put `pack_context` on public `autonomy-edge`.

## Non-goals

Widening `AUTONOMY_EDGE_TOOLS`; `SYMBOTREE_ALLOW_TOOLS=all` on a public endpoint; a new MCP tool.
