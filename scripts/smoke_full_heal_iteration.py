#!/usr/bin/env python3
"""SELFOPT-1704 one full Cursor self-heal iteration smoke.

Modes:

1. Structural / dry-run (default CI path):
   `python3 scripts/smoke_full_heal_iteration.py --dry-run`
   Asserts iteration runbook + agent prompt pack, manifest contracts,
   MCP/allowlist autonomy vs autonomy-edge, sandbox + main_untouched markers,
   and durable fixture presence. Never requires a live private host.

2. Optional CLI rehearsal (still no private MCP host):
   `python3 scripts/smoke_full_heal_iteration.py --dry-run --with-cli`
   When `symbotree` is available, runs heal-queue ingest + closed-loop
   dry-run + apply sandbox under a throwaway artifact dir and asserts
   main_untouched / durable fixtures byte-identical.

Never embeds secret values. Does not widen public Cloud Run.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parents[1]
MANIFEST_PATH = ROOT / "deploy" / "private-plane" / "full-heal-iteration.manifest.json"
RUNBOOK_PATH = (
    ROOT
    / "docs"
    / "project-files"
    / "07-selfopt"
    / "SELFOPT-1704-one-full-cursor-self-heal-iteration.md"
)
PROMPT_PACK_PATH = (
    ROOT
    / "docs"
    / "project-files"
    / "07-selfopt"
    / "SELFOPT-1704-agent-prompt-pack.md"
)
CLOSED_LOOP_RS = ROOT / "crates" / "symbotree-bootstrap" / "src" / "closed_loop.rs"
MCP_RS = ROOT / "crates" / "symbotree-daemon" / "src" / "mcp.rs"
ALLOWLIST_RS = ROOT / "crates" / "symbotree-daemon" / "src" / "allowlist.rs"
ENTRYPOINT = ROOT / "scripts" / "cloud_run_entrypoint.sh"

ITERATION_TOOLS = (
    "ingest_heal_queue",
    "run_closed_loop",
    "list_promote_status",
)
DURABLE_FIXTURES = (
    "samples/heal-queue/poisoned_bug.c",
    "samples/heal-queue/known_bug.rs",
)
SANDBOX_DIR = ".symbotree/closed-loop-sandbox"


def load_manifest() -> dict[str, Any]:
    if not MANIFEST_PATH.is_file():
        return {}
    return json.loads(MANIFEST_PATH.read_text(encoding="utf-8"))


def check_runbook() -> dict[str, Any]:
    text = RUNBOOK_PATH.read_text(encoding="utf-8") if RUNBOOK_PATH.is_file() else ""
    required = {
        "runbook_exists": RUNBOOK_PATH.is_file(),
        "mentions_selfopt_1704": "SELFOPT-1704" in text,
        "mentions_ingest": "ingest_heal_queue" in text,
        "mentions_closed_loop": "run_closed_loop" in text,
        "mentions_list_promote": "list_promote_status" in text,
        "mentions_dry_run": "dry_run" in text or "dry-run" in text,
        "mentions_apply_sandbox": "apply" in text.lower() and "sandbox" in text.lower(),
        "mentions_main_untouched": "main_untouched" in text,
        "mentions_sandbox_dir": SANDBOX_DIR in text,
        "mentions_autonomy_edge": "autonomy-edge" in text,
        "mentions_prompt_pack": "prompt pack" in text.lower() or "prompt-pack" in text,
        "mentions_durable": "byte-identical" in text or "durable" in text.lower(),
        "mentions_never_all": "SYMBOTREE_ALLOW_TOOLS=all" in text
        or "ALLOW_TOOLS=all" in text
        or "never set" in text.lower(),
        "mentions_private_plane": "private" in text.lower(),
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
        "mentions_selfopt_1704": "SELFOPT-1704" in text,
        "mentions_ingest": "ingest_heal_queue" in text,
        "mentions_closed_loop": "run_closed_loop" in text,
        "mentions_list_promote": "list_promote_status" in text,
        "mentions_dry_run": "dry_run" in text,
        "mentions_apply": '"apply": true' in text or '"apply":true' in text,
        "mentions_main_untouched": "main_untouched" in text,
        "mentions_sandbox": SANDBOX_DIR in text or "closed-loop-sandbox" in text,
        "mentions_never_force_push": "force-push" in text.lower()
        or "force_push_main" in text,
        "mentions_private": "private" in text.lower(),
        "mentions_not_public_mutators": "Cloud Run" in text
        and ("never" in text.lower() or "inspection" in text.lower()),
    }
    missing = [name for name, ok in required.items() if not ok]
    return {
        "ok": not missing,
        "required": required,
        "missing": missing,
        "path": str(PROMPT_PACK_PATH.relative_to(ROOT)),
    }


def check_manifest(manifest: dict[str, Any]) -> dict[str, Any]:
    steps = manifest.get("iteration_steps") or []
    tools = {s.get("tool") for s in steps if isinstance(s, dict)}
    public = manifest.get("public_cloud_run") or {}
    durable = set(manifest.get("durable_fixtures") or [])
    required = {
        "manifest_exists": MANIFEST_PATH.is_file(),
        "ticket": manifest.get("ticket") == "SELFOPT-1704",
        "iteration_mode_prompt_pack": (
            manifest.get("iteration_mode") == "cursor_agent_prompt_pack"
        ),
        "mcp_surface_growth_none": manifest.get("mcp_surface_growth") == "none",
        "sandbox_dir": manifest.get("sandbox_dir") == SANDBOX_DIR,
        "force_push_main_false": manifest.get("force_push_main") is False,
        "main_untouched_required": manifest.get("main_untouched_required") is True,
        "step_ingest": "ingest_heal_queue" in tools,
        "step_closed_loop": "run_closed_loop" in tools,
        "step_list_promote": "list_promote_status" in tools,
        "durable_poisoned": "samples/heal-queue/poisoned_bug.c" in durable,
        "durable_known_bug": "samples/heal-queue/known_bug.rs" in durable,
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
        "tools": sorted(tools),
    }


def check_mcp_allowlist() -> dict[str, Any]:
    mcp = MCP_RS.read_text(encoding="utf-8") if MCP_RS.is_file() else ""
    allow = ALLOWLIST_RS.read_text(encoding="utf-8") if ALLOWLIST_RS.is_file() else ""
    entry = ENTRYPOINT.read_text(encoding="utf-8") if ENTRYPOINT.is_file() else ""
    named = set(re.findall(r'name:\s*"([a-z0-9_]+)"', mcp))
    required = {
        "mcp_rs_exists": MCP_RS.is_file(),
        "allowlist_exists": ALLOWLIST_RS.is_file(),
        "catalog_ingest": "ingest_heal_queue" in named,
        "catalog_closed_loop": "run_closed_loop" in named,
        "catalog_list_promote": "list_promote_status" in named,
        "edge_tools_marker": "AUTONOMY_EDGE_TOOLS" in allow,
        "edge_denylist_marker": "EDGE_MUTATOR_DENYLIST" in allow,
        "edge_denies_ingest": '"ingest_heal_queue"' in allow,
        "edge_denies_closed_loop": '"run_closed_loop"' in allow,
        "autonomy_has_closed_loop": "run_closed_loop" in allow,
        "entrypoint_autonomy_edge": "autonomy-edge" in entry,
        "entrypoint_not_all": not re.search(
            r"(?i)ALLOW_TOOLS\s*=\s*all|allow-tools\s+all", entry
        ),
    }
    missing = [name for name, ok in required.items() if not ok]
    return {
        "ok": not missing,
        "required": required,
        "missing": missing,
        "catalog_tools_present": sorted(t for t in ITERATION_TOOLS if t in named),
    }


def check_closed_loop_contracts() -> dict[str, Any]:
    text = CLOSED_LOOP_RS.read_text(encoding="utf-8") if CLOSED_LOOP_RS.is_file() else ""
    required = {
        "closed_loop_rs_exists": CLOSED_LOOP_RS.is_file(),
        "default_sandbox_dir": SANDBOX_DIR in text
        or '".symbotree/closed-loop-sandbox"' in text,
        "main_untouched_field": "main_untouched" in text,
        "force_push_main_false": "force_push_main: false" in text
        or "force_push_main = false" in text,
        "plan_json": "plan.json" in text,
        "pr_metadata": "PR_METADATA.json" in text,
    }
    fixture_presence = {
        rel: (ROOT / rel).is_file() for rel in DURABLE_FIXTURES
    }
    required.update({f"fixture:{rel}": ok for rel, ok in fixture_presence.items()})
    missing = [name for name, ok in required.items() if not ok]
    return {
        "ok": not missing,
        "required": required,
        "missing": missing,
        "sandbox_dir": SANDBOX_DIR,
        "durable_fixtures": list(DURABLE_FIXTURES),
    }


def resolve_symbotree_bin() -> str | None:
    env = os.environ.get("SYMBOTREE_BIN")
    if env and Path(env).is_file():
        return env
    which = shutil.which("symbotree")
    if which:
        return which
    for path in (
        ROOT / "target" / "release" / "symbotree",
        ROOT / "target" / "debug" / "symbotree",
    ):
        if path.is_file():
            return str(path)
    return None


def _file_digest(path: Path) -> str:
    h = hashlib.sha256()
    h.update(path.read_bytes())
    return h.hexdigest()


def check_cli_iteration(with_cli: bool) -> dict[str, Any]:
    if not with_cli:
        return {
            "ok": True,
            "skipped": True,
            "detail": "CLI rehearsal skipped (pass --with-cli to exercise)",
        }
    binary = resolve_symbotree_bin()
    if not binary:
        return {
            "ok": True,
            "skipped": True,
            "detail": "symbotree binary not found; structural checks only",
        }

    durable_before = {
        rel: _file_digest(ROOT / rel) for rel in DURABLE_FIXTURES if (ROOT / rel).is_file()
    }
    if len(durable_before) != len(DURABLE_FIXTURES):
        return {
            "ok": False,
            "skipped": False,
            "error": "durable fixtures missing before CLI rehearsal",
            "durable_before": durable_before,
        }

    with tempfile.TemporaryDirectory(prefix="selfopt-1704-") as tmp:
        tmp_path = Path(tmp)
        queue = tmp_path / "heal-queue.json"
        artifacts = tmp_path / "heal-artifacts"
        sandbox = tmp_path / "closed-loop-sandbox"
        artifacts.mkdir(parents=True, exist_ok=True)

        steps: list[dict[str, Any]] = []

        ingest_cmd = [
            binary,
            "--format",
            "json",
            "--no-vault",
            "heal-queue",
            "--root",
            str(ROOT),
            "--queue",
            str(queue),
            "--ingest-samples",
            "--inject-bug",
            "--persist",
            "true",
        ]
        try:
            proc = subprocess.run(
                ingest_cmd,
                cwd=ROOT,
                capture_output=True,
                text=True,
                timeout=180,
                check=False,
            )
        except (OSError, subprocess.TimeoutExpired) as exc:
            return {"ok": False, "skipped": False, "error": str(exc), "step": "ingest"}
        steps.append(
            {
                "step": "ingest",
                "returncode": proc.returncode,
                "ok": proc.returncode == 0,
            }
        )
        if proc.returncode != 0:
            return {
                "ok": False,
                "skipped": False,
                "error": (proc.stderr or proc.stdout)[:500],
                "steps": steps,
                "binary": binary,
            }

        for label, extra in (
            (
                "dry_run",
                ["--dry-run", "true"],
            ),
            (
                "apply",
                ["--apply"],
            ),
        ):
            cmd = [
                binary,
                "--format",
                "json",
                "--no-vault",
                "closed-loop",
                "--root",
                str(ROOT),
                "--queue",
                str(queue),
                "--artifact-dir",
                str(artifacts),
                "--sandbox-dir",
                str(sandbox),
                "--demo",
                "--require-dod",
                *extra,
            ]
            try:
                proc = subprocess.run(
                    cmd,
                    cwd=ROOT,
                    capture_output=True,
                    text=True,
                    timeout=300,
                    check=False,
                )
            except (OSError, subprocess.TimeoutExpired) as exc:
                return {
                    "ok": False,
                    "skipped": False,
                    "error": str(exc),
                    "step": label,
                    "steps": steps,
                }
            payload: dict[str, Any] = {}
            try:
                payload = json.loads(proc.stdout or "{}")
            except json.JSONDecodeError:
                payload = {}
            report = payload.get("report") or {}
            step_ok = (
                proc.returncode == 0
                and bool(report.get("ok", payload.get("ok")))
                and report.get("main_untouched", True) is True
                and report.get("force_push_main", False) is False
            )
            steps.append(
                {
                    "step": label,
                    "returncode": proc.returncode,
                    "ok": step_ok,
                    "mode": report.get("mode"),
                    "main_untouched": report.get("main_untouched"),
                    "force_push_main": report.get("force_push_main"),
                    "sandbox_path": report.get("sandbox_path"),
                }
            )
            if not step_ok:
                return {
                    "ok": False,
                    "skipped": False,
                    "error": (proc.stderr or proc.stdout)[:500],
                    "steps": steps,
                    "binary": binary,
                }

        durable_after = {rel: _file_digest(ROOT / rel) for rel in DURABLE_FIXTURES}
        fixtures_identical = durable_before == durable_after
        apply_sandbox_ok = sandbox.exists() and (
            (sandbox / "branches").exists() or any(sandbox.rglob("PR_METADATA.json"))
        )
        ok = fixtures_identical and apply_sandbox_ok and all(s.get("ok") for s in steps)
        return {
            "ok": ok,
            "skipped": False,
            "binary": binary,
            "steps": steps,
            "durable_fixtures_byte_identical": fixtures_identical,
            "sandbox_artifacts_present": apply_sandbox_ok,
            "main_untouched": True,
            "force_push_main": False,
        }


def build_report(*, dry_run: bool, with_cli: bool) -> dict[str, Any]:
    manifest = load_manifest()
    chunks = {
        "runbook": check_runbook(),
        "prompt_pack": check_prompt_pack(),
        "manifest": check_manifest(manifest),
        "mcp_allowlist": check_mcp_allowlist(),
        "closed_loop_contracts": check_closed_loop_contracts(),
        "cli_iteration": check_cli_iteration(with_cli),
    }
    ok = all(chunk.get("ok") for chunk in chunks.values())
    return {
        "ok": ok,
        "ticket": "SELFOPT-1704",
        "mode": "dry-run-mock" if dry_run else "cli-rehearsal",
        "full_heal_iteration_smoke": True,
        "iteration_mode": "cursor_agent_prompt_pack",
        "mcp_surface_growth": "none",
        "sandbox_dir": SANDBOX_DIR,
        "main_untouched_required": True,
        "force_push_main": False,
        "public_edge_allow_tools": "autonomy-edge",
        "widens_public_cloud_run": False,
        "requires_live_private_host": False,
        "iteration_tools": list(ITERATION_TOOLS),
        "durable_fixtures": list(DURABLE_FIXTURES),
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
        "--with-cli",
        action="store_true",
        help="Also rehearse heal-queue + closed-loop when a binary is available",
    )
    parser.add_argument(
        "--json-out",
        type=Path,
        default=None,
        help="Optional path to write the JSON report",
    )
    args = parser.parse_args(argv)
    dry_run = True if args.dry_run or not args.with_cli else False
    report = build_report(dry_run=args.dry_run or dry_run, with_cli=args.with_cli)
    if args.dry_run or not args.with_cli:
        report["mode"] = "dry-run-mock"
    text = json.dumps(report, indent=2, sort_keys=True)
    print(text)
    if args.json_out:
        args.json_out.parent.mkdir(parents=True, exist_ok=True)
        args.json_out.write_text(text + "\n", encoding="utf-8")
    return 0 if report.get("ok") else 1


if __name__ == "__main__":
    raise SystemExit(main())
