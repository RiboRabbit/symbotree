#!/usr/bin/env bash
# AUTONOMY-1501: Long-lived soak runtime for symbotree + symbotreed.
# AUTONOMY-1502: also binds an authenticated TCP remote MCP/API gateway
# (--listen, default 127.0.0.1:8741) with the autonomy tool allowlist so
# Cursor can reach CLI-1102 tools against the soak deployment.
#
# Starts a local soak environment (native binaries or an optional CI-1004
# GHCR/runtime image), health-probes the daemon over its UNIX socket, detects
# crashes, auto-restarts, and writes durable soak artifacts:
#   - daemon.log / supervisor.log
#   - telemetry.jsonl  (OBS-1301 / INSTRUMENT-604 compatible shape)
#   - summary.json     (restart_count, exit_reason, probe stats, durations)
#   - remote_mcp.url / cursor-mcp.json  (AUTONOMY-1502 Cursor attach)
#
# Usage:
#   bash scripts/soak_runtime.sh --duration-seconds 300 --artifact-dir artifacts/soak
#   bash scripts/soak_runtime.sh --duration-seconds 18000   # 5 hours
#   bash scripts/soak_runtime.sh --duration-seconds 120 --inject-crash
#   bash scripts/soak_runtime.sh --duration-seconds 300 --image ghcr.io/owner/symbotree:latest
#   bash scripts/soak_runtime.sh --listen 0.0.0.0:8741 --allow-tools autonomy
#   bash scripts/soak_runtime.sh --no-remote   # UNIX socket only (CLI-1102)
#
# Env overrides:
#   SOAK_DURATION_SECONDS, SOAK_ARTIFACT_DIR, SOAK_PROBE_INTERVAL_SECONDS,
#   SOAK_MAX_RESTARTS, SYMBOTREE_BIN, SYMBOTREED_BIN, SOAK_IMAGE,
#   SOAK_LISTEN, SOAK_ALLOW_TOOLS
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "${ROOT}"

DURATION_SECONDS="${SOAK_DURATION_SECONDS:-300}"
ARTIFACT_DIR="${SOAK_ARTIFACT_DIR:-artifacts/soak}"
PROBE_INTERVAL="${SOAK_PROBE_INTERVAL_SECONDS:-5}"
MAX_RESTARTS="${SOAK_MAX_RESTARTS:-20}"
SYMBOTREE_BIN="${SYMBOTREE_BIN:-}"
SYMBOTREED_BIN="${SYMBOTREED_BIN:-}"
IMAGE="${SOAK_IMAGE:-}"
INJECT_CRASH=0
TOKEN="soak-autonomy-1501-token"
# AUTONOMY-1502: authenticated TCP remote MCP/API gateway (Cursor-reachable).
# Defaults to loopback; override with SOAK_LISTEN / --listen for runner tunnels.
LISTEN="${SOAK_LISTEN:-127.0.0.1:8741}"
ALLOW_TOOLS="${SOAK_ALLOW_TOOLS:-autonomy}"
ENABLE_REMOTE=1

usage() {
  sed -n '2,20p' "$0" | sed 's/^# \{0,1\}//'
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --duration-seconds) DURATION_SECONDS="$2"; shift 2 ;;
    --artifact-dir) ARTIFACT_DIR="$2"; shift 2 ;;
    --probe-interval-seconds) PROBE_INTERVAL="$2"; shift 2 ;;
    --max-restarts) MAX_RESTARTS="$2"; shift 2 ;;
    --symbotree) SYMBOTREE_BIN="$2"; shift 2 ;;
    --symbotreed) SYMBOTREED_BIN="$2"; shift 2 ;;
    --image) IMAGE="$2"; shift 2 ;;
    --listen) LISTEN="$2"; shift 2 ;;
    --allow-tools) ALLOW_TOOLS="$2"; shift 2 ;;
    --no-remote) ENABLE_REMOTE=0; shift ;;
    --inject-crash) INJECT_CRASH=1; shift ;;
    -h|--help) usage; exit 0 ;;
    *)
      echo "unknown argument: $1" >&2
      usage >&2
      exit 2
      ;;
  esac
done

if ! [[ "${DURATION_SECONDS}" =~ ^[0-9]+$ ]] || [[ "${DURATION_SECONDS}" -lt 5 ]]; then
  echo "duration-seconds must be an integer >= 5 (got: ${DURATION_SECONDS})" >&2
  exit 2
