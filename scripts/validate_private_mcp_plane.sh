#!/usr/bin/env bash
# SELFOPT-1701 — structural validation for private Cursor MCP control plane.
#
# Checks runbook (edge vs private, Cursor Web split-args, gated all),
# example mcp.json argv split, start script + soak listen reuse, allowlist
# markers (autonomy includes ingest/closed-loop; edge denylist), dry-run
# smoke, and secret hygiene. Never requires a live private host.
#
# Optional live gate (operator only; never print token values):
#   SYMBOTREE_REMOTE_URL=http://127.0.0.1:8741 SYMBOTREE_RPC_TOKEN=… \
#     bash scripts/validate_private_mcp_plane.sh --live
#
# Usage:
#   bash scripts/validate_private_mcp_plane.sh
#   bash scripts/validate_private_mcp_plane.sh --live
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "${ROOT}"

LIVE=0
for arg in "$@"; do
  case "${arg}" in
    --live) LIVE=1 ;;
    -h|--help)
      sed -n '2,20p' "$0" | sed 's/^# \{0,1\}//'
      exit 0
      ;;
  esac
done

fail=0
note() { echo "==> $*"; }
ok() { echo "    ok: $*"; }
bad() { echo "    FAIL: $*" >&2; fail=1; }

note "ops runbook (private plane vs public edge)"
DOC="docs/project-files/07-selfopt/SELFOPT-1701-private-cursor-mcp-plane.md"
if [[ -f "${DOC}" ]] \
  && grep -q 'SELFOPT-1701' "${DOC}" \
  && grep -q 'autonomy-edge' "${DOC}" \
  && grep -q 'ingest_heal_queue' "${DOC}" \
  && grep -q 'run_closed_loop' "${DOC}" \
  && grep -q 'cursor_remote_mcp.py' "${DOC}" \
  && grep -q '\-\-url' "${DOC}" \
  && grep -q 'SYMBOTREE_RPC_TOKEN' "${DOC}" \
  && grep -q 'SYMBOTREE_REMOTE_URL' "${DOC}" \
  && grep -qi 'split' "${DOC}" \
  && grep -q 'GCE\|gcloud compute ssh' "${DOC}" \
  && grep -qi 'Cloud Shell\|cloud shell' "${DOC}" \
  && grep -q 'start_private_mcp_plane' "${DOC}" \
  && grep -q 'smoke_private_mcp_plane' "${DOC}" \
  && grep -q '\-\-allow-tools all\|allow-tools all' "${DOC}" \
  && grep -q 'NEVER\|Never' "${DOC}" \
  && grep -q 'Cloud Run' "${DOC}"; then
  ok "${DOC}"
else
  bad "missing or incomplete ${DOC}"
fi

note "Cursor Web Command MCP example (split args)"
EXAMPLE="docs/project-files/07-selfopt/cursor-mcp-private-plane.json.example"
if [[ -f "${EXAMPLE}" ]] \
  && python3 - "${EXAMPLE}" <<'PY'
import json, sys
path = sys.argv[1]
data = json.loads(open(path, encoding="utf-8").read())
servers = data.get("mcpServers") or {}
srv = servers.get("symbotree-private-plane") or {}
args = srv.get("args") or []
env = srv.get("env") or {}
ok = (
    srv.get("command") == "python3"
    and len(args) >= 3
    and args[0].endswith("scripts/cursor_remote_mcp.py")
    and args[1] == "--url"
    and isinstance(args[2], str)
    and args[2].startswith("http")
    and " " not in args[1]
    and "SYMBOTREE_RPC_TOKEN" in env
    # Must be split argv — not a single concatenated "--url http://..." element
    and not any(isinstance(a, str) and a.startswith("--url ") for a in args)
)
sys.exit(0 if ok else 1)
PY
then
  ok "${EXAMPLE} split --url argv + env token"
else
  bad "${EXAMPLE} missing split-args Cursor Web contract"
fi

note "start script + soak listen reuse markers"
START="scripts/start_private_mcp_plane.sh"
SOAK="scripts/soak_runtime.sh"
BRIDGE="scripts/cursor_remote_mcp.py"
if [[ -f "${START}" && -x "${START}" ]] \
  && grep -q 'allow-tools' "${START}" \
  && grep -q 'autonomy' "${START}" \
  && grep -q 'i-accept-private-all' "${START}" \
  && grep -q 'cursor_remote_mcp.py' "${START}" \
  && grep -q '\-\-url' "${START}" \
  && grep -q 'SELFOPT-1701' "${START}" \
  && [[ -f "${SOAK}" ]] \
  && grep -q '\-\-listen' "${SOAK}" \
  && grep -q 'ALLOW_TOOLS' "${SOAK}" \
  && grep -q 'autonomy' "${SOAK}" \
  && [[ -f "${BRIDGE}" ]]; then
  ok "${START} + soak listen reuse"
