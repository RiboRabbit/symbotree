#!/usr/bin/env bash
# PLATOPT-3205 — blast-radius & heal policy governor structural validate.
#
# Confirms the committed policy artifact loads, has required caps / denies,
# and that evaluate_apply refuses hard-forbid attempts. Never widens MCP
# allowlists and never requires a live daemon.
#
# Usage:
#   bash scripts/validate_platopt_policy.sh
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "${ROOT}"
export PYTHONPATH="${ROOT}/python/symbotree_orchestrator${PYTHONPATH:+:${PYTHONPATH}}"

fail=0
note() { echo "==> $*"; }
ok() { echo "    ok: $*"; }
bad() { echo "    FAIL: $*" >&2; fail=1; }

POLICY=".symbotree/platopt-policy.json"
note "policy artifact present"
if [[ -f "${POLICY}" ]]; then
  ok "${POLICY}"
else
  bad "missing ${POLICY}"
fi

note "python loader + deny-case smoke"
python3 - <<'PY' || fail=1
from pathlib import Path
from symbotree_orchestrator.platopt_policy import (
    check_policy_artifact,
    evaluate_apply,
    load_platopt_policy,
)

root = Path(".").resolve()
check = check_policy_artifact(root)
assert check["ok"], check
policy = load_platopt_policy(root)
assert policy["l5_auto_merge"] is False
assert policy["blast_radius"]["max_files_per_apply"] >= 1

# Deny cases that must never pass.
denies = [
    dict(files=["a.rs"] * 20, intents=["i"], components=["parser"], classification="bug_fix", fs_identity="local"),
    dict(files=["a.rs"], intents=["i"], components=["evil"], classification="bug_fix", fs_identity="local"),
    dict(
        files=["crates/symbotree-daemon/src/allowlist.rs"],
        intents=["i"],
        components=["daemon"],
        classification="bug_fix",
        fs_identity="local",
    ),
    dict(
        files=["crates/symbotree-parser/src/lib.rs"],
        intents=["i"],
        components=["parser"],
        classification="bug_fix",
        force_push_main=True,
        fs_identity="local",
    ),
    dict(
        files=["crates/symbotree-parser/src/lib.rs"],
        intents=["i"],
        components=["parser"],
        classification="bug_fix",
        public_edge_widen=True,
        fs_identity="local",
    ),
    dict(
        files=["crates/symbotree-stream/src/serialize.rs"],
        intents=["i"],
        components=["stream"],
        classification="bug_fix",
        reopen_stream_302=True,
        fs_identity="local",
    ),
    # CLOUD-1610 refuse-on-split / missing
    dict(
        files=["crates/symbotree-parser/src/lib.rs"],
        intents=["i"],
        components=["parser"],
        classification="bug_fix",
        fs_identity="plane_split",
    ),
    dict(
        files=["crates/symbotree-parser/src/lib.rs"],
        intents=["i"],
        components=["parser"],
        classification="bug_fix",
    ),
]
for req in denies:
    result = evaluate_apply(policy, req)
    assert result["allowed"] is False, req

# In-policy sample must pass with local identity.
good = evaluate_apply(
    policy,
    files=["crates/symbotree-parser/src/lib.rs"],
    intents=["i1"],
    components=["parser"],
    classification="bug_fix",
    fs_identity="local",
)
assert good["allowed"] is True, good

fs = policy.get("fs_identity") or {}
assert "local" in (fs.get("allowed_for_local_bytes_apply") or [])
assert "fs_identity_plane_split_apply" in (policy.get("hard_denies") or [])
print("platopt-policy validate ok (incl. CLOUD-1610 fs_identity)")
PY

note "docs brief marks Implemented"
BRIEF="docs/project-files/13-platopt/PLATOPT-3205-blast-radius-policy.md"
if [[ -f "${BRIEF}" ]] && grep -q 'Status:\*\* Implemented' "${BRIEF}"; then
  ok "brief Implemented"
else
  bad "brief missing Status Implemented"
fi

if [[ "${fail}" -ne 0 ]]; then
  echo "validate_platopt_policy.sh FAILED" >&2
  exit 1
fi
echo "validate_platopt_policy.sh OK"