fi
if ! [[ "${PROBE_INTERVAL}" =~ ^[0-9]+$ ]] || [[ "${PROBE_INTERVAL}" -lt 1 ]]; then
  echo "probe-interval-seconds must be an integer >= 1" >&2
  exit 2
fi

resolve_bin() {
  local name="$1"
  local override="$2"
  if [[ -n "${override}" && -x "${override}" ]]; then
    echo "${override}"
    return 0
  fi
  for candidate in \
    "${ROOT}/target/release/${name}" \
    "${ROOT}/target/debug/${name}"
  do
    if [[ -x "${candidate}" ]]; then
      echo "${candidate}"
      return 0
    fi
  done
  if command -v "${name}" >/dev/null 2>&1; then
    command -v "${name}"
    return 0
  fi
  return 1
}

mkdir -p "${ARTIFACT_DIR}"
ARTIFACT_DIR="$(cd "${ARTIFACT_DIR}" && pwd)"
SOCKET="${ARTIFACT_DIR}/symbotree.sock"
TOKEN_FILE="${ARTIFACT_DIR}/rpc.token"
DAEMON_LOG="${ARTIFACT_DIR}/daemon.log"
SUPERVISOR_LOG="${ARTIFACT_DIR}/supervisor.log"
TELEMETRY_JSONL="${ARTIFACT_DIR}/telemetry.jsonl"
SUMMARY_JSON="${ARTIFACT_DIR}/summary.json"
PID_FILE="${ARTIFACT_DIR}/daemon.pid"
CONTAINER_ID_FILE="${ARTIFACT_DIR}/container.id"
REMOTE_URL_FILE="${ARTIFACT_DIR}/remote_mcp.url"
CURSOR_MCP_SNIPPET="${ARTIFACT_DIR}/cursor-mcp.json"

: >"${DAEMON_LOG}"
: >"${SUPERVISOR_LOG}"
: >"${TELEMETRY_JSONL}"
printf '%s' "${TOKEN}" >"${TOKEN_FILE}"
chmod 600 "${TOKEN_FILE}"
rm -f "${SOCKET}" "${PID_FILE}" "${CONTAINER_ID_FILE}"

MODE="native"
CONTAINER_ID=""
DAEMON_PID=""
RESTART_COUNT=0
HEALTH_OK=0
HEALTH_FAIL=0
CLI_OK=0
CLI_FAIL=0
TELEMETRY_SEQ=0
EXIT_REASON="completed"
STARTED_EPOCH="$(date +%s)"
CRASH_INJECTED=0
STOP_REQUESTED=0

log() {
  local msg="$*"
  printf '[%s] %s\n' "$(date -u +%Y-%m-%dT%H:%M:%SZ)" "${msg}" | tee -a "${SUPERVISOR_LOG}"
}

emit_telemetry() {
  # INSTRUMENT-604 / OBS-1301 compatible TelemetryEvent-shaped JSONL.
  local kind="$1"
  local detail="$2"
  local elapsed_ms="${3:-0}"
  local path="${4:-soak/runtime}"
  local violations="${5:-}"
  TELEMETRY_SEQ=$((TELEMETRY_SEQ + 1))
  python3 - "${TELEMETRY_JSONL}" "${TELEMETRY_SEQ}" "${kind}" "${detail}" "${elapsed_ms}" "${path}" "${violations}" <<'PY'
import json, sys
path, seq, kind, detail, elapsed_ms, event_path, violations = sys.argv[1:8]
viol_list = [v for v in violations.split(",") if v]
rec = {
    "seq": int(seq),
    "kind": kind,
    "path": event_path,
    "elapsed_ms": int(elapsed_ms),
    "elapsed_ns": int(elapsed_ms) * 1_000_000,
    "violations": viol_list,
    "frozen_unoptimizable": False,
    "detail": detail,
}
with open(path, "a", encoding="utf-8") as fh:
    fh.write(json.dumps(rec, separators=(",", ":")) + "\n")
PY
}

