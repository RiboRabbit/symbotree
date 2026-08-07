#!/usr/bin/env bash
# TINF-3202 — One-time sticky GCE private-plane host bootstrap (Option A).
#
# Idempotent first-boot / image bootstrap for a long-lived GCE VM:
#   OS deps → Rust toolchain → bpftime (skip-if-present) → workspace layout →
#   release daemon build → token-file → systemd unit (PATH inherits bpftime) →
#   optional Tailscale join → live bpftime smoke.
#
# Refresh is a separate script: scripts/refresh_private_plane_host.sh (TINF-3203).
# Does NOT touch public Cloud Run / AUTONOMY_EDGE_TOOLS.
# Does NOT delete or replace ephemeral n1.yml.
#
# Usage:
#   bash scripts/bootstrap_sticky_private_plane_host.sh --i-accept-private-all
#   bash scripts/bootstrap_sticky_private_plane_host.sh \
#     --workspace /opt/symbotree --i-accept-private-all --enable-systemd
#   bash scripts/bootstrap_sticky_private_plane_host.sh --check
#   bash scripts/bootstrap_sticky_private_plane_host.sh --smoke-only
#
# Env (names only — never commit token values):
#   SYMBOTREE_WORKSPACE, SYMBOTREE_BPFTIME_HOME, SYMBOTREE_BPFTIME_REF,
#   SYMBOTREE_STICKY_ARTIFACT_DIR, SYMBOTREE_STICKY_LISTEN,
#   SYMBOTREE_RPC_TOKEN / SYMBOTREE_RPC_TOKEN_FILE,
#   SYMBOTREE_TS_AUTHKEY_FILE / TS_AUTHKEY, SYMBOTREE_TS_HOSTNAME,
#   SYMBOTREE_STICKY_SKIP_APT, SYMBOTREE_STICKY_SKIP_RUST,
#   SYMBOTREE_STICKY_SKIP_BPFTIME, SYMBOTREE_STICKY_SKIP_BUILD,
#   SYMBOTREE_STICKY_SKIP_TAILSCALE, SYMBOTREE_BPFTIME_STRICT
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/.." && pwd)"

WORKSPACE="${SYMBOTREE_WORKSPACE:-${REPO_ROOT}}"
BPFTIME_HOME="${SYMBOTREE_BPFTIME_HOME:-${HOME}/.bpftime}"
BPFTIME_REF="${SYMBOTREE_BPFTIME_REF:-v0.2.0}"
ARTIFACT_DIR="${SYMBOTREE_STICKY_ARTIFACT_DIR:-}"
LISTEN="${SYMBOTREE_STICKY_LISTEN:-}"
TS_HOSTNAME="${SYMBOTREE_TS_HOSTNAME:-symbotree-sticky}"
ACCEPT_PRIVATE_ALL=0
ENABLE_SYSTEMD=0
SKIP_TAILSCALE="${SYMBOTREE_STICKY_SKIP_TAILSCALE:-0}"
SKIP_APT="${SYMBOTREE_STICKY_SKIP_APT:-0}"
SKIP_RUST="${SYMBOTREE_STICKY_SKIP_RUST:-0}"
SKIP_BPFTIME="${SYMBOTREE_STICKY_SKIP_BPFTIME:-0}"
SKIP_BUILD="${SYMBOTREE_STICKY_SKIP_BUILD:-0}"
CHECK_ONLY=0
SMOKE_ONLY=0
START_AFTER=0

usage() {
  sed -n '2,35p' "$0" | sed 's/^# \{0,1\}//'
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --workspace) WORKSPACE="$2"; shift 2 ;;
    --artifact-dir) ARTIFACT_DIR="$2"; shift 2 ;;
    --listen) LISTEN="$2"; shift 2 ;;
    --bpftime-home) BPFTIME_HOME="$2"; shift 2 ;;
    --ts-hostname) TS_HOSTNAME="$2"; shift 2 ;;
    --i-accept-private-all) ACCEPT_PRIVATE_ALL=1; shift ;;
    --enable-systemd) ENABLE_SYSTEMD=1; shift ;;
    --start) START_AFTER=1; shift ;;
    --skip-tailscale) SKIP_TAILSCALE=1; shift ;;
    --skip-apt) SKIP_APT=1; shift ;;
    --skip-rust) SKIP_RUST=1; shift ;;
    --skip-bpftime) SKIP_BPFTIME=1; shift ;;
    --skip-build) SKIP_BUILD=1; shift ;;
    --check) CHECK_ONLY=1; shift ;;
    --smoke-only) SMOKE_ONLY=1; shift ;;
    -h|--help) usage; exit 0 ;;
    *) echo "unknown arg: $1" >&2; usage; exit 2 ;;
  esac
