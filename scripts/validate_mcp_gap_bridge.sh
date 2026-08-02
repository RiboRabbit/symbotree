#!/usr/bin/env bash
# SELFOPT-1703 — structural validation for MCP gap bridge (playbook contracts).
#
# Checks Cursor-agent playbook (architect-inventory / host-parse / self-optimize
# JSON contracts + MCP closed-loop alongside), machine-readable manifest,
# CLI source presence, MCP catalog minimal surface (no new edge tools),
# autonomy-edge invariants, Z3/BMC/decoder gate markers, dry-run smoke, and
# secret hygiene. Never requires a live private host.
#
# Usage:
#   bash scripts/validate_mcp_gap_bridge.sh
#   bash scripts/validate_mcp_gap_bridge.sh --with-cli
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "${ROOT}"

WITH_CLI=0
for arg in "$@"; do
  case "${arg}" in
    --with-cli) WITH_CLI=1 ;;
    -h|--help)
      sed -n '2,16p' "$0" | sed 's/^# \{0,1\}//'
      exit 0
      ;;
  esac
done

fail=0
note() { echo "==> $*"; }
ok() { echo "    ok: $*"; }
bad() { echo "    FAIL: $*" >&2; fail=1; }

note "ops playbook (CLI gap bridge + MCP closed-loop)"
DOC="docs/project-files/07-selfopt/SELFOPT-1703-mcp-gap-bridge.md"
if [[ -f "${DOC}" ]] \
  && grep -q 'SELFOPT-1703' "${DOC}" \
  && grep -q 'architect-inventory' "${DOC}" \
  && grep -q 'host-parse' "${DOC}" \
  && grep -q 'self-optimize' "${DOC}" \
  && grep -q 'ingest_heal_queue' "${DOC}" \
  && grep -q 'run_closed_loop' "${DOC}" \
  && grep -q 'list_promote_status' "${DOC}" \
  && grep -q 'autonomy-edge' "${DOC}" \
  && grep -q 'playbook' "${DOC}" \
  && grep -q 'Z3' "${DOC}" \
  && grep -q 'BMC' "${DOC}" \
  && grep -qi 'decoder' "${DOC}" \
  && grep -qi 'minimal MCP' "${DOC}" \
  && grep -q 'smoke_mcp_gap_bridge' "${DOC}" \
  && grep -q 'mcp-gap-bridge.manifest.json' "${DOC}" \
  && grep -qi 'NEVER\|Never\|never' "${DOC}" \
  && grep -q 'Cloud Run' "${DOC}"; then
  ok "${DOC}"
else
  bad "missing or incomplete ${DOC}"
fi

note "machine-readable gap-bridge manifest"
MANIFEST="deploy/private-plane/mcp-gap-bridge.manifest.json"
if [[ -f "${MANIFEST}" ]] \
  && python3 - "${MANIFEST}" <<'PY'
import json, sys
data = json.loads(open(sys.argv[1], encoding="utf-8").read())
cmds = {b.get("command") for b in (data.get("cli_bridges") or [])}
alongside = set(data.get("mcp_closed_loop_alongside") or [])
public = data.get("public_cloud_run") or {}
ok = (
    data.get("ticket") == "SELFOPT-1703"
    and data.get("bridge_mode") == "cursor_agent_playbook"
    and data.get("mcp_surface_growth") == "none"
    and "architect-inventory" in cmds
    and "host-parse" in cmds
    and "self-optimize" in cmds
    and "ingest_heal_queue" in alongside
    and "run_closed_loop" in alongside
    and public.get("allow_tools") == "autonomy-edge"
    and public.get("ships_gap_bridge_cli_as_mcp") is False
    and data.get("never_set_all_on_cloud_run") is True
    and data.get("never_disable_z3_bmc_decoder") is True
)
sys.exit(0 if ok else 1)
PY
then
  ok "${MANIFEST}"
else
  bad "${MANIFEST} incomplete gap-bridge contracts"
fi

note "CLI source exposes gap commands"
CLI="crates/symbotree-cli/src/main.rs"
if [[ -f "${CLI}" ]] \
  && grep -q 'ArchitectInventory' "${CLI}" \
  && grep -q 'HostParse' "${CLI}" \
  && grep -q 'SelfOptimize' "${CLI}" \
  && grep -q '"architect-inventory"' "${CLI}" \
  && grep -q '"host-parse"' "${CLI}" \
  && grep -q '"self-optimize"' "${CLI}"; then
  ok "${CLI}"
else
  bad "CLI missing architect-inventory / host-parse / self-optimize"
fi

