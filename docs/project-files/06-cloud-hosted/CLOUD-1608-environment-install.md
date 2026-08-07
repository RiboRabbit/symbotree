# CLOUD-1608 | Cursor environment install (Option A co-locate)

**Do not** commit a repo-level `.cursor/environment.json` — it overrides
personal/team Cursor environments (CTXPACK-1802). Put this snippet in the
**saved personal or team environment** install command (dashboard or
`propose-environment-json`).

## Install (idempotent)

```bash
bash scripts/ensure_symbotreed.sh
```

What it does:

1. Reuses `target/release|debug/symbotreed` or `PATH` when present
2. Otherwise `cargo build --release -p symbotree-daemon --bin symbotreed`
3. Installs to `.symbotree/bin/symbotreed` (and `/usr/local/bin` when writable)

`scripts/cursor_local_mcp.py` locates `.symbotree/bin/symbotreed` first, so cold
agents that ran install never fall through to a surprise `cargo run` build on
the first MCP tool call.

## Start

Leave **start** empty. The stdio bridge (`symbotree-local`) autostarts
`symbotreed` against `/workspace` and forces `SYMBOTREE_FS_IDENTITY=local`.

## One-shot cold path (no env image yet)

On a VM that has cargo but no binary:

```bash
bash scripts/ensure_symbotreed.sh
python3 scripts/smoke_cloud_1608_local_fs_identity.py --cold-path --json
```

Expect `fs_identity=local` on the agent-written fixture.

## Hard denies

- No `SYMBOTREE_ALLOW_TOOLS=all` on public Cloud Run
- No pretend-local-on-remote / no sticky auto-pull of dirty `/workspace`