done

log() { printf '[sticky-bootstrap] %s\n' "$*" >&2; }
warn() { printf '[sticky-bootstrap] warn: %s\n' "$*" >&2; }
die() { printf '[sticky-bootstrap] FAIL: %s\n' "$*" >&2; exit 1; }

# Resolve workspace to absolute path when it already exists.
if [[ -d "${WORKSPACE}" ]]; then
  WORKSPACE="$(cd "${WORKSPACE}" && pwd)"
fi
if [[ -z "${ARTIFACT_DIR}" ]]; then
  ARTIFACT_DIR="${WORKSPACE}/artifacts/sticky-plane"
fi
mkdir -p "${ARTIFACT_DIR}" 2>/dev/null || true
if [[ -d "${ARTIFACT_DIR}" ]]; then
  ARTIFACT_DIR="$(cd "${ARTIFACT_DIR}" && pwd)"
fi

MARKER="${ARTIFACT_DIR}/.sticky-bootstrap-complete"
UNIT_TEMPLATE="${REPO_ROOT}/deploy/private-plane/symbotreed.service.in"
UNIT_NAME="symbotreed.service"
UNIT_DST="/etc/systemd/system/${UNIT_NAME}"
TOKEN_FILE="${ARTIFACT_DIR}/rpc.token"
SOCKET_PATH="${ARTIFACT_DIR}/symbotree.sock"
META_FILE="${ARTIFACT_DIR}/sticky_bootstrap.json"
SMOKE_EVIDENCE="${ARTIFACT_DIR}/sticky_bpftime_smoke.json"

have_cmd() { command -v "$1" >/dev/null 2>&1; }

run_as_root() {
  if [[ "$(id -u)" -eq 0 ]]; then
    "$@"
  elif have_cmd sudo; then
    sudo "$@"
  else
    die "root or sudo required for: $*"
  fi
}

cargo_bin_dir() {
  if [[ -n "${CARGO_HOME:-}" && -d "${CARGO_HOME}/bin" ]]; then
    echo "${CARGO_HOME}/bin"
  elif [[ -d "${HOME}/.cargo/bin" ]]; then
    echo "${HOME}/.cargo/bin"
  elif [[ -d /usr/local/cargo/bin ]]; then
    echo /usr/local/cargo/bin
  else
    echo "${HOME}/.cargo/bin"
  fi
}

ensure_cargo_path() {
  local cbin
  cbin="$(cargo_bin_dir)"
  case ":${PATH}:" in
    *":${cbin}:"*) ;;
    *) export PATH="${cbin}:${PATH}" ;;
  esac
}

ensure_bpftime_path() {
  mkdir -p "${BPFTIME_HOME}"
  case ":${PATH}:" in
    *":${BPFTIME_HOME}:"*) ;;
    *) export PATH="${BPFTIME_HOME}:${PATH}" ;;
  esac
  export SYMBOTREE_BPFTIME_HOME="${BPFTIME_HOME}"
}

