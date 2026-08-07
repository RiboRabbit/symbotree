#!/usr/bin/env bash
# CLOUD-1607 — structural gate for workspace FS identity (E4 Phase 0).
#
# Asserts ADR Accepted, epic spine, fs_identity module + dispatch stamp,
# local MCP bridge env, edge unchanged, catalog CLOUD-1607 implemented.
# Never requires a live remote plane and never embeds token values.
#
# Usage:
#   bash scripts/validate_cloud_1607_fs_identity.sh
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "${ROOT}"

fail=0
note() { echo "==> $*"; }
ok() { echo "    ok: $*"; }
bad() { echo "    FAIL: $*" >&2; fail=1; }

ADR="docs/project-files/06-cloud-hosted/CLOUD-1607-workspace-fs-bridge-adr.md"
EPIC="docs/project-files/06-cloud-hosted/CLOUD-1600-e4-workspace-fs-identity.md"
TICKET="docs/project-files/06-cloud-hosted/CLOUD-1607-phase0-fs-identity.md"
EVIDENCE="docs/project-files/06-cloud-hosted/CLOUD-1607-fs-identity-evidence.json"
FS_RS="crates/symbotree-daemon/src/fs_identity.rs"
PLATFORM="crates/symbotree-daemon/src/platform.rs"
LOCAL_MCP="scripts/cursor_local_mcp.py"
ALLOW="crates/symbotree-daemon/src/allowlist.rs"
ENTRY="scripts/cloud_run_entrypoint.sh"
CATALOG="agents/tickets.yaml"
VALIDATE_PY="python/symbotree_orchestrator/symbotree_orchestrator/fs_identity_validate.py"

ticket_status() {
  local tid="$1"
  grep -A20 "id: ${tid}" "${CATALOG}" | grep -E '^\s+status:' | head -1 | awk '{print $2}'
}

note "ADR Accepted + epic + evidence"
for f in "${ADR}" "${EPIC}" "${TICKET}" "${EVIDENCE}" "${FS_RS}" "${VALIDATE_PY}"; do
  if [[ -f "${f}" ]]; then ok "${f}"; else bad "missing ${f}"; fi
done
if grep -qE 'Status:\*\* Accepted|Status: Accepted|\*\*Status:\*\* Accepted' "${ADR}"; then
  ok "ADR Accepted"
else
  bad "ADR must be Status Accepted"
fi

note "fs_identity module + dispatch stamp"
if grep -q 'attach_fs_identity' "${PLATFORM}" \
  && grep -q 'fs_identity' "${FS_RS}" \
  && grep -q 'plane_split' "${FS_RS}"; then
  ok "dispatch + module markers"
else
  bad "fs_identity not wired into platform dispatch"
fi

note "local MCP forces local identity"
if grep -q 'SYMBOTREE_FS_IDENTITY' "${LOCAL_MCP}" \
  && grep -q 'SYMBOTREE_AGENT_WORKSPACE' "${LOCAL_MCP}"; then
  ok "${LOCAL_MCP}"
else
  bad "cursor_local_mcp must set FS identity env"
fi

note "CLOUD-1608 coloc smoke (structural)"
SMOKE1608="scripts/smoke_cloud_1608_local_fs_identity.py"
TICKET1608="docs/project-files/06-cloud-hosted/CLOUD-1608-colocate-local-identity.md"
ENSURE1608="scripts/ensure_symbotreed.sh"
EVIDENCE1608="docs/project-files/06-cloud-hosted/CLOUD-1608-colocate-evidence.json"
ENV1608="docs/project-files/06-cloud-hosted/CLOUD-1608-environment-install.md"
if [[ -f "${SMOKE1608}" && -f "${TICKET1608}" && -f "${ENSURE1608}" && -f "${EVIDENCE1608}" && -f "${ENV1608}" ]]; then
  if python3 "${SMOKE1608}" --dry-run >/dev/null; then
    ok "CLOUD-1608 dry-run"
  else
    bad "CLOUD-1608 dry-run failed"
  fi
else
  bad "CLOUD-1608 smoke/ticket/ensure/evidence missing"
fi

note "public edge unchanged"
if [[ -f "${ENTRY}" ]] \
  && grep -q 'autonomy-edge' "${ENTRY}" \
  && ! grep -qE 'ALLOW_TOOLS=all|allow-tools all' "${ENTRY}"; then
  ok "${ENTRY}"
else
  bad "cloud_run_entrypoint must stay autonomy-edge"
