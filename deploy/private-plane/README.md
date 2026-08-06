# Private Cursor MCP control plane (SELFOPT-1701..1704)

Operator helpers for reaching a **private** `symbotreed --listen` host from
Cursor Web / Desktop, with a documented workspace source mount for heal /
bootstrap fixtures and first-party crates, CLI gap-bridge playbook, and one
full Cursor self-heal iteration prompt pack. Public Cloud Run remains
`autonomy-edge` — do not widen its allowlist or ship the full tree on the
edge image.

| Path | Role |
|------|------|
| [`ssh_tunnel.example.sh`](./ssh_tunnel.example.sh) | GCE `gcloud compute ssh -L` or plain `ssh -L` to `127.0.0.1:8741` |
| [`symbotreed.service.in`](./symbotreed.service.in) | TINF-3202 systemd unit template for sticky GCE host (`--allow-tools all`, gated) |
| [`source-mount.manifest.json`](./source-mount.manifest.json) | SELFOPT-1702 path contracts (heal + crate probes) |
| [`mcp-gap-bridge.manifest.json`](./mcp-gap-bridge.manifest.json) | SELFOPT-1703 CLI gap-bridge contracts |
| [`full-heal-iteration.manifest.json`](./full-heal-iteration.manifest.json) | SELFOPT-1704 one-iteration MCP loop contracts |
| `../../scripts/bootstrap_sticky_private_plane_host.sh` | TINF-3202 one-time sticky host bootstrap (Rust, bpftime, systemd, Tailscale) |
| `../../scripts/validate_sticky_host_bootstrap.sh` | TINF-3202 structural validation (no GCE required) |
| `../../scripts/start_private_mcp_plane.sh` | Start private plane (`autonomy` default; gated `all`) |
| `../../scripts/prepare_private_plane_source_mount.sh` | Verify workspace mount + write `source-mount.json` |
| `../../scripts/smoke_source_mount.py` | Dry-run / optional live `query_ast_node` + `run_sast_scan` |
| `../../scripts/smoke_full_heal_iteration.py` | Dry-run / optional CLI rehearsal for one heal iteration |
| `../../scripts/run_full_heal_iteration.sh` | Scripted ingest → dry-run → apply sandbox path |
| `../../docs/project-files/07-selfopt/SELFOPT-1701-private-cursor-mcp-plane.md` | Private plane runbook + Cursor Web split-args contract |
| `../../docs/project-files/07-selfopt/SELFOPT-1702-platform-source-mount.md` | Source mount + fixture pack layout (GCE / local / soak) |
| `../../docs/project-files/07-selfopt/SELFOPT-1703-mcp-gap-bridge.md` | CLI gap bridge playbook |
| `../../docs/project-files/07-selfopt/SELFOPT-1704-one-full-cursor-self-heal-iteration.md` | One full Cursor self-heal iteration |
| `../../docs/project-files/07-selfopt/SELFOPT-1704-agent-prompt-pack.md` | Ready-to-copy agent prompt pack |
| `../../docs/project-files/09-tinf/TINF-3202-sticky-host-bootstrap.md` | Sticky GCE first-boot bootstrap (TINF-3202) |

Cloud Run deploy skeletons stay under [`../cloud-run/`](../cloud-run/) and
must keep `SYMBOTREE_ALLOW_TOOLS=autonomy-edge`.