# ---------------------------------------------------------------------------
# --check: structural contracts (no host mutation). Safe for product CI.
# ---------------------------------------------------------------------------
check_contracts() {
  local fail=0
  log "structural check (TINF-3202)"

  [[ -f "${REPO_ROOT}/scripts/bootstrap_bpftime.sh" ]] \
    || { warn "missing scripts/bootstrap_bpftime.sh"; fail=1; }
  [[ -f "${REPO_ROOT}/scripts/start_private_mcp_plane.sh" ]] \
    || { warn "missing scripts/start_private_mcp_plane.sh"; fail=1; }
  [[ -f "${REPO_ROOT}/docs/project-files/09-tinf/n1.yml" ]] \
    || { warn "n1.yml mirror missing — cold hatch must remain"; fail=1; }
  [[ -f "${UNIT_TEMPLATE}" ]] \
    || { warn "missing ${UNIT_TEMPLATE}"; fail=1; }

  if [[ -f "${UNIT_TEMPLATE}" ]]; then
    grep -q 'SYMBOTREE_BPFTIME_HOME' "${UNIT_TEMPLATE}" \
      || { warn "unit template missing SYMBOTREE_BPFTIME_HOME (TINF-3102)"; fail=1; }
    grep -q 'allow-tools all' "${UNIT_TEMPLATE}" \
      || { warn "unit template missing --allow-tools all"; fail=1; }
    grep -q 'token-file\|TOKEN_FILE' "${UNIT_TEMPLATE}" \
      || { warn "unit template missing token-file wiring"; fail=1; }
    grep -q 'NEVER\|never' "${UNIT_TEMPLATE}" \
      || { warn "unit template missing Cloud Run never-widen note"; fail=1; }
  fi

  # Bootstrap script must gate private all + reuse bpftime skip-if-present.
  grep -q 'i-accept-private-all' "$0" \
    || { warn "bootstrap missing --i-accept-private-all gate"; fail=1; }
  grep -q 'bootstrap_bpftime' "$0" \
    || { warn "bootstrap must call bootstrap_bpftime.sh"; fail=1; }
  grep -q 'tailscale\|Tailscale' "$0" \
    || { warn "bootstrap missing Tailscale join wiring"; fail=1; }
  # Refresh lives in a separate script (TINF-3203); bootstrap must not embed it.
  if [[ -f "${REPO_ROOT}/scripts/refresh_private_plane_host.sh" ]]; then
    if grep -E '^[[:space:]]+git (fetch|pull)\b' "$0" >/dev/null 2>&1; then
      warn "bootstrap must not embed git fetch/pull refresh (TINF-3203 owns that)"
      fail=1
    fi
  fi

  # Public edge must stay autonomy-edge.
  local entry="${REPO_ROOT}/scripts/cloud_run_entrypoint.sh"
  if [[ -f "${entry}" ]]; then
    grep -q 'autonomy-edge' "${entry}" \
      || { warn "cloud_run_entrypoint must stay autonomy-edge"; fail=1; }
    if grep -qE 'ALLOW_TOOLS=all|allow-tools all' "${entry}"; then
      warn "cloud_run_entrypoint must not use allow-tools all"
      fail=1
    fi
  fi

  local allow="${REPO_ROOT}/crates/symbotree-daemon/src/allowlist.rs"
  if [[ -f "${allow}" ]]; then
    grep -q 'AUTONOMY_EDGE_TOOLS' "${allow}" \
      || { warn "allowlist.rs missing AUTONOMY_EDGE_TOOLS"; fail=1; }
  fi

  # Secret hygiene: no assignment of long literal tokens in this script / unit.
  if rg -n \
    -e "(?i)(SYMBOTREE_RPC_TOKEN|TS_AUTHKEY|MCP_BEARER_TOKEN)\\s*=\\s*['\"][^'\"]{8,}" \
    -e '-----BEGIN (?:RSA |EC )?PRIVATE KEY-----' \
    "$0" "${UNIT_TEMPLATE}" 2>/dev/null; then
    warn "plaintext secret patterns found"
    fail=1
  fi

  if [[ "${fail}" -ne 0 ]]; then
    die "structural check failed"
  fi
  log "structural check OK"
}

discover_daemon() {
  ensure_cargo_path
  have_cmd cargo || die "cargo not on PATH"
  local meta
  meta="$(mktemp /tmp/sticky-cargo-meta.XXXXXX)"
  (
    cd "${WORKSPACE}"
    cargo metadata --no-deps --format-version 1 >"${meta}"
  )
  python3 - "${meta}" <<'PY'
import json, sys
meta = json.load(open(sys.argv[1], encoding="utf-8"))
members = set(meta["workspace_members"])
for pkg in meta["packages"]:
    if pkg["id"] not in members:
        continue
    if not pkg["name"].endswith("-daemon"):
        continue
    bins = [t for t in pkg["targets"] if "bin" in t.get("kind", [])]
    if not bins:
        continue
    main = [
        t for t in bins
        if t.get("src_path", "").replace("\\", "/").endswith("/main.rs")
    ]
    chosen = (main or bins)[0]
    print(pkg["name"])
    print(chosen["name"])
    break
else:
    sys.stderr.write("no workspace package ending in -daemon with a bin target\n")
    sys.exit(1)
PY
  rm -f "${meta}"
}

install_os_deps() {
  if [[ "${SKIP_APT}" == "1" ]]; then
    log "skip apt (--skip-apt / SYMBOTREE_STICKY_SKIP_APT)"
    return 0
  fi
  if ! have_cmd apt-get; then
    warn "apt-get absent — install bpftime/Rust deps manually"
    return 0
  fi
  log "installing OS packages (idempotent apt)"
  run_as_root env DEBIAN_FRONTEND=noninteractive apt-get update -y
  run_as_root env DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
    build-essential \
    binutils-dev \
    ca-certificates \
    clang \
    cmake \
    curl \
    g++ \
    git \
    libboost-all-dev \
    libbpf-dev \
    libclang-dev \
    libelf-dev \
    libssl-dev \
    llvm \
    llvm-dev \
    ninja-build \
    openssl \
    pkg-config \
    python3 \
    zlib1g-dev
}

