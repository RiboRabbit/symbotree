#!/usr/bin/env python3
"""SELFOPT-1705 gate evidence & promote discipline smoke.

Modes:

1. Structural / dry-run (default CI path):
   `python3 scripts/smoke_gate_evidence_promote.py --dry-run`
   Asserts gate-evidence runbook + agent prompt pack, manifest contracts,
   CI/SAST workflow gates, closed-loop OVERSEER/PR_METADATA/CI_GATES markers,
   rollback / never-force-push-main, and autonomy-edge invariants.
   Never requires a live private host.

2. Optional closed-loop structural cross-check:
   `python3 scripts/smoke_gate_evidence_promote.py --dry-run --with-closed-loop`
   Also asserts validate_closed_loop_pipeline.sh markers exist (does not run
   the full CLI pipeline unless a binary path is already covered elsewhere).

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
MANIFEST_PATH = (
    ROOT / "deploy" / "private-plane" / "gate-evidence-promote.manifest.json"
)
RUNBOOK_PATH = (
    ROOT
    / "docs"
    / "project-files"
    / "07-selfopt"
    / "SELFOPT-1705-gate-evidence-promote.md"
)
PROMPT_PACK_PATH = (
    ROOT
    / "docs"
    / "project-files"
    / "07-selfopt"
    / "SELFOPT-1705-agent-prompt-pack.md"
)
CLOSED_LOOP_RS = ROOT / "crates" / "symbotree-bootstrap" / "src" / "closed_loop.rs"
ALLOWLIST_RS = ROOT / "crates" / "symbotree-daemon" / "src" / "allowlist.rs"
ENTRYPOINT = ROOT / "scripts" / "cloud_run_entrypoint.sh"
CI_YML = ROOT / ".github" / "workflows" / "ci.yml"
SAST_YML = ROOT / ".github" / "workflows" / "sast-scan.yml"
CLOSED_LOOP_YML = ROOT / ".github" / "workflows" / "closed-loop-promote.yml"
CLOSED_LOOP_DOC = (
    ROOT / "docs" / "project-files" / "05-autonomy-ops" / "closed-loop-promote.md"
)
VALIDATE_CLOSED_LOOP = ROOT / "scripts" / "validate_closed_loop_pipeline.sh"

REQUIRED_CI_GATES = ("fmt", "clippy", "test", "sast")
SANDBOX_DIR = ".symbotree/closed-loop-sandbox"
OVERSEER_HOOK = ".symbotree/closed-loop-sandbox/overseer/compliance-hook.json"


def load_manifest() -> dict[str, Any]:
    if not MANIFEST_PATH.is_file():
        return {}
    return json.loads(MANIFEST_PATH.read_text(encoding="utf-8"))


def check_runbook() -> dict[str, Any]:
    text = RUNBOOK_PATH.read_text(encoding="utf-8") if RUNBOOK_PATH.is_file() else ""
    required = {
        "runbook_exists": RUNBOOK_PATH.is_file(),
        "mentions_selfopt_1705": "SELFOPT-1705" in text,
        "mentions_fmt": "fmt" in text,
        "mentions_clippy": "clippy" in text,
        "mentions_test": "cargo test" in text or "`test`" in text or "test /" in text,
        "mentions_sast": "SAST" in text or "sast" in text,
        "mentions_ci_yml": "ci.yml" in text,
        "mentions_sast_yml": "sast-scan.yml" in text,
        "mentions_overseer": "compliance-hook" in text or "OVERSEER" in text,
        "mentions_rollback": "rollback" in text.lower() or "close PR" in text,
        "mentions_never_force_push": "force-push" in text.lower()
        or "force_push_main" in text,
        "mentions_main_untouched": "main_untouched" in text,
        "mentions_list_promote": "list_promote_status" in text,
        "mentions_autonomy_edge": "autonomy-edge" in text,
        "mentions_prompt_pack": "prompt pack" in text.lower() or "prompt-pack" in text,
        "mentions_never_all": "SYMBOTREE_ALLOW_TOOLS=all" in text
        or "ALLOW_TOOLS=all" in text
        or "never set" in text.lower(),
        "mentions_private_plane": "private" in text.lower(),
        "out_of_scope_1706": "SELFOPT-1706" in text,
        "out_of_scope_overseer_full": "OVERSEER-1401" in text or "1402" in text,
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
        "mentions_selfopt_1705": "SELFOPT-1705" in text,
        "mentions_fmt": "fmt" in text,
        "mentions_clippy": "clippy" in text,
        "mentions_test": "test" in text,
        "mentions_sast": "sast" in text.lower() or "SAST" in text,
        "mentions_ci_gates": "CI_GATES" in text or "ci_gates" in text,
        "mentions_pr_metadata": "PR_METADATA" in text,
        "mentions_overseer": "compliance-hook" in text or "OVERSEER" in text,
        "mentions_list_promote": "list_promote_status" in text,
        "mentions_main_untouched": "main_untouched" in text,
        "mentions_rollback": "close PR" in text or "rollback" in text.lower(),
        "mentions_never_force_push": "force-push" in text.lower()
        or "force_push_main" in text,
        "mentions_private": "private" in text.lower(),
        "mentions_not_public_mutators": "Cloud Run" in text
        and ("never" in text.lower() or "inspection" in text.lower()),
        "out_of_scope_1706": "SELFOPT-1706" in text,
    }
    missing = [name for name, ok in required.items() if not ok]
    return {
        "ok": not missing,
        "required": required,
        "missing": missing,
        "path": str(PROMPT_PACK_PATH.relative_to(ROOT)),
    }


def check_manifest(manifest: dict[str, Any]) -> dict[str, Any]:
    gates = list(manifest.get("required_ci_gates") or [])
    public = manifest.get("public_cloud_run") or {}
    overseer = manifest.get("overseer_hook") or {}
    rollback = manifest.get("rollback") or {}
    workflows = manifest.get("ci_workflows") or {}
    required = {
        "manifest_exists": MANIFEST_PATH.is_file(),
        "ticket": manifest.get("ticket") == "SELFOPT-1705",
        "discipline_mode_prompt_pack": (
            manifest.get("discipline_mode") == "cursor_agent_prompt_pack"
        ),
        "mcp_surface_growth_none": manifest.get("mcp_surface_growth") == "none",
        "sandbox_dir": manifest.get("sandbox_dir") == SANDBOX_DIR,
        "force_push_main_false": manifest.get("force_push_main") is False,
        "main_untouched_required": manifest.get("main_untouched_required") is True,
        "gates_fmt": "fmt" in gates,
        "gates_clippy": "clippy" in gates,
        "gates_test": "test" in gates,
        "gates_sast": "sast" in gates,
        "workflow_ci": workflows.get("fmt") == ".github/workflows/ci.yml"
        and workflows.get("clippy") == ".github/workflows/ci.yml"
        and workflows.get("test") == ".github/workflows/ci.yml",
        "workflow_sast": workflows.get("sast") == ".github/workflows/sast-scan.yml",
        "overseer_optional": overseer.get("optional") is True,
        "overseer_kind": overseer.get("kind") == "OVERSEER_COMPLIANCE_HOOK",
        "overseer_not_full": overseer.get("implements_overseer_1401_1402") is False,
        "overseer_path": overseer.get("path") == OVERSEER_HOOK,
        "rollback_never_force_push": rollback.get("never_force_push_main") is True,
        "rollback_close_pr": "close_pr" in (rollback.get("pre_merge") or []),
        "promote_status_tool": manifest.get("promote_status_tool")
        == "list_promote_status",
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
        "required_ci_gates": gates,
    }


def check_ci_workflows() -> dict[str, Any]:
    ci = CI_YML.read_text(encoding="utf-8") if CI_YML.is_file() else ""
    sast = SAST_YML.read_text(encoding="utf-8") if SAST_YML.is_file() else ""
    cl = CLOSED_LOOP_YML.read_text(encoding="utf-8") if CLOSED_LOOP_YML.is_file() else ""
    required = {
        "ci_yml_exists": CI_YML.is_file(),
        "sast_yml_exists": SAST_YML.is_file(),
        "closed_loop_yml_exists": CLOSED_LOOP_YML.is_file(),
        "ci_fmt": "cargo fmt" in ci or "Format" in ci,
        "ci_clippy": "clippy" in ci,
        "ci_test": "cargo test" in ci,
        "sast_job": "sast" in sast.lower() or "SAST" in sast or "SARIF" in sast,
        "closed_loop_no_force_push": (
            "never force-push" in cl.lower() or "Never force-pushes" in cl
        ),
    }
    missing = [name for name, ok in required.items() if not ok]
    return {
        "ok": not missing,
        "required": required,
        "missing": missing,
        "required_ci_gates": list(REQUIRED_CI_GATES),
        "workflows": {
            "ci": str(CI_YML.relative_to(ROOT)),
            "sast": str(SAST_YML.relative_to(ROOT)),
            "closed_loop_promote": str(CLOSED_LOOP_YML.relative_to(ROOT)),
        },
    }


def check_closed_loop_contracts() -> dict[str, Any]:
    text = CLOSED_LOOP_RS.read_text(encoding="utf-8") if CLOSED_LOOP_RS.is_file() else ""
    allow = ALLOWLIST_RS.read_text(encoding="utf-8") if ALLOWLIST_RS.is_file() else ""
    entry = ENTRYPOINT.read_text(encoding="utf-8") if ENTRYPOINT.is_file() else ""
    doc = (
        CLOSED_LOOP_DOC.read_text(encoding="utf-8") if CLOSED_LOOP_DOC.is_file() else ""
    )
    required = {
        "closed_loop_rs_exists": CLOSED_LOOP_RS.is_file(),
        "required_ci_gates_const": "REQUIRED_CI_GATES" in text,
        "gates_fmt_clippy_test_sast": all(
            g in text for g in ('"fmt"', '"clippy"', '"test"', '"sast"')
        )
        or all(g in text for g in ("fmt", "clippy", "test", "sast")),
        "pr_metadata": "PR_METADATA.json" in text,
        "ci_gates_json": "CI_GATES.json" in text,
        "compliance_hook": "compliance-hook.json" in text,
        "overseer_dir": "overseer" in text,
        "main_untouched_field": "main_untouched" in text,
        "force_push_main_false": "force_push_main: false" in text
        or "force_push_main = false" in text
        or '"force_push_main": false' in text,
        "sandbox_dir": SANDBOX_DIR in text
        or '".symbotree/closed-loop-sandbox"' in text,
        "edge_tools_marker": "AUTONOMY_EDGE_TOOLS" in allow,
        "edge_denylist_marker": "EDGE_MUTATOR_DENYLIST" in allow,
        "entrypoint_autonomy_edge": "autonomy-edge" in entry,
        "entrypoint_not_all": not re.search(
            r"(?i)ALLOW_TOOLS\s*=\s*all|allow-tools\s+all", entry
        ),
        "doc_mentions_ci_gates": "fmt" in doc and "clippy" in doc and "sast" in doc,
        "doc_mentions_force_push_forbidden": "force-push" in doc.lower()
        or "force_push_main" in doc,
        "doc_mentions_overseer": "compliance-hook" in doc or "OVERSEER" in doc,
    }
    missing = [name for name, ok in required.items() if not ok]
    return {
        "ok": not missing,
        "required": required,
        "missing": missing,
        "sandbox_dir": SANDBOX_DIR,
        "overseer_hook_path": OVERSEER_HOOK,
        "required_ci_gates": list(REQUIRED_CI_GATES),
    }


def check_closed_loop_optional(with_closed_loop: bool) -> dict[str, Any]:
    if not with_closed_loop:
        return {
            "ok": True,
            "skipped": True,
            "detail": "closed-loop cross-check skipped (pass --with-closed-loop)",
        }
    exists = VALIDATE_CLOSED_LOOP.is_file()
    text = VALIDATE_CLOSED_LOOP.read_text(encoding="utf-8") if exists else ""
    required = {
        "validate_closed_loop_exists": exists,
        "mentions_fmt": "fmt" in text,
        "mentions_clippy": "clippy" in text,
        "mentions_sast": "sast" in text.lower(),
        "mentions_force_push": "force_push" in text or "force-push" in text,
        "mentions_rollback": "rollback" in text.lower() or "regression" in text.lower(),
    }
    missing = [name for name, ok in required.items() if not ok]
    return {
        "ok": not missing,
        "skipped": False,
        "required": required,
        "missing": missing,
        "path": str(VALIDATE_CLOSED_LOOP.relative_to(ROOT)) if exists else None,
    }


def build_report(*, dry_run: bool, with_closed_loop: bool) -> dict[str, Any]:
    del dry_run  # structural path is always dry-run-mock for this ticket
    manifest = load_manifest()
    chunks = {
        "runbook": check_runbook(),
        "prompt_pack": check_prompt_pack(),
        "manifest": check_manifest(manifest),
        "ci_workflows": check_ci_workflows(),
        "closed_loop_contracts": check_closed_loop_contracts(),
        "closed_loop_optional": check_closed_loop_optional(with_closed_loop),
    }
    ok = all(chunk.get("ok") for chunk in chunks.values())
    return {
        "ok": ok,
        "ticket": "SELFOPT-1705",
        "mode": "dry-run-mock",
        "gate_evidence_promote_smoke": True,
        "discipline_mode": "cursor_agent_prompt_pack",
        "mcp_surface_growth": "none",
        "sandbox_dir": SANDBOX_DIR,
        "main_untouched_required": True,
        "force_push_main": False,
        "required_ci_gates": list(REQUIRED_CI_GATES),
        "overseer_hook_path": OVERSEER_HOOK,
        "overseer_implements_1401_1402": False,
        "rollback_never_force_push_main": True,
        "public_edge_allow_tools": "autonomy-edge",
        "widens_public_cloud_run": False,
        "requires_live_private_host": False,
        "chunks": chunks,
    }


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--dry-run",
        action="store_true",
        help="Structural mock (default CI path; never needs private host)",
    )
    parser.add_argument(
        "--with-closed-loop",
        action="store_true",
        help="Also assert closed-loop validate script markers",
    )
    parser.add_argument(
        "--json-out",
        type=Path,
        default=None,
        help="Optional path to write the JSON report",
    )
    args = parser.parse_args(argv)
    report = build_report(dry_run=True, with_closed_loop=args.with_closed_loop)
    report["mode"] = "dry-run-mock"
    text = json.dumps(report, indent=2, sort_keys=True)
    print(text)
    if args.json_out:
        args.json_out.parent.mkdir(parents=True, exist_ok=True)
        args.json_out.write_text(text + "\n", encoding="utf-8")
    return 0 if report.get("ok") else 1


if __name__ == "__main__":
    sys.exit(main())
