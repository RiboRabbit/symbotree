#!/usr/bin/env python3
"""SELFOPT-1706 pre-release cut v0.0.1-rc3 smoke.

Modes:

1. Structural / dry-run (default CI path):
   `python3 scripts/smoke_rc3_cut.py --dry-run`
   Asserts rc3 cut runbook + agent prompt pack, manifest contracts,
   CI-1004 release.yml / package / validate scripts, release lineage notes,
   optional Cloud Run autonomy-edge redeploy notes, and catalog closure
   (SELFOPT-1706 implemented; no pending SELFOPT tickets).
   Never requires a live tag push or private host.

2. Optional release-pipeline structural cross-check:
   `python3 scripts/smoke_rc3_cut.py --dry-run --with-release`
   Also asserts validate_release_pipeline.sh markers for TAG=v0.0.1-rc3
   (does not run the full cargo package path unless invoked via
   validate_rc3_cut.sh --with-release).

Never embeds secret values. Does not widen public Cloud Run.
"""

from __future__ import annotations

import argparse
import json
import re
import sys
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parents[1]
MANIFEST_PATH = ROOT / "deploy" / "private-plane" / "rc3-cut.manifest.json"
RUNBOOK_PATH = (
    ROOT
    / "docs"
    / "project-files"
    / "07-selfopt"
    / "SELFOPT-1706-pre-release-cut-rc3.md"
)
PROMPT_PACK_PATH = (
    ROOT
    / "docs"
    / "project-files"
    / "07-selfopt"
    / "SELFOPT-1706-agent-prompt-pack.md"
)
EPIC_PATH = (
    ROOT
    / "docs"
    / "project-files"
    / "07-selfopt"
    / "SELFOPT-1700-cursor-platform-self-optimize.md"
)
TICKETS_PATH = ROOT / "agents" / "tickets.yaml"
RELEASE_YML = ROOT / ".github" / "workflows" / "release.yml"
PACKAGE_SH = ROOT / "scripts" / "package_release.sh"
VALIDATE_RELEASE_SH = ROOT / "scripts" / "validate_release_pipeline.sh"
GCLOUD_DEPLOY = ROOT / "deploy" / "cloud-run" / "gcloud_deploy.sh"
ALLOWLIST_RS = ROOT / "crates" / "symbotree-daemon" / "src" / "allowlist.rs"
ENTRYPOINT = ROOT / "scripts" / "cloud_run_entrypoint.sh"

RELEASE_TAG = "v0.0.1-rc3"
PUBLIC_EDGE_URL = "https://symbotreed-mcp-54204228771.us-central1.run.app"
SECRET_ID = "symbotree-mcp-rpc-token"


def load_manifest() -> dict[str, Any]:
    if not MANIFEST_PATH.is_file():
        return {}
    return json.loads(MANIFEST_PATH.read_text(encoding="utf-8"))


def check_runbook() -> dict[str, Any]:
    text = RUNBOOK_PATH.read_text(encoding="utf-8") if RUNBOOK_PATH.is_file() else ""
    required = {
        "runbook_exists": RUNBOOK_PATH.is_file(),
        "mentions_selfopt_1706": "SELFOPT-1706" in text,
        "mentions_rc3_tag": RELEASE_TAG in text,
        "mentions_release_yml": "release.yml" in text,
        "mentions_ci_1004": "CI-1004" in text,
        "mentions_package_release": "package_release.sh" in text,
        "mentions_validate_release": "validate_release_pipeline.sh" in text,
        "mentions_rc1": "rc1" in text and "initial runtime" in text.lower(),
        "mentions_rc2": "rc2" in text and "dress-rehearsal" in text.lower(),
        "mentions_rc3_meaning": "Cursor-driven heal" in text
        or "first Cursor-driven" in text,
        "mentions_autonomy_edge": "autonomy-edge" in text,
        "mentions_cloud_run_redeploy": "redeploy" in text.lower()
        or "gcloud_deploy" in text,
        "mentions_catalog": "catalog" in text.lower()
        or "SELFOPT-1700 complete" in text
        or "next-open" in text.lower(),
        "mentions_prompt_pack": "prompt pack" in text.lower()
        or "prompt-pack" in text,
        "mentions_smoke": "smoke_rc3_cut" in text,
        "mentions_never_all": "SYMBOTREE_ALLOW_TOOLS=all" in text
        or "ALLOW_TOOLS=all" in text
        or "never set" in text.lower(),
        "mentions_private_plane": "private" in text.lower(),
        "mentions_secret_id": SECRET_ID in text,
        "out_of_scope_post_rc3": "post" in text.lower()
        and ("rc3" in text.lower() or "1706" in text),
    }
    missing = [name for name, ok in required.items() if not ok]
    return {
        "ok": not missing,
        "required": required,
        "missing": missing,
        "path": str(RUNBOOK_PATH.relative_to(ROOT)),
    }


