# Private Cursor MCP control plane (SELFOPT-1701 / SELFOPT-1702)

Operator helpers for reaching a **private** `symbotreed --listen` host from
Cursor Web / Desktop, with a documented workspace source mount for heal /
bootstrap fixtures and first-party crates. Public Cloud Run remains
`autonomy-edge` — do not widen its allowlist or ship the full tree on the
edge image.

| Path | Role |
|------|------|
| [`ssh_tunnel.example.sh`](./ssh_tunnel.example.sh) | GCE `gcloud compute ssh -L` or plain `ssh -L` to `127.0.0.1:8741` |
| [`source-mount.manifest.json`](./source-mount.manifest.json) | SELFOPT-1702 path contracts (heal + crate probes) |
| `../../scripts/start_private_mcp_plane.sh` | Start private plane (`autonomy` default; gated `all`) |
| `../../scripts/prepare_private_plane_source_mount.sh` | Verify workspace mount + write `source-mount.json` |
| `../../scripts/smoke_source_mount.py` | Dry-run / optional live `query_ast_node` + `run_sast_scan` |
| `../../docs/project-files/07-selfopt/SELFOPT-1701-private-cursor-mcp-plane.md` | Private plane runbook + Cursor Web split-args contract |
| `../../docs/project-files/07-selfopt/SELFOPT-1702-platform-source-mount.md` | Source mount + fixture pack layout (GCE / local / soak) |

Cloud Run deploy skeletons stay under [`../cloud-run/`](../cloud-run/) and
must keep `SYMBOTREE_ALLOW_TOOLS=autonomy-edge`.
