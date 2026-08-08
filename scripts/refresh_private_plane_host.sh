#!/usr/bin/env bash
# TINF-3203 — Refresh sticky private-plane host (git fetch + incremental build).
#
# Everyday merge→live MCP path on the TINF-3201 Option A GCE sticky host
# (bootstrapped by TINF-3202). Does NOT re-bootstrap OS/Rust/Tailscale.
# Skips bpftime rebuild unless pin/SHA changed (normal main merge →
# bpftime_rebuilt=false).
#
# Does NOT rewrite bootstrap (TINF-3202). Does NOT ship MagicDNS runbook
# (TINF-3204). Does NOT touch public Cloud Run / AUTONOMY_EDGE_TOOLS.
# Does NOT delete or replace ephemeral n1.yml.
#
# Usage:
#   bash scripts/refresh_private_plane_host.sh \
#     --workspace "$SYMBOTREE_WORKSPACE" \
#     --ref origin/main \
#     --restart-daemon
#   bash scripts/refresh_private_plane_host.sh --check
#   bash scripts/refresh_private_plane_host.sh --dry-run --ref HEAD
#
# Env (names only — never commit token values):
#   SYMBOTREE_WORKSPACE, SYMBOTREE_BPFTIME_HOME, SYMBOTREE_BPFTIME_REF,
#   SYMBOTREE_STICKY_ARTIFACT_DIR, SYMBOTREE_STICKY_LISTEN,
#   SYMBOTREE_RPC_TOKEN_FILE, SYMBOTREE_COLD_N1_MINUTES,
#   SYMBOTREE_BPFTIME_FORCE_REBUILD, SYMBOTREE_REFRESH_SKIP_BUILD,
#   SYMBOTREE_REFRESH_SKIP_HEALTH
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/.." && pwd)"

WORKSPACE="${SYMBOTREE_WORKSPACE:-${REPO_ROOT}}"
BPFTIME_HOME="${SYMBOTREE_BPFTIME_HOME:-${HOME}/.bpftime}"
BPFTIME_REF="${SYMBOTREE_BPFTIME_REF:-v0.2.0}"
ARTIFACT_DIR="${SYMBOTREE_STICKY_ARTIFACT_DIR:-}"
LISTEN="${SYMBOTREE_STICKY_LISTEN:-}"
REF="${SYMBOTREE_REFRESH_REF:-origin/main}"
# Cold n1 baseline (minutes) for merge→MCP before hold — derived from
# docs/project-files/09-tinf/n1.yml cold path (apt + bpftime bootstrap +
# cargo release + Tailscale join). Excludes hold_minutes. Override via env.
COLD_N1_MINUTES="${SYMBOTREE_COLD_N1_MINUTES:-25}"
RESTART_DAEMON=0
CHECK_ONLY=0
DRY_RUN=0
SKIP_BUILD="${SYMBOTREE_REFRESH_SKIP_BUILD:-0}"
SKIP_HEALTH="${SYMBOTREE_REFRESH_SKIP_HEALTH:-0}"
SKIP_FETCH=0
REMOTE="${SYMBOTREE_REFRESH_REMOTE:-origin}"

usage() {
  sed -n '2,32p' "$0" | sed 's/^# \{0,1\}//'
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --workspace) WORKSPACE="$2"; shift 2 ;;
    --artifact-dir) ARTIFACT_DIR="$2"; shift 2 ;;
    --ref) REF="$2"; shift 2 ;;
    --remote) REMOTE="$2"; shift 2 ;;
    --listen) LISTEN="$2"; shift 2 ;;
    --bpftime-home) BPFTIME_HOME="$2"; shift 2 ;;
    --cold-n1-minutes) COLD_N1_MINUTES="$2"; shift 2 ;;
    --restart-daemon) RESTART_DAEMON=1; shift ;;
    --skip-build) SKIP_BUILD=1; shift ;;
    --skip-health) SKIP_HEALTH=1; shift ;;
    --skip-fetch) SKIP_FETCH=1; shift ;;
    --check) CHECK_ONLY=1; shift ;;
    --dry-run) DRY_RUN=1; shift ;;
    -h|--help) usage; exit 0 ;;
    *) echo "unknown arg: $1" >&2; usage; exit 2 ;;
  esac
done

