# Private Cursor MCP control plane (SELFOPT-1701)

Operator helpers for reaching a **private** `symbotreed --listen` host from
Cursor Web / Desktop. Public Cloud Run remains `autonomy-edge` — do not widen
its allowlist here.

| Path | Role |
|------|------|
| [`ssh_tunnel.example.sh`](./ssh_tunnel.example.sh) | GCE `gcloud compute ssh -L` or plain `ssh -L` to `127.0.0.1:8741` |
| `../../scripts/start_private_mcp_plane.sh` | Start private plane (`autonomy` default; gated `all`) |
| `../../docs/project-files/07-selfopt/SELFOPT-1701-private-cursor-mcp-plane.md` | Full runbook + Cursor Web split-args contract |

Cloud Run deploy skeletons stay under [`../cloud-run/`](../cloud-run/) and
must keep `SYMBOTREE_ALLOW_TOOLS=autonomy-edge`.
