"""Async SELFOPT-1706 pre-release cut v0.0.1-rc3 validation (LangGraph).

Fans concurrent structural checks without blocking the event loop:

* RC3 cut runbook + agent prompt pack
* Manifest / release.yml / package-validate / lineage contracts
* Catalog-closure (SELFOPT-1706 implemented; no pending SELFOPT) + edge
* Offline validate/--dry-run mock (no live tag / private host)

Never requires a live tag push or private host and never embeds secret values.
"""

from __future__ import annotations

import asyncio
import json
import re
import subprocess
from pathlib import Path
from typing import Any

DOCS_REL_PATH = (
    "docs/project-files/07-selfopt/SELFOPT-1706-pre-release-cut-rc3.md"
)
PROMPT_PACK_REL_PATH = (
    "docs/project-files/07-selfopt/SELFOPT-1706-agent-prompt-pack.md"
)
EPIC_REL_PATH = (
    "docs/project-files/07-selfopt/SELFOPT-1700-cursor-platform-self-optimize.md"
)
MANIFEST_REL_PATH = "deploy/private-plane/rc3-cut.manifest.json"
SMOKE_REL_PATH = "scripts/smoke_rc3_cut.py"
VALIDATE_REL_PATH = "scripts/validate_rc3_cut.sh"
RELEASE_YML_REL = ".github/workflows/release.yml"
PACKAGE_REL = "scripts/package_release.sh"
VALIDATE_RELEASE_REL = "scripts/validate_release_pipeline.sh"
ALLOWLIST_REL = "crates/symbotree-daemon/src/allowlist.rs"
ENTRYPOINT_REL = "scripts/cloud_run_entrypoint.sh"
GCLOUD_REL = "deploy/cloud-run/gcloud_deploy.sh"
TICKETS_REL = "agents/tickets.yaml"

RELEASE_TAG = "v0.0.1-rc3"
PUBLIC_EDGE_URL = "https://symbotreed-mcp-54204228771.us-central1.run.app"
SECRET_ID = "symbotree-mcp-rpc-token"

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

RC3_CUT_CHUNKS: list[str] = [
    "runbook_docs",
    "release_catalog_contracts",
    "edge_redeploy_markers",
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
        "mentions_rc3_tag": False,
        "mentions_release_yml": False,
        "mentions_ci_1004": False,
        "mentions_lineage": False,
        "mentions_catalog": False,
        "mentions_prompt_pack": False,
        "mentions_autonomy_edge": False,
        "mentions_redeploy": False,
        "secret_hygiene": True,
    }
    secret_hits: list[str] = []
    if path.is_file():
        text = path.read_text(encoding="utf-8")
        lower = text.lower()
        required["mentions_rc3_tag"] = RELEASE_TAG in text
        required["mentions_release_yml"] = "release.yml" in text
        required["mentions_ci_1004"] = "CI-1004" in text
        required["mentions_lineage"] = (
            "rc1" in text and "rc2" in text and "initial runtime" in lower
        )
        required["mentions_catalog"] = (
            "catalog" in lower
            or "SELFOPT-1700 complete" in text
            or "next-open" in lower
        )
        required["mentions_prompt_pack"] = "prompt pack" in lower
        required["mentions_autonomy_edge"] = "autonomy-edge" in text
        required["mentions_redeploy"] = (
            "redeploy" in lower or "gcloud_deploy" in text
        )
        for name, pattern in FORBIDDEN_SECRET_PATTERNS:
            if pattern.search(text):
                secret_hits.append(f"{DOCS_REL_PATH}:{name}")
        required["secret_hygiene"] = not secret_hits
    if pack.is_file():
        pt = pack.read_text(encoding="utf-8")
        required["prompt_has_cut"] = (
            RELEASE_TAG in pt
            and "release.yml" in pt
            and "smoke_rc3_cut" in pt
            and "autonomy-edge" in pt
            and "SELFOPT-1706" in pt
        )
        required["mentions_prompt_pack"] = required["mentions_prompt_pack"] or (
            "SELFOPT-1706" in pt
        )
        for name, pattern in FORBIDDEN_SECRET_PATTERNS:
            if pattern.search(pt):
                secret_hits.append(f"{PROMPT_PACK_REL_PATH}:{name}")
        required["secret_hygiene"] = required["secret_hygiene"] and not secret_hits
    else:
        required["prompt_has_cut"] = False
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


