#!/usr/bin/env bash
# SELFOPT-1706 — structural validation for pre-release cut v0.0.1-rc3.
#
# Checks rc3 cut runbook + agent prompt pack, machine-readable manifest,
# CI-1004 release.yml / package / validate contracts, release lineage notes,
# optional Cloud Run autonomy-edge redeploy notes, catalog closure
# (SELFOPT-1706 implemented; no pending SELFOPT tickets), dry-run smoke, and
# secret hygiene. Never requires a live tag push or private host.
#
# Usage:
#   bash scripts/validate_rc3_cut.sh
#   bash scripts/validate_rc3_cut.sh --with-release
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "${ROOT}"

WITH_RELEASE=0
for arg in "$@"; do
  case "${arg}" in
    --with-release) WITH_RELEASE=1 ;;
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

RELEASE_TAG="v0.0.1-rc3"

note "ops runbook (pre-release cut v0.0.1-rc3)"
DOC="docs/project-files/07-selfopt/SELFOPT-1706-pre-release-cut-rc3.md"
if [[ -f "${DOC}" ]] \
  && grep -q 'SELFOPT-1706' "${DOC}" \
  && grep -q "${RELEASE_TAG}" "${DOC}" \
  && grep -q 'release.yml' "${DOC}" \
  && grep -q 'CI-1004' "${DOC}" \
  && grep -q 'package_release.sh' "${DOC}" \
  && grep -q 'validate_release_pipeline.sh' "${DOC}" \
  && grep -qi 'initial runtime' "${DOC}" \
  && grep -qi 'dress-rehearsal' "${DOC}" \
  && grep -qi 'Cursor-driven heal' "${DOC}" \
  && grep -q 'autonomy-edge' "${DOC}" \
  && grep -qiE 'redeploy|gcloud_deploy' "${DOC}" \
  && grep -qiE 'catalog|SELFOPT-1700 complete|next-open' "${DOC}" \
  && grep -qi 'prompt pack' "${DOC}" \
  && grep -q 'smoke_rc3_cut' "${DOC}" \
  && grep -q 'rc3-cut.manifest.json' "${DOC}" \
  && grep -q 'symbotree-mcp-rpc-token' "${DOC}" \
  && grep -q 'Cloud Run' "${DOC}"; then
  ok "${DOC}"
else
  bad "missing or incomplete ${DOC}"
fi

note "agent prompt pack"
PACK="docs/project-files/07-selfopt/SELFOPT-1706-agent-prompt-pack.md"
if [[ -f "${PACK}" ]] \
  && grep -q 'SELFOPT-1706' "${PACK}" \
  && grep -q "${RELEASE_TAG}" "${PACK}" \
  && grep -q 'release.yml' "${PACK}" \
  && grep -q 'smoke_rc3_cut' "${PACK}" \
  && grep -q 'validate_rc3_cut' "${PACK}" \
  && grep -q 'autonomy-edge' "${PACK}" \
  && grep -qi 'catalog\|SELFOPT-1700' "${PACK}" \
  && grep -qi 'private' "${PACK}" \
  && grep -qiE 'post-rc3|post–SELFOPT|Out of scope' "${PACK}"; then
  ok "${PACK}"
else
  bad "missing or incomplete ${PACK}"
fi

note "machine-readable rc3-cut manifest"
MANIFEST="deploy/private-plane/rc3-cut.manifest.json"
if [[ -f "${MANIFEST}" ]] \
  && python3 - "${MANIFEST}" <<'PY'
