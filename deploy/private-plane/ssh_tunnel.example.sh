#!/usr/bin/env bash
# SELFOPT-1701 — example SSH tunnel to a private Cursor MCP control plane.
#
# Run the private plane on the remote host first:
#   bash scripts/start_private_mcp_plane.sh --listen 127.0.0.1:8741
#
# Then forward loopback :8741 to your laptop / Cloud Shell / agent host.
# Never print or commit SYMBOTREE_RPC_TOKEN values.
#
# Usage examples (pick one; replace placeholders):
#
#   # gcloud + GCE
#   INSTANCE=symbotree-private ZONE=us-central1-a \
#     bash deploy/private-plane/ssh_tunnel.example.sh
#
#   # plain ssh
#   SSH_TARGET=user@bastion.example.com \
#     bash deploy/private-plane/ssh_tunnel.example.sh
#
set -euo pipefail

LOCAL_PORT="${LOCAL_PORT:-8741}"
REMOTE_HOST="${REMOTE_HOST:-127.0.0.1}"
REMOTE_PORT="${REMOTE_PORT:-8741}"

if [[ -n "${INSTANCE:-}" ]]; then
  ZONE="${ZONE:?ZONE required with INSTANCE}"
  echo "==> gcloud compute ssh tunnel ${INSTANCE} (${ZONE}) -> localhost:${LOCAL_PORT}"
  exec gcloud compute ssh "${INSTANCE}" \
    --zone="${ZONE}" \
    -- \
    -L "${LOCAL_PORT}:${REMOTE_HOST}:${REMOTE_PORT}" -N
fi

if [[ -n "${SSH_TARGET:-}" ]]; then
  echo "==> ssh tunnel ${SSH_TARGET} -> localhost:${LOCAL_PORT}"
  exec ssh -N -L "${LOCAL_PORT}:${REMOTE_HOST}:${REMOTE_PORT}" "${SSH_TARGET}"
fi

cat <<'EOF' >&2
Set INSTANCE+ZONE (gcloud) or SSH_TARGET (plain ssh).

Examples:
  INSTANCE=my-vm ZONE=us-central1-a bash deploy/private-plane/ssh_tunnel.example.sh
  SSH_TARGET=user@host bash deploy/private-plane/ssh_tunnel.example.sh

After the tunnel is up, Cursor Command MCP:
  args: ["scripts/cursor_remote_mcp.py", "--url", "http://127.0.0.1:8741"]
  env:  SYMBOTREE_RPC_TOKEN=<from remote rpc.token>
EOF
exit 2
