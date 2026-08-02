#!/usr/bin/env bash
# SELFOPT-1702 — prepare / verify platform source mount + fixture pack
# for the private Cursor MCP control plane (SELFOPT-1701).
#
# Asserts heal/bootstrap fixtures + first-party crates are visible under
# the workspace root and writes source-mount.json for operators.
# Does NOT bloat the public Cloud Run image.
#
# Usage:
#   bash scripts/prepare_private_plane_source_mount.sh
#   bash scripts/prepare_private_plane_source_mount.sh --workspace /opt/symbotree
#   bash scripts/prepare_private_plane_source_mount.sh --artifact-dir artifacts/private-plane
#
# Env:
#   SYMBOTREE_WORKSPACE, PRIVATE_PLANE_ARTIFACT_DIR
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
WORKSPACE="${SYMBOTREE_WORKSPACE:-${ROOT}}"
ARTIFACT_DIR="${PRIVATE_PLANE_ARTIFACT_DIR:-artifacts/private-plane}"
MANIFEST="${ROOT}/deploy/private-plane/source-mount.manifest.json"

usage() {
  sed -n '2,18p' "$0" | sed 's/^# \{0,1\}//'
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --workspace) WORKSPACE="$2"; shift 2 ;;
    --artifact-dir) ARTIFACT_DIR="$2"; shift 2 ;;
    --manifest) MANIFEST="$2"; shift 2 ;;
    -h|--help) usage; exit 0 ;;
    *) echo "unknown arg: $1" >&2; usage; exit 2 ;;
  esac
done

if [[ ! -d "${WORKSPACE}" ]]; then
  echo "workspace not a directory: ${WORKSPACE}" >&2
  exit 2
fi
WORKSPACE="$(cd "${WORKSPACE}" && pwd)"

if [[ ! -f "${MANIFEST}" ]]; then
  echo "missing manifest: ${MANIFEST}" >&2
  exit 2
fi

mkdir -p "${ARTIFACT_DIR}"
# Prefer artifact dir under workspace when relative.
if [[ "${ARTIFACT_DIR}" != /* ]]; then
  mkdir -p "${WORKSPACE}/${ARTIFACT_DIR}"
  ARTIFACT_DIR="$(cd "${WORKSPACE}/${ARTIFACT_DIR}" && pwd)"
else
  ARTIFACT_DIR="$(cd "${ARTIFACT_DIR}" && pwd)"
fi

MOUNT_JSON="${ARTIFACT_DIR}/source-mount.json"
MOUNT_ENV="${ARTIFACT_DIR}/source-mount.env"

python3 - "${WORKSPACE}" "${MANIFEST}" "${MOUNT_JSON}" "${MOUNT_ENV}" <<'PY'
import json
import sys
from pathlib import Path

workspace = Path(sys.argv[1]).resolve()
manifest_path = Path(sys.argv[2])
out_json = Path(sys.argv[3])
out_env = Path(sys.argv[4])
manifest = json.loads(manifest_path.read_text(encoding="utf-8"))

missing: list[str] = []
present_dirs: list[str] = []
present_files: list[str] = []

for rel in manifest.get("required_directories") or []:
    p = workspace / rel
    if p.is_dir():
        present_dirs.append(rel)
    else:
        missing.append(f"dir:{rel}")

for rel in manifest.get("required_files") or []:
    p = workspace / rel
    if p.is_file():
        present_files.append(rel)
    else:
        missing.append(f"file:{rel}")

probes = manifest.get("probe_paths") or {}
heal = probes.get("heal_fixture") or ""
crate = probes.get("platform_crate") or ""
if heal and not (workspace / heal).is_file():
    missing.append(f"probe_heal:{heal}")
if crate and not (workspace / crate).is_file():
    missing.append(f"probe_crate:{crate}")

meta = {
    "ticket": "SELFOPT-1702",
    "workspace": str(workspace),
    "manifest": str(manifest_path),
    "required_directories": present_dirs,
    "required_files": present_files,
    "probe_paths": {
        "heal_fixture": str(workspace / heal) if heal else "",
        "heal_fixture_rel": heal,
        "platform_crate": str(workspace / crate) if crate else "",
        "platform_crate_rel": crate,
    },
    "mcp_tools": list(manifest.get("mcp_tools") or []),
    "public_cloud_run": manifest.get("public_cloud_run") or {},
    "never_set_all_on_cloud_run": True,
    "ships_full_tree_on_public_cloud_run": False,
    "ok": not missing,
    "missing": missing,
}
out_json.write_text(json.dumps(meta, indent=2) + "\n", encoding="utf-8")
out_env.write_text(
    f"# SELFOPT-1702 source mount (no secrets)\n"
    f"SYMBOTREE_WORKSPACE={workspace}\n",
    encoding="utf-8",
)
if missing:
    print(json.dumps({"ok": False, "missing": missing, "workspace": str(workspace)}))
    sys.exit(1)
print(json.dumps({"ok": True, "workspace": str(workspace), "artifact": str(out_json)}))
PY

echo "==> source mount workspace=${WORKSPACE}"
echo "==> artifact=${MOUNT_JSON}"
echo "==> env snippet=${MOUNT_ENV}"
echo "==> public Cloud Run remains slim (hello.py only); full tree is private-plane only"