import json, sys
data = json.loads(open(sys.argv[1], encoding="utf-8").read())
ci = data.get("ci_1004") or {}
dry = data.get("structural_dry_run") or {}
edge = data.get("optional_cloud_run_redeploy") or {}
catalog = data.get("catalog_closure") or {}
public = data.get("public_cloud_run") or {}
lineage = data.get("release_lineage") or {}
ok = (
    data.get("ticket") == "SELFOPT-1706"
    and data.get("cut_mode") == "cursor_operator_prompt_pack"
    and data.get("mcp_surface_growth") == "none"
    and data.get("release_tag") == "v0.0.1-rc3"
    and lineage.get("v0.0.1-rc1") == "initial runtime"
    and lineage.get("v0.0.1-rc2") == "dress-rehearsal fixture"
    and lineage.get("v0.0.1-rc3") == "first Cursor-driven heal iteration release"
    and ci.get("workflow") == ".github/workflows/release.yml"
    and ci.get("package_script") == "scripts/package_release.sh"
    and ci.get("validate_script") == "scripts/validate_release_pipeline.sh"
    and ci.get("prerelease") is True
    and ci.get("omit_latest_for_prerelease") is True
    and dry.get("smoke") == "scripts/smoke_rc3_cut.py"
    and dry.get("validate") == "scripts/validate_rc3_cut.sh"
    and dry.get("requires_live_tag_push") is False
    and dry.get("requires_live_private_host") is False
    and edge.get("allow_tools") == "autonomy-edge"
    and edge.get("secret_id") == "symbotree-mcp-rpc-token"
    and edge.get("never_set_all") is True
    and edge.get("widens_allowlist") is False
    and catalog.get("epic") == "SELFOPT-1700"
    and catalog.get("mark_ticket_implemented") == "SELFOPT-1706"
    and catalog.get("pending_selfopt_tickets_remain") is False
    and catalog.get("next_open") is None
    and public.get("allow_tools") == "autonomy-edge"
    and data.get("never_set_all_on_cloud_run") is True
    and data.get("never_force_push_main") is True
)
sys.exit(0 if ok else 1)
PY
then
  ok "${MANIFEST}"
else
  bad "${MANIFEST} incomplete rc3-cut contracts"
fi

note "CI-1004 release.yml + package/validate scripts"
REL=".github/workflows/release.yml"
PKG="scripts/package_release.sh"
VREL="scripts/validate_release_pipeline.sh"
if [[ -f "${REL}" ]] \
  && grep -q 'tags:' "${REL}" \
  && grep -q 'v\[0-9\]+\\.\[0-9\]+\\.\[0-9\]+' "${REL}" \
  && grep -q 'workflow_dispatch' "${REL}" \
  && grep -q 'dry_run' "${REL}" \
  && grep -q 'softprops/action-gh-release' "${REL}" \
  && grep -q 'ghcr.io' "${REL}" \
  && grep -q 'prerelease' "${REL}" \
  && grep -q 'package_release.sh' "${REL}" \
  && [[ -f "${PKG}" ]] \
  && grep -q -- '--version' "${PKG}" \
  && [[ -f "${VREL}" ]] \
  && grep -q 'package_release.sh' "${VREL}" \
  && grep -q 'release.yml' "${VREL}"; then
  ok "release.yml + package_release.sh + validate_release_pipeline.sh"
else
  bad "CI-1004 release surfaces incomplete"
fi

note "autonomy-edge + Cloud Run redeploy + catalog markers"
ALLOW="crates/symbotree-daemon/src/allowlist.rs"
ENTRY="scripts/cloud_run_entrypoint.sh"
GCLOUD="deploy/cloud-run/gcloud_deploy.sh"
TICKETS="agents/tickets.yaml"
if [[ -f "${ALLOW}" ]] \
  && grep -q 'AUTONOMY_EDGE_TOOLS' "${ALLOW}" \
  && grep -q 'EDGE_MUTATOR_DENYLIST' "${ALLOW}" \
  && [[ -f "${ENTRY}" ]] \
  && grep -q 'autonomy-edge' "${ENTRY}" \
  && ! grep -qE 'ALLOW_TOOLS=all|allow-tools all' "${ENTRY}" \
  && [[ -f "${GCLOUD}" ]] \
  && grep -q 'autonomy-edge' "${GCLOUD}" \
  && grep -q 'symbotree-mcp-rpc-token' "${GCLOUD}" \
  && grep -q -- '--dry-run' "${GCLOUD}" \
  && [[ -f "${TICKETS}" ]] \
  && grep -q 'SELFOPT-1706' "${TICKETS}" \
  && python3 - "${TICKETS}" <<'PY'
import re, sys
text = open(sys.argv[1], encoding="utf-8").read()
# Find SELFOPT-1706 status block
m = re.search(
    r"- id: SELFOPT-1706\n(?:.*\n)*?        status: (\w+)",
    text,
)
if not m or m.group(1) != "implemented":
    sys.exit(1)
# Block-scoped: stop at the next `- id:` so later epics' pending tickets
# (e.g. CTXPACK-1801) are never attributed to a SELFOPT block.
pending = re.findall(
    r"- id: (SELFOPT-\d+)\n(?:(?!\s*- id: ).*\n)*?        status: pending",
    text,
)
sys.exit(0 if not pending else 1)
PY
then
  ok "edge + gcloud redeploy + catalog SELFOPT-1706 implemented / no pending"
