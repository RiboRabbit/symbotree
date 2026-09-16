#!/usr/bin/env bash
# Structural gate for the combined Cursor Cloud execution environment.
# Asserts tinf toolchain is encoded, basic-test RDP is NOT ported, and
# CLOUD-1608 / CTXPACK-1802 invariants hold. No live Tailscale, no tokens.
#
# Usage:
#   bash scripts/validate_cursor_cloud_env.sh
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "${ROOT}"

fail=0
ok() { echo "    ok: $*"; }
bad() { echo "    FAIL: $*" >&2; fail=1; }

INSTALL="scripts/cursor_cloud_install.sh"
START="scripts/cursor_cloud_start.sh"
ENSURE="scripts/ensure_symbotreed.sh"
DOCKER="deploy/cursor-cloud/Dockerfile"
ENVDOC="docs/project-files/06-cloud-hosted/CLOUD-1608-environment-install.md"
LOCAL="scripts/cursor_local_mcp.py"
MCP=".cursor/mcp.json"
ENTRY="scripts/cloud_run_entrypoint.sh"

echo "==> required files"
for f in "${INSTALL}" "${START}" "${ENSURE}" "${DOCKER}" "${ENVDOC}" "${LOCAL}" "${MCP}"; do
  if [[ -f "${f}" ]]; then ok "${f}"; else bad "missing ${f}"; fi
done
for f in "${INSTALL}" "${START}" "${ENSURE}"; do
  if [[ -x "${f}" ]]; then ok "executable ${f}"; else bad "not executable ${f}"; fi
done

echo "==> SHA stamp + any-ref rebuild"
if grep -q 'symbotreed.srcsha' "${ENSURE}" && grep -q 'rev-parse HEAD' "${ENSURE}"; then
  ok "ensure_symbotreed SHA stamp"
else
  bad "ensure_symbotreed.sh must stamp git HEAD"
fi
if grep -q 'ensure_symbotreed.sh' "${START}" && grep -q -- '--ensure-soak' "${START}"; then
  ok "start rebuilds via ensure and bakes UNIX soak"
else
  bad "cursor_cloud_start.sh must call ensure_symbotreed.sh and --ensure-soak"
fi
if grep -q -- '--ensure-soak' "${LOCAL}"; then
  ok "local MCP has --ensure-soak harbor"
else
  bad "cursor_local_mcp.py must expose --ensure-soak"
fi

echo "==> combined install encodes tinf compile deps, not GHA hold"
if grep -q 'libssl-dev' "${INSTALL}" && grep -q 'PACKAGES_BPFTIME' "${INSTALL}"; then
  ok "tinf package lists in install"
else
  bad "cursor_cloud_install.sh missing tinf package lists"
fi
if grep -E '^[^#]*\b(tailscale|xrdp|xfce4|hold_minutes)\b' "${INSTALL}" >/dev/null; then
  bad "install must not port tinf Tailscale hold or basic-test xrdp/xfce"
else
  ok "no Tailscale/xrdp/xfce commands in install"
fi
if grep -E '^[^#]*\b(tailscale|xrdp|xfce4)\b' "${START}" >/dev/null; then
  bad "start must not launch Tailscale/xrdp"
else
  ok "no Tailscale/xrdp commands in start"
fi

echo "==> Dockerfile union + remote-control substitution"
if grep -q 'FROM ubuntu' "${DOCKER}" \
  && grep -q 'libssl-dev' "${DOCKER}" \
  && grep -q 'remote control' "${DOCKER}" \
  && ! grep -E '^[^#]*\b(xrdp|xfce4|tailscale)\b' "${DOCKER}" >/dev/null; then
  ok "${DOCKER}"
else
  bad "${DOCKER} must be Ubuntu, include compile deps, omit xrdp/xfce/tailscale"
fi

echo "==> CTXPACK-1802 / CLOUD-1608 / edge freeze"
if [[ -f .cursor/environment.json ]]; then
  bad "repo .cursor/environment.json overrides personal/team env"
else
  ok "no repo .cursor/environment.json"
fi
if grep -q 'cursor_cloud_install.sh' "${ENVDOC}" \
  && grep -q 'cursor_cloud_start.sh' "${ENVDOC}" \
  && grep -q 'mcp.sock' "${ENVDOC}"; then
  ok "env install doc points at combined scripts and UNIX soak"
else
  bad "${ENVDOC} must name cursor_cloud_install.sh, cursor_cloud_start.sh, and mcp.sock"
fi
if grep -q 'SYMBOTREE_FS_IDENTITY' "${LOCAL}"; then
  ok "local MCP forces FS identity"
else
  bad "cursor_local_mcp.py must set SYMBOTREE_FS_IDENTITY"
fi
if [[ -f "${ENTRY}" ]] && ! grep -qE 'ALLOW_TOOLS=all|allow-tools all' "${ENTRY}"; then
  ok "cloud_run_entrypoint stays autonomy-edge"
else
  bad "must not set SYMBOTREE_ALLOW_TOOLS=all on the public entrypoint"
fi
if python3 -c 'import json,sys; json.load(open(".cursor/mcp.json")).get("mcpServers",{}).get("symbotree-local") or sys.exit(1)'; then
  ok "mcp.json has symbotree-local"
else
  bad ".cursor/mcp.json missing symbotree-local"
fi

if [[ "${fail}" -ne 0 ]]; then
  echo "cursor cloud env gate FAILED" >&2
  exit 1
fi
echo "cursor cloud env gate OK"
