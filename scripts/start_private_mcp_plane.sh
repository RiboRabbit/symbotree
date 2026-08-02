#!/usr/bin/env bash
# SELFOPT-1701 — start a private Cursor MCP control plane.
#
# Reuses AUTONOMY-1502 listen + Bearer auth and AUTONOMY-1501 soak listen
# defaults (127.0.0.1:8741, --allow-tools autonomy). Does NOT touch public
# Cloud Run (autonomy-edge).
#
# Usage:
#   bash scripts/start_private_mcp_plane.sh
#   bash scripts/start_private_mcp_plane.sh --listen 127.0.0.1:8741
#   bash scripts/start_private_mcp_plane.sh --allow-tools all --i-accept-private-all
#   bash scripts/start_private_mcp_plane.sh --print-only   # emit cursor-mcp.json only
#
# Env:
#   SYMBOTREED_BIN, PRIVATE_PLANE_LISTEN, PRIVATE_PLANE_ALLOW_TOOLS,
#   PRIVATE_PLANE_ARTIFACT_DIR, SYMBOTREE_RPC_TOKEN / SYMBOTREE_RPC_TOKEN_FILE
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "${ROOT}"

LISTEN="${PRIVATE_PLANE_LISTEN:-127.0.0.1:8741}"
ALLOW_TOOLS="${PRIVATE_PLANE_ALLOW_TOOLS:-autonomy}"
ARTIFACT_DIR="${PRIVATE_PLANE_ARTIFACT_DIR:-artifacts/private-plane}"
ACCEPT_PRIVATE_ALL=0
PRINT_ONLY=0
FOREGROUND=0
SYMBOTREED_BIN="${SYMBOTREED_BIN:-}"

usage() {
  sed -n '2,20p' "$0" | sed 's/^# \{0,1\}//'
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --listen) LISTEN="$2"; shift 2 ;;
    --allow-tools) ALLOW_TOOLS="$2"; shift 2 ;;
    --artifact-dir) ARTIFACT_DIR="$2"; shift 2 ;;
    --i-accept-private-all) ACCEPT_PRIVATE_ALL=1; shift ;;
    --print-only) PRINT_ONLY=1; shift ;;
    --foreground) FOREGROUND=1; shift ;;
    -h|--help) usage; exit 0 ;;
    *) echo "unknown arg: $1" >&2; usage; exit 2 ;;
  esac
done

if [[ "${ALLOW_TOOLS}" == "all" && "${ACCEPT_PRIVATE_ALL}" -ne 1 ]]; then
  cat <<'EOF' >&2
Refusing --allow-tools all without --i-accept-private-all.

Threat note: 'all' exposes execute_ast_surgery + probe/USDT attach on this
listener. Use only on a private host (prefer loopback + SSH tunnel).
NEVER set SYMBOTREE_ALLOW_TOOLS=all on public Cloud Run (autonomy-edge).
EOF
  exit 2
fi

if [[ "${ALLOW_TOOLS}" == "autonomy-edge" ]]; then
  echo "autonomy-edge is the public Cloud Run preset; private plane defaults to autonomy" >&2
  exit 2
fi

mkdir -p "${ARTIFACT_DIR}"
ARTIFACT_DIR="$(cd "${ARTIFACT_DIR}" && pwd)"
SOCKET="${ARTIFACT_DIR}/symbotree.sock"
TOKEN_FILE="${ARTIFACT_DIR}/rpc.token"
URL_FILE="${ARTIFACT_DIR}/remote_mcp.url"
CURSOR_MCP="${ARTIFACT_DIR}/cursor-mcp.json"
PID_FILE="${ARTIFACT_DIR}/daemon.pid"
DAEMON_LOG="${ARTIFACT_DIR}/daemon.log"
META_FILE="${ARTIFACT_DIR}/private_plane.json"

if [[ -n "${SYMBOTREE_RPC_TOKEN_FILE:-}" && -f "${SYMBOTREE_RPC_TOKEN_FILE}" ]]; then
  TOKEN="$(tr -d '\n' <"${SYMBOTREE_RPC_TOKEN_FILE}")"
elif [[ -n "${SYMBOTREE_RPC_TOKEN:-}" ]]; then
  TOKEN="${SYMBOTREE_RPC_TOKEN}"
elif [[ -f "${TOKEN_FILE}" ]]; then
  TOKEN="$(tr -d '\n' <"${TOKEN_FILE}")"
else
  TOKEN="$(openssl rand -hex 32)"
fi
printf '%s' "${TOKEN}" >"${TOKEN_FILE}"
chmod 600 "${TOKEN_FILE}"

URL="http://${LISTEN}"
printf '%s\n' "${URL}" >"${URL_FILE}"

