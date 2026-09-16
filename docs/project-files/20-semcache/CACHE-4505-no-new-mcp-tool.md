# CACHE-4505 | no_new_mcp_tool

**Status:** chartered (**parked**) — blocked on 4502  
**Epic:** CACHE-4500  
**Catechism name:** `no_new_mcp_tool`  
**mcp_tools_new:** 0

---

## Aim

Do not add `retrieve_completion` / `replay_cache`. A hit replays intents on the existing `execute_ast_surgery` / decode path (`dry_run` first). Public `autonomy-edge` cannot serve completions. Allowlist greps stay red on those names.