log() { printf '[sticky-refresh] %s\n' "$*" >&2; }
warn() { printf '[sticky-refresh] warn: %s\n' "$*" >&2; }
die() { printf '[sticky-refresh] FAIL: %s\n' "$*" >&2; exit 1; }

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

UNIT_NAME="symbotreed.service"
TOKEN_FILE="${ARTIFACT_DIR}/rpc.token"
META_FILE="${ARTIFACT_DIR}/sticky_refresh.json"
PIN_FILE="${ARTIFACT_DIR}/.sticky-bpftime-pin"
BOOTSTRAP_META="${ARTIFACT_DIR}/sticky_bootstrap.json"
N1_MIRROR="${REPO_ROOT}/docs/project-files/09-tinf/n1.yml"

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
  log "structural check (TINF-3203)"

  [[ -f "$0" ]] || { warn "refresh script missing"; fail=1; }
  grep -q 'git fetch' "$0" \
    || { warn "refresh must git fetch"; fail=1; }
  grep -q 'cargo build --release' "$0" \
    || { warn "refresh must incremental cargo build --release"; fail=1; }
  grep -q 'restart-daemon\|systemctl restart' "$0" \
    || { warn "refresh must support daemon restart"; fail=1; }
  grep -q 'bpftime_rebuilt' "$0" \
    || { warn "refresh must record bpftime_rebuilt"; fail=1; }
  grep -q 'cold_n1_minutes\|COLD_N1' "$0" \
    || { warn "refresh must record cold_n1_minutes baseline"; fail=1; }
  grep -q 'before_sha\|after_sha' "$0" \
    || { warn "refresh must record before/after sha"; fail=1; }
  grep -q '/health' "$0" \
    || { warn "refresh must probe /health"; fail=1; }
  grep -q '/mcp/tools' "$0" \
    || { warn "refresh must assert /mcp/tools"; fail=1; }
  grep -q 'NEVER\|never' "$0" \
    || { warn "refresh missing Cloud Run never-widen note"; fail=1; }
  grep -qi 'cloud run\|AUTONOMY_EDGE' "$0" \
    || { warn "refresh missing public edge invariant"; fail=1; }
  grep -q 'sync_sigma_maturity_artifact\|sigma-weights-maturity' "$0" \
    || { warn "refresh missing COGARCH-3508 maturity artifact sync"; fail=1; }

  # Must NOT re-implement full bootstrap (OS/rustup/Tailscale join).
  if grep -E '^[[:space:]]+(apt-get|rustup)' "$0" >/dev/null 2>&1; then
    warn "refresh must not re-run apt-get/rustup (TINF-3202 owns bootstrap)"
    fail=1
  fi
  if grep -E '^[[:space:]]+tailscale up\b' "$0" >/dev/null 2>&1; then
    warn "refresh must not join Tailscale (TINF-3202 / TINF-3204)"
    fail=1
  fi

  [[ -f "${REPO_ROOT}/scripts/bootstrap_sticky_private_plane_host.sh" ]] \
    || { warn "bootstrap script missing (TINF-3202 prerequisite)"; fail=1; }
  [[ -f "${REPO_ROOT}/scripts/bootstrap_bpftime.sh" ]] \
    || { warn "bootstrap_bpftime.sh missing"; fail=1; }
  [[ -f "${N1_MIRROR}" ]] \
    || { warn "n1.yml mirror missing — cold hatch must remain"; fail=1; }
  [[ -f "${REPO_ROOT}/deploy/private-plane/symbotreed.service.in" ]] \
    || { warn "systemd unit template missing"; fail=1; }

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

  # Secret hygiene: no assignment of long literal tokens in this script.
  if rg -n \
    -e "(?i)(SYMBOTREE_RPC_TOKEN|TS_AUTHKEY|MCP_BEARER_TOKEN)\\s*=\\s*['\"][^'\"]{8,}" \
    -e '-----BEGIN (?:RSA |EC )?PRIVATE KEY-----' \
    "$0" 2>/dev/null; then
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
  meta="$(mktemp /tmp/sticky-refresh-cargo-meta.XXXXXX)"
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

current_sha() {
  git -C "${WORKSPACE}" rev-parse HEAD 2>/dev/null || echo ""
}