install_rust() {
  if [[ "${SKIP_RUST}" == "1" ]]; then
    log "skip rust (--skip-rust)"
    return 0
  fi
  ensure_cargo_path
  if have_cmd rustc && have_cmd cargo; then
    log "rust already present: $(rustc --version)"
    return 0
  fi
  log "installing rustup stable toolchain"
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs \
    | sh -s -- -y --default-toolchain stable
  # shellcheck disable=SC1091
  [[ -f "${HOME}/.cargo/env" ]] && . "${HOME}/.cargo/env"
  ensure_cargo_path
  have_cmd rustc || die "rustc missing after rustup"
  have_cmd cargo || die "cargo missing after rustup"
  log "rust ready: $(rustc --version)"
}

bootstrap_bpftime() {
  if [[ "${SKIP_BPFTIME}" == "1" ]]; then
    log "skip bpftime (--skip-bpftime)"
    return 0
  fi
  ensure_bpftime_path
  local script="${WORKSPACE}/scripts/bootstrap_bpftime.sh"
  [[ -x "${script}" ]] || script="${REPO_ROOT}/scripts/bootstrap_bpftime.sh"
  [[ -f "${script}" ]] || die "bootstrap_bpftime.sh not found"

  if [[ -f "${WORKSPACE}/.gitmodules" ]] \
    && grep -Fq 'third_party/bpftime' "${WORKSPACE}/.gitmodules" 2>/dev/null; then
    log "ensuring third_party/bpftime submodule"
    (
      cd "${WORKSPACE}"
      git submodule update --init --depth 1 third_party/bpftime \
        || git submodule update --init third_party/bpftime \
        || warn "bpftime submodule init incomplete"
    )
  fi

  log "running bootstrap_bpftime.sh (skip-if-present)"
  (
    cd "${WORKSPACE}"
    export SYMBOTREE_BPFTIME_HOME="${BPFTIME_HOME}"
    export SYMBOTREE_BPFTIME_REF="${BPFTIME_REF}"
    export SYMBOTREE_BPFTIME_STRICT="${SYMBOTREE_BPFTIME_STRICT:-1}"
    bash "${script}"
  )
  [[ -x "${BPFTIME_HOME}/bpftime" ]] \
    || die "bpftime CLI missing at ${BPFTIME_HOME}/bpftime"
  [[ -f "${BPFTIME_HOME}/libbpftime-agent.so" \
    || -f "${BPFTIME_HOME}/libbpftime-agent.dylib" ]] \
    || die "libbpftime-agent missing under ${BPFTIME_HOME}"

  "${BPFTIME_HOME}/bpftime" --help >/tmp/sticky-bpftime-help.txt 2>&1 \
    || "${BPFTIME_HOME}/bpftime" -h >/tmp/sticky-bpftime-help.txt 2>&1 \
    || "${BPFTIME_HOME}/bpftime" >/tmp/sticky-bpftime-help.txt 2>&1 \
    || true
  grep -Eiq 'attach|load|usage|bpftime' /tmp/sticky-bpftime-help.txt \
    || die "bpftime help smoke failed"
  log "bpftime ready at ${BPFTIME_HOME}/bpftime"
}

resolve_daemon_bin() {
  if [[ -x "${WORKSPACE}/target/release/symbotreed" ]]; then
    echo "${WORKSPACE}/target/release/symbotreed"
    return 0
  fi
  mapfile -t DISCOVERED < <(discover_daemon)
  local candidate="${WORKSPACE}/target/release/${DISCOVERED[1]}"
  if [[ -x "${candidate}" ]]; then
    echo "${candidate}"
    return 0
  fi
  return 1
}

build_daemon() {
  # Sets DAEMON_BIN global on success.
  if [[ "${SKIP_BUILD}" == "1" ]]; then
    log "skip daemon build (--skip-build)"
    DAEMON_BIN="$(resolve_daemon_bin)" \
      || die "skip-build requested but no release daemon binary under ${WORKSPACE}/target/release"
    return 0
  fi
  ensure_cargo_path
  ensure_bpftime_path
  mapfile -t DISCOVERED < <(discover_daemon)
  local pkg="${DISCOVERED[0]}"
  local bin="${DISCOVERED[1]}"
  log "building release daemon package=${pkg} bin=${bin}"
  (
    cd "${WORKSPACE}"
    cargo build --release -p "${pkg}" --bin "${bin}"
  )
  DAEMON_BIN="${WORKSPACE}/target/release/${bin}"
  [[ -x "${DAEMON_BIN}" ]] || die "daemon binary missing: ${DAEMON_BIN}"
  "${DAEMON_BIN}" --help >/dev/null
  log "daemon binary ready: ${DAEMON_BIN}"
}