write_summary() {
  local ended_epoch
  ended_epoch="$(date +%s)"
  local elapsed=$((ended_epoch - STARTED_EPOCH))
  local ok_json="false"
  if [[ "${EXIT_REASON}" == "completed" ]]; then
    ok_json="true"
  fi
  SOAK_SUMMARY_OK="${ok_json}" \
  SOAK_EXIT_REASON="${EXIT_REASON}" \
  SOAK_MODE="${MODE}" \
  SOAK_IMAGE="${IMAGE}" \
  SOAK_DURATION_REQUESTED="${DURATION_SECONDS}" \
  SOAK_DURATION_ELAPSED="${elapsed}" \
  SOAK_RESTART_COUNT="${RESTART_COUNT}" \
  SOAK_MAX_RESTARTS="${MAX_RESTARTS}" \
  SOAK_HEALTH_OK="${HEALTH_OK}" \
  SOAK_HEALTH_FAIL="${HEALTH_FAIL}" \
  SOAK_CLI_OK="${CLI_OK}" \
  SOAK_CLI_FAIL="${CLI_FAIL}" \
  SOAK_TELEMETRY_SEQ="${TELEMETRY_SEQ}" \
  SOAK_INJECT_CRASH="${INJECT_CRASH}" \
  SOAK_CRASH_INJECTED="${CRASH_INJECTED}" \
  SOAK_STARTED="${STARTED_EPOCH}" \
  SOAK_ENDED="${ended_epoch}" \
  SOAK_SOCKET="${SOCKET}" \
  SOAK_LISTEN="${LISTEN}" \
  SOAK_REMOTE_GATEWAY="${ENABLE_REMOTE}" \
  SOAK_ALLOW_TOOLS="${ALLOW_TOOLS}" \
  SOAK_ARTIFACT_DIR="${ARTIFACT_DIR}" \
  SOAK_SUMMARY_PATH="${SUMMARY_JSON}" \
  python3 - <<'PY'
import json
import os
from pathlib import Path

summary = {
    "ticket": "AUTONOMY-1501",
    "ok": os.environ["SOAK_SUMMARY_OK"] == "true",
    "exit_reason": os.environ["SOAK_EXIT_REASON"],
    "mode": os.environ["SOAK_MODE"],
    "image": os.environ.get("SOAK_IMAGE") or None,
    "duration_requested_seconds": int(os.environ["SOAK_DURATION_REQUESTED"]),
    "duration_elapsed_seconds": int(os.environ["SOAK_DURATION_ELAPSED"]),
    "restart_count": int(os.environ["SOAK_RESTART_COUNT"]),
    "max_restarts": int(os.environ["SOAK_MAX_RESTARTS"]),
    "health_ok": int(os.environ["SOAK_HEALTH_OK"]),
    "health_fail": int(os.environ["SOAK_HEALTH_FAIL"]),
    "cli_ok": int(os.environ["SOAK_CLI_OK"]),
    "cli_fail": int(os.environ["SOAK_CLI_FAIL"]),
    "telemetry_events": int(os.environ["SOAK_TELEMETRY_SEQ"]),
    "inject_crash": os.environ["SOAK_INJECT_CRASH"] == "1",
    "crash_injected": os.environ["SOAK_CRASH_INJECTED"] == "1",
    "started_at_unix": int(os.environ["SOAK_STARTED"]),
    "ended_at_unix": int(os.environ["SOAK_ENDED"]),
    "socket": os.environ["SOAK_SOCKET"],
    "listen": os.environ.get("SOAK_LISTEN") or None,
    "remote_gateway": os.environ.get("SOAK_REMOTE_GATEWAY") == "1",
    "allow_tools": os.environ.get("SOAK_ALLOW_TOOLS") or None,
    "artifact_dir": os.environ["SOAK_ARTIFACT_DIR"],
    "artifacts": {
        "daemon_log": "daemon.log",
        "supervisor_log": "supervisor.log",
        "telemetry_jsonl": "telemetry.jsonl",
        "summary_json": "summary.json",
        "remote_mcp_url": "remote_mcp.url",
        "cursor_mcp_json": "cursor-mcp.json",
    },
}
path = Path(os.environ["SOAK_SUMMARY_PATH"])
path.write_text(json.dumps(summary, indent=2) + "\n", encoding="utf-8")
print(json.dumps(summary, indent=2))
PY
}

cleanup() {
  STOP_REQUESTED=1
  if [[ -n "${CONTAINER_ID}" ]]; then
    docker stop -t 2 "${CONTAINER_ID}" >/dev/null 2>&1 || true
    docker rm -f "${CONTAINER_ID}" >/dev/null 2>&1 || true
  fi
  if [[ -n "${DAEMON_PID}" ]] && kill -0 "${DAEMON_PID}" 2>/dev/null; then
    kill "${DAEMON_PID}" 2>/dev/null || true
    wait "${DAEMON_PID}" 2>/dev/null || true
  fi
  rm -f "${SOCKET}" "${PID_FILE}" "${CONTAINER_ID_FILE}"
}
trap cleanup EXIT
trap 'EXIT_REASON="signal"; STOP_REQUESTED=1' INT TERM

