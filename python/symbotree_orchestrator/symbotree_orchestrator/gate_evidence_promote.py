"""Async SELFOPT-1705 gate evidence & promote discipline validation (LangGraph).

Fans concurrent structural checks without blocking the event loop:

* Gate-evidence runbook + agent prompt pack
* Manifest / CI workflow / OVERSEER-hook / rollback contracts
* Autonomy-edge + never-force-push-main markers
* Offline validate/--dry-run mock (no live private host)

Never requires a live private host and never embeds secret values.
"""

from __future__ import annotations

import asyncio
import json
import re
import subprocess
from pathlib import Path
from typing import Any

DOCS_REL_PATH = (
    "docs/project-files/07-selfopt/SELFOPT-1705-gate-evidence-promote.md"
)
PROMPT_PACK_REL_PATH = (
    "docs/project-files/07-selfopt/SELFOPT-1705-agent-prompt-pack.md"
)
EPIC_REL_PATH = (
    "docs/project-files/07-selfopt/SELFOPT-1700-cursor-platform-self-optimize.md"
)
MANIFEST_REL_PATH = "deploy/private-plane/gate-evidence-promote.manifest.json"
SMOKE_REL_PATH = "scripts/smoke_gate_evidence_promote.py"
VALIDATE_REL_PATH = "scripts/validate_gate_evidence_promote.sh"
CLOSED_LOOP_REL = "crates/symbotree-bootstrap/src/closed_loop.rs"
ALLOWLIST_REL = "crates/symbotree-daemon/src/allowlist.rs"
ENTRYPOINT_REL = "scripts/cloud_run_entrypoint.sh"
CI_YML_REL = ".github/workflows/ci.yml"
SAST_YML_REL = ".github/workflows/sast-scan.yml"
CIRCLECI_CONFIG_REL = ".circleci/config.yml"
CLOSED_LOOP_DOC_REL = "docs/project-files/05-autonomy-ops/closed-loop-promote.md"
SANDBOX_DIR = ".symbotree/closed-loop-sandbox"
OVERSEER_HOOK = ".symbotree/closed-loop-sandbox/overseer/compliance-hook.json"
REQUIRED_CI_GATES = ("fmt", "clippy", "test", "sast")

FORBIDDEN_SECRET_PATTERNS: list[tuple[str, re.Pattern[str]]] = [
    (
        "rpc_token_assignment",
        re.compile(r"(?i)SYMBOTREE_RPC_TOKEN\s*=\s*['\"][^'\"]{8,}"),
    ),
    (
        "dockerhub_token_assignment",
        re.compile(r"(?i)DOCKERHUB_TOKEN\s*=\s*['\"][^'\"]{8,}"),
    ),
    (
        "private_key_block",
        re.compile(r"-----BEGIN (?:RSA |EC )?PRIVATE KEY-----"),
    ),
]

GATE_EVIDENCE_PROMOTE_CHUNKS: list[str] = [
    "runbook_docs",
    "ci_overseer_contracts",
    "edge_force_push_markers",
    "validate_script",
]