# Cursor Web / Desktop: Command stdio bridge with SPLIT args (never concatenated).
BRIDGE_SCRIPT="${ROOT}/scripts/cursor_remote_mcp.py"
LISTEN_URL="${URL}" BRIDGE="${BRIDGE_SCRIPT}" python3 - "${CURSOR_MCP}" <<'PY'
import json, os, sys
path = sys.argv[1]
snippet = {
    "mcpServers": {
        "symbotree-private-plane": {
            "command": "python3",
            "args": [
                os.environ["BRIDGE"],
                "--url",
                os.environ["LISTEN_URL"],
            ],
            "env": {
                "SYMBOTREE_RPC_TOKEN": "<from rpc.token — set in Cursor env, do not commit>",
            },
        }
    }
}
with open(path, "w", encoding="utf-8") as fh:
    json.dump(snippet, fh, indent=2)
    fh.write("\n")
PY

python3 - "${META_FILE}" "${LISTEN}" "${ALLOW_TOOLS}" "${URL}" <<'PY'
import json, sys
path, listen, allow, url = sys.argv[1:5]
meta = {
    "ticket": "SELFOPT-1701",
    "listen": listen,
    "allow_tools": allow,
    "url": url,
    "public_cloud_run_allow_tools": "autonomy-edge",
    "never_set_all_on_cloud_run": True,
    "cursor_stdio_args_split": True,
    "required_autonomy_tools": ["ingest_heal_queue", "run_closed_loop"],
}
with open(path, "w", encoding="utf-8") as fh:
    json.dump(meta, fh, indent=2)
    fh.write("\n")
PY

echo "==> private plane url=${URL} allow_tools=${ALLOW_TOOLS}"
echo "==> token file=${TOKEN_FILE} (not printed)"
echo "==> cursor mcp snippet=${CURSOR_MCP}"

# SELFOPT-1702: verify workspace source mount when prepare script is present.
# Non-fatal if prepare is absent on older checkouts; operators may run it
# explicitly. Never required for --print-only Cursor snippet emission.
PREPARE_MOUNT="${ROOT}/scripts/prepare_private_plane_source_mount.sh"
if [[ -x "${PREPARE_MOUNT}" ]]; then
  if bash "${PREPARE_MOUNT}" \
    --workspace "${ROOT}" \
    --artifact-dir "${ARTIFACT_DIR}" >/dev/null; then
    echo "==> source mount ok (SELFOPT-1702) workspace=${ROOT}"
  else
    echo "==> warning: source mount prepare reported missing paths under ${ROOT}" >&2
    echo "==> see docs/project-files/07-selfopt/SELFOPT-1702-platform-source-mount.md" >&2
  fi
fi

if [[ "${PRINT_ONLY}" -eq 1 ]]; then
  echo "==> --print-only: daemon not started"
  exit 0
fi

resolve_daemon() {
  if [[ -n "${SYMBOTREED_BIN}" && -x "${SYMBOTREED_BIN}" ]]; then
    return 0
  fi
  if command -v symbotreed >/dev/null 2>&1; then
    SYMBOTREED_BIN="$(command -v symbotreed)"
    return 0
  fi
  local candidate
  for candidate in \
    "${ROOT}/target/release/symbotreed" \
    "${ROOT}/target/debug/symbotreed"; do
    if [[ -x "${candidate}" ]]; then
      SYMBOTREED_BIN="${candidate}"
      return 0
    fi
  done
  return 1
}

if ! resolve_daemon; then
  cat <<EOF >&2
symbotreed binary not found. Build it (cargo build -p symbotree-daemon --release)
or set SYMBOTREED_BIN. Artifacts (token / cursor-mcp.json / url) were still written
under ${ARTIFACT_DIR} for Cursor config dry-runs.
EOF
  exit 3
fi

if [[ -f "${PID_FILE}" ]]; then
  old_pid="$(cat "${PID_FILE}" || true)"
  if [[ -n "${old_pid}" ]] && kill -0 "${old_pid}" 2>/dev/null; then
    echo "private plane already running pid=${old_pid}" >&2
    exit 0
  fi
  rm -f "${PID_FILE}"
fi

rm -f "${SOCKET}"
: >"${DAEMON_LOG}"

cmd=(
  "${SYMBOTREED_BIN}"
  --socket "${SOCKET}"
  --listen "${LISTEN}"
  --token-file "${TOKEN_FILE}"
  --allow-tools "${ALLOW_TOOLS}"
)

echo "==> starting: ${cmd[*]}"
if [[ "${FOREGROUND}" -eq 1 ]]; then
  exec "${cmd[@]}"
fi

"${cmd[@]}" >>"${DAEMON_LOG}" 2>&1 &
echo $! >"${PID_FILE}"
sleep 0.3
if ! kill -0 "$(cat "${PID_FILE}")" 2>/dev/null; then
  echo "daemon failed to start; see ${DAEMON_LOG}" >&2
  exit 1
fi
echo "==> private plane pid=$(cat "${PID_FILE}") log=${DAEMON_LOG}"
echo "==> stop with: kill \$(cat ${PID_FILE})"
