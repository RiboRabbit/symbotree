#!/usr/bin/env bash
# CLOUD-1608 — ensure a workspace-local `symbotreed` exists for Option A.
#
# Idempotent: reuse `.symbotree/bin/symbotreed` when its SHA stamp matches
# `git rev-parse HEAD`; otherwise `cargo build --release` (incremental) and
# install. That is how a Cloud Agent on any ref gets a matching daemon
# without a surprise `cargo run` on the first MCP call.
#
# Intended for Cursor Cloud Agent *environment install* (personal/team), or
# a one-shot cold-path before first `symbotree-local` MCP use:
#
#   bash scripts/ensure_symbotreed.sh
#
# Do not commit a repo-level `.cursor/environment.json` — that overrides
# personal/team env install (CTXPACK-1802). Propose the install snippet via
# the environment dashboard / propose-environment-json instead.
#
# Usage:
#   bash scripts/ensure_symbotreed.sh
#   bash scripts/ensure_symbotreed.sh --check   # exit 0 iff binary locatable
#   bash scripts/ensure_symbotreed.sh --force   # always rebuild release
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "${ROOT}"

BIN_DIR="${ROOT}/.symbotree/bin"
DEST="${BIN_DIR}/symbotreed"
STAMP="${BIN_DIR}/symbotreed.srcsha"
FORCE=0
CHECK_ONLY=0

for arg in "$@"; do
  case "${arg}" in
    --force) FORCE=1 ;;
    --check) CHECK_ONLY=1 ;;
    -h|--help)
      sed -n '2,20p' "$0"
      exit 0
      ;;
    *)
      echo "unknown arg: ${arg}" >&2
      exit 2
      ;;
  esac
done

is_exec() {
  [[ -f "$1" && -x "$1" ]]
}

source_sha() {
  git -C "${ROOT}" rev-parse HEAD 2>/dev/null || echo "no-git"
}

write_stamp() {
  mkdir -p "${BIN_DIR}"
  source_sha > "${STAMP}"
}

locate_existing() {
  local c
  for c in \
    "${DEST}" \
    "${ROOT}/target/release/symbotreed" \
    "${ROOT}/target/debug/symbotreed"
  do
    if is_exec "${c}"; then
      echo "${c}"
      return 0
    fi
  done
  if command -v symbotreed >/dev/null 2>&1; then
    command -v symbotreed
    return 0
  fi
  return 1
}

if [[ "${CHECK_ONLY}" -eq 1 ]]; then
  if found="$(locate_existing)"; then
    echo "symbotreed ok: ${found}"
    exit 0
  fi
  echo "symbotreed missing" >&2
  exit 1
fi

WANT_SHA="$(source_sha)"
if [[ "${FORCE}" -eq 0 ]] && is_exec "${DEST}"; then
  HAVE_SHA="$(cat "${STAMP}" 2>/dev/null || true)"
  if [[ "${HAVE_SHA}" == "${WANT_SHA}" ]]; then
    echo "ensured ${DEST} (sha=${WANT_SHA})"
    if [[ -w /usr/local/bin ]] && [[ ! -x /usr/local/bin/symbotreed ]]; then
      install -m 755 "${DEST}" /usr/local/bin/symbotreed 2>/dev/null \
        && echo "also installed /usr/local/bin/symbotreed" || true
    fi
    exit 0
  fi
  echo "==> ${DEST} stale (have=${HAVE_SHA:-none} want=${WANT_SHA}); rebuilding"
fi

if ! command -v cargo >/dev/null 2>&1; then
  echo "cargo not on PATH; cannot build symbotreed" >&2
  exit 1
fi

echo "==> cargo build --release -p symbotree-daemon --bin symbotreed"
cargo build --release -p symbotree-daemon --bin symbotreed

SRC="${ROOT}/target/release/symbotreed"
if ! is_exec "${SRC}"; then
  echo "build did not produce ${SRC}" >&2
  exit 1
fi

mkdir -p "${BIN_DIR}"
install -m 755 "${SRC}" "${DEST}"
write_stamp
echo "installed ${DEST} (sha=${WANT_SHA})"

if [[ -w /usr/local/bin ]]; then
  install -m 755 "${SRC}" /usr/local/bin/symbotreed
  echo "installed /usr/local/bin/symbotreed"
fi

echo "CLOUD-1608 ensure_symbotreed OK"