def check_runbook_docs(root: Path) -> dict[str, Any]:
    path = root / DOCS_REL_PATH
    pack = root / PROMPT_PACK_REL_PATH
    epic = root / EPIC_REL_PATH
    required = {
        "docs_exist": path.is_file(),
        "prompt_pack_exists": pack.is_file(),
        "epic_exists": epic.is_file(),
        "mentions_fmt": False,
        "mentions_clippy": False,
        "mentions_sast": False,
        "mentions_overseer": False,
        "mentions_rollback": False,
        "mentions_main_untouched": False,
        "mentions_list_promote": False,
        "mentions_prompt_pack": False,
        "mentions_autonomy_edge": False,
        "secret_hygiene": True,
    }
    secret_hits: list[str] = []
    if path.is_file():
        text = path.read_text(encoding="utf-8")
        lower = text.lower()
        required["mentions_fmt"] = "fmt" in text
        required["mentions_clippy"] = "clippy" in text
        required["mentions_sast"] = "sast" in lower or "SAST" in text
        required["mentions_overseer"] = (
            "compliance-hook" in text or "OVERSEER" in text
        )
        required["mentions_rollback"] = (
            "rollback" in lower or "close pr" in lower
        )
        required["mentions_main_untouched"] = "main_untouched" in text
        required["mentions_list_promote"] = "list_promote_status" in text
        required["mentions_prompt_pack"] = "prompt pack" in lower
        required["mentions_autonomy_edge"] = "autonomy-edge" in text
        for name, pattern in FORBIDDEN_SECRET_PATTERNS:
            if pattern.search(text):
                secret_hits.append(f"{DOCS_REL_PATH}:{name}")
        required["secret_hygiene"] = not secret_hits
    if pack.is_file():
        pt = pack.read_text(encoding="utf-8")
        required["prompt_has_gates"] = (
            "fmt" in pt
            and "clippy" in pt
            and "sast" in pt.lower()
            and "list_promote_status" in pt
            and "main_untouched" in pt
        )
        # keep key name stable for missing list
        required["mentions_prompt_pack"] = required["mentions_prompt_pack"] or (
            "SELFOPT-1705" in pt
        )
        for name, pattern in FORBIDDEN_SECRET_PATTERNS:
            if pattern.search(pt):
                secret_hits.append(f"{PROMPT_PACK_REL_PATH}:{name}")
        required["secret_hygiene"] = required["secret_hygiene"] and not secret_hits
    else:
        required["prompt_has_gates"] = False
    missing = [name for name, ok in required.items() if not ok]
    return {
        "ok": not missing,
        "skipped": False,
        "required": required,
        "missing": missing,
        "secret_hits": secret_hits,
        "path": DOCS_REL_PATH,
        "prompt_pack": PROMPT_PACK_REL_PATH,
    }


def check_ci_overseer_contracts(root: Path) -> dict[str, Any]:
    manifest = root / MANIFEST_REL_PATH
    smoke = root / SMOKE_REL_PATH
    closed_loop = root / CLOSED_LOOP_REL
    ci = root / CI_YML_REL
    sast = root / SAST_YML_REL
    circle = root / CIRCLECI_CONFIG_REL
    cl_doc = root / CLOSED_LOOP_DOC_REL
    required = {
        "manifest_exists": manifest.is_file(),
        "manifest_ticket": False,
        "manifest_discipline_mode": False,
        "manifest_gates": False,
        "manifest_overseer": False,
        "manifest_rollback": False,
        "manifest_main_untouched": False,
        "manifest_edge": False,
        "ci_yml_exists": ci.is_file() or circle.is_file(),
        "ci_fmt_clippy_test": False,
        "sast_yml_exists": sast.is_file() or circle.is_file(),
        "sast_marker": False,
        "closed_loop_exists": closed_loop.is_file(),
        "closed_loop_required_gates": False,
        "closed_loop_pr_metadata": False,
        "closed_loop_ci_gates_json": False,
        "closed_loop_compliance_hook": False,
        "closed_loop_main_untouched": False,
        "smoke_exists": smoke.is_file(),
        "smoke_dry_run": False,
        "smoke_marker": False,
        "closed_loop_doc_exists": cl_doc.is_file(),
        "secret_hygiene": True,
    }
    secret_hits: list[str] = []
    if manifest.is_file():
        try:
            data = json.loads(manifest.read_text(encoding="utf-8"))
            gates = set(data.get("required_ci_gates") or [])
            public = data.get("public_cloud_run") or {}
            overseer = data.get("overseer_hook") or {}
            rollback = data.get("rollback") or {}
            required["manifest_ticket"] = data.get("ticket") == "SELFOPT-1705"
            required["manifest_discipline_mode"] = (
                data.get("discipline_mode") == "cursor_agent_prompt_pack"
            )
            required["manifest_gates"] = set(REQUIRED_CI_GATES).issubset(gates)
            required["manifest_overseer"] = (
                overseer.get("optional") is True
                and overseer.get("kind") == "OVERSEER_COMPLIANCE_HOOK"
                and overseer.get("implements_overseer_1401_1402") is False
                and overseer.get("path") == OVERSEER_HOOK
            )
            required["manifest_rollback"] = (
                rollback.get("never_force_push_main") is True
                and "close_pr" in (rollback.get("pre_merge") or [])
            )
            required["manifest_main_untouched"] = (
                data.get("main_untouched_required") is True
                and data.get("force_push_main") is False
            )
            required["manifest_edge"] = public.get("allow_tools") == "autonomy-edge"
        except json.JSONDecodeError:
            pass
        text = manifest.read_text(encoding="utf-8")
        for name, pattern in FORBIDDEN_SECRET_PATTERNS:
            if pattern.search(text):
                secret_hits.append(f"{MANIFEST_REL_PATH}:{name}")
        required["secret_hygiene"] = not secret_hits
    ct = ""
    if ci.is_file():
        ct += ci.read_text(encoding="utf-8")
    if circle.is_file():
        ct += "\n" + circle.read_text(encoding="utf-8")
    if ct:
        required["ci_fmt_clippy_test"] = (
            ("cargo fmt" in ct or "Format" in ct)
            and "clippy" in ct
            and "cargo test" in ct
        )
    st = ""
    if sast.is_file():
        st += sast.read_text(encoding="utf-8")
    if circle.is_file():
        st += "\n" + circle.read_text(encoding="utf-8")
    if st:
        required["sast_marker"] = (
            "sast" in st.lower() or "SAST" in st or "SARIF" in st
        )
    if closed_loop.is_file():
        clt = closed_loop.read_text(encoding="utf-8")
        required["closed_loop_required_gates"] = "REQUIRED_CI_GATES" in clt
        required["closed_loop_pr_metadata"] = "PR_METADATA.json" in clt
        required["closed_loop_ci_gates_json"] = "CI_GATES.json" in clt
        required["closed_loop_compliance_hook"] = "compliance-hook.json" in clt
        required["closed_loop_main_untouched"] = "main_untouched" in clt
    if smoke.is_file():
        smt = smoke.read_text(encoding="utf-8")
        required["smoke_dry_run"] = "--dry-run" in smt
        required["smoke_marker"] = "gate_evidence_promote_smoke" in smt
        for name, pattern in FORBIDDEN_SECRET_PATTERNS:
            if pattern.search(smt):
                secret_hits.append(f"{SMOKE_REL_PATH}:{name}")
        required["secret_hygiene"] = required["secret_hygiene"] and not secret_hits
    missing = [name for name, ok in required.items() if not ok]
    return {
        "ok": not missing,
        "skipped": False,
        "required": required,
        "missing": missing,
        "secret_hits": secret_hits,
        "path": MANIFEST_REL_PATH,
        "sandbox_dir": SANDBOX_DIR,
        "required_ci_gates": list(REQUIRED_CI_GATES),
        "overseer_hook_path": OVERSEER_HOOK,
        "discipline_mode": "cursor_agent_prompt_pack",
    }