def check_release_catalog_contracts(root: Path) -> dict[str, Any]:
    manifest = root / MANIFEST_REL_PATH
    smoke = root / SMOKE_REL_PATH
    release = root / RELEASE_YML_REL
    package = root / PACKAGE_REL
    validate_release = root / VALIDATE_RELEASE_REL
    tickets = root / TICKETS_REL
    required = {
        "manifest_exists": manifest.is_file(),
        "manifest_ticket": False,
        "manifest_cut_mode": False,
        "manifest_tag": False,
        "manifest_lineage": False,
        "manifest_release_workflow": False,
        "manifest_no_live_tag": False,
        "manifest_catalog_closed": False,
        "manifest_edge": False,
        "release_yml_exists": release.is_file(),
        "release_tag_trigger": False,
        "release_dry_run": False,
        "package_exists": package.is_file(),
        "validate_release_exists": validate_release.is_file(),
        "smoke_exists": smoke.is_file(),
        "smoke_dry_run": False,
        "smoke_marker": False,
        "tickets_exist": tickets.is_file(),
        "tickets_1706_implemented": False,
        "tickets_no_pending_selfopt": False,
        "secret_hygiene": True,
    }
    secret_hits: list[str] = []
    if manifest.is_file():
        try:
            data = json.loads(manifest.read_text(encoding="utf-8"))
            ci = data.get("ci_1004") or {}
            dry = data.get("structural_dry_run") or {}
            public = data.get("public_cloud_run") or {}
            catalog = data.get("catalog_closure") or {}
            lineage = data.get("release_lineage") or {}
            required["manifest_ticket"] = data.get("ticket") == "SELFOPT-1706"
            required["manifest_cut_mode"] = (
                data.get("cut_mode") == "cursor_operator_prompt_pack"
            )
            required["manifest_tag"] = data.get("release_tag") == RELEASE_TAG
            required["manifest_lineage"] = (
                lineage.get("v0.0.1-rc1") == "initial runtime"
                and lineage.get("v0.0.1-rc2") == "dress-rehearsal fixture"
                and lineage.get("v0.0.1-rc3")
                == "first Cursor-driven heal iteration release"
            )
            required["manifest_release_workflow"] = (
                ci.get("workflow") == ".github/workflows/release.yml"
                and ci.get("package_script") == "scripts/package_release.sh"
            )
            required["manifest_no_live_tag"] = (
                dry.get("requires_live_tag_push") is False
                and dry.get("requires_live_private_host") is False
            )
            required["manifest_catalog_closed"] = (
                catalog.get("epic") == "SELFOPT-1700"
                and catalog.get("mark_ticket_implemented") == "SELFOPT-1706"
                and catalog.get("pending_selfopt_tickets_remain") is False
                and catalog.get("next_open") is None
            )
            required["manifest_edge"] = public.get("allow_tools") == "autonomy-edge"
        except json.JSONDecodeError:
            pass
        text = manifest.read_text(encoding="utf-8")
        for name, pattern in FORBIDDEN_SECRET_PATTERNS:
            if pattern.search(text):
                secret_hits.append(f"{MANIFEST_REL_PATH}:{name}")
        required["secret_hygiene"] = not secret_hits
    if release.is_file():
        rt = release.read_text(encoding="utf-8")
        required["release_tag_trigger"] = "tags:" in rt and "v[0-9]+" in rt
        required["release_dry_run"] = (
            "workflow_dispatch" in rt and "dry_run" in rt
        )
    if smoke.is_file():
        smt = smoke.read_text(encoding="utf-8")
        required["smoke_dry_run"] = "--dry-run" in smt
        required["smoke_marker"] = "rc3_cut_smoke" in smt
        for name, pattern in FORBIDDEN_SECRET_PATTERNS:
            if pattern.search(smt):
                secret_hits.append(f"{SMOKE_REL_PATH}:{name}")
        required["secret_hygiene"] = required["secret_hygiene"] and not secret_hits
    if tickets.is_file():
        tt = tickets.read_text(encoding="utf-8")
        m = re.search(
            r"- id: SELFOPT-1706\n(?:.*\n)*?        status: (\w+)",
            tt,
        )
        required["tickets_1706_implemented"] = bool(
            m and m.group(1) == "implemented"
        )
        # Block-scoped: stop at the next `- id:` so a later epic's pending
        # ticket (e.g. CTXPACK-1801) is never attributed to a SELFOPT block.
        pending = re.findall(
            r"- id: (SELFOPT-\d+)\n(?:(?!\s*- id: ).*\n)*?        status: pending",
            tt,
        )
        required["tickets_no_pending_selfopt"] = len(pending) == 0
    missing = [name for name, ok in required.items() if not ok]
    return {
        "ok": not missing,
        "skipped": False,
        "required": required,
        "missing": missing,
        "secret_hits": secret_hits,
        "path": MANIFEST_REL_PATH,
        "release_tag": RELEASE_TAG,
        "cut_mode": "cursor_operator_prompt_pack",
    }