health_probe() {
  local start_ms end_ms elapsed
  start_ms="$(python3 - <<'PY'
import time
print(int(time.time() * 1000))
PY
)"
  if python3 - "${SOCKET}" <<'PY'
import asyncio, json, sys
socket_path = sys.argv[1]

async def main() -> int:
    try:
        reader, writer = await asyncio.wait_for(
            asyncio.open_unix_connection(socket_path), timeout=2.0
        )
    except Exception:
        return 1
    try:
        req = (
            "GET /health HTTP/1.1\r\n"
            "Host: localhost\r\n"
            "Connection: close\r\n"
            "\r\n"
        ).encode("ascii")
        writer.write(req)
        await writer.drain()
        header = await asyncio.wait_for(reader.readuntil(b"\r\n\r\n"), timeout=2.0)
        status = int(header.decode("iso-8859-1", "replace").split(" ", 2)[1])
        body = await reader.read(65536)
        if status != 200:
            return 2
        payload = json.loads(body.decode("utf-8"))
        return 0 if payload.get("ok") is True else 3
    finally:
        writer.close()
        try:
            await writer.wait_closed()
        except Exception:
            pass

raise SystemExit(asyncio.run(main()))
PY
  then
    end_ms="$(python3 - <<'PY'
import time
print(int(time.time() * 1000))
PY
)"
    elapsed=$((end_ms - start_ms))
    HEALTH_OK=$((HEALTH_OK + 1))
    emit_telemetry "execution_latency" "health probe ok" "${elapsed}" "soak/health_probe" "execution_latency"
    return 0
  fi
  HEALTH_FAIL=$((HEALTH_FAIL + 1))
  emit_telemetry "h_node_failure" "health probe failed" "0" "soak/health_probe" "h_node_failure,soak_health_fail"
  return 1
}

cli_probe() {
  if [[ -z "${SYMBOTREE_BIN}" ]]; then
    return 0
  fi
  if "${SYMBOTREE_BIN}" --help >/dev/null 2>&1; then
    CLI_OK=$((CLI_OK + 1))
    emit_telemetry "execution_latency" "symbotree cli help ok" "0" "soak/cli_probe" "execution_latency"
    return 0
  fi
  CLI_FAIL=$((CLI_FAIL + 1))
  emit_telemetry "h_node_failure" "symbotree cli help failed" "0" "soak/cli_probe" "h_node_failure,soak_cli_fail"
  return 1
}

daemon_alive() {
  if [[ "${MODE}" == "docker" ]]; then
    [[ -n "${CONTAINER_ID}" ]] || return 1
    docker inspect -f '{{.State.Running}}' "${CONTAINER_ID}" 2>/dev/null | grep -qx true
    return $?
  fi
  [[ -n "${DAEMON_PID}" ]] || return 1
  kill -0 "${DAEMON_PID}" 2>/dev/null
}

write_remote_cursor_artifacts() {
  if [[ "${ENABLE_REMOTE}" != "1" ]]; then
    rm -f "${REMOTE_URL_FILE}" "${CURSOR_MCP_SNIPPET}"
    return 0
  fi
  local url="http://${LISTEN}"
  printf '%s\n' "${url}" >"${REMOTE_URL_FILE}"
  LISTEN_URL="${url}" TOKEN_VALUE="${TOKEN}" python3 - "${CURSOR_MCP_SNIPPET}" <<'PY'
import json, os, sys
path = sys.argv[1]
snippet = {
    "mcpServers": {
        "symbotree-soak": {
            "command": "python3",
            "args": [
                "scripts/cursor_remote_mcp.py",
                "--url",
                os.environ["LISTEN_URL"],
            ],
            "env": {
                "SYMBOTREE_RPC_TOKEN": os.environ["TOKEN_VALUE"],
            },
        }
    }
}
with open(path, "w", encoding="utf-8") as fh:
    json.dump(snippet, fh, indent=2)
    fh.write("\n")
PY
  log "remote MCP gateway url=${url} allow_tools=${ALLOW_TOOLS}"
}

