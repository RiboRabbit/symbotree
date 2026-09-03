#!/usr/bin/env bash
# Combined Cursor Cloud Agent install (tinf toolchain + local MCP).
#
# Union of:
#   tinf n1.yml          — rust/clang/cmake + daemon release build
#   .devcontainer        — python/sqlite/pkg-config already assumed on snapshot
#   basic-test RDP flow  — NOT ported: Cursor web/desktop remote control
#                           replaces XFCE+xrdp+Tailscale on a GHA runner
#
# Does not start Tailscale, xrdp, or a hold loop. Does not set
# SYMBOTREE_ALLOW_TOOLS=all. Does not write .cursor/environment.json
# (CTXPACK-1802 / CLOUD-1608).
#
# Dashboard / propose-environment-json:
#   install: bash scripts/cursor_cloud_install.sh
#   start:   bash scripts/cursor_cloud_start.sh
#
# Usage:
#   bash scripts/cursor_cloud_install.sh
#   bash scripts/cursor_cloud_install.sh --check
#   SYMBOTREE_BOOTSTRAP_BPFTIME=1 bash scripts/cursor_cloud_install.sh
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "${ROOT}"

CHECK_ONLY=0
for arg in "$@"; do
  case "${arg}" in
    --check) CHECK_ONLY=1 ;;
    -h|--help)
      sed -n '2,24p' "$0"
      exit 0
      ;;
    *)
      echo "unknown arg: ${arg}" >&2
      exit 2
      ;;
  esac
done

# Compile/runtime deps for `cargo build -p symbotree-daemon` on a cold VM.
# tinf n1.yml + .devcontainer intersection, minus bpftime-only packages.
PACKAGES_CORE=(
  build-essential
  ca-certificates
  cmake
  curl
  git
  libsqlite3-dev
  libssl-dev
  pkg-config
  python3-pip
  python3-venv
  sqlite3
  zlib1g-dev
)

# tinf n1.yml / TINF-3101 — only when live bpftime is requested.
PACKAGES_BPFTIME=(
  binutils-dev
  clang
  g++
  libboost-all-dev
  libbpf-dev
  libclang-dev
  libelf-dev
  llvm
  llvm-dev
  ninja-build
)

need_pkg() {
  ! dpkg-query -W -f='${Status}' "$1" 2>/dev/null | grep -q 'install ok installed'
}

ensure_apt() {
  local missing=()
  local p
  for p in "$@"; do
    if need_pkg "${p}"; then
      missing+=("${p}")
    fi
  done
  if [[ ${#missing[@]} -eq 0 ]]; then
    echo "apt: already present ($# packages checked)"
    return 0
  fi
  echo "==> apt-get install ${missing[*]}"
  sudo apt-get update -y
  sudo DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends "${missing[@]}"
}

if [[ "${CHECK_ONLY}" -eq 1 ]]; then
  missing=0
  for p in "${PACKAGES_CORE[@]}"; do
    if need_pkg "${p}"; then
      echo "missing package: ${p}" >&2
      missing=1
    fi
  done
  if [[ "${SYMBOTREE_BOOTSTRAP_BPFTIME:-0}" == "1" ]]; then
    for p in "${PACKAGES_BPFTIME[@]}"; do
      if need_pkg "${p}"; then
        echo "missing bpftime package: ${p}" >&2
        missing=1
      fi
    done
  fi
  bash "${ROOT}/scripts/ensure_symbotreed.sh" --check || missing=1
  if [[ ! -x "${ROOT}/scripts/cursor_local_mcp.py" ]]; then
    echo "cursor_local_mcp.py missing" >&2
    missing=1
  fi
  if [[ -f "${ROOT}/.cursor/environment.json" ]]; then
    echo "repo .cursor/environment.json must not exist (CTXPACK-1802)" >&2
    missing=1
  fi
  exit "${missing}"
fi

ensure_apt "${PACKAGES_CORE[@]}"
if [[ "${SYMBOTREE_BOOTSTRAP_BPFTIME:-0}" == "1" ]]; then
  ensure_apt "${PACKAGES_BPFTIME[@]}"
fi

if [[ -x "${ROOT}/scripts/bootstrap.sh" ]]; then
  bash "${ROOT}/scripts/bootstrap.sh"
fi

bash "${ROOT}/scripts/ensure_symbotreed.sh"
echo "cursor_cloud_install OK"