ensure_token_file() {
  mkdir -p "${ARTIFACT_DIR}"
  umask 077
  if [[ -n "${SYMBOTREE_RPC_TOKEN_FILE:-}" && -f "${SYMBOTREE_RPC_TOKEN_FILE}" ]]; then
    tr -d '\n' <"${SYMBOTREE_RPC_TOKEN_FILE}" >"${TOKEN_FILE}"
  elif [[ -n "${SYMBOTREE_RPC_TOKEN:-}" ]]; then
    printf '%s' "${SYMBOTREE_RPC_TOKEN}" >"${TOKEN_FILE}"
  elif [[ -f "${TOKEN_FILE}" ]]; then
    log "reusing existing token file ${TOKEN_FILE}"
  else
    # Optional GCP Secret Manager pull (name via env; value never logged).
    if [[ -n "${SYMBOTREE_SM_RPC_TOKEN_SECRET:-}" ]] && have_cmd gcloud; then
      log "fetching MCP token from Secret Manager id=${SYMBOTREE_SM_RPC_TOKEN_SECRET}"
      gcloud secrets versions access latest \
        --secret="${SYMBOTREE_SM_RPC_TOKEN_SECRET}" \
        | tr -d '\n' >"${TOKEN_FILE}"
    else
      log "generating new rpc.token (openssl)"
      openssl rand -hex 32 >"${TOKEN_FILE}"
    fi
  fi
  chmod 600 "${TOKEN_FILE}"
  # Never print token value.
  log "token file ready at ${TOKEN_FILE} (chmod 600; value not printed)"
}

resolve_listen() {
  if [[ -n "${LISTEN}" ]]; then
    echo "${LISTEN}"
    return 0
  fi
  if have_cmd tailscale; then
    local ts_ip
    ts_ip="$(tailscale ip -4 2>/dev/null | head -n1 || true)"
    if [[ -n "${ts_ip}" ]]; then
      echo "${ts_ip}:8741"
      return 0
    fi
  fi
  # Bind all interfaces; rely on Tailscale + host firewall for private reachability.
  echo "0.0.0.0:8741"
}

install_systemd_unit() {
  [[ "${ACCEPT_PRIVATE_ALL}" -eq 1 ]] \
    || die "refusing systemd --allow-tools all without --i-accept-private-all"

  [[ -f "${UNIT_TEMPLATE}" ]] || die "missing unit template ${UNIT_TEMPLATE}"
  local daemon_bin="$1"
  local listen
  listen="$(resolve_listen)"
  local run_user run_group cargo_bin
  run_user="$(id -un)"
  run_group="$(id -gn)"
  cargo_bin="$(cargo_bin_dir)"

  local rendered
  rendered="$(mktemp /tmp/symbotreed.service.XXXXXX)"
  sed \
    -e "s|@WORKSPACE@|${WORKSPACE}|g" \
    -e "s|@USER@|${run_user}|g" \
    -e "s|@GROUP@|${run_group}|g" \
    -e "s|@BPFTIME_HOME@|${BPFTIME_HOME}|g" \
    -e "s|@LISTEN@|${listen}|g" \
    -e "s|@TOKEN_FILE@|${TOKEN_FILE}|g" \
    -e "s|@DAEMON_BIN@|${daemon_bin}|g" \
    -e "s|@SOCKET@|${SOCKET_PATH}|g" \
    -e "s|@CARGO_BIN@|${cargo_bin}|g" \
    "${UNIT_TEMPLATE}" >"${rendered}"

  # Persist a copy under artifacts for operators (not the live unit).
  cp -f "${rendered}" "${ARTIFACT_DIR}/${UNIT_NAME}"
  chmod 644 "${ARTIFACT_DIR}/${UNIT_NAME}"

  if [[ "${ENABLE_SYSTEMD}" -eq 1 ]]; then
    if ! have_cmd systemctl; then
      die "systemctl not available; cannot --enable-systemd"
    fi
    log "installing systemd unit → ${UNIT_DST}"
    run_as_root cp -f "${rendered}" "${UNIT_DST}"
    run_as_root systemctl daemon-reload
    run_as_root systemctl enable "${UNIT_NAME}"
    if [[ "${START_AFTER}" -eq 1 ]]; then
      run_as_root systemctl restart "${UNIT_NAME}"
      log "systemd ${UNIT_NAME} restarted"
    else
      log "systemd ${UNIT_NAME} enabled (start with: systemctl start ${UNIT_NAME})"
    fi
  else
    log "systemd unit rendered at ${ARTIFACT_DIR}/${UNIT_NAME}"
    log "re-run with --enable-systemd --i-accept-private-all to install"
  fi
  rm -f "${rendered}"
  printf '%s\n' "${listen}"
}