else
  bad "start/soak/bridge contract incomplete"
fi

note "tunnel helper under deploy/private-plane"
TUNNEL="deploy/private-plane/ssh_tunnel.example.sh"
if [[ -f "${TUNNEL}" && -x "${TUNNEL}" ]] \
  && grep -q '8741' "${TUNNEL}" \
  && grep -qE 'gcloud compute ssh|ssh -N' "${TUNNEL}"; then
  ok "${TUNNEL}"
else
  bad "missing deploy/private-plane tunnel helper"
fi

note "allowlist autonomy vs autonomy-edge contract"
ALLOW="crates/symbotree-daemon/src/allowlist.rs"
if [[ -f "${ALLOW}" ]] \
  && grep -q 'AUTONOMY_READONLY_TOOLS' "${ALLOW}" \
  && grep -q 'AUTONOMY_EDGE_TOOLS' "${ALLOW}" \
  && grep -q 'EDGE_MUTATOR_DENYLIST' "${ALLOW}" \
  && grep -q 'ingest_heal_queue' "${ALLOW}" \
  && grep -q 'run_closed_loop' "${ALLOW}"; then
  # autonomy allowlist block includes both; edge denylist includes both
  if python3 - "${ALLOW}" <<'PY'
from pathlib import Path
import sys
text = Path(sys.argv[1]).read_text(encoding="utf-8")
auto = text.split("AUTONOMY_READONLY_TOOLS", 1)[1].split("];", 1)[0]
edge_deny = text.split("EDGE_MUTATOR_DENYLIST", 1)[1].split("];", 1)[0]
edge_allow = text.split("AUTONOMY_EDGE_TOOLS", 1)[1].split("];", 1)[0]
ok = (
    "ingest_heal_queue" in auto
    and "run_closed_loop" in auto
    and "ingest_heal_queue" in edge_deny
    and "run_closed_loop" in edge_deny
    and "ingest_heal_queue" not in edge_allow
    and "run_closed_loop" not in edge_allow
)
sys.exit(0 if ok else 1)
PY
  then
    ok "private autonomy includes ingest/closed-loop; edge denies them"
  else
    bad "allowlist autonomy/edge split incorrect"
  fi
else
  bad "allowlist.rs missing autonomy/edge markers"
fi

note "Cloud Run entrypoint stays autonomy-edge (not widened)"
ENTRY="scripts/cloud_run_entrypoint.sh"
if [[ -f "${ENTRY}" ]] \
  && grep -q 'autonomy-edge' "${ENTRY}" \
  && ! grep -qE 'ALLOW_TOOLS=all|allow-tools all' "${ENTRY}"; then
  ok "${ENTRY} remains autonomy-edge"
else
  bad "Cloud Run entrypoint must stay autonomy-edge (no all)"
fi

note "start script --print-only emits Cursor snippet without daemon"
PRINT_DIR="$(mktemp -d /tmp/selfopt-1701-print.XXXXXX)"
if bash "${START}" --print-only --artifact-dir "${PRINT_DIR}" >/tmp/selfopt-1701-print.out 2>/tmp/selfopt-1701-print.err; then
  if [[ -f "${PRINT_DIR}/cursor-mcp.json" ]] \
    && [[ -f "${PRINT_DIR}/remote_mcp.url" ]] \
    && [[ -f "${PRINT_DIR}/rpc.token" ]] \
    && python3 - "${PRINT_DIR}/cursor-mcp.json" <<'PY'
import json, sys
data = json.loads(open(sys.argv[1], encoding="utf-8").read())
args = data["mcpServers"]["symbotree-private-plane"]["args"]
assert args[1] == "--url"
assert not any(a.startswith("--url ") for a in args)
sys.exit(0)
PY
  then
    ok "print-only artifacts + split args"
  else
    bad "print-only artifacts incomplete"
  fi
else
  bad "start_private_mcp_plane.sh --print-only failed"
  cat /tmp/selfopt-1701-print.err >&2 || true
fi
rm -rf "${PRINT_DIR}"

note "offline dry-run mock (no private host)"
SMOKE="scripts/smoke_private_mcp_plane.py"
if [[ -f "${SMOKE}" && -x "${SMOKE}" ]] \
  && grep -q -- '--dry-run' "${SMOKE}" \
  && grep -q 'ingest_heal_queue' "${SMOKE}" \
  && grep -q 'run_closed_loop' "${SMOKE}" \
  && grep -q 'private_plane_smoke' "${SMOKE}" \
  && grep -q 'EDGE_MUTATOR_DENYLIST\|edge_denies' "${SMOKE}"; then
  ok "${SMOKE} markers"
