# CLOUD-1608 | Co-locate `symbotreed` + local FS identity DoD

**Type:** Implementation ticket (Phase 1 of E4 / Option A)  
**Status:** Implemented  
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
| 3 | Env install builds/ships `symbotreed` so locate never fails cold | Done (`scripts/ensure_symbotreed.sh` + env install doc; propose via dashboard) |
| 4 | Smoke: agent-written file packed with `fs_identity=local` | Done (`--cold-path` / live smoke) |
| 5 | No `AUTONOMY_EDGE_TOOLS` widen / no public `pack_context` | Invariant |

## 3. Env install (operator)

See [`CLOUD-1608-environment-install.md`](./CLOUD-1608-environment-install.md).

Personal / team Cursor environments should set **install** to:

```bash
bash scripts/cursor_cloud_install.sh
```

and **start** to:

```bash
bash scripts/cursor_cloud_start.sh
```

Start bakes `.symbotree/mcp.sock` (AGENT-3734). Do **not** leave start empty
(Cloud Agents never load the stdio MCP config). Do **not** commit
`.cursor/environment.json` (overrides personal/team env — CTXPACK-1802).

Locate order after install:

1. `.symbotree/bin/symbotreed`
2. `target/release` / `target/debug`
3. `PATH`
4. `cargo run` fallback (only when cargo exists and no binary)

## 4. Operator routing (until CLOUD-1609)

| Need | Use |
|------|-----|
| Pack / heal / closed-loop vs agent `/workspace` | `symbotree-local` (`fs_identity=local`) |
| Live bpftime / sticky probes | Remote private plane (`fs_identity=plane_split`) + committed fixtures |
| Public Cloud Run | `autonomy-edge` only — never FS bridge |

## 5. Out of scope

- CLOUD-1609 session FS-RPC (**next** after 1610)  
- E1 / E5 weight learning / attending clinic  

CLOUD-1610 PLATOPT refuse-on-split is **implemented** (policy pays off once identity is stamped).

## 6. Evidence

See `CLOUD-1608-colocate-evidence.json` and:

```bash
python3 scripts/smoke_cloud_1608_local_fs_identity.py --cold-path --json
```
