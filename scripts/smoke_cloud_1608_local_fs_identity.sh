#!/usr/bin/env bash
# CLOUD-1608 — wrapper around the Python local FS identity smoke.
#
# Usage:
#   bash scripts/smoke_cloud_1608_local_fs_identity.sh
#   bash scripts/smoke_cloud_1608_local_fs_identity.sh --dry-run
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
exec python3 "${ROOT}/scripts/smoke_cloud_1608_local_fs_identity.py" "$@"