start_daemon() {
  rm -f "${SOCKET}"
  local remote_args=()
  if [[ "${ENABLE_REMOTE}" == "1" ]]; then
    remote_args+=(--listen "${LISTEN}" --allow-tools "${ALLOW_TOOLS}")
  fi
  if [[ -n "${IMAGE}" ]]; then
    MODE="docker"
    if ! command -v docker >/dev/null 2>&1; then
      echo "docker not available but --image was set" >&2
      EXIT_REASON="docker_unavailable"
      return 1
    fi
    # CI-1004 runtime image ENTRYPOINT is symbotree; override for soak daemon.
    # Publish the AUTONOMY-1502 remote gateway port when enabled.
    local docker_publish=()
    if [[ "${ENABLE_REMOTE}" == "1" ]]; then
      local host_port="${LISTEN##*:}"
      docker_publish+=(-p "${host_port}:${host_port}")
      remote_args=(--listen "0.0.0.0:${host_port}" --allow-tools "${ALLOW_TOOLS}")
    fi
    CONTAINER_ID="$(docker run -d \
      --name "symbotree-soak-$$" \
      -v "${ARTIFACT_DIR}:/soak" \
      --user "$(id -u):$(id -g)" \
      "${docker_publish[@]}" \
      --entrypoint symbotreed \
      "${IMAGE}" \
      --socket /soak/symbotree.sock \
      --token-file /soak/rpc.token \
      --max-concurrent 32 \
      "${remote_args[@]}")"
    echo "${CONTAINER_ID}" >"${CONTAINER_ID_FILE}"
    docker logs -f "${CONTAINER_ID}" >>"${DAEMON_LOG}" 2>&1 &
    log "started docker soak container ${CONTAINER_ID} from ${IMAGE}"
  else
    MODE="native"
    if [[ -z "${SYMBOTREED_BIN}" ]]; then
      if ! SYMBOTREED_BIN="$(resolve_bin symbotreed "${SYMBOTREED_BIN:-}")"; then
        echo "symbotreed binary not found; build with cargo build --release -p symbotree-daemon" >&2
        EXIT_REASON="missing_symbotreed"
        return 1
      fi
    fi
    if [[ -z "${SYMBOTREE_BIN}" ]]; then
      SYMBOTREE_BIN="$(resolve_bin symbotree "" || true)"
    fi
    "${SYMBOTREED_BIN}" \
      --socket "${SOCKET}" \
      --token-file "${TOKEN_FILE}" \
      --max-concurrent 32 \
      "${remote_args[@]}" \
      >>"${DAEMON_LOG}" 2>&1 &
    DAEMON_PID=$!
    echo "${DAEMON_PID}" >"${PID_FILE}"
    log "started native symbotreed pid=${DAEMON_PID} bin=${SYMBOTREED_BIN}"
  fi
  write_remote_cursor_artifacts

  # Wait for socket + healthy /health.
  local deadline=$(( $(date +%s) + 30 ))
  while [[ "$(date +%s)" -lt "${deadline}" ]]; do
    if [[ -S "${SOCKET}" ]] && health_probe; then
      emit_telemetry "execution_latency" "daemon ready" "0" "soak/daemon_start" "execution_latency"
      return 0
    fi
    if ! daemon_alive; then
      emit_telemetry "h_node_failure" "daemon exited during startup" "0" "soak/daemon_start" "h_node_failure,soak_crash"
      return 1
    fi
    sleep 0.2
  done
  emit_telemetry "h_node_failure" "daemon startup timeout" "0" "soak/daemon_start" "h_node_failure,soak_timeout"
  return 1
}

stop_daemon_instance() {
  if [[ "${MODE}" == "docker" && -n "${CONTAINER_ID}" ]]; then
    docker stop -t 1 "${CONTAINER_ID}" >/dev/null 2>&1 || true
    docker rm -f "${CONTAINER_ID}" >/dev/null 2>&1 || true
    CONTAINER_ID=""
    rm -f "${CONTAINER_ID_FILE}"
  elif [[ -n "${DAEMON_PID}" ]]; then
    kill "${DAEMON_PID}" 2>/dev/null || true
    wait "${DAEMON_PID}" 2>/dev/null || true
    DAEMON_PID=""
    rm -f "${PID_FILE}"
  fi
  rm -f "${SOCKET}"
}

restart_daemon() {
  RESTART_COUNT=$((RESTART_COUNT + 1))
  emit_telemetry "h_node_failure" "restarting after crash (${RESTART_COUNT}/${MAX_RESTARTS})" "0" "soak/restart" "h_node_failure,soak_restart"
  log "crash detected; restart ${RESTART_COUNT}/${MAX_RESTARTS}"
  if [[ "${RESTART_COUNT}" -gt "${MAX_RESTARTS}" ]]; then
    EXIT_REASON="max_restarts_exceeded"
    return 1
  fi
  stop_daemon_instance
  start_daemon
}