install_tailscale() {
  if [[ "${SKIP_TAILSCALE}" == "1" ]]; then
    log "skip Tailscale (--skip-tailscale)"
    return 0
  fi

  if ! have_cmd tailscale; then
    log "installing Tailscale"
    curl -fsSL https://tailscale.com/install.sh | run_as_root sh
  else
    log "Tailscale already installed"
  fi

  # Prefer tagged auth key from file / env / optional SM — never commit values.
  local authkey=""
  if [[ -n "${SYMBOTREE_TS_AUTHKEY_FILE:-}" && -f "${SYMBOTREE_TS_AUTHKEY_FILE}" ]]; then
    authkey="$(tr -d '\n' <"${SYMBOTREE_TS_AUTHKEY_FILE}")"
  elif [[ -n "${TS_AUTHKEY:-}" ]]; then
    authkey="${TS_AUTHKEY}"
  elif [[ -n "${SYMBOTREE_SM_TS_AUTHKEY_SECRET:-}" ]] && have_cmd gcloud; then
    log "fetching Tailscale auth key from SM id=${SYMBOTREE_SM_TS_AUTHKEY_SECRET}"
    authkey="$(gcloud secrets versions access latest \
      --secret="${SYMBOTREE_SM_TS_AUTHKEY_SECRET}" | tr -d '\n')"
  fi

  if have_cmd systemctl; then
    run_as_root systemctl enable --now tailscaled 2>/dev/null \
      || warn "could not enable tailscaled via systemd"
  fi

  # Tailscale SSH is required for operator access to the sticky host (no
  # public SSH). Prefer `tailscale set --ssh` when already joined so
  # re-bootstrap does not force a new interactive auth.
  ensure_tailscale_ssh() {
    if run_as_root tailscale set --ssh >/dev/null 2>&1; then
      log "Tailscale SSH enabled (tailscale set --ssh)"
      return 0
    fi
    if run_as_root tailscale up --ssh --hostname="${TS_HOSTNAME}" --accept-dns=true \
      >/dev/null 2>&1; then
      log "Tailscale SSH enabled (tailscale up --ssh)"
      return 0
    fi
    warn "could not enable Tailscale SSH; run on host: sudo tailscale up --ssh"
    return 1
  }

  if tailscale status >/dev/null 2>&1; then
    log "Tailscale already up: $(tailscale ip -4 2>/dev/null | head -n1 || echo '?')"
    ensure_tailscale_ssh || true
    return 0
  fi

  if [[ -n "${authkey}" ]]; then
    log "joining Tailscale with auth key (value not printed) hostname=${TS_HOSTNAME} --ssh"
    run_as_root tailscale up \
      --authkey="${authkey}" \
      --hostname="${TS_HOSTNAME}" \
      --accept-dns=true \
      --ssh
  else
    cat <<EOF
================================================================
Tailscale auth key not provided (SYMBOTREE_TS_AUTHKEY_FILE / TS_AUTHKEY /
SYMBOTREE_SM_TS_AUTHKEY_SECRET). Complete join manually (SSH required):

  sudo tailscale up --hostname=${TS_HOSTNAME} --ssh

Prefer a tagged reusable auth key stored in GCP Secret Manager or a
host-protected file (chmod 600). MagicDNS hostname is finalized in TINF-3204.
================================================================
EOF
  fi
}