def check_edge_force_push_markers(root: Path) -> dict[str, Any]:
    allow = root / ALLOWLIST_REL
    entry = root / ENTRYPOINT_REL
    docs = root / DOCS_REL_PATH
    required = {
        "allowlist_exists": allow.is_file(),
        "edge_tools_marker": False,
        "edge_denylist_marker": False,
        "entrypoint_autonomy_edge": False,
        "entrypoint_not_all": False,
        "docs_never_force_push": False,
        "docs_main_untouched": False,
        "docs_rollback": False,
        "docs_private_mutation": False,
    }
    if allow.is_file():
        at = allow.read_text(encoding="utf-8")
        required["edge_tools_marker"] = "AUTONOMY_EDGE_TOOLS" in at
        required["edge_denylist_marker"] = "EDGE_MUTATOR_DENYLIST" in at
    if entry.is_file():
        et = entry.read_text(encoding="utf-8")
        required["entrypoint_autonomy_edge"] = "autonomy-edge" in et
        required["entrypoint_not_all"] = not re.search(
            r"(?i)ALLOW_TOOLS\s*=\s*all|allow-tools\s+all", et
        )
    if docs.is_file():
        dt = docs.read_text(encoding="utf-8")
        lower = dt.lower()
        required["docs_never_force_push"] = (
            "force-push" in lower or "force_push_main" in dt
        )
        required["docs_main_untouched"] = "main_untouched" in dt
        required["docs_rollback"] = "rollback" in lower or "close pr" in lower
        required["docs_private_mutation"] = (
            "private" in lower and ("mutation" in lower or "heal" in lower)
        )
    missing = [name for name, ok in required.items() if not ok]
    return {
        "ok": not missing,
        "skipped": False,
        "required": required,
        "missing": missing,
        "path": ALLOWLIST_REL,
        "public_edge_allow_tools": "autonomy-edge",
        "force_push_main": False,
        "widens_public_cloud_run": False,
    }