def check_prompt_pack() -> dict[str, Any]:
    text = (
        PROMPT_PACK_PATH.read_text(encoding="utf-8") if PROMPT_PACK_PATH.is_file() else ""
    )
    required = {
        "prompt_pack_exists": PROMPT_PACK_PATH.is_file(),
        "mentions_selfopt_1706": "SELFOPT-1706" in text,
        "mentions_rc3_tag": RELEASE_TAG in text,
        "mentions_release_yml": "release.yml" in text,
        "mentions_dry_run": "--dry-run" in text or "dry-run" in text,
        "mentions_smoke": "smoke_rc3_cut" in text,
        "mentions_validate": "validate_rc3_cut" in text,
        "mentions_lineage_rc1": "rc1" in text,
        "mentions_lineage_rc2": "rc2" in text,
        "mentions_autonomy_edge": "autonomy-edge" in text,
        "mentions_cloud_run": "Cloud Run" in text,
        "mentions_catalog": "catalog" in text.lower() or "SELFOPT-1700" in text,
        "mentions_never_all": "SYMBOTREE_ALLOW_TOOLS=all" in text
        or "ALLOW_TOOLS=all" in text,
        "mentions_private": "private" in text.lower(),
        "out_of_scope_post": "post-rc3" in text.lower()
        or "post–SELFOPT" in text
        or "post-rc3" in text,
    }
    missing = [name for name, ok in required.items() if not ok]
    return {
        "ok": not missing,
        "required": required,
        "missing": missing,
        "path": str(PROMPT_PACK_PATH.relative_to(ROOT)),
    }


def check_manifest(manifest: dict[str, Any]) -> dict[str, Any]:
    ci = manifest.get("ci_1004") or {}
    dry = manifest.get("structural_dry_run") or {}
    edge = manifest.get("optional_cloud_run_redeploy") or {}
    catalog = manifest.get("catalog_closure") or {}
    public = manifest.get("public_cloud_run") or {}
    lineage = manifest.get("release_lineage") or {}
    required = {
        "manifest_exists": MANIFEST_PATH.is_file(),
        "ticket": manifest.get("ticket") == "SELFOPT-1706",
        "cut_mode_prompt_pack": (
            manifest.get("cut_mode") == "cursor_operator_prompt_pack"
        ),
        "mcp_surface_growth_none": manifest.get("mcp_surface_growth") == "none",
        "release_tag": manifest.get("release_tag") == RELEASE_TAG,
        "lineage_rc1": lineage.get("v0.0.1-rc1") == "initial runtime",
        "lineage_rc2": lineage.get("v0.0.1-rc2") == "dress-rehearsal fixture",
        "lineage_rc3": lineage.get("v0.0.1-rc3")
        == "first Cursor-driven heal iteration release",
        "workflow": ci.get("workflow") == ".github/workflows/release.yml",
        "package_script": ci.get("package_script") == "scripts/package_release.sh",
        "validate_script": ci.get("validate_script")
        == "scripts/validate_release_pipeline.sh",
        "prerelease": ci.get("prerelease") is True,
        "omit_latest": ci.get("omit_latest_for_prerelease") is True,
        "smoke_path": dry.get("smoke") == "scripts/smoke_rc3_cut.py",
        "validate_path": dry.get("validate") == "scripts/validate_rc3_cut.sh",
        "no_live_tag_required": dry.get("requires_live_tag_push") is False,
        "no_private_host_required": dry.get("requires_live_private_host") is False,
        "edge_autonomy": edge.get("allow_tools") == "autonomy-edge",
        "edge_secret_id": edge.get("secret_id") == SECRET_ID,
        "edge_url": edge.get("url") == PUBLIC_EDGE_URL,
        "edge_never_all": edge.get("never_set_all") is True,
        "edge_no_widen": edge.get("widens_allowlist") is False,
        "catalog_epic": catalog.get("epic") == "SELFOPT-1700",
        "catalog_mark_1706": catalog.get("mark_ticket_implemented") == "SELFOPT-1706",
        "catalog_no_pending": catalog.get("pending_selfopt_tickets_remain") is False,
        "catalog_next_open_none": catalog.get("next_open") is None,
        "public_edge": public.get("allow_tools") == "autonomy-edge",
        "never_all": manifest.get("never_set_all_on_cloud_run") is True,
        "never_force_push": manifest.get("never_force_push_main") is True,
        "private_mutation": manifest.get("private_plane_mutation_surface") is True,
        "prompt_pack_path": bool(manifest.get("prompt_pack")),
    }
    missing = [name for name, ok in required.items() if not ok]
    return {
        "ok": not missing,
        "required": required,
        "missing": missing,
        "path": str(MANIFEST_PATH.relative_to(ROOT)),
        "release_tag": RELEASE_TAG,
    }