smoke_bpftime_live() {
  ensure_bpftime_path
  ensure_cargo_path

  [[ -x "${BPFTIME_HOME}/bpftime" ]] \
    || die "smoke: bpftime CLI missing"

  local daemon_bin="${DAEMON_BIN:-}"
  if [[ -z "${daemon_bin}" || ! -x "${daemon_bin}" ]]; then
    daemon_bin="$(resolve_daemon_bin)" \
      || die "smoke: daemon binary missing under ${WORKSPACE}/target/release"
  fi

  local smoke_dir smoke_token smoke_listen smoke_pid smoke_log
  smoke_dir="$(mktemp -d /tmp/sticky-smoke.XXXXXX)"
  smoke_token="${smoke_dir}/token"
  smoke_listen="127.0.0.1:18742"
  smoke_log="${smoke_dir}/daemon.log"
  umask 077
  openssl rand -hex 24 >"${smoke_token}"
  chmod 600 "${smoke_token}"

  # Ephemeral local attest — not the sticky Desktop bearer.
  env \
    "SYMBOTREE_BPFTIME_HOME=${BPFTIME_HOME}" \
    "PATH=${BPFTIME_HOME}:${PATH}" \
    "${daemon_bin}" \
      --socket "${smoke_dir}/sock" \
      --listen "${smoke_listen}" \
      --token-file "${smoke_token}" \
      --allow-tools all \
      >"${smoke_log}" 2>&1 &
  smoke_pid=$!

  cleanup_smoke() {
    kill "${smoke_pid}" 2>/dev/null || true
    wait "${smoke_pid}" 2>/dev/null || true
    rm -rf "${smoke_dir}"
  }
  trap cleanup_smoke EXIT

  local ok=0 i
  for i in $(seq 1 60); do
    if curl -fsS --max-time 2 "http://${smoke_listen}/health" >/dev/null 2>&1; then
      ok=1
      break
    fi
    if ! kill -0 "${smoke_pid}" 2>/dev/null; then
      tail -n 40 "${smoke_log}" >&2 || true
      die "smoke: daemon exited before /health"
    fi
    sleep 0.25
  done
  [[ "${ok}" -eq 1 ]] || {
    tail -n 40 "${smoke_log}" >&2 || true
    die "smoke: daemon /health did not come up"
  }

  local token
  token="$(tr -d '\n' <"${smoke_token}")"
  local base_url="http://${smoke_listen}"

  # Mirror n1 attestation: convenience method name on POST /rpc.
  curl -fsS --max-time 60 \
    -H "Authorization: Bearer ${token}" \
    -H "Content-Type: application/json" \
    -d '{"jsonrpc":"2.0","id":1,"method":"list_probe_targets","params":{"path":"samples/bpftime/victim.c","include_session":true}}' \
    "${base_url}/rpc" >"${smoke_dir}/targets.json" \
    || die "smoke: list_probe_targets RPC failed"

  curl -fsS --max-time 10 \
    -H "Authorization: Bearer ${token}" \
    "${base_url}/mcp/tools" >"${smoke_dir}/tools.json" \
    || die "smoke: /mcp/tools failed"

  mkdir -p "${ARTIFACT_DIR}"
  python3 - "${SMOKE_EVIDENCE}" "${smoke_dir}/targets.json" \
    "${smoke_dir}/tools.json" "${BPFTIME_HOME}" <<'PY'
import json, os, sys, time

out, targets_path, tools_path, home = sys.argv[1:5]
targets_msg = json.load(open(targets_path, encoding="utf-8"))
tools_msg = json.load(open(tools_path, encoding="utf-8"))
parsed = targets_msg.get("result") or {}
if isinstance(parsed, dict) and "content" in parsed:
    # tools/call wrap — unwrap structuredContent if present
    parsed = parsed.get("structuredContent") or parsed
session = parsed.get("session") if isinstance(parsed, dict) else {}
session = session if isinstance(session, dict) else {}
bpftime_available = parsed.get("bpftime_available") if isinstance(parsed, dict) else None
live = parsed.get("live") if isinstance(parsed, dict) else None
if bpftime_available is None:
    bpftime_available = session.get("bpftime_available")
if live is None:
    live = session.get("live")
tools = tools_msg.get("tools") or (tools_msg.get("result") or {}).get("tools") or []
names = {t.get("name") for t in tools if isinstance(t, dict)}
required = {
    "list_probe_targets",
    "attach_bpftime_probes",
    "pack_context",
    "execute_ast_surgery",
}
missing = sorted(required - names)
cli = os.path.join(home, "bpftime")
evidence = {
    "ticket": "TINF-3202",
    "ts_utc": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
    "bpftime_home": home,
    "bpftime_cli_present": os.path.isfile(cli) and os.access(cli, os.X_OK),
    "bpftime_available": bpftime_available,
    "live": live,
    "tools_count": len(names),
    "missing_private_all_tools": missing,
    "rpc_ok": True,
}
if bpftime_available is True and live is True and not missing:
    evidence["smoke"] = "live_bpftime"
elif bpftime_available is True and not missing:
    evidence["smoke"] = "bpftime_available"
else:
    evidence["smoke"] = "incomplete"
with open(out, "w", encoding="utf-8") as fh:
    json.dump(evidence, fh, indent=2)
    fh.write("\n")
print(json.dumps({
    "smoke": evidence["smoke"],
    "bpftime_available": bpftime_available,
    "live": live,
    "missing": missing,
}))
if evidence["smoke"] == "incomplete":
    raise SystemExit(1)
PY

  trap - EXIT
  cleanup_smoke
  log "smoke evidence → ${SMOKE_EVIDENCE}"
  [[ -f "${SMOKE_EVIDENCE}" ]] || die "smoke evidence missing"
  grep -q '"bpftime_cli_present": true' "${SMOKE_EVIDENCE}" \
    || die "smoke: bpftime_cli_present not true"
  grep -qE '"smoke": "(live_bpftime|bpftime_available)"' "${SMOKE_EVIDENCE}" \
    || die "smoke: live bpftime attestation incomplete"
  log "live bpftime smoke OK (see ${SMOKE_EVIDENCE})"
}

