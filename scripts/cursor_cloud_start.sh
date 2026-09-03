#!/usr/bin/env bash
# Per-boot Cursor Cloud start: rebuild `symbotreed` when HEAD moved.
#
# Environment builds do not rerun `install` on a feature-branch boot, so a
# SHA-stale snapshot binary would serve the wrong daemon. This script is
# incremental (`cargo` reuse of `target/`) and a no-op when the stamp matches.
#
# Does not keep a foreground process. The stdio bridge autostarts the daemon
# against /workspace with SYMBOTREE_FS_IDENTITY=local (CLOUD-1608).
#
# Dashboard / propose-environment-json:
#   start: bash scripts/cursor_cloud_start.sh
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "${ROOT}"

bash "${ROOT}/scripts/ensure_symbotreed.sh"
bash "${ROOT}/scripts/ensure_symbotreed.sh" --check
echo "cursor_cloud_start OK"
