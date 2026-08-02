"""Async CLOUD-1604 secrets / edge-allowlist validation (LangGraph node).

Fans concurrent structural checks without blocking the event loop:

* autonomy-edge preset presence + mutator denylist in daemon allowlist
* Secret Manager wiring in gcloud + Terraform skeletons
* Docs + rotation runbook + secret hygiene (no plaintext credentials)

Never requires GCP credentials and never deploys or reads secret values.
"""

from __future__ import annotations

import asyncio
import re
import subprocess
from pathlib import Path
from typing import Any

DOCS_REL_PATH = "docs/project-files/06-cloud-hosted/CLOUD-1604-secrets-edge-allowlist.md"
ADR_REL_PATH = "docs/project-files/06-cloud-hosted/CLOUD-1601-hosted-mcp-adr.md"
ALLOWLIST_REL_PATH = "crates/symbotree-daemon/src/allowlist.rs"
ENTRYPOINT_REL_PATH = "scripts/cloud_run_entrypoint.sh"
GCLOUD_REL_PATH = "deploy/cloud-run/gcloud_deploy.sh"
TF_DIR_REL = "deploy/cloud-run/terraform"
VALIDATE_REL_PATH = "scripts/validate_secrets_edge.sh"

EDGE_ALLOWED_MARKERS = (
    "query_ast_node",
    "run_sast_scan",
    "list_heal_queue",
    "list_promote_status",
)

EDGE_DENIED_MARKERS = (
    "execute_ast_surgery",
    "attach_bpftime_probes",
    "inject_usdt_markers",
    "run_closed_loop",
    "ingest_heal_queue",
)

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

SECRETS_EDGE_CHUNKS: list[str] = [
    "autonomy_edge_allowlist",
    "secret_manager_wiring",
    "docs_rotation_hygiene",
    "validate_script",
]


def _edge_tools_block(text: str) -> str:
    """Return the AUTONOMY_EDGE_TOOLS const body when present."""
    match = re.search(
        r"AUTONOMY_EDGE_TOOLS[^=]*=\s*&\[(.*?)\]",
        text,
        flags=re.DOTALL,
    )
    return match.group(1) if match else ""


def check_autonomy_edge_allowlist(root: Path) -> dict[str, Any]:
    path = root / ALLOWLIST_REL_PATH
    entry = root / ENTRYPOINT_REL_PATH
    required = {
        "allowlist_exists": path.is_file(),
        "edge_preset_const": False,
        "edge_preset_name": False,
        "edge_constructor": False,
        "mutator_denylist": False,
        "parse_edge": False,
        "entrypoint_default_edge": False,
    }
    if path.is_file():
        text = path.read_text(encoding="utf-8")
        required["edge_preset_const"] = "AUTONOMY_EDGE_PRESET" in text
        required["edge_preset_name"] = "autonomy-edge" in text
        required["edge_constructor"] = "fn autonomy_edge" in text or "autonomy_edge()" in text
        required["mutator_denylist"] = "EDGE_MUTATOR_DENYLIST" in text
        required["parse_edge"] = "AUTONOMY_EDGE_PRESET" in text and "parse" in text
        edge_block = _edge_tools_block(text)
        for name in EDGE_ALLOWED_MARKERS:
            required[f"allows_{name}"] = f'"{name}"' in edge_block
        for name in EDGE_DENIED_MARKERS:
            # Denied tools must appear in EDGE_MUTATOR_DENYLIST, not in EDGE tools.
            required[f"denies_{name}"] = (
                f'"{name}"' in text
                and f'"{name}"' not in edge_block
                and "EDGE_MUTATOR_DENYLIST" in text
            )
    if entry.is_file():
        entry_txt = entry.read_text(encoding="utf-8")
        required["entrypoint_default_edge"] = "autonomy-edge" in entry_txt
    missing = [name for name, ok in required.items() if not ok]
    return {
        "ok": not missing,
        "skipped": False,
        "required": required,
        "missing": missing,
        "path": ALLOWLIST_REL_PATH,
    }


def check_secret_manager_wiring(root: Path) -> dict[str, Any]:
    gcloud = root / GCLOUD_REL_PATH
    tf_main = root / TF_DIR_REL / "main.tf"
    tf_vars = root / TF_DIR_REL / "variables.tf"
    required = {
        "gcloud_exists": gcloud.is_file(),
        "gcloud_set_secrets": False,
        "gcloud_rpc_token": False,
        "gcloud_secret_id": False,
        "gcloud_autonomy_edge": False,
        "tf_secret_key_ref": False,
        "tf_secret_resource": False,
        "tf_rpc_token_env": False,
        "tf_secret_accessor": False,
        "tf_autonomy_edge": False,
        "tf_secret_id_var": False,
    }
    if gcloud.is_file():
        text = gcloud.read_text(encoding="utf-8")
        required["gcloud_set_secrets"] = "--set-secrets" in text
        required["gcloud_rpc_token"] = "SYMBOTREE_RPC_TOKEN" in text
        required["gcloud_secret_id"] = "symbotree-mcp-rpc-token" in text
        required["gcloud_autonomy_edge"] = "autonomy-edge" in text
    tf_text = ""
    if tf_main.is_file():
        tf_text += tf_main.read_text(encoding="utf-8")
    if tf_vars.is_file():
        tf_text += "\n" + tf_vars.read_text(encoding="utf-8")
    if tf_text:
        required["tf_secret_key_ref"] = "secret_key_ref" in tf_text
        required["tf_secret_resource"] = "google_secret_manager_secret" in tf_text
        required["tf_rpc_token_env"] = "SYMBOTREE_RPC_TOKEN" in tf_text
        required["tf_secret_accessor"] = "secretmanager.secretAccessor" in tf_text
        required["tf_autonomy_edge"] = "autonomy-edge" in tf_text
        required["tf_secret_id_var"] = "mcp_token_secret_id" in tf_text

    missing = [name for name, ok in required.items() if not ok]
    dry_run_ok = False
    dry_run_error: str | None = None
    dry_run_has_secrets = False
    if gcloud.is_file():
        try:
            proc = subprocess.run(
                ["bash", str(gcloud), "--dry-run"],
                cwd=root,
                capture_output=True,
                text=True,
                timeout=30,
                check=False,
            )
            out = (proc.stdout or "") + (proc.stderr or "")
            dry_run_ok = proc.returncode == 0
            dry_run_has_secrets = (
                "--set-secrets=SYMBOTREE_RPC_TOKEN=" in out and "autonomy-edge" in out
            )
            if not dry_run_ok:
                dry_run_error = out[:400]
        except (OSError, subprocess.TimeoutExpired) as exc:
            dry_run_error = str(exc)
    if not dry_run_ok:
        missing.append("dry_run_exec")
    if not dry_run_has_secrets:
        missing.append("dry_run_secret_markers")
    return {
        "ok": not missing,
        "skipped": False,
        "required": required,
        "missing": missing,
        "dry_run_ok": dry_run_ok,
        "dry_run_has_secrets": dry_run_has_secrets,
        "dry_run_error": dry_run_error,
    }