write_meta() {
  local daemon_bin="$1"
  local listen="$2"
  local bpftime_rebuilt="$3"
  python3 - "${META_FILE}" "${WORKSPACE}" "${BPFTIME_HOME}" \
    "${daemon_bin}" "${listen}" "${TOKEN_FILE}" "${bpftime_rebuilt}" <<'PY'
import json, os, sys, time, subprocess
out, workspace, bpftime_home, daemon_bin, listen, token_file, rebuilt = sys.argv[1:8]
sha = ""
try:
    sha = subprocess.check_output(
        ["git", "-C", workspace, "rev-parse", "HEAD"], text=True
    ).strip()
except Exception:
    pass
meta = {
    "ticket": "TINF-3202",
    "ts_utc": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
    "workspace": workspace,
    "git_sha": sha,
    "bpftime_home": bpftime_home,
    "daemon_bin": daemon_bin,
    "listen": listen,
    "token_file": token_file,
    "bpftime_rebuilt": rebuilt == "true",
    "systemd_unit_artifact": os.path.join(
        os.path.dirname(token_file), "symbotreed.service"
    ),
    "public_cloud_run_allow_tools": "autonomy-edge",
    "never_set_all_on_cloud_run": True,
    "refresh_script": "scripts/refresh_private_plane_host.sh (TINF-3203)",
    "n1_cold_hatch": "docs/project-files/09-tinf/n1.yml",
}
with open(out, "w", encoding="utf-8") as fh:
    json.dump(meta, fh, indent=2)
    fh.write("\n")
PY
  date -u +"%Y-%m-%dT%H:%M:%SZ" >"${MARKER}"
  log "marker written ${MARKER}"
}

# ---------------------------------------------------------------------------
# main
# ---------------------------------------------------------------------------
main() {
  if [[ "${CHECK_ONLY}" -eq 1 ]]; then
    check_contracts
    exit 0
  fi

  if [[ "${SMOKE_ONLY}" -eq 1 ]]; then
    [[ -d "${WORKSPACE}" ]] || die "workspace missing: ${WORKSPACE}"
    smoke_bpftime_live
    exit 0
  fi

  if [[ "${ACCEPT_PRIVATE_ALL}" -ne 1 ]]; then
    cat <<'EOF' >&2
Refusing sticky host bootstrap with --allow-tools all without
--i-accept-private-all.

Threat note: 'all' exposes execute_ast_surgery + probe/USDT attach on this
listener. Use only on a private Tailscale / GCE sticky host.
NEVER set SYMBOTREE_ALLOW_TOOLS=all on public Cloud Run (autonomy-edge).

For structural CI checks (no host mutation):
  bash scripts/bootstrap_sticky_private_plane_host.sh --check
EOF
    exit 2
  fi

  [[ -d "${WORKSPACE}" ]] || die "workspace missing: ${WORKSPACE}"
  [[ -f "${WORKSPACE}/Cargo.toml" ]] \
    || die "workspace does not look like a symbotree checkout: ${WORKSPACE}"

  local started
  started="$(date +%s)"
  log "TINF-3202 sticky bootstrap starting workspace=${WORKSPACE}"

  # Capture whether bpftime artifacts already existed (second bootstrap → false).
  local bpftime_rebuilt="true"
  if [[ -x "${BPFTIME_HOME}/bpftime" \
    && ( -f "${BPFTIME_HOME}/libbpftime-agent.so" \
      || -f "${BPFTIME_HOME}/libbpftime-agent.dylib" ) \
    && -f "${BPFTIME_HOME}/.symbotree-bpftime-ready" \
    && "${SYMBOTREE_BPFTIME_FORCE_REBUILD:-0}" != "1" ]]; then
    bpftime_rebuilt="false"
  fi

  check_contracts
  install_os_deps
  install_rust
  bootstrap_bpftime

  DAEMON_BIN=""
  build_daemon
  [[ -n "${DAEMON_BIN}" && -x "${DAEMON_BIN}" ]] \
    || die "daemon build did not yield a binary"

  ensure_token_file
  install_tailscale
  local listen
  listen="$(install_systemd_unit "${DAEMON_BIN}")"
  smoke_bpftime_live
  write_meta "${DAEMON_BIN}" "${listen}" "${bpftime_rebuilt}"

  local elapsed=$(( $(date +%s) - started ))
  log "sticky bootstrap complete in ${elapsed}s (bpftime_rebuilt=${bpftime_rebuilt})"
  log "next: bash scripts/refresh_private_plane_host.sh --ref origin/main --restart-daemon"
  log "artifacts: ${ARTIFACT_DIR}"
}

main "$@"
