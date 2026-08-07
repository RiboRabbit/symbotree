#!/usr/bin/env bash
# CLOUD-1609 — structural gate for workspace FS session protocol (E4 Option B).
#
# Asserts PathResolver module, remote bridge multiplex, write allowlist,
# edge freeze, catalog CLOUD-1609 implemented, next_open(28) None.
#
# Usage:
#   bash scripts/validate_cloud_1609_session_fs.sh
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "${ROOT}"

fail=0
note() { echo "==> $*"; }
ok() { echo "    ok: $*"; }
bad() { echo "    FAIL: $*" >&2; fail=1; }

TICKET="docs/project-files/06-cloud-hosted/CLOUD-1609-session-fs-rpc.md"
EVIDENCE="docs/project-files/06-cloud-hosted/CLOUD-1609-session-fs-evidence.json"
EPIC="docs/project-files/06-cloud-hosted/CLOUD-1600-e4-workspace-fs-identity.md"
FS_RS="crates/symbotree-daemon/src/workspace_fs.rs"
IDENTITY="crates/symbotree-daemon/src/fs_identity.rs"
PLATFORM="crates/symbotree-daemon/src/platform.rs"
SERVER="crates/symbotree-daemon/src/server.rs"
REMOTE="scripts/cursor_remote_mcp.py"
ALLOW="crates/symbotree-daemon/src/allowlist.rs"
ENTRY="scripts/cloud_run_entrypoint.sh"
CATALOG="agents/tickets.yaml"
SMOKE="scripts/smoke_cloud_1609_session_fs.py"

ticket_status() {
  local tid="$1"
  grep -A20 "id: ${tid}" "${CATALOG}" | grep -E '^\s+status:' | head -1 | awk '{print $2}'
}

note "ticket + evidence + module"
for f in "${TICKET}" "${EVIDENCE}" "${EPIC}" "${FS_RS}" "${IDENTITY}" "${PLATFORM}" "${SERVER}" "${REMOTE}" "${SMOKE}"; do
  if [[ -f "${f}" ]]; then ok "${f}"; else bad "missing ${f}"; fi
done
if grep -qE 'Status:\*\* Implemented|Status: Implemented|\*\*Status:\*\* Implemented' "${TICKET}"; then
  ok "CLOUD-1609 Implemented"
else
  bad "CLOUD-1609 ticket must be Status Implemented"
fi

note "session PathResolver + protocol"
if grep -q 'PathResolver' "${FS_RS}" \
  && grep -q 'workspace.fs' "${FS_RS}" \
  && grep -q 'SYMBOTREE_WORKSPACE_SESSION' "${FS_RS}" \
  && grep -q 'write_allowed' "${FS_RS}"; then
  ok "workspace_fs markers"
else
  bad "workspace_fs.rs missing protocol markers"
fi
if grep -q 'workspace_session' "${IDENTITY}" \
  && grep -q 'SYMBOTREE_WORKSPACE_SESSION' "${IDENTITY}"; then
  ok "fs_identity activates Session"
else
  bad "fs_identity must activate Session on WORKSPACE_SESSION"
fi
if grep -q 'workspace.fs.stat' "${SERVER}" \
  && grep -q 'handle_workspace_fs_rpc' "${SERVER}"; then
  ok "server RPC wiring"
else
  bad "server.rs missing workspace.fs handlers"
fi
if grep -q 'read_source_text' "${PLATFORM}"; then
  ok "platform PathResolver open"
else
  bad "platform.rs missing read_source_text"
fi

note "remote bridge multiplex"
if grep -q 'SYMBOTREE_WORKSPACE_SESSION' "${REMOTE}" \
  && grep -q 'tools_call_with_workspace_session' "${REMOTE}" \
  && grep -q 'workspace.fs.read' "${REMOTE}" \
  && grep -q 'drain_session_writes' "${REMOTE}"; then
  ok "${REMOTE}"
else
  bad "cursor_remote_mcp missing session multiplex"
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
  && grep -q 'cloud_1607_keeps_pack_context_off_autonomy_edge\|world_3306_keeps_pack_context_off_autonomy_edge' "${ALLOW}"; then
  ok "allowlist edge freeze"
else
  bad "allowlist missing edge freeze test"
fi

note "catalog Phase 28 closed"
for tid in CLOUD-1607 CLOUD-1608 CLOUD-1609 CLOUD-1610; do
  if [[ "$(ticket_status "${tid}")" == "implemented" ]]; then
    ok "${tid} implemented"
  else
    bad "${tid} expected implemented (got $(ticket_status "${tid}"))"
  fi
done

note "smoke dry-run"
if python3 "${SMOKE}" --dry-run >/dev/null; then
  ok "smoke --dry-run"
else
  bad "smoke --dry-run failed"
fi

note "cargo unit tests (workspace_fs + fs_identity session)"
if command -v cargo >/dev/null 2>&1; then
  if cargo test -p symbotree-daemon --lib workspace_fs -- --nocapture \
    && cargo test -p symbotree-daemon --lib fs_identity -- --nocapture; then
    ok "daemon unit tests"
  else
    bad "daemon unit tests failed"
  fi
else
  ok "cargo unavailable; skip"
fi

note "LangGraph / catalog next_open(28) None"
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
catalog = load_catalog(root)
assert catalog.get("CLOUD-1609").status == "implemented"
assert catalog.next_open(28) is None, catalog.next_open(28)
print("fs_identity_validate CLOUD-1609 ok; next_open(28)=None")
PY

if [[ "${fail}" -ne 0 ]]; then
  echo "CLOUD-1609 session FS gate FAILED" >&2
  exit 1
fi
echo "CLOUD-1609 session FS gate OK"