def check_edge_redeploy_markers(root: Path) -> dict[str, Any]:
    allow = root / ALLOWLIST_REL
    entry = root / ENTRYPOINT_REL
    gcloud = root / GCLOUD_REL
    docs = root / DOCS_REL_PATH
    required = {
        "allowlist_exists": allow.is_file(),
        "edge_tools_marker": False,
        "edge_denylist_marker": False,
        "entrypoint_autonomy_edge": False,
        "entrypoint_not_all": False,
        "gcloud_exists": gcloud.is_file(),
        "gcloud_autonomy_edge": False,
        "gcloud_secret_id": False,
        "gcloud_dry_run": False,
        "docs_redeploy_edge": False,
        "docs_never_all": False,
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
    if gcloud.is_file():
        gt = gcloud.read_text(encoding="utf-8")
        required["gcloud_autonomy_edge"] = "autonomy-edge" in gt
        required["gcloud_secret_id"] = SECRET_ID in gt
        required["gcloud_dry_run"] = "--dry-run" in gt
    if docs.is_file():
        dt = docs.read_text(encoding="utf-8")
        lower = dt.lower()
        required["docs_redeploy_edge"] = (
            ("redeploy" in lower or "gcloud_deploy" in dt)
            and "autonomy-edge" in dt
        )
        required["docs_never_all"] = (
            "SYMBOTREE_ALLOW_TOOLS=all" in dt
            or "never set" in lower
            or "ALLOW_TOOLS=all" in dt
        )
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
        "public_edge_url": PUBLIC_EDGE_URL,
        "secret_id": SECRET_ID,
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
        "mentions_selfopt_1706": "SELFOPT-1706" in text,
        "mentions_smoke": "smoke_rc3_cut" in text,
        "mentions_dry_run": "--dry-run" in text,
        "mentions_rc3_tag": RELEASE_TAG in text,
        "mentions_release_yml": "release.yml" in text,
        "mentions_package": "package_release" in text,
        "mentions_catalog": "catalog" in text.lower() or "SELFOPT-1706" in text,
        "mentions_edge": "autonomy-edge" in text,
        "secret_hygiene": "plaintext" in text.lower()
        or "secret hygiene" in text.lower(),
        "mentions_prompt_pack": "prompt" in text.lower(),
        "mentions_gcloud": "gcloud_deploy" in text or "Cloud Run" in text,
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


async def dispatch_release_catalog_contracts(root: Path) -> dict[str, Any]:
    return await asyncio.to_thread(check_release_catalog_contracts, root)


async def dispatch_edge_redeploy_markers(root: Path) -> dict[str, Any]:
    return await asyncio.to_thread(check_edge_redeploy_markers, root)


async def dispatch_validate_script(root: Path) -> dict[str, Any]:
    return await asyncio.to_thread(check_validate_script, root)


async def verify_rc3_cut(root: Path) -> dict[str, Any]:
    """Fan SELFOPT-1706 rc3 cut / catalog-closure checks concurrently."""
    runbook_t = asyncio.create_task(dispatch_runbook_docs(root))
    contracts_t = asyncio.create_task(dispatch_release_catalog_contracts(root))
    edge_t = asyncio.create_task(dispatch_edge_redeploy_markers(root))
    validate_t = asyncio.create_task(dispatch_validate_script(root))
    runbook, contracts, edge, validate = await asyncio.gather(
        runbook_t, contracts_t, edge_t, validate_t
    )
    chunks = {
        "runbook_docs": runbook,
        "release_catalog_contracts": contracts,
        "edge_redeploy_markers": edge,
        "validate_script": validate,
    }
    ok = all(chunk.get("ok") for chunk in chunks.values())
    return {
        "ok": ok,
        "skipped": False,
        "chunk_count": len(RC3_CUT_CHUNKS),
        "chunks": chunks,
        "docs_path": DOCS_REL_PATH,
        "rc3_cut": True,
        "cut_mode": "cursor_operator_prompt_pack",
        "release_tag": RELEASE_TAG,
        "public_edge_allow_tools": "autonomy-edge",
        "public_edge_url": PUBLIC_EDGE_URL,
        "secret_id": SECRET_ID,
        "requires_live_tag_push": False,
        "requires_live_private_host": False,
        "widens_public_cloud_run": False,
        "catalog_epic_complete": "SELFOPT-1700",
        "catalog_next_open": None,
    }
