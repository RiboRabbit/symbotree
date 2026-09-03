#!/usr/bin/env bash
# Structural gate for the cursor-env GHA harbor (no live dispatch).
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "${ROOT}"

fail=0
ok() { echo "    ok: $*"; }
bad() { echo "    FAIL: $*" >&2; fail=1; }

WF=".github/workflows/cursor-env.yml"
TINF_WF="docs/project-files/09-tinf/cursor-env.yml"
DOC="docs/project-files/09-tinf/TINF-3206-cursor-env-gha.md"
ENTRY="scripts/cloud_run_entrypoint.sh"

echo "==> files"
for f in "${WF}" "${TINF_WF}" "${DOC}" "scripts/cursor_cloud_install.sh" "scripts/ensure_symbotreed.sh"; do
  if [[ -f "${f}" ]]; then ok "${f}"; else bad "missing ${f}"; fi
done

echo "==> dispatch-only (does not widen PR CI)"
if grep -qE '^[[:space:]]+(push|pull_request):' "${WF}"; then
  bad "${WF} must not trigger on push/pull_request"
else
  ok "workflow_dispatch only"
fi
if grep -q 'workflow_dispatch:' "${WF}" && grep -q 'timeout-minutes: 360' "${WF}"; then
  ok "dispatch + 360m hold"
else
  bad "missing workflow_dispatch or 360m timeout"
fi

echo "==> full harbor features"
for needle in \
  "cursor_cloud_install.sh" \
  "ensure_symbotreed.sh" \
  "xrdp" \
  "xfce4" \
  "tailscale" \
  "agent worker" \
  "computer-use" \
  "share-desktop" \
  "gha-symbotree" \
  "--allow-tools all" \
  "CURSOR_API_KEY" \
  "MCP_BEARER_TOKEN"
do
  if grep -qF -- "${needle}" "${WF}"; then
    ok "${needle}"
  else
    bad "${WF} missing ${needle}"
  fi
done

echo "==> RDP home dirs need root (GHA runner is not rdp)"
if grep -nE '^[[:space:]]+install -d' "${WF}" "${TINF_WF}"; then
  bad "install -d under /home/rdp must be sudo install -d (tinf run 33815464822)"
else
  ok "no unsudo'd install -d"
fi
if grep -qF 'sudo install -d -o rdp -g rdp' "${WF}" \
  && grep -qF 'sudo install -d -o rdp -g rdp' "${TINF_WF}"; then
  ok "sudo install -d for /home/rdp/.config/autostart"
else
  bad "both workflows must sudo-create /home/rdp/.config/autostart"
fi

echo "==> docs + edge freeze"
if grep -q 'cursor-env.yml' "${DOC}" && grep -q 'gha-symbotree' "${DOC}" \
  && grep -q 'gha-cursor-env' "${TINF_WF}" && grep -q 'DEFAULT_SOURCE_REPO' "${TINF_WF}"; then
  ok "${DOC} + tinf drop-in"
else
  bad "docs/tinf drop-in must name both workers and DEFAULT_SOURCE_REPO"
fi
if [[ -f "${ENTRY}" ]] && ! grep -qE 'ALLOW_TOOLS=all|allow-tools all' "${ENTRY}"; then
  ok "public entrypoint stays autonomy-edge"
else
  bad "must not set ALLOW_TOOLS=all on Cloud Run"
fi

if [[ "${fail}" -ne 0 ]]; then
  echo "cursor-env GHA gate FAILED" >&2
  exit 1
fi
echo "cursor-env GHA gate OK"
