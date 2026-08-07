# CLOUD-1608 | Co-locate `symbotreed` + local FS identity DoD

**Type:** Implementation ticket (Phase 1 of E4 / Option A)  
**Status:** Partial  
**Epic:** CLOUD-1600 E4 / WORLD ultimate epoch E4  
**Priority:** 142  
**Depends on:** CLOUD-1607  

---

## 1. Intent

Make Option A real on Cloud Agents: a co-located `symbotreed` always available
against `/workspace`, so `pack_context` / heal / closed-loop hash **agent**
bytes and stamp `fs_identity=local`.

## 2. DoD

| # | Criterion | Status |
|---|-----------|--------|
| 1 | `scripts/cursor_local_mcp.py` autostart forces `SYMBOTREE_FS_IDENTITY=local` + workspace env | Done (with 1607) |
| 2 | `.cursor/mcp.json` ships `symbotree-local` stdio bridge | Done (CTXPACK-1802) |
| 3 | Env install builds/ships `symbotreed` so locate never fails cold | Open (personal env; propose install snippet) |
| 4 | Smoke: agent-written file packed with `fs_identity=local` | Scaffolded (`scripts/smoke_cloud_1608_local_fs_identity.sh`) |
| 5 | No `AUTONOMY_EDGE_TOOLS` widen / no public `pack_context` | Invariant |

## 3. Env install snippet (operator)

Personal / team Cursor environments should include in install:

```bash
cargo build --release -p symbotree-daemon --bin symbotreed
# optional: install to PATH
install -m 755 target/release/symbotreed /usr/local/bin/symbotreed
```

Until the env image always ships the binary, agents may build once per VM
(`cargo build -p symbotree-daemon --bin symbotreed`) before first local MCP use.

## 4. Operator routing (until CLOUD-1609)

| Need | Use |
|------|-----|
| Pack / heal / closed-loop vs agent `/workspace` | `symbotree-local` (`fs_identity=local`) |
| Live bpftime / sticky probes | Remote private plane (`fs_identity=plane_split`) + committed fixtures |
| Public Cloud Run | `autonomy-edge` only — never FS bridge |

## 5. Out of scope

- CLOUD-1609 session FS-RPC  
- CLOUD-1610 PLATOPT refuse-on-split  
- E1 / E5 weight learning / attending clinic  

## 6. Evidence

See `CLOUD-1607-fs-identity-evidence.json` (shared E4 evidence) and smoke script
output when run locally.