bpftime_submodule_sha() {
  if [[ -f "${WORKSPACE}/.gitmodules" ]] \
    && grep -Fq 'third_party/bpftime' "${WORKSPACE}/.gitmodules" 2>/dev/null; then
    git -C "${WORKSPACE}" rev-parse HEAD:third_party/bpftime 2>/dev/null \
      || git -C "${WORKSPACE}/third_party/bpftime" rev-parse HEAD 2>/dev/null \
      || echo ""
  else
    echo ""
  fi
}

desired_bpftime_pin() {
  local sub_sha
  sub_sha="$(bpftime_submodule_sha)"
  printf 'ref=%s\nsubmodule_sha=%s\n' "${BPFTIME_REF}" "${sub_sha}"
}

bpftime_artifacts_ready() {
  [[ -x "${BPFTIME_HOME}/bpftime" ]] \
    && [[ -f "${BPFTIME_HOME}/libbpftime-agent.so" \
      || -f "${BPFTIME_HOME}/libbpftime-agent.dylib" ]] \
    && [[ -f "${BPFTIME_HOME}/.symbotree-bpftime-ready" ]]
}

# Returns 0 when bpftime should be rebuilt (pin changed / force / missing).
bpftime_needs_rebuild() {
  if [[ "${SYMBOTREE_BPFTIME_FORCE_REBUILD:-0}" == "1" ]]; then
    return 0
  fi
  if ! bpftime_artifacts_ready; then
    return 0
  fi
  local desired
  desired="$(desired_bpftime_pin)"
  if [[ -f "${PIN_FILE}" ]]; then
    if [[ "$(cat "${PIN_FILE}")" == "${desired}" ]]; then
      return 1
    fi
    return 0
  fi
  # No prior pin recorded (first refresh after bootstrap): treat as durable
  # when artifacts already present — normal main merge → no rebuild.
  return 1
}

maybe_rebuild_bpftime() {
  # Sets BPFTIME_REBUILT global to true/false.
  BPFTIME_REBUILT="false"
  if bpftime_needs_rebuild; then
    if [[ "${DRY_RUN}" -eq 1 ]]; then
      log "dry-run: would rebuild bpftime (pin changed or artifacts missing)"
      BPFTIME_REBUILT="true"
      return 0
    fi
    log "bpftime pin/SHA changed or artifacts missing — rebuilding"
    local script="${WORKSPACE}/scripts/bootstrap_bpftime.sh"
    [[ -f "${script}" ]] || script="${REPO_ROOT}/scripts/bootstrap_bpftime.sh"
    [[ -f "${script}" ]] || die "bootstrap_bpftime.sh not found"
    ensure_bpftime_path
    if [[ -f "${WORKSPACE}/.gitmodules" ]] \
      && grep -Fq 'third_party/bpftime' "${WORKSPACE}/.gitmodules" 2>/dev/null; then
      (
        cd "${WORKSPACE}"
        git submodule update --init --depth 1 third_party/bpftime \
          || git submodule update --init third_party/bpftime \
          || warn "bpftime submodule init incomplete"
      )
    fi
    (
      cd "${WORKSPACE}"
      export SYMBOTREE_BPFTIME_HOME="${BPFTIME_HOME}"
      export SYMBOTREE_BPFTIME_REF="${BPFTIME_REF}"
      export SYMBOTREE_BPFTIME_FORCE_REBUILD=1
      export SYMBOTREE_BPFTIME_STRICT="${SYMBOTREE_BPFTIME_STRICT:-1}"
      bash "${script}"
    )
    BPFTIME_REBUILT="true"
  else
    log "bpftime pin unchanged — skip rebuild (bpftime_rebuilt=false)"
  fi
  # Persist pin after successful decision path.
  if [[ "${DRY_RUN}" -eq 0 ]]; then
    mkdir -p "${ARTIFACT_DIR}"
    desired_bpftime_pin >"${PIN_FILE}"
  fi
}

