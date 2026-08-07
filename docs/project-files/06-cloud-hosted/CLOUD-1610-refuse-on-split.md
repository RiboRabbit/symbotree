# CLOUD-1610 | PLATOPT refuse-on-split (`fs_identity` policy)

**Type:** Implementation ticket (Phase 2 of E4)  
**Status:** Implemented  
**Epic:** CLOUD-1600 E4 / WORLD ultimate epoch E4  
**Priority:** 143  
**Depends on:** CLOUD-1607, CLOUD-1608  

---

## 1. Intent

Consume the CLOUD-1607 `fs_identity` stamp in the PLATOPT-3205 blast-radius
governor: **refuse apply / closed-loop promote** when a campaign needs
agent-local or session bytes and MCP identity is `plane_split` or missing.

No pretend-local-on-remote. No CLOUD-1609 session RPC. Edge unchanged.

## 2. DoD

| # | Criterion | Status |
|---|-----------|--------|
| 1 | `.symbotree/platopt-policy.json` carries `fs_identity` block + hard denies | Done |
| 2 | `evaluate_apply` / `run_closed_loop_preflight` refuse `plane_split` + missing when `requires_local_or_session_bytes` (default true) | Done |
| 3 | `local` and `session` allowed; remote+fixtures may set `requires_local_or_session_bytes=false` | Done |
| 4 | Campaign / heal evidence records `fs_identity` + `plane_root_redacted` via `record_fs_identity_evidence` | Done |
| 5 | Tests + `validate_platopt_policy.sh` + `validate_cloud_1607_fs_identity.sh` green | Done |
| 6 | Catalog: CLOUD-1610 implemented; `next_open(28)` → CLOUD-1609 | Done |
| 7 | No `AUTONOMY_EDGE_TOOLS` widen / no public `ALLOW_TOOLS=all` | Invariant |

## 3. Policy surface

```json
"fs_identity": {
  "allowed_for_local_bytes_apply": ["local", "session"],
  "refuse_identities": ["plane_split"],
  "missing_is_refuse": true,
  "default_requires_local_or_session_bytes": true
}
```

Hard denies: `fs_identity_plane_split_apply`, `fs_identity_missing_apply`.

Loader: `python/symbotree_orchestrator/symbotree_orchestrator/platopt_policy.py`

## 4. Operator usage

```python
from symbotree_orchestrator.platopt_policy import (
    evaluate_apply,
    load_platopt_policy,
    record_fs_identity_evidence,
    run_closed_loop_preflight,
)

policy = load_platopt_policy(root)
# Pass fs_identity from MCP reply (or mcp_reply=...).
result = run_closed_loop_preflight(
    root,
    files=[...],
    intents=[...],
    components=["parser"],
    classification="bug_fix",
    fs_identity=mcp_reply["fs_identity"],  # must be local|session for agent bytes
)
assert result["allowed"], result["detail"]

evidence = record_fs_identity_evidence({"ticket": "..."}, mcp_reply=mcp_reply)
```

Remote plane + committed fixtures only:

```python
run_closed_loop_preflight(..., fs_identity="plane_split",
                          requires_local_or_session_bytes=False)
```

## 5. Out of scope (at land; closed later by CLOUD-1609)

- ~~CLOUD-1609 workspace FS session RPC~~ → implemented  
- E1 / E5 weight learning / attending clinic  
- Widening public Cloud Run `autonomy-edge`  

## 6. Evidence

See `CLOUD-1610-refuse-on-split-evidence.json`.

```bash
bash scripts/validate_platopt_policy.sh
bash scripts/validate_cloud_1607_fs_identity.sh
```
