# CLOUD-1608 | Cursor environment install (Option A co-locate)

**Do not** commit a repo-level `.cursor/environment.json` — it overrides
personal/team Cursor environments (CTXPACK-1802). Put these snippets in the
**saved personal or team environment** (dashboard or `propose-environment-json`).

This is the combined Cloud Agent recipe. It folds **tinf** compile/build
(`n1.yml` rust + daemon) into this VM and substitutes **basic-test**'s
GHA XFCE+xrdp+Tailscale desktop with Cursor web/desktop **remote control**
of the same agent VM.

## Install (idempotent)

```bash
bash scripts/cursor_cloud_install.sh
```

What it does:

1. Installs missing compile packages (`libssl-dev`, `cmake`, `pkg-config`, …)
2. Runs `scripts/bootstrap.sh` (grammars; bpftime only if
   `SYMBOTREE_BOOTSTRAP_BPFTIME=1`)
3. Calls `scripts/ensure_symbotreed.sh` — `cargo build --release` when the
   SHA stamp (`.symbotree/bin/symbotreed.srcsha`) does not match `git HEAD`
4. Installs to `.symbotree/bin/symbotreed` (and `/usr/local/bin` when writable)

`scripts/cursor_local_mcp.py` locates `.symbotree/bin/symbotreed` first, so cold
agents that ran install never fall through to a surprise `cargo run` build on
the first MCP tool call.

## Start

```bash
bash scripts/cursor_cloud_start.sh
```

Environment builds do not rerun install on a feature-branch boot. Start
re-runs `ensure_symbotreed.sh` so any checked-out ref gets a matching daemon
(incremental `cargo`; no-op when the stamp matches), then **bakes the UNIX
MCP soak** (`python3 scripts/cursor_local_mcp.py --ensure-soak`) so
`.symbotree/mcp.sock` is listening with `pack_context` **before** agent
handoff (AGENT-3734). Cloud Agents load repo rules but not
`.cursor/mcp.json`, so the stdio bridge never autostarts for them. Start is
idempotent if the sock is already live (one daemon). Token stays in a file
the daemon already reads. Do not autostart from the model prompt.

## Prefer GHA if you do not want Cursor VM credits

Dispatch **Actions → cursor-env** (`.github/workflows/cursor-env.yml`).
That runner is the combined tinf + basic-test harbor: any `ref`, local
`symbotreed`, Tailscale MCP, xrdp, and a Cursor **My Machines** worker
named `gha-symbotree`. Cursor web talks to that runner, not a billed
Cloud VM. Runbook: `docs/project-files/09-tinf/TINF-3206-cursor-env-gha.md`.

## Remote control on a Cloud Agent VM (uses Cursor credits)

On a running Cloud Agent: **Take control**. Same VM as the agent and
`symbotree-local` MCP. Skip this path when you are saving Cursor VM credits.

## One-shot cold path (no env image yet)

On a VM that has cargo but no binary:

```bash
bash scripts/cursor_cloud_install.sh
python3 scripts/smoke_cloud_1608_local_fs_identity.py --cold-path --json
```

Expect `fs_identity=local` on the agent-written fixture.

## Hard denies

- No `SYMBOTREE_ALLOW_TOOLS=all` on public Cloud Run
- No pretend-local-on-remote / no sticky auto-pull of dirty `/workspace`
- No repo-level `.cursor/environment.json`
- No GHA hold loop / Tailscale RDP on the Cloud Agent