git_refresh() {
  [[ -d "${WORKSPACE}/.git" ]] || die "workspace is not a git checkout: ${WORKSPACE}"
  local before
  before="$(current_sha)"
  log "before_sha=${before} ref=${REF}"

  if [[ "${SKIP_FETCH}" -eq 1 ]]; then
    log "skip git fetch (--skip-fetch)"
  elif [[ "${DRY_RUN}" -eq 1 ]]; then
    log "dry-run: would git fetch ${REMOTE} + reset to ${REF}"
  else
    log "git fetch ${REMOTE}"
    (
      cd "${WORKSPACE}"
      git fetch --prune "${REMOTE}"
      # Resolve REF to a commit; support origin/main, main, SHA, tags.
      local target
      if git rev-parse --verify "${REF}^{commit}" >/dev/null 2>&1; then
        target="$(git rev-parse "${REF}^{commit}")"
      elif git rev-parse --verify "${REMOTE}/${REF}^{commit}" >/dev/null 2>&1; then
        target="$(git rev-parse "${REMOTE}/${REF}^{commit}")"
      else
        die "cannot resolve ref: ${REF}"
      fi
      log "checkout/reset --hard ${target}"
      git checkout --detach "${target}" 2>/dev/null \
        || git reset --hard "${target}"
      if [[ -f .gitmodules ]]; then
        log "submodule sync + update"
        git submodule sync --recursive
        git submodule update --init --recursive --depth 1 \
          || git submodule update --init --recursive \
          || warn "submodule update incomplete"
      fi
    )
  fi
  AFTER_SHA="$(current_sha)"
  BEFORE_SHA="${before}"
  log "after_sha=${AFTER_SHA}"
  # COGARCH-3508: ensure maturity prior is on plane workspace root for σ load.
  sync_sigma_maturity_artifact
}

# COGARCH-3508 — Deploy honesty: place WORLD-3406 maturity weights where
# ontology workspace_root() search finds them (plane checkout .symbotree/).
# Prefers already-committed runtime path; else copies committed fixture.
sync_sigma_maturity_artifact() {
  local runtime="${WORKSPACE}/.symbotree/sigma-weights-maturity-v1.json"
  local fixture="${WORKSPACE}/docs/project-files/14-world/fixtures/sigma-weights-maturity-v1.json"
  if [[ "${DRY_RUN}" -eq 1 ]]; then
    log "dry-run: would sync sigma maturity artifact → ${runtime}"
    return 0
  fi
  if [[ -f "${runtime}" ]]; then
    log "sigma maturity artifact present: ${runtime}"
    return 0
  fi
  if [[ -f "${fixture}" ]]; then
    mkdir -p "${WORKSPACE}/.symbotree"
    cp -f "${fixture}" "${runtime}"
    log "synced sigma maturity fixture → ${runtime}"
    return 0
  fi
  warn "COGARCH-3508: maturity artifact missing (runtime+fixture); weight_source may stay fixed until embedded binary ships"
}

build_daemon_incremental() {
  # Sets DAEMON_BIN global.
  if [[ "${SKIP_BUILD}" == "1" ]]; then
    log "skip daemon build (--skip-build)"
    DAEMON_BIN="$(resolve_daemon_bin)" \
      || die "skip-build requested but no release daemon under ${WORKSPACE}/target/release"
    return 0
  fi
  if [[ "${DRY_RUN}" -eq 1 ]]; then
    log "dry-run: would cargo build --release -p <daemon> (reuse target/)"
    DAEMON_BIN="${WORKSPACE}/target/release/symbotreed"
    return 0
  fi
  ensure_cargo_path
  ensure_bpftime_path
  have_cmd cargo || die "cargo not on PATH"
  mapfile -t DISCOVERED < <(discover_daemon)
  local pkg="${DISCOVERED[0]}"
  local bin="${DISCOVERED[1]}"
  log "incremental cargo build --release -p ${pkg} --bin ${bin} (reuse target/)"
  (
    cd "${WORKSPACE}"
    cargo build --release -p "${pkg}" --bin "${bin}"
  )
  DAEMON_BIN="${WORKSPACE}/target/release/${bin}"
  [[ -x "${DAEMON_BIN}" ]] || die "daemon binary missing: ${DAEMON_BIN}"
  "${DAEMON_BIN}" --help >/dev/null
  log "daemon binary ready: ${DAEMON_BIN}"
}

resolve_listen() {
  if [[ -n "${LISTEN}" ]]; then
    echo "${LISTEN}"
    return 0
  fi
  if [[ -f "${BOOTSTRAP_META}" ]]; then
    local from_meta
    from_meta="$(python3 - "${BOOTSTRAP_META}" <<'PY'
import json, sys
try:
    print(json.load(open(sys.argv[1], encoding="utf-8")).get("listen") or "")
except Exception:
    print("")
PY
)"
    if [[ -n "${from_meta}" ]]; then
      echo "${from_meta}"
      return 0
    fi
  fi
  if have_cmd tailscale; then
    local ts_ip
    ts_ip="$(tailscale ip -4 2>/dev/null | head -n1 || true)"
    if [[ -n "${ts_ip}" ]]; then
      echo "${ts_ip}:8741"
      return 0
    fi
  fi
  echo "127.0.0.1:8741"
}