else
  bad "missing smoke contract markers in ${SMOKE}"
fi

if python3 "${SMOKE}" --dry-run >/tmp/selfopt-1701-smoke.json 2>/tmp/selfopt-1701-smoke.err; then
  if grep -q '"ok": true' /tmp/selfopt-1701-smoke.json \
    && grep -q '"mode": "dry-run-mock"' /tmp/selfopt-1701-smoke.json \
    && grep -q '"tools_list_ok": true' /tmp/selfopt-1701-smoke.json \
    && grep -q '"ingest_heal_queue_listed": true' /tmp/selfopt-1701-smoke.json \
    && grep -q '"run_closed_loop_listed": true' /tmp/selfopt-1701-smoke.json \
    && grep -q '"edge_denies_ingest_and_closed_loop": true' /tmp/selfopt-1701-smoke.json \
    && grep -q '"private_plane_smoke": true' /tmp/selfopt-1701-smoke.json; then
    ok "dry-run mock private plane passed"
  else
    bad "dry-run report incomplete"
    cat /tmp/selfopt-1701-smoke.json >&2 || true
  fi
else
  bad "dry-run mock failed"
  cat /tmp/selfopt-1701-smoke.err >&2 || true
  cat /tmp/selfopt-1701-smoke.json >&2 || true
fi

if [[ "${LIVE}" -eq 1 ]]; then
  note "operator live gate (private plane SYMBOTREE_REMOTE_URL + SYMBOTREE_RPC_TOKEN)"
  if [[ -z "${SYMBOTREE_REMOTE_URL:-}" || -z "${SYMBOTREE_RPC_TOKEN:-}" ]]; then
    bad " --live requested but SYMBOTREE_REMOTE_URL / SYMBOTREE_RPC_TOKEN unset"
  else
    if python3 "${SMOKE}" \
      --url "${SYMBOTREE_REMOTE_URL}" \
      >/tmp/selfopt-1701-live.json 2>/tmp/selfopt-1701-live.err; then
      if grep -q '"ok": true' /tmp/selfopt-1701-live.json \
        && grep -q '"mode": "live"' /tmp/selfopt-1701-live.json \
        && grep -q '"ingest_heal_queue_listed": true' /tmp/selfopt-1701-live.json \
        && grep -q '"run_closed_loop_listed": true' /tmp/selfopt-1701-live.json; then
        ok "live private plane smoke passed (token not printed)"
      else
        bad "live report incomplete"
        sed -E 's/(token|Bearer|SYMBOTREE_RPC_TOKEN)[^[:space:]]*/\1=<redacted>/gi' \
          /tmp/selfopt-1701-live.json >&2 || true
      fi
    else
      bad "live private plane smoke failed"
      sed -E 's/(token|Bearer|SYMBOTREE_RPC_TOKEN)[^[:space:]]*/\1=<redacted>/gi' \
        /tmp/selfopt-1701-live.err >&2 || true
      sed -E 's/(token|Bearer|SYMBOTREE_RPC_TOKEN)[^[:space:]]*/\1=<redacted>/gi' \
        /tmp/selfopt-1701-live.json >&2 || true
    fi
  fi
else
  note "live gate skipped (no --live; private host not required)"
  ok "structural path only"
fi

note "secret hygiene (no plaintext credentials)"
if rg -n --glob '!**/target/**' \
  -e "(?i)(SYMBOTREE_RPC_TOKEN|DOCKERHUB_TOKEN|GCP_SA_KEY)\\s*=\\s*['\"][^'\"]{8,}" \
  -e '-----BEGIN (?:RSA |EC )?PRIVATE KEY-----' \
  scripts/smoke_private_mcp_plane.py \
  scripts/start_private_mcp_plane.sh \
  scripts/validate_private_mcp_plane.sh \
  docs/project-files/07-selfopt/SELFOPT-1701-private-cursor-mcp-plane.md \
  docs/project-files/07-selfopt/cursor-mcp-private-plane.json.example \
  deploy/private-plane/ \
  2>/dev/null; then
  bad "plaintext secret patterns found"
else
  ok "no plaintext secret assignments in SELFOPT-1701 surfaces"
fi

if [[ "${fail}" -ne 0 ]]; then
  echo "SELFOPT-1701 validation FAILED" >&2
  exit 1
fi
echo "SELFOPT-1701 validation OK"