def check_docs_rotation_hygiene(root: Path) -> dict[str, Any]:
    docs = root / DOCS_REL_PATH
    if not docs.is_file():
        return {
            "ok": False,
            "skipped": False,
            "path": DOCS_REL_PATH,
            "exists": False,
            "missing": ["file"],
        }
    text = docs.read_text(encoding="utf-8")
    lower = text.lower()
    markers = {
        "secret_manager": "secret manager" in lower,
        "autonomy_edge": "autonomy-edge" in text,
        "rotation": "rotation" in lower,
        "secret_id": "symbotree-mcp-rpc-token" in text,
        "deny_code": "-32003" in text,
        "cloud_1601_adr": "CLOUD-1601" in text,
        "closed_loop_off_edge": "closed-loop" in lower or "run_closed_loop" in text,
        "no_plaintext_rule": "never" in lower and "commit" in lower,
    }
    missing = [name for name, ok in markers.items() if not ok]

    # Skip the bash validator itself — its grep patterns false-positive on
    # SYMBOTREE_RPC_TOKEN='…' shell quoting inside the script.
    paths = [
        docs,
        root / ADR_REL_PATH,
        root / ENTRYPOINT_REL_PATH,
        root / GCLOUD_REL_PATH,
        root / TF_DIR_REL / "main.tf",
        root / TF_DIR_REL / "variables.tf",
        root / ALLOWLIST_REL_PATH,
    ]
    hits: list[str] = []
    scanned = 0
    for path in paths:
        if not path.is_file():
            continue
        scanned += 1
        body = path.read_text(encoding="utf-8")
        for name, pattern in FORBIDDEN_SECRET_PATTERNS:
            if pattern.search(body):
                hits.append(f"{name}:{path.as_posix()}")

    return {
        "ok": not missing and not hits and scanned >= 5,
        "skipped": False,
        "path": DOCS_REL_PATH,
        "exists": True,
        "markers": markers,
        "missing": missing,
        "secret_hits": hits,
        "scanned": scanned,
        "size": docs.stat().st_size,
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
        "mentions_edge": "autonomy-edge" in text,
        "mentions_secrets": "set-secrets" in text or "Secret Manager" in text,
        "mentions_rotation_doc": "CLOUD-1604" in text,
        "secret_hygiene": "plaintext" in text.lower() or "secret hygiene" in text.lower(),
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
            timeout=60,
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


async def dispatch_autonomy_edge_allowlist(root: Path) -> dict[str, Any]:
    return await asyncio.to_thread(check_autonomy_edge_allowlist, root)


async def dispatch_secret_manager_wiring(root: Path) -> dict[str, Any]:
    return await asyncio.to_thread(check_secret_manager_wiring, root)


async def dispatch_docs_rotation_hygiene(root: Path) -> dict[str, Any]:
    return await asyncio.to_thread(check_docs_rotation_hygiene, root)


async def dispatch_validate_script(root: Path) -> dict[str, Any]:
    return await asyncio.to_thread(check_validate_script, root)


async def verify_secrets_edge(root: Path) -> dict[str, Any]:
    """Fan CLOUD-1604 secrets / edge-allowlist checks concurrently."""
    edge_t = asyncio.create_task(dispatch_autonomy_edge_allowlist(root))
    secret_t = asyncio.create_task(dispatch_secret_manager_wiring(root))
    docs_t = asyncio.create_task(dispatch_docs_rotation_hygiene(root))
    validate_t = asyncio.create_task(dispatch_validate_script(root))
    edge, secret, docs, validate = await asyncio.gather(edge_t, secret_t, docs_t, validate_t)
    chunks = {
        "autonomy_edge_allowlist": edge,
        "secret_manager_wiring": secret,
        "docs_rotation_hygiene": docs,
        "validate_script": validate,
    }
    ok = all(chunk.get("ok") for chunk in chunks.values())
    return {
        "ok": ok,
        "skipped": False,
        "chunk_count": len(SECRETS_EDGE_CHUNKS),
        "chunks": chunks,
        "docs_path": DOCS_REL_PATH,
        "allowlist": "autonomy-edge",
        "secret_id": "symbotree-mcp-rpc-token",
        "requires_gcp_credentials": False,
    }
