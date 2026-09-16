#!/usr/bin/env bash
# Per-boot Cursor Cloud start: rebuild `symbotreed` when HEAD moved, then
# bring the UNIX MCP soak up so Cloud Agents have pack_context without
# repo `.cursor/mcp.json` (AGENT-3734).
#
# Environment builds do not rerun `install` on a feature-branch boot, so a
# SHA-stale snapshot binary would serve the wrong daemon. This script is
# incremental (`cargo` reuse of `target/`) and a no-op when the stamp matches.
#
# Cloud Agents load repo rules but not the stdio MCP config, so start must
# listen on `.symbotree/mcp.sock` (or `$SYMBOTREE_MCP_SOCKET`) itself.
# Idempotent if the sock is already live: does not start a second daemon.
# Does not keep a foreground process. Token stays in a file the daemon
# already reads. Never put the bearer in the model prompt.
#
# Dashboard / propose-environment-json:
#   start: bash scripts/cursor_cloud_start.sh
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "${ROOT}"

bash "${ROOT}/scripts/ensure_symbotreed.sh"
bash "${ROOT}/scripts/ensure_symbotreed.sh" --check
python3 "${ROOT}/scripts/cursor_local_mcp.py" --ensure-soak
echo "cursor_cloud_start OK"
