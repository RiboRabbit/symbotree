# TINF-3206 | cursor-env GitHub Action (no Cursor VM credits)

**Status:** Implemented  
**Plane:** private (Tailscale + My Machines worker). Never public Cloud Run.

## What this is

A **dispatch-only** workflow that turns a GitHub-hosted runner into the
combined execution environment.

| Copy | Path | Worker name |
| --- | --- | --- |
| Product repo (runnable after this PR merges) | `.github/workflows/cursor-env.yml` | `gha-symbotree` |
| Infra drop-in for **tinf** (TINF-2500 home) | `docs/project-files/09-tinf/cursor-env.yml` → copy to tinf `.github/workflows/cursor-env.yml` | `gha-cursor-env` |

| Old surface | What this job does instead |
| --- | --- |
| Cursor Cloud VM | **Does not start.** You pay GHA minutes, not Cursor VM credits. |
| tinf `n1.yml` | Builds any `ref`, starts `symbotreed` on the Tailscale IP, full private catalog |
| basic-test RDP | XFCE + xrdp, port 3389 on `tailscale0` only |
| Cursor web / Take control | `agent worker --computer-use --share-desktop --name gha-symbotree` so [cursor.com/agents](https://cursor.com/agents) runs **on this runner** |

Product PR/push CI is untouched. This workflow has **no** `push` / `pull_request` trigger.

## How to run it

1. Repo **Settings → Secrets and variables → Actions**. Add:

   | Secret | Required | What |
   | --- | --- | --- |
   | `CURSOR_API_KEY` | yes | Personal user API key (Cursor Dashboard → API Keys). Service-account keys cannot start My Machines workers. |
   | `MCP_BEARER_TOKEN` | yes | Shared by the daemon and your laptop MCP client |
   | `TAILSCALE_AUTH_KEY` | no | If unset, approve the Tailscale URL in the job log (n1-style) |
   | `RDP_PASSWORD` | no | If unset, the job generates one and writes it to the job summary |
   | `SOURCE_FETCH_TOKEN` | only for another `owner/name` | PAT to checkout a different source repo |

2. **Actions → cursor-env → Run workflow**
   - `ref`: any branch / tag / SHA (default `main`)
   - `hold_minutes`: 1..360 (default 360)
   - `bootstrap_bpftime`: leave false unless you need live probes

3. Open the run → **Summary**. Wait until "cursor-env session ready".

## How to use it (Cursor web)

1. https://cursor.com/agents
2. In the environment / machine picker, choose **gha-symbotree** (My Machines).
3. Send a task. **Take control** / desktop share is the worker desktop.
4. From Slack/GitHub: `worker=gha-symbotree`

Do **not** start a Cursor Cloud (billed VM) agent for this. If the picker
defaults to Cloud, switch it to the self-hosted machine.

## Laptop Cursor MCP

```bash
export SYMBOTREE_PRIVATE_PLANE_URL=http://<TS_IP>:8741
export SYMBOTREE_RPC_TOKEN=<MCP_BEARER_TOKEN>
export SYMBOTREE_WORKSPACE_SESSION=gha-<run_id>
# then .cursor/mcp.json → symbotree-private-plane
```

Use the stdio bridge (`scripts/cursor_remote_mcp.py`). Bare HTTP MCP will not
stage agent bytes (CLOUD-1609).

## RDP

`mstsc` / any RDP client → Tailscale IPv4, port 3389, user `rdp`. Password is
the secret or the ephemeral value in the job summary. Not reachable from the
public internet.

## Build another version

Re-dispatch with a different `ref`. Single-flight: a new run cancels the old
one (`concurrency: cursor-env-session`).

## Troubleshooting

`Create RDP user` / `install: cannot change owner … /home/rdp/.config/autostart`:
the runner user cannot write `/home/rdp`. The directory create must be
`sudo install -d -o rdp -g rdp`. Seen on tinf run
[33815464822](https://github.com/RiboRabbit/tinf/actions/runs/33815464822).

## Hard denies

- No `SYMBOTREE_ALLOW_TOOLS=all` on public Cloud Run
- No `push` / `pull_request` trigger on this workflow
- No Android RE tools from basic-test
- tinf `n1.yml` remains the cold private-plane escape hatch
  (if you pasted this drop-in *over* `n1.yml`, keep a copy of the old hatch)