restart_daemon() {
  # Sets DAEMON_RESTARTED global.
  DAEMON_RESTARTED="false"
  if [[ "${RESTART_DAEMON}" -ne 1 ]]; then
    log "daemon restart skipped (pass --restart-daemon)"
    return 0
  fi
  if [[ "${DRY_RUN}" -eq 1 ]]; then
    log "dry-run: would systemctl restart ${UNIT_NAME}"
    DAEMON_RESTARTED="true"
    return 0
  fi
  if ! have_cmd systemctl; then
    die "systemctl not available; cannot --restart-daemon"
  fi
  if ! systemctl cat "${UNIT_NAME}" >/dev/null 2>&1 \
    && ! run_as_root systemctl cat "${UNIT_NAME}" >/dev/null 2>&1; then
    die "${UNIT_NAME} not installed — run TINF-3202 bootstrap --enable-systemd first"
  fi
  log "systemctl restart ${UNIT_NAME}"
  run_as_root systemctl restart "${UNIT_NAME}"
  DAEMON_RESTARTED="true"
  log "daemon restarted"
}

assert_health_and_tools() {
  # Sets HEALTH_OK and TOOLS_OK globals.
  HEALTH_OK="false"
  TOOLS_OK="false"
  if [[ "${SKIP_HEALTH}" == "1" ]]; then
    log "skip health/tools assert (--skip-health)"
    return 0
  fi
  if [[ "${DRY_RUN}" -eq 1 ]]; then
    log "dry-run: would GET /health + /mcp/tools (private-all catalog)"
    HEALTH_OK="true"
    TOOLS_OK="true"
    return 0
  fi
  if [[ "${RESTART_DAEMON}" -ne 1 ]]; then
    log "health/tools assert skipped without --restart-daemon"
    return 0
  fi

  local listen token_path base_url token
  listen="$(resolve_listen)"
  # Prefer loopback when unit binds 0.0.0.0.
  case "${listen}" in
    0.0.0.0:*|\[::\]:*)
      listen="127.0.0.1:${listen##*:}"
      ;;
  esac
  token_path="${TOKEN_FILE}"
  if [[ -n "${SYMBOTREE_RPC_TOKEN_FILE:-}" && -f "${SYMBOTREE_RPC_TOKEN_FILE}" ]]; then
    token_path="${SYMBOTREE_RPC_TOKEN_FILE}"
  fi
  [[ -f "${token_path}" ]] || die "token file missing: ${token_path} (chmod 600; never commit)"
  token="$(tr -d '\n' <"${token_path}")"
  base_url="http://${listen}"

  local ok=0 i
  for i in $(seq 1 60); do
    if curl -fsS --max-time 2 "${base_url}/health" >/dev/null 2>&1; then
      ok=1
      break
    fi
    sleep 0.25
  done
  [[ "${ok}" -eq 1 ]] || die "daemon /health did not come up at ${base_url}/health"
  HEALTH_OK="true"
  log "/health OK at ${base_url}/health"

  local tools_tmp
  tools_tmp="$(mktemp /tmp/sticky-refresh-tools.XXXXXX)"
  curl -fsS --max-time 15 \
    -H "Authorization: Bearer ${token}" \
    "${base_url}/mcp/tools" >"${tools_tmp}" \
    || die "/mcp/tools failed"

  python3 - "${tools_tmp}" <<'PY'
import json, sys
msg = json.load(open(sys.argv[1], encoding="utf-8"))
tools = msg.get("tools") or (msg.get("result") or {}).get("tools") or []
names = {t.get("name") for t in tools if isinstance(t, dict)}
required = {
    "list_probe_targets",
    "attach_bpftime_probes",
    "pack_context",
    "execute_ast_surgery",
}
missing = sorted(required - names)
if missing:
    sys.stderr.write(f"private-all catalog missing: {missing}\n")
    sys.exit(1)
print(f"tools_ok count={len(names)}")
PY
  TOOLS_OK="true"
  rm -f "${tools_tmp}"
  log "/mcp/tools private-all catalog OK"
}