# --- main ---
log "AUTONOMY-1501 soak starting duration=${DURATION_SECONDS}s artifacts=${ARTIFACT_DIR}"
if [[ -n "${IMAGE}" ]]; then
  log "deploy mode=docker image=${IMAGE}"
else
  if [[ -z "${SYMBOTREED_BIN}" ]]; then
    SYMBOTREED_BIN="$(resolve_bin symbotreed "" || true)"
  fi
  if [[ -z "${SYMBOTREE_BIN}" ]]; then
    SYMBOTREE_BIN="$(resolve_bin symbotree "" || true)"
  fi
  if [[ -z "${SYMBOTREED_BIN}" ]]; then
    log "building release binaries (symbotree-cli + symbotree-daemon)"
    cargo build --release -p symbotree-cli -p symbotree-daemon
    SYMBOTREED_BIN="$(resolve_bin symbotreed "")"
    SYMBOTREE_BIN="$(resolve_bin symbotree "")"
  fi
  log "deploy mode=native symbotreed=${SYMBOTREED_BIN} symbotree=${SYMBOTREE_BIN:-none}"
fi

if ! start_daemon; then
  EXIT_REASON="${EXIT_REASON:-daemon_start_failed}"
  write_summary
  exit 1
fi

# Optional one-shot CLI probe after deploy.
cli_probe || true

DEADLINE=$(( STARTED_EPOCH + DURATION_SECONDS ))
NEXT_PROBE=$(( $(date +%s) + PROBE_INTERVAL ))
CRASH_AT=0
if [[ "${INJECT_CRASH}" -eq 1 ]]; then
  # Inject near the midpoint so both pre/post restart windows are exercised.
  CRASH_AT=$(( STARTED_EPOCH + DURATION_SECONDS / 2 ))
  if [[ "${CRASH_AT}" -le "${STARTED_EPOCH}" ]]; then
    CRASH_AT=$(( STARTED_EPOCH + 2 ))
  fi
  log "crash injection scheduled at unix=${CRASH_AT}"
fi

while [[ "$(date +%s)" -lt "${DEADLINE}" && "${STOP_REQUESTED}" -eq 0 ]]; do
  now="$(date +%s)"

  if [[ "${INJECT_CRASH}" -eq 1 && "${CRASH_INJECTED}" -eq 0 && "${now}" -ge "${CRASH_AT}" ]]; then
    log "injecting intentional crash for restart DoD"
    CRASH_INJECTED=1
    emit_telemetry "h_node_failure" "intentional crash injection" "0" "soak/inject_crash" "h_node_failure,soak_crash"
    stop_daemon_instance
    # Fall through; next loop detects death and restarts.
  fi

  if ! daemon_alive; then
    if ! restart_daemon; then
      break
    fi
    NEXT_PROBE=$(( $(date +%s) + PROBE_INTERVAL ))
    continue
  fi

  if [[ "${now}" -ge "${NEXT_PROBE}" ]]; then
    if ! health_probe; then
      # A failed probe while process is "alive" may mean hung socket — restart.
      if ! restart_daemon; then
        break
      fi
    else
      # Periodic light CLI probe (every other health ok).
      if (( HEALTH_OK % 2 == 0 )); then
        cli_probe || true
      fi
    fi
    NEXT_PROBE=$(( $(date +%s) + PROBE_INTERVAL ))
  fi

  sleep 0.5
done

if [[ "${EXIT_REASON}" == "completed" && "${STOP_REQUESTED}" -eq 0 ]]; then
  if [[ "${HEALTH_OK}" -lt 1 ]]; then
    EXIT_REASON="no_successful_health_probes"
  elif [[ "${INJECT_CRASH}" -eq 1 && "${RESTART_COUNT}" -lt 1 ]]; then
    EXIT_REASON="crash_inject_without_restart"
  else
    EXIT_REASON="completed"
  fi
fi

log "soak finished reason=${EXIT_REASON} restarts=${RESTART_COUNT} health_ok=${HEALTH_OK} health_fail=${HEALTH_FAIL}"
write_summary

if [[ "${EXIT_REASON}" == "completed" ]]; then
  exit 0
fi
exit 1
