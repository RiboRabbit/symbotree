#!/usr/bin/env bash
# SELFOPT-1704 — structural validation for one full Cursor self-heal iteration.
#
# Checks iteration runbook + agent prompt pack, machine-readable manifest,
# MCP/allowlist autonomy vs autonomy-edge, closed-loop sandbox / main_untouched
# contracts, durable fixtures, dry-run smoke, and secret hygiene.
# Never requires a live private host.
#
# Usage:
#   bash scripts/validate_full_heal_iteration.sh
#   bash scripts/validate_full_heal_iteration.sh --with-cli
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

note "ops runbook (one full Cursor self-heal iteration)"
DOC="docs/project-files/07-selfopt/SELFOPT-1704-one-full-cursor-self-heal-iteration.md"
if [[ -f "${DOC}" ]] \
  && grep -q 'SELFOPT-1704' "${DOC}" \
  && grep -q 'ingest_heal_queue' "${DOC}" \
  && grep -q 'run_closed_loop' "${DOC}" \
  && grep -q 'list_promote_status' "${DOC}" \
  && grep -q 'main_untouched' "${DOC}" \
  && grep -q '.symbotree/closed-loop-sandbox' "${DOC}" \
  && grep -q 'autonomy-edge' "${DOC}" \
  && grep -qi 'prompt pack' "${DOC}" \
  && grep -qi 'byte-identical\|durable' "${DOC}" \
  && grep -q 'smoke_full_heal_iteration' "${DOC}" \
  && grep -q 'full-heal-iteration.manifest.json' "${DOC}" \
  && grep -q 'Cloud Run' "${DOC}"; then
  ok "${DOC}"
else
  bad "missing or incomplete ${DOC}"
fi

note "agent prompt pack"
PACK="docs/project-files/07-selfopt/SELFOPT-1704-agent-prompt-pack.md"
if [[ -f "${PACK}" ]] \
  && grep -q 'SELFOPT-1704' "${PACK}" \
  && grep -q 'ingest_heal_queue' "${PACK}" \
  && grep -q 'run_closed_loop' "${PACK}" \
  && grep -q 'list_promote_status' "${PACK}" \
  && grep -q 'main_untouched' "${PACK}" \
  && grep -q 'dry_run' "${PACK}" \
  && grep -q 'closed-loop-sandbox' "${PACK}" \
  && grep -qi 'force-push\|force_push_main' "${PACK}" \
  && grep -qi 'private' "${PACK}"; then
  ok "${PACK}"
else
  bad "missing or incomplete ${PACK}"
fi

note "machine-readable full-heal-iteration manifest"
MANIFEST="deploy/private-plane/full-heal-iteration.manifest.json"
if [[ -f "${MANIFEST}" ]] \
  && python3 - "${MANIFEST}" <<'PY'
import json, sys
data = json.loads(open(sys.argv[1], encoding="utf-8").read())
tools = {s.get("tool") for s in (data.get("iteration_steps") or [])}
public = data.get("public_cloud_run") or {}
durable = set(data.get("durable_fixtures") or [])
ok = (
    data.get("ticket") == "SELFOPT-1704"
    and data.get("iteration_mode") == "cursor_agent_prompt_pack"
    and data.get("mcp_surface_growth") == "none"
    and data.get("sandbox_dir") == ".symbotree/closed-loop-sandbox"
    and data.get("force_push_main") is False
    and data.get("main_untouched_required") is True
    and "ingest_heal_queue" in tools
    and "run_closed_loop" in tools
    and "list_promote_status" in tools
    and "samples/heal-queue/poisoned_bug.c" in durable
    and "samples/heal-queue/known_bug.rs" in durable
    and public.get("allow_tools") == "autonomy-edge"
    and data.get("never_set_all_on_cloud_run") is True
    and data.get("never_force_push_main") is True
)
sys.exit(0 if ok else 1)
PY
then
  ok "${MANIFEST}"
else
  bad "${MANIFEST} incomplete full-heal-iteration contracts"
fi

note "MCP catalog + autonomy-edge denylist; closed-loop sandbox contracts"
MCP="crates/symbotree-daemon/src/mcp.rs"
ALLOW="crates/symbotree-daemon/src/allowlist.rs"
CL="crates/symbotree-bootstrap/src/closed_loop.rs"
ENTRY="scripts/cloud_run_entrypoint.sh"
if [[ -f "${MCP}" ]] \
  && grep -q 'ingest_heal_queue' "${MCP}" \
  && grep -q 'run_closed_loop' "${MCP}" \
  && grep -q 'list_promote_status' "${MCP}" \
  && [[ -f "${ALLOW}" ]] \
  && grep -q 'AUTONOMY_EDGE_TOOLS' "${ALLOW}" \
  && grep -q 'EDGE_MUTATOR_DENYLIST' "${ALLOW}" \
  && grep -q 'ingest_heal_queue' "${ALLOW}" \
  && grep -q 'run_closed_loop' "${ALLOW}" \
  && [[ -f "${CL}" ]] \
  && grep -q 'closed-loop-sandbox' "${CL}" \
  && grep -q 'main_untouched' "${CL}" \
  && grep -q 'force_push_main' "${CL}" \
  && [[ -f "${ENTRY}" ]] \
  && grep -q 'autonomy-edge' "${ENTRY}" \
  && ! grep -qE 'ALLOW_TOOLS=all|allow-tools all' "${ENTRY}"; then
  ok "MCP + edge + closed-loop sandbox contracts"