note "MCP catalog stays minimal (no gap CLI tools); edge invariants"
MCP="crates/symbotree-daemon/src/mcp.rs"
ALLOW="crates/symbotree-daemon/src/allowlist.rs"
ENTRY="scripts/cloud_run_entrypoint.sh"
if [[ -f "${MCP}" ]] \
  && [[ -f "${ALLOW}" ]] \
  && ! grep -qE 'name:\s*"(run_architect_inventory|run_host_parse|run_self_optimize|architect-inventory|host-parse|self-optimize)"' "${MCP}" \
  && grep -q 'AUTONOMY_EDGE_TOOLS' "${ALLOW}" \
  && grep -q 'EDGE_MUTATOR_DENYLIST' "${ALLOW}" \
  && grep -q 'ingest_heal_queue' "${ALLOW}" \
  && grep -q 'run_closed_loop' "${ALLOW}" \
  && [[ -f "${ENTRY}" ]] \
  && grep -q 'autonomy-edge' "${ENTRY}" \
  && ! grep -qE 'ALLOW_TOOLS=all|allow-tools all' "${ENTRY}"; then
  ok "MCP catalog + autonomy-edge invariants"
else
  bad "MCP catalog grew gap tools or edge allowlist broken"
fi

note "offline dry-run smoke (no private host)"
SMOKE="scripts/smoke_mcp_gap_bridge.py"
if [[ -f "${SMOKE}" && -x "${SMOKE}" ]] \
  && grep -q -- '--dry-run' "${SMOKE}" \
  && grep -q 'architect-inventory' "${SMOKE}" \
  && grep -q 'host-parse' "${SMOKE}" \
  && grep -q 'self-optimize' "${SMOKE}" \
  && grep -q 'ingest_heal_queue' "${SMOKE}" \
  && grep -q 'run_closed_loop' "${SMOKE}" \
  && grep -q 'mcp_gap_bridge_smoke' "${SMOKE}"; then
  ok "${SMOKE} markers"
else
  bad "missing smoke contract markers in ${SMOKE}"
fi

SMOKE_ARGS=(--dry-run)
if [[ "${WITH_CLI}" -eq 1 ]]; then
  SMOKE_ARGS+=(--with-cli)
fi

if python3 "${SMOKE}" "${SMOKE_ARGS[@]}" >/tmp/selfopt-1703-smoke.json 2>/tmp/selfopt-1703-smoke.err; then
  if grep -q '"ok": true' /tmp/selfopt-1703-smoke.json \
    && grep -q '"mode": "dry-run-mock"' /tmp/selfopt-1703-smoke.json \
    && grep -q '"mcp_gap_bridge_smoke": true' /tmp/selfopt-1703-smoke.json \
    && grep -q '"bridge_mode": "cursor_agent_playbook"' /tmp/selfopt-1703-smoke.json \
    && grep -q '"mcp_surface_growth": "none"' /tmp/selfopt-1703-smoke.json \
    && grep -q '"public_edge_allow_tools": "autonomy-edge"' /tmp/selfopt-1703-smoke.json \
    && grep -q '"widens_public_cloud_run": false' /tmp/selfopt-1703-smoke.json \
    && grep -q '"never_disable_z3_bmc_decoder": true' /tmp/selfopt-1703-smoke.json \
    && grep -q '"requires_live_private_host": false' /tmp/selfopt-1703-smoke.json; then
    ok "dry-run MCP gap bridge smoke passed"
  else
    bad "dry-run report incomplete"
    cat /tmp/selfopt-1703-smoke.json >&2 || true
  fi
else
  bad "dry-run mock failed"
  cat /tmp/selfopt-1703-smoke.err >&2 || true
  cat /tmp/selfopt-1703-smoke.json >&2 || true
fi

note "secret hygiene (no plaintext credentials)"
if rg -n --glob '!**/target/**' \
  -e "(?i)(SYMBOTREE_RPC_TOKEN|DOCKERHUB_TOKEN|GCP_SA_KEY)\\s*=\\s*['\"][^'\"]{8,}" \
  -e '-----BEGIN (?:RSA |EC )?PRIVATE KEY-----' \
  scripts/smoke_mcp_gap_bridge.py \
  scripts/validate_mcp_gap_bridge.sh \
  docs/project-files/07-selfopt/SELFOPT-1703-mcp-gap-bridge.md \
  deploy/private-plane/mcp-gap-bridge.manifest.json \
  2>/dev/null; then
  bad "plaintext secret patterns found"
else
  ok "no plaintext secret assignments in SELFOPT-1703 surfaces"
fi

if [[ "${fail}" -ne 0 ]]; then
  echo "SELFOPT-1703 validation FAILED" >&2
  exit 1
fi
echo "SELFOPT-1703 validation OK"