else
  bad "edge/catalog contracts incomplete (is SELFOPT-1706 implemented?)"
fi

note "offline dry-run smoke"
SMOKE="scripts/smoke_rc3_cut.py"
if [[ -f "${SMOKE}" && -x "${SMOKE}" ]] \
  && grep -q -- '--dry-run' "${SMOKE}" \
  && grep -q 'v0.0.1-rc3' "${SMOKE}" \
  && grep -q 'rc3_cut_smoke' "${SMOKE}" \
  && grep -q 'release.yml' "${SMOKE}" \
  && grep -q 'autonomy-edge' "${SMOKE}" \
  && grep -q 'SELFOPT-1706' "${SMOKE}" \
  && grep -q 'catalog' "${SMOKE}"; then
  ok "${SMOKE} markers"
else
  bad "missing smoke contract markers in ${SMOKE}"
fi

SMOKE_ARGS=(--dry-run)
if [[ "${WITH_RELEASE}" -eq 1 ]]; then
  SMOKE_ARGS+=(--with-release)
fi

if python3 "${SMOKE}" "${SMOKE_ARGS[@]}" >/tmp/selfopt-1706-smoke.json 2>/tmp/selfopt-1706-smoke.err; then
  if grep -q '"ok": true' /tmp/selfopt-1706-smoke.json \
    && grep -q '"mode": "dry-run-mock"' /tmp/selfopt-1706-smoke.json \
    && grep -q '"rc3_cut_smoke": true' /tmp/selfopt-1706-smoke.json \
    && grep -q '"cut_mode": "cursor_operator_prompt_pack"' /tmp/selfopt-1706-smoke.json \
    && grep -q '"release_tag": "v0.0.1-rc3"' /tmp/selfopt-1706-smoke.json \
    && grep -q '"public_edge_allow_tools": "autonomy-edge"' /tmp/selfopt-1706-smoke.json \
    && grep -q '"widens_public_cloud_run": false' /tmp/selfopt-1706-smoke.json \
    && grep -q '"requires_live_tag_push": false' /tmp/selfopt-1706-smoke.json \
    && grep -q '"requires_live_private_host": false' /tmp/selfopt-1706-smoke.json \
    && grep -q '"catalog_selfopt_pending_none": true' /tmp/selfopt-1706-smoke.json \
    && grep -q '"catalog_selfopt_1706_implemented": true' /tmp/selfopt-1706-smoke.json; then
    ok "dry-run rc3 cut smoke passed"
  else
    bad "dry-run report incomplete"
    cat /tmp/selfopt-1706-smoke.json >&2 || true
  fi
else
  bad "dry-run mock failed"
  cat /tmp/selfopt-1706-smoke.err >&2 || true
  cat /tmp/selfopt-1706-smoke.json >&2 || true
fi

if [[ "${WITH_RELEASE}" -eq 1 ]]; then
  note "optional CI-1004 release pipeline dry-run (TAG=v0.0.1-rc3; no tag push)"
  if TAG="${RELEASE_TAG}" bash scripts/validate_release_pipeline.sh; then
    ok "validate_release_pipeline.sh for ${RELEASE_TAG}"
  else
    bad "validate_release_pipeline.sh for ${RELEASE_TAG} failed"
  fi
fi

note "secret hygiene (no plaintext credentials)"
if rg -n --glob '!**/target/**' \
  -e "(?i)(SYMBOTREE_RPC_TOKEN|DOCKERHUB_TOKEN|GCP_SA_KEY)\\s*=\\s*['\"][^'\"]{8,}" \
  -e '-----BEGIN (?:RSA |EC )?PRIVATE KEY-----' \
  scripts/smoke_rc3_cut.py \
  scripts/validate_rc3_cut.sh \
  docs/project-files/07-selfopt/SELFOPT-1706-pre-release-cut-rc3.md \
  docs/project-files/07-selfopt/SELFOPT-1706-agent-prompt-pack.md \
  deploy/private-plane/rc3-cut.manifest.json \
  2>/dev/null; then
  bad "plaintext secret patterns found"
else
  ok "no plaintext secret assignments in SELFOPT-1706 surfaces"
fi

if [[ "${fail}" -ne 0 ]]; then
  echo "SELFOPT-1706 validation FAILED" >&2
  exit 1
fi
echo "SELFOPT-1706 validation OK"