else
  bad "MCP/edge/closed-loop contracts incomplete"
fi

note "durable heal fixtures present"
for f in samples/heal-queue/poisoned_bug.c samples/heal-queue/known_bug.rs; do
  if [[ -f "${f}" ]]; then
    ok "${f}"
  else
    bad "missing durable fixture ${f}"
  fi
done

note "scripted iteration helper + offline dry-run smoke"
RUN="scripts/run_full_heal_iteration.sh"
SMOKE="scripts/smoke_full_heal_iteration.py"
if [[ -f "${RUN}" && -x "${RUN}" ]] \
  && grep -q 'SELFOPT-1704' "${RUN}" \
  && grep -q 'heal-queue\|ingest' "${RUN}" \
  && grep -q 'closed-loop' "${RUN}" \
  && grep -q 'main_untouched' "${RUN}"; then
  ok "${RUN} markers"
else
  bad "missing run_full_heal_iteration.sh contract markers"
fi

if [[ -f "${SMOKE}" && -x "${SMOKE}" ]] \
  && grep -q -- '--dry-run' "${SMOKE}" \
  && grep -q 'ingest_heal_queue' "${SMOKE}" \
  && grep -q 'run_closed_loop' "${SMOKE}" \
  && grep -q 'list_promote_status' "${SMOKE}" \
  && grep -q 'full_heal_iteration_smoke' "${SMOKE}" \
  && grep -q 'main_untouched' "${SMOKE}"; then
  ok "${SMOKE} markers"
else
  bad "missing smoke contract markers in ${SMOKE}"
fi

SMOKE_ARGS=(--dry-run)
if [[ "${WITH_CLI}" -eq 1 ]]; then
  SMOKE_ARGS+=(--with-cli)
fi

if python3 "${SMOKE}" "${SMOKE_ARGS[@]}" >/tmp/selfopt-1704-smoke.json 2>/tmp/selfopt-1704-smoke.err; then
  if grep -q '"ok": true' /tmp/selfopt-1704-smoke.json \
    && grep -q '"mode": "dry-run-mock"' /tmp/selfopt-1704-smoke.json \
    && grep -q '"full_heal_iteration_smoke": true' /tmp/selfopt-1704-smoke.json \
    && grep -q '"iteration_mode": "cursor_agent_prompt_pack"' /tmp/selfopt-1704-smoke.json \
    && grep -q '"sandbox_dir": ".symbotree/closed-loop-sandbox"' /tmp/selfopt-1704-smoke.json \
    && grep -q '"public_edge_allow_tools": "autonomy-edge"' /tmp/selfopt-1704-smoke.json \
    && grep -q '"widens_public_cloud_run": false' /tmp/selfopt-1704-smoke.json \
    && grep -q '"requires_live_private_host": false' /tmp/selfopt-1704-smoke.json \
    && grep -q '"force_push_main": false' /tmp/selfopt-1704-smoke.json \
    && grep -q '"main_untouched_required": true' /tmp/selfopt-1704-smoke.json; then
    ok "dry-run full heal iteration smoke passed"
  else
    bad "dry-run report incomplete"
    cat /tmp/selfopt-1704-smoke.json >&2 || true
  fi
else
  bad "dry-run mock failed"
  cat /tmp/selfopt-1704-smoke.err >&2 || true
  cat /tmp/selfopt-1704-smoke.json >&2 || true
fi

note "secret hygiene (no plaintext credentials)"
if rg -n --glob '!**/target/**' \
  -e "(?i)(SYMBOTREE_RPC_TOKEN|DOCKERHUB_TOKEN|GCP_SA_KEY)\\s*=\\s*['\"][^'\"]{8,}" \
  -e '-----BEGIN (?:RSA |EC )?PRIVATE KEY-----' \
  scripts/smoke_full_heal_iteration.py \
  scripts/validate_full_heal_iteration.sh \
  scripts/run_full_heal_iteration.sh \
  docs/project-files/07-selfopt/SELFOPT-1704-one-full-cursor-self-heal-iteration.md \
  docs/project-files/07-selfopt/SELFOPT-1704-agent-prompt-pack.md \
  deploy/private-plane/full-heal-iteration.manifest.json \
  2>/dev/null; then
  bad "plaintext secret patterns found"
else
  ok "no plaintext secret assignments in SELFOPT-1704 surfaces"
fi

if [[ "${fail}" -ne 0 ]]; then
  echo "SELFOPT-1704 validation FAILED" >&2
  exit 1
fi
echo "SELFOPT-1704 validation OK"
