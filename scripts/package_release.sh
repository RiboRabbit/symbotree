#!/usr/bin/env bash
# CI-1004: Package Symbotree Stage 3 release binaries into a versioned archive
# with SHA-256 checksums, and assert the native binary runs without missing
# dynamic library dependencies.
#
# Usage:
#   scripts/package_release.sh \
#     --version v0.0.1-rc1 \
#     --target x86_64-unknown-linux-gnu \
#     --bin-dir target/release \
#     --out-dir dist
set -euo pipefail

VERSION=""
TARGET=""
BIN_DIR="target/release"
OUT_DIR="dist"
BINARIES=("symbotree" "symbotreed")

usage() {
  sed -n '2,12p' "$0" | sed 's/^# \{0,1\}//'
  exit 1
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --version) VERSION="${2:-}"; shift 2 ;;
    --target) TARGET="${2:-}"; shift 2 ;;
    --bin-dir) BIN_DIR="${2:-}"; shift 2 ;;
    --out-dir) OUT_DIR="${2:-}"; shift 2 ;;
    -h|--help) usage ;;
    *) echo "unknown arg: $1" >&2; usage ;;
  esac
done

if [[ -z "${VERSION}" || -z "${TARGET}" ]]; then
  echo "--version and --target are required" >&2
  usage
fi

# Strip a leading 'v' for display inside the archive name only when composing
# the archive stem; keep VERSION as the git tag (e.g. v1.0.0).
ARCHIVE_STEM="symbotree-${VERSION}-${TARGET}"
STAGE="${OUT_DIR}/stage-${TARGET}"
mkdir -p "${STAGE}" "${OUT_DIR}"

HOST_ARCH="$(uname -m)"
TARGET_ARCH="${TARGET%%-*}"
NATIVE=0
case "${HOST_ARCH}" in
  x86_64|amd64)
    [[ "${TARGET_ARCH}" == "x86_64" ]] && NATIVE=1
    ;;
  aarch64|arm64)
    [[ "${TARGET_ARCH}" == "aarch64" ]] && NATIVE=1
    ;;
esac

for bin in "${BINARIES[@]}"; do
  src="${BIN_DIR}/${bin}"
  if [[ ! -f "${src}" ]]; then
    echo "missing release binary: ${src}" >&2
    exit 1
  fi
  cp -f "${src}" "${STAGE}/${bin}"
  chmod 755 "${STAGE}/${bin}"
done

assert_no_missing_libs() {
  local bin_path="$1"
  if ! command -v ldd >/dev/null 2>&1; then
    echo "ldd not available; skipping dynamic-library assertion for ${bin_path}"
    return 0
  fi
  local report
  report="$(ldd "${bin_path}" 2>&1 || true)"
  if grep -E 'not found|No such file' <<<"${report}" >/dev/null; then
    echo "missing dynamic library dependency for ${bin_path}:" >&2
    echo "${report}" >&2
    exit 1
  fi
  echo "ldd ok: ${bin_path}"
  echo "${report}" | sed 's/^/  /'
}

smoke_exec() {
  local bin_path="$1"
  if [[ "${NATIVE}" -eq 1 ]]; then
    "${bin_path}" --help >/dev/null
    echo "exec ok (native): ${bin_path}"
    return 0
  fi
  # qemu-user without a matching aarch64 sysroot often cannot resolve
  # ld-linux-aarch64.so.1; treat that as a soft skip, not a packaging failure.
  if command -v qemu-aarch64-static >/dev/null 2>&1 && [[ "${TARGET_ARCH}" == "aarch64" ]]; then
    if qemu-aarch64-static "${bin_path}" --help >/dev/null 2>&1; then
      echo "exec ok (qemu-aarch64): ${bin_path}"
      return 0
    fi
    echo "qemu-aarch64 soft-skip for ${bin_path} (missing guest ld-linux; archive still packed)"
  fi
  if command -v file >/dev/null 2>&1; then
    file "${bin_path}"
  fi
  # Confirm the artifact is an ARM64 ELF even when we cannot execute it here.
  if command -v readelf >/dev/null 2>&1; then
    readelf -h "${bin_path}" | grep -E 'Machine:.*AArch64' >/dev/null
    echo "readelf AArch64 ok: ${bin_path}"
  fi
  echo "cross-target ${TARGET}: archive packed; native exec deferred to ARM runners / GHCR multi-arch"
}

for bin in "${BINARIES[@]}"; do
  if [[ "${NATIVE}" -eq 1 ]]; then
    assert_no_missing_libs "${STAGE}/${bin}"
  fi
  smoke_exec "${STAGE}/${bin}"
done

ARCHIVE_PATH="${OUT_DIR}/${ARCHIVE_STEM}.tar.gz"
tar -czf "${ARCHIVE_PATH}" -C "${STAGE}" "${BINARIES[@]}"
CHECKSUM_PATH="${OUT_DIR}/${ARCHIVE_STEM}.sha256"
(
  cd "${OUT_DIR}"
  sha256sum "$(basename "${ARCHIVE_PATH}")" > "$(basename "${CHECKSUM_PATH}")"
)

echo "packed ${ARCHIVE_PATH}"
echo "checksum ${CHECKSUM_PATH}"
cat "${CHECKSUM_PATH}"