fi
if grep -q 'AUTONOMY_EDGE_TOOLS' "${ALLOW}" \
  && grep -q 'world_3306_keeps_pack_context_off_autonomy_edge\|cloud_1607_keeps_pack_context_off_autonomy_edge' "${ALLOW}"; then
  ok "allowlist edge markers"
else
  bad "allowlist missing edge freeze test"
fi

note "catalog Phase 28"
if [[ "$(ticket_status CLOUD-1607)" == "implemented" ]]; then
  ok "CLOUD-1607 implemented"
else
  bad "CLOUD-1607 not implemented (got $(ticket_status CLOUD-1607))"
fi
if [[ "$(ticket_status CLOUD-1608)" == "implemented" ]]; then
  ok "CLOUD-1608 implemented"
else
  bad "CLOUD-1608 not implemented (got $(ticket_status CLOUD-1608))"
fi
if [[ "$(ticket_status CLOUD-1610)" == "implemented" ]]; then
  ok "CLOUD-1610 implemented"
else
  bad "CLOUD-1610 not implemented (got $(ticket_status CLOUD-1610))"
fi
if [[ "$(ticket_status CLOUD-1609)" == "implemented" ]]; then
  ok "catalog CLOUD-1609 status=implemented"
else
  bad "CLOUD-1609 expected implemented (got $(ticket_status CLOUD-1609))"
fi

note "platopt refuse-on-split (CLOUD-1610)"
if bash "${ROOT}/scripts/validate_platopt_policy.sh"; then
  ok "validate_platopt_policy.sh"
else
  bad "validate_platopt_policy.sh failed"
fi
TICKET1610="docs/project-files/06-cloud-hosted/CLOUD-1610-refuse-on-split.md"
EVIDENCE1610="docs/project-files/06-cloud-hosted/CLOUD-1610-refuse-on-split-evidence.json"
if [[ -f "${TICKET1610}" && -f "${EVIDENCE1610}" ]] \
  && grep -q 'Status:\*\* Implemented' "${TICKET1610}"; then
  ok "CLOUD-1610 ticket + evidence"
else
  bad "CLOUD-1610 ticket/evidence missing or not Implemented"
fi

note "CLOUD-1609 session FS (structural)"
TICKET1609="docs/project-files/06-cloud-hosted/CLOUD-1609-session-fs-rpc.md"
EVIDENCE1609="docs/project-files/06-cloud-hosted/CLOUD-1609-session-fs-evidence.json"
WS_FS="crates/symbotree-daemon/src/workspace_fs.rs"
SMOKE1609="scripts/smoke_cloud_1609_session_fs.py"
if [[ -f "${TICKET1609}" && -f "${EVIDENCE1609}" && -f "${WS_FS}" && -f "${SMOKE1609}" ]] \
  && grep -q 'PathResolver' "${WS_FS}" \
  && python3 "${SMOKE1609}" --dry-run >/dev/null; then
  ok "CLOUD-1609 ticket + PathResolver + smoke dry-run"
else
  bad "CLOUD-1609 session FS artifacts missing"
fi

note "LangGraph verify_fs_identity CLOUD-1607/1608/1609/1610"
PYTHONPATH="${ROOT}/python/symbotree_orchestrator${PYTHONPATH:+:${PYTHONPATH}}" \
  python3 - <<'PY' || fail=1
import asyncio
from pathlib import Path
from symbotree_orchestrator.catalog import load_catalog
from symbotree_orchestrator.fs_identity_validate import verify_fs_identity

root = Path(".").resolve()
for tid in ("CLOUD-1607", "CLOUD-1608", "CLOUD-1609", "CLOUD-1610"):
    result = asyncio.run(verify_fs_identity(root, ticket_id=tid))
    assert result.get("ok") is True, (tid, result)
    assert result.get("skipped") is False
catalog = load_catalog(root)
assert catalog.get("CLOUD-1607").status == "implemented"
assert catalog.get("CLOUD-1608").status == "implemented"
assert catalog.get("CLOUD-1609").status == "implemented"
assert catalog.get("CLOUD-1610").status == "implemented"
assert catalog.next_open(28) is None
print("fs_identity_validate CLOUD-1607..1610 ok; next_open(28)=None")
PY

note "cargo unit tests (fs_identity)"
if command -v cargo >/dev/null 2>&1; then
  if cargo test -p symbotree-daemon --lib fs_identity -- --nocapture; then
    ok "fs_identity unit tests"
  else
    bad "fs_identity unit tests failed"
  fi
else
  ok "cargo unavailable; skip unit tests"
fi

if [[ "${fail}" -ne 0 ]]; then
  echo "CLOUD-1607 fs identity gate FAILED" >&2
  exit 1
fi
echo "CLOUD-1607 fs identity gate OK"
