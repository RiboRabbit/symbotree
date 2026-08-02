#!/usr/bin/env bash
# CLOUD-1603 — Cloud Run entrypoint for the hosted Cursor MCP edge.
#
# Starts symbotreed listening on 0.0.0.0:$PORT (Cloud Run contract) with the
# AUTONOMY-1502 remote MCP surfaces:
#   GET  /health     — unauthenticated liveness
#   GET  /mcp/tools  — Bearer / X-Symbotree-Token required
#   POST /rpc        — Bearer / X-Symbotree-Token required
#
# Precedence for bind address:
#   1) explicit SYMBOTREE_LISTEN (operator override)
#   2) PORT → 0.0.0.0:$PORT (Cloud Run default path)
#
# Secrets (SYMBOTREE_RPC_TOKEN / token file) are injected at runtime
# (CLOUD-1604 Secret Manager). This script never embeds credentials.
#
# Usage (image command override):
#   docker run --rm -e PORT=8080 -e SYMBOTREE_RPC_TOKEN=... \
#     --entrypoint cloud_run_entrypoint.sh ghcr.io/<owner>/symbotree:<tag>
set -euo pipefail

PORT="${PORT:-8080}"
if ! [[ "${PORT}" =~ ^[1-9][0-9]{0,4}$ ]] || (( PORT > 65535 )); then
  echo "cloud_run_entrypoint: invalid PORT='${PORT}' (expected 1-65535)" >&2
  exit 1
fi

if [[ -z "${SYMBOTREE_LISTEN:-}" ]]; then
  export SYMBOTREE_LISTEN="0.0.0.0:${PORT}"
fi

# Cloud Run containers are non-root; keep the UNIX socket on a writable path.
# The hosted edge is TCP; the socket remains for local-sidecar compatibility.
export SYMBOTREE_SOCK="${SYMBOTREE_SOCK:-/tmp/symbotree.sock}"

# Remote listen defaults to autonomy allowlist when unset (AUTONOMY-1502).
# CLOUD-1604 will tighten to autonomy-edge; do not invent new presets here.
export SYMBOTREE_ALLOW_TOOLS="${SYMBOTREE_ALLOW_TOOLS:-autonomy}"

# Prefer env token when present. Auto-generate is allowed for local smoke only;
# production Cloud Run must inject SYMBOTREE_RPC_TOKEN (CLOUD-1604).
if [[ -z "${SYMBOTREE_RPC_TOKEN:-}" && -z "${SYMBOTREE_RPC_TOKEN_FILE:-}" ]]; then
  echo "cloud_run_entrypoint: warning: SYMBOTREE_RPC_TOKEN unset; daemon may auto-generate a token (not for production)" >&2
fi

exec symbotreed \
  --listen "${SYMBOTREE_LISTEN}" \
  --socket "${SYMBOTREE_SOCK}" \
  --allow-tools "${SYMBOTREE_ALLOW_TOOLS}" \
  "$@"
