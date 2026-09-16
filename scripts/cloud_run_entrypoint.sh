#!/usr/bin/env bash
# CLOUD-1603 / CLOUD-1604 — Cloud Run entrypoint for the hosted Cursor MCP edge.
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
# Auth (CLOUD-1604 / ADR D7/D8):
#   Inject SYMBOTREE_RPC_TOKEN (or SYMBOTREE_RPC_TOKEN_FILE) from Secret Manager
#   at deploy time. This script never embeds credentials.
#
# Allowlist (CLOUD-1604 / ADR D6):
#   Defaults to autonomy-edge on the hosted public edge (mutators + closed-loop
#   apply denied with JSON-RPC -32003). Soak may still use autonomy privately.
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

# Hosted public edge defaults to autonomy-edge (CLOUD-1604 / ADR D6).
# Operators may override via SYMBOTREE_ALLOW_TOOLS, but must not set the
# public URL to the unrestricted allowlist token. KERNEL-4203: the
# public-edge artifact compiles apply out — even that unrestricted token
# cannot enable execute_ast_surgery.
export SYMBOTREE_ALLOW_TOOLS="${SYMBOTREE_ALLOW_TOOLS:-autonomy-edge}"

# Prefer env token when present (Secret Manager → env injection). Auto-generate
# is allowed for local smoke only; production Cloud Run must inject
# SYMBOTREE_RPC_TOKEN from Secret Manager (never commit values).
if [[ -z "${SYMBOTREE_RPC_TOKEN:-}" && -z "${SYMBOTREE_RPC_TOKEN_FILE:-}" ]]; then
  echo "cloud_run_entrypoint: warning: SYMBOTREE_RPC_TOKEN unset; daemon may auto-generate a token (not for production)" >&2
fi

exec symbotreed \
  --listen "${SYMBOTREE_LISTEN}" \
  --socket "${SYMBOTREE_SOCK}" \
  --allow-tools "${SYMBOTREE_ALLOW_TOOLS}" \
  "$@"