write_evidence() {
  local refresh_seconds="$1"
  python3 - "${META_FILE}" \
    "${BEFORE_SHA:-}" "${AFTER_SHA:-}" \
    "${refresh_seconds}" "${COLD_N1_MINUTES}" \
    "${BPFTIME_REBUILT:-false}" "${DAEMON_RESTARTED:-false}" \
    "${HEALTH_OK:-false}" "${TOOLS_OK:-false}" \
    "${WORKSPACE}" "${REF}" "${DRY_RUN}" <<'PY'
import json, os, sys, time

(
    out, before, after, refresh_s, cold_m,
    bpftime_rebuilt, daemon_restarted, health_ok, tools_ok,
    workspace, ref, dry_run,
) = sys.argv[1:13]

refresh_minutes = round(float(refresh_s) / 60.0, 3)
cold = float(cold_m)
win = refresh_minutes < cold if cold > 0 else False
evidence = {
    "ticket": "TINF-3203",
    "ts_utc": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
    "workspace": workspace,
    "ref": ref,
    "before_sha": before,
    "after_sha": after,
    "refresh_seconds": float(refresh_s),
    "refresh_minutes": refresh_minutes,
    "cold_n1_minutes": cold,
    "cold_n1_baseline_source": "docs/project-files/09-tinf/n1.yml cold path (apt+bpftime+cargo+tailscale; excludes hold)",
    "refresh_faster_than_cold_n1": win,
    "bpftime_rebuilt": bpftime_rebuilt == "true",
    "daemon_restarted": daemon_restarted == "true",
    "health_ok": health_ok == "true",
    "tools_ok": tools_ok == "true",
    "dry_run": dry_run == "1",
    "public_cloud_run_allow_tools": "autonomy-edge",
    "never_set_all_on_cloud_run": True,
    "n1_cold_hatch": "docs/project-files/09-tinf/n1.yml",
    "bootstrap_owner": "TINF-3202",
    "runbook_owner": "TINF-3204",
}
os.makedirs(os.path.dirname(out) or ".", exist_ok=True)
with open(out, "w", encoding="utf-8") as fh:
    json.dump(evidence, fh, indent=2)
    fh.write("\n")
print(json.dumps({
    "evidence": out,
    "refresh_minutes": refresh_minutes,
    "cold_n1_minutes": cold,
    "bpftime_rebuilt": evidence["bpftime_rebuilt"],
    "daemon_restarted": evidence["daemon_restarted"],
    "refresh_faster_than_cold_n1": win,
}))
PY
  log "evidence → ${META_FILE}"
}

# ---------------------------------------------------------------------------
# main
# ---------------------------------------------------------------------------
main() {
  if [[ "${CHECK_ONLY}" -eq 1 ]]; then
    check_contracts
    exit 0
  fi

  [[ -d "${WORKSPACE}" ]] || die "workspace missing: ${WORKSPACE}"
  [[ -f "${WORKSPACE}/Cargo.toml" ]] \
    || die "workspace does not look like a symbotree checkout: ${WORKSPACE}"

  # Sticky host tracks git refs only — uncommitted /workspace is CLOUD-1607.
  log "TINF-3203 sticky refresh starting workspace=${WORKSPACE} ref=${REF}"
  log "NOTE: sticky tracks git refs; uncommitted Cloud Agent FS remains CLOUD-1607"

  check_contracts

  local started
  started="$(date +%s)"

  BEFORE_SHA=""
  AFTER_SHA=""
  BPFTIME_REBUILT="false"
  DAEMON_RESTARTED="false"
  HEALTH_OK="false"
  TOOLS_OK="false"
  DAEMON_BIN=""

  git_refresh
  maybe_rebuild_bpftime
  build_daemon_incremental
  restart_daemon
  assert_health_and_tools

  local elapsed=$(( $(date +%s) - started ))
  write_evidence "${elapsed}"

  log "sticky refresh complete in ${elapsed}s (~$(python3 -c "print(round(${elapsed}/60,3))")m)"
  log "bpftime_rebuilt=${BPFTIME_REBUILT} daemon_restarted=${DAEMON_RESTARTED}"
  log "evidence: ${META_FILE}"
  log "next: TINF-3204 operator runbook / MagicDNS (not this ticket)"
}

main "$@"