def check_release_contracts() -> dict[str, Any]:
    wf = RELEASE_YML.read_text(encoding="utf-8") if RELEASE_YML.is_file() else ""
    pkg = PACKAGE_SH.read_text(encoding="utf-8") if PACKAGE_SH.is_file() else ""
    val = (
        VALIDATE_RELEASE_SH.read_text(encoding="utf-8")
        if VALIDATE_RELEASE_SH.is_file()
        else ""
    )
    required = {
        "release_yml_exists": RELEASE_YML.is_file(),
        "tag_trigger": "tags:" in wf and "v[0-9]+.[0-9]+.[0-9]+" in wf,
        "prerelease_tag_pattern": "v[0-9]+.[0-9]+.[0-9]+-*" in wf
        or "v[0-9]+.[0-9]+.[0-9]+-" in wf,
        "workflow_dispatch_dry_run": "workflow_dispatch" in wf and "dry_run" in wf,
        "softprops_gh_release": "softprops/action-gh-release" in wf,
        "ghcr_registry": "ghcr.io" in wf,
        "package_release_sh": "package_release.sh" in wf or PACKAGE_SH.is_file(),
        "prerelease_flag": "prerelease" in wf,
        "omit_latest_prerelease": "contains" in wf and "latest" in wf,
        "package_script_exists": PACKAGE_SH.is_file(),
        "package_version_arg": "--version" in pkg,
        "validate_release_exists": VALIDATE_RELEASE_SH.is_file(),
        "validate_mentions_tag": "TAG" in val and "v0.0.1-rc" in val,
        "validate_mentions_package": "package_release.sh" in val,
    }
    missing = [name for name, ok in required.items() if not ok]
    return {
        "ok": not missing,
        "required": required,
        "missing": missing,
        "release_tag": RELEASE_TAG,
        "workflows": {
            "release": str(RELEASE_YML.relative_to(ROOT)),
            "package": str(PACKAGE_SH.relative_to(ROOT)),
            "validate_release": str(VALIDATE_RELEASE_SH.relative_to(ROOT)),
        },
    }


def check_edge_and_catalog() -> dict[str, Any]:
    allow = ALLOWLIST_RS.read_text(encoding="utf-8") if ALLOWLIST_RS.is_file() else ""
    entry = ENTRYPOINT.read_text(encoding="utf-8") if ENTRYPOINT.is_file() else ""
    gcloud = (
        GCLOUD_DEPLOY.read_text(encoding="utf-8") if GCLOUD_DEPLOY.is_file() else ""
    )
    tickets = TICKETS_PATH.read_text(encoding="utf-8") if TICKETS_PATH.is_file() else ""
    epic = EPIC_PATH.read_text(encoding="utf-8") if EPIC_PATH.is_file() else ""

    # Parse SELFOPT-1706 status from tickets.yaml (simple structural scan).
    selfopt_1706_implemented = False
    pending_selfopt: list[str] = []
    current_id: str | None = None
    current_status: str | None = None
    in_selfopt = False
    for line in tickets.splitlines():
        id_match = re.match(r"^\s+- id: (SELFOPT-\d+)\s*$", line)
        if id_match:
            if current_id and current_status == "pending":
                pending_selfopt.append(current_id)
            current_id = id_match.group(1)
            current_status = None
            in_selfopt = True
            continue
        if in_selfopt and re.match(r"^\s+- id: ", line):
            if current_id and current_status == "pending":
                pending_selfopt.append(current_id)
            current_id = None
            current_status = None
            in_selfopt = False
            continue
        if in_selfopt:
            st = re.match(r"^\s+status:\s+(\w+)\s*$", line)
            if st:
                current_status = st.group(1)
                if current_id == "SELFOPT-1706" and current_status == "implemented":
                    selfopt_1706_implemented = True
    if current_id and current_status == "pending":
        pending_selfopt.append(current_id)

    required = {
        "tickets_exist": TICKETS_PATH.is_file(),
        "selfopt_1706_implemented": selfopt_1706_implemented,
        "no_pending_selfopt": len(pending_selfopt) == 0,
        "epic_exists": EPIC_PATH.is_file(),
        "epic_mentions_rc3": RELEASE_TAG in epic,
        "edge_tools_marker": "AUTONOMY_EDGE_TOOLS" in allow,
        "edge_denylist_marker": "EDGE_MUTATOR_DENYLIST" in allow,
        "entrypoint_autonomy_edge": "autonomy-edge" in entry,
        "entrypoint_not_all": not re.search(
            r"(?i)ALLOW_TOOLS\s*=\s*all|allow-tools\s+all", entry
        ),
        "gcloud_deploy_exists": GCLOUD_DEPLOY.is_file(),
        "gcloud_autonomy_edge": "autonomy-edge" in gcloud,
        "gcloud_secret_id": SECRET_ID in gcloud,
        "gcloud_dry_run": "--dry-run" in gcloud,
        "gcloud_not_all_default": not re.search(
            r"(?i)ALLOW_TOOLS\}:-all\}|ALLOW_TOOLS:-all", gcloud
        ),
    }
    missing = [name for name, ok in required.items() if not ok]
    return {
        "ok": not missing,
        "required": required,
        "missing": missing,
        "pending_selfopt": pending_selfopt,
        "selfopt_1706_implemented": selfopt_1706_implemented,
        "public_edge_url": PUBLIC_EDGE_URL,
        "secret_id": SECRET_ID,
    }