def check_validate_script(root: Path) -> dict[str, Any]:
    path = root / VALIDATE_REL_PATH
    if not path.is_file():
        return {
            "ok": False,
            "skipped": False,
            "path": VALIDATE_REL_PATH,
            "exists": False,
            "missing": ["file"],
        }
    text = path.read_text(encoding="utf-8")
    required = {
        "executable": bool(path.stat().st_mode & 0o111),
        "mentions_selfopt_1705": "SELFOPT-1705" in text,
        "mentions_smoke": "smoke_gate_evidence_promote" in text,
        "mentions_dry_run": "--dry-run" in text,
        "mentions_fmt": "fmt" in text,
        "mentions_clippy": "clippy" in text,
        "mentions_sast": "sast" in text.lower(),
        "mentions_overseer": "compliance-hook" in text or "OVERSEER" in text,
        "mentions_main_untouched": "main_untouched" in text,
        "mentions_list_promote": "list_promote_status" in text
        or "promote" in text.lower(),
        "secret_hygiene": "plaintext" in text.lower() or "secret hygiene" in text.lower(),
        "mentions_edge": "autonomy-edge" in text,
        "mentions_prompt_pack": "prompt" in text.lower(),
    }
    missing = [name for name, ok in required.items() if not ok]
    script_ok = False
    script_error: str | None = None
    try:
        proc = subprocess.run(
            ["bash", str(path)],
            cwd=root,
            capture_output=True,
            text=True,
            timeout=180,
            check=False,
        )
        script_ok = proc.returncode == 0
        if not script_ok:
            script_error = ((proc.stderr or "") + (proc.stdout or ""))[:500]
    except (OSError, subprocess.TimeoutExpired) as exc:
        script_error = str(exc)
    if not script_ok:
        missing.append("validate_exec")
    return {
        "ok": not missing,
        "skipped": False,
        "path": VALIDATE_REL_PATH,
        "required": required,
        "missing": missing,
        "script_ok": script_ok,
        "script_error": script_error,
    }


async def dispatch_runbook_docs(root: Path) -> dict[str, Any]:
    return await asyncio.to_thread(check_runbook_docs, root)


async def dispatch_ci_overseer_contracts(root: Path) -> dict[str, Any]:
    return await asyncio.to_thread(check_ci_overseer_contracts, root)


async def dispatch_edge_force_push_markers(root: Path) -> dict[str, Any]:
    return await asyncio.to_thread(check_edge_force_push_markers, root)


async def dispatch_validate_script(root: Path) -> dict[str, Any]:
    return await asyncio.to_thread(check_validate_script, root)


async def verify_gate_evidence_promote(root: Path) -> dict[str, Any]:
    """Fan SELFOPT-1705 gate evidence / promote discipline checks concurrently."""
    runbook_t = asyncio.create_task(dispatch_runbook_docs(root))
    contracts_t = asyncio.create_task(dispatch_ci_overseer_contracts(root))
    edge_t = asyncio.create_task(dispatch_edge_force_push_markers(root))
    validate_t = asyncio.create_task(dispatch_validate_script(root))
    runbook, contracts, edge, validate = await asyncio.gather(
        runbook_t, contracts_t, edge_t, validate_t
    )
    chunks = {
        "runbook_docs": runbook,
        "ci_overseer_contracts": contracts,
        "edge_force_push_markers": edge,
        "validate_script": validate,
    }
    ok = all(chunk.get("ok") for chunk in chunks.values())
    return {
        "ok": ok,
        "skipped": False,
        "chunk_count": len(GATE_EVIDENCE_PROMOTE_CHUNKS),
        "chunks": chunks,
        "docs_path": DOCS_REL_PATH,
        "gate_evidence_promote": True,
        "discipline_mode": "cursor_agent_prompt_pack",
        "sandbox_dir": SANDBOX_DIR,
        "required_ci_gates": list(REQUIRED_CI_GATES),
        "overseer_hook_path": OVERSEER_HOOK,
        "overseer_implements_1401_1402": False,
        "main_untouched_required": True,
        "force_push_main": False,
        "rollback_never_force_push_main": True,
        "public_edge_allow_tools": "autonomy-edge",
        "requires_live_private_host": False,
        "widens_public_cloud_run": False,
    }