def check_release_optional(with_release: bool) -> dict[str, Any]:
    if not with_release:
        return {
            "ok": True,
            "skipped": True,
            "detail": "release-pipeline cross-check skipped (pass --with-release)",
        }
    exists = VALIDATE_RELEASE_SH.is_file()
    text = VALIDATE_RELEASE_SH.read_text(encoding="utf-8") if exists else ""
    required = {
        "validate_release_exists": exists,
        "mentions_tag_env": "TAG=" in text or 'TAG:-' in text or "${TAG" in text,
        "mentions_package": "package_release.sh" in text,
        "mentions_release_yml": "release.yml" in text,
        "mentions_sha256": "sha256" in text.lower(),
        "accepts_rc_tag": "v0.0.1-rc" in text
        or "v[0-9]+.[0-9]+.[0-9]+(-[A-Za-z0-9.-]+)?" in text,
    }
    missing = [name for name, ok in required.items() if not ok]
    return {
        "ok": not missing,
        "skipped": False,
        "required": required,
        "missing": missing,
        "path": str(VALIDATE_RELEASE_SH.relative_to(ROOT)) if exists else None,
        "suggested_tag": RELEASE_TAG,
    }


def build_report(*, dry_run: bool, with_release: bool) -> dict[str, Any]:
    del dry_run  # structural path is always dry-run-mock for this ticket
    manifest = load_manifest()
    edge_catalog = check_edge_and_catalog()
    chunks = {
        "runbook": check_runbook(),
        "prompt_pack": check_prompt_pack(),
        "manifest": check_manifest(manifest),
        "release_contracts": check_release_contracts(),
        "edge_and_catalog": edge_catalog,
        "release_optional": check_release_optional(with_release),
    }
    ok = all(chunk.get("ok") for chunk in chunks.values())
    return {
        "ok": ok,
        "ticket": "SELFOPT-1706",
        "mode": "dry-run-mock",
        "rc3_cut_smoke": True,
        "cut_mode": "cursor_operator_prompt_pack",
        "mcp_surface_growth": "none",
        "release_tag": RELEASE_TAG,
        "public_edge_allow_tools": "autonomy-edge",
        "public_edge_url": PUBLIC_EDGE_URL,
        "secret_id": SECRET_ID,
        "widens_public_cloud_run": False,
        "requires_live_tag_push": False,
        "requires_live_private_host": False,
        "catalog_selfopt_1706_implemented": edge_catalog.get(
            "selfopt_1706_implemented"
        ),
        "catalog_selfopt_pending_none": edge_catalog.get("required", {}).get(
            "no_pending_selfopt", False
        )
        and not edge_catalog.get("pending_selfopt"),
        "epic_complete": "SELFOPT-1700",
        "chunks": chunks,
    }


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--dry-run",
        action="store_true",
        help="Structural mock (default CI path; never needs live tag / private host)",
    )
    parser.add_argument(
        "--with-release",
        action="store_true",
        help="Also assert CI-1004 validate_release_pipeline.sh markers",
    )
    parser.add_argument(
        "--json-out",
        type=Path,
        default=None,
        help="Optional path to write the JSON report",
    )
    args = parser.parse_args(argv)
    report = build_report(dry_run=True, with_release=args.with_release)
    report["mode"] = "dry-run-mock"
    text = json.dumps(report, indent=2, sort_keys=True)
    print(text)
    if args.json_out:
        args.json_out.parent.mkdir(parents=True, exist_ok=True)
        args.json_out.write_text(text + "\n", encoding="utf-8")
    return 0 if report.get("ok") else 1


if __name__ == "__main__":
    sys.exit(main())
