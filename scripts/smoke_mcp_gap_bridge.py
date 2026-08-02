#!/usr/bin/env python3
"""SELFOPT-1703 MCP gap bridge smoke (inventory / host-parse / self-optimize).

Modes:

1. Structural / dry-run (default when no extra flags):
   `python3 scripts/smoke_mcp_gap_bridge.py --dry-run`
   Asserts playbook + manifest contracts, CLI source presence, MCP catalog
   does not expose the three CLIs as tools, autonomy-edge invariants, and
   Z3/BMC/decoder gate markers. Never requires a live private host.

2. Optional CLI probe (still no private MCP host):
   `python3 scripts/smoke_mcp_gap_bridge.py --dry-run --with-cli`
   When `symbotree` (or cargo-built binary) is available, runs
   `architect-inventory --help`-style presence via `symbotree --help`.

Never embeds secret values. Distinct from SELFOPT-1701 tools/list smoke and
SELFOPT-1702 source-mount smoke. Does not widen public Cloud Run.
"""

from __future__ import annotations

import argparse
import json
import os
import re
import shutil
import subprocess
import sys
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parents[1]
MANIFEST_PATH = ROOT / "deploy" / "private-plane" / "mcp-gap-bridge.manifest.json"
PLAYBOOK_PATH = (
    ROOT / "docs" / "project-files" / "07-selfopt" / "SELFOPT-1703-mcp-gap-bridge.md"
)
CLI_MAIN = ROOT / "crates" / "symbotree-cli" / "src" / "main.rs"
MCP_RS = ROOT / "crates" / "symbotree-daemon" / "src" / "mcp.rs"
ALLOWLIST_RS = ROOT / "crates" / "symbotree-daemon" / "src" / "allowlist.rs"
ENTRYPOINT = ROOT / "scripts" / "cloud_run_entrypoint.sh"

REQUIRED_CLI_COMMANDS = ("architect-inventory", "host-parse", "self-optimize")
FORBIDDEN_MCP_TOOL_NAMES = (
    "architect-inventory",
    "host-parse",
    "self-optimize",
    "run_architect_inventory",
    "run_host_parse",
    "run_self_optimize",
)
MCP_ALONGSIDE = (
    "ingest_heal_queue",
    "run_closed_loop",
    "query_ast_node",
    "run_sast_scan",
    "list_promote_status",
)


def load_manifest() -> dict[str, Any]:
    if not MANIFEST_PATH.is_file():
        return {}
    return json.loads(MANIFEST_PATH.read_text(encoding="utf-8"))


def check_playbook() -> dict[str, Any]:
    text = PLAYBOOK_PATH.read_text(encoding="utf-8") if PLAYBOOK_PATH.is_file() else ""
    required = {
        "playbook_exists": PLAYBOOK_PATH.is_file(),
        "mentions_selfopt_1703": "SELFOPT-1703" in text,
        "mentions_architect_inventory": "architect-inventory" in text,
        "mentions_host_parse": "host-parse" in text,
        "mentions_self_optimize": "self-optimize" in text,
        "mentions_ingest": "ingest_heal_queue" in text,
        "mentions_closed_loop": "run_closed_loop" in text,
        "mentions_list_promote": "list_promote_status" in text,
        "mentions_autonomy_edge": "autonomy-edge" in text,
        "mentions_minimal_surface": "minimal MCP" in text or "minimal MCP surface" in text,
        "mentions_z3": "Z3" in text,
        "mentions_bmc": "BMC" in text,
        "mentions_decoder": "decoder" in text.lower(),
        "mentions_never_all": "SYMBOTREE_ALLOW_TOOLS=all" in text
        or "ALLOW_TOOLS=all" in text
        or "never set" in text.lower(),
        "mentions_playbook": "playbook" in text.lower(),
        "mentions_json_contract": "command" in text and "inventory" in text,
    }
    missing = [name for name, ok in required.items() if not ok]
    return {
        "ok": not missing,
        "required": required,
        "missing": missing,
        "path": str(PLAYBOOK_PATH.relative_to(ROOT)),
    }


def check_manifest(manifest: dict[str, Any]) -> dict[str, Any]:
    bridges = manifest.get("cli_bridges") or []
    cmds = {b.get("command") for b in bridges if isinstance(b, dict)}
    public = manifest.get("public_cloud_run") or {}
    alongside = set(manifest.get("mcp_closed_loop_alongside") or [])
    not_mcp = set(manifest.get("not_mcp_tools") or [])
    required = {
        "manifest_exists": MANIFEST_PATH.is_file(),
        "ticket": manifest.get("ticket") == "SELFOPT-1703",
        "bridge_mode_playbook": manifest.get("bridge_mode") == "cursor_agent_playbook",
        "mcp_surface_growth_none": manifest.get("mcp_surface_growth") == "none",
        "has_architect_inventory": "architect-inventory" in cmds,
        "has_host_parse": "host-parse" in cmds,
        "has_self_optimize": "self-optimize" in cmds,
        "alongside_ingest": "ingest_heal_queue" in alongside,
        "alongside_closed_loop": "run_closed_loop" in alongside,
        "not_mcp_architect": "architect-inventory" in not_mcp
        or "run_architect_inventory" in not_mcp,
        "public_edge": public.get("allow_tools") == "autonomy-edge",
        "ships_gap_as_mcp_false": public.get("ships_gap_bridge_cli_as_mcp") is False,
        "never_all": manifest.get("never_set_all_on_cloud_run") is True,
        "never_disable_gates": manifest.get("never_disable_z3_bmc_decoder") is True,
        "private_mutation": manifest.get("private_plane_mutation_surface") is True,
    }
    # Per-bridge envelope keys
    for bridge in bridges:
        if not isinstance(bridge, dict):
            continue
        cmd = bridge.get("command")
        keys = bridge.get("response_keys") or []
        required[f"keys:{cmd}"] = (
            "command" in keys
            and ("inventory" in keys or "report" in keys)
        )
    missing = [name for name, ok in required.items() if not ok]
    return {
        "ok": not missing,
        "required": required,
        "missing": missing,
        "path": str(MANIFEST_PATH.relative_to(ROOT)),
        "cli_commands": sorted(cmds),
    }


def check_cli_source() -> dict[str, Any]:
    text = CLI_MAIN.read_text(encoding="utf-8") if CLI_MAIN.is_file() else ""
    required = {
        "cli_main_exists": CLI_MAIN.is_file(),
        "architect_inventory_cmd": 'ArchitectInventory' in text
        and '"architect-inventory"' in text,
        "host_parse_cmd": "HostParse" in text and '"host-parse"' in text,
        "self_optimize_cmd": "SelfOptimize" in text and '"self-optimize"' in text,
        "json_architect": '"architect-inventory"' in text,
        "json_host_parse": '"host-parse"' in text,
        "json_self_optimize": '"self-optimize"' in text,
    }
    missing = [name for name, ok in required.items() if not ok]
    return {
        "ok": not missing,
        "required": required,
        "missing": missing,
        "path": str(CLI_MAIN.relative_to(ROOT)),
    }


def check_mcp_catalog_minimal() -> dict[str, Any]:
    mcp = MCP_RS.read_text(encoding="utf-8") if MCP_RS.is_file() else ""
    allow = ALLOWLIST_RS.read_text(encoding="utf-8") if ALLOWLIST_RS.is_file() else ""
    entry = ENTRYPOINT.read_text(encoding="utf-8") if ENTRYPOINT.is_file() else ""

    # Tool names in mcp.rs appear as name: "...". Ensure gap CLIs are absent.
    named = set(re.findall(r'name:\s*"([a-z0-9_]+)"', mcp))
    required = {
        "mcp_rs_exists": MCP_RS.is_file(),
        "allowlist_exists": ALLOWLIST_RS.is_file(),
        "no_gap_tools_in_catalog": not any(n in named for n in FORBIDDEN_MCP_TOOL_NAMES),
        "edge_tools_marker": "AUTONOMY_EDGE_TOOLS" in allow,
        "edge_denylist_marker": "EDGE_MUTATOR_DENYLIST" in allow,
        "edge_denies_ingest": '"ingest_heal_queue"' in allow
        and "EDGE_MUTATOR_DENYLIST" in allow,
        "edge_denies_closed_loop": '"run_closed_loop"' in allow,
        "entrypoint_autonomy_edge": "autonomy-edge" in entry,
        "entrypoint_not_all": not re.search(
            r"(?i)ALLOW_TOOLS\s*=\s*all|allow-tools\s+all", entry
        ),
        "autonomy_has_closed_loop": "run_closed_loop" in allow
        and "AUTONOMY_READONLY_TOOLS" in allow,
    }
    # Gap CLI command strings must not appear as allowlisted tool names on edge.
    for cmd in REQUIRED_CLI_COMMANDS:
        snake = "run_" + cmd.replace("-", "_")
        required[f"edge_not_{cmd}"] = (
            f'"{cmd}"' not in allow.split("AUTONOMY_EDGE_TOOLS", 1)[-1].split(";", 1)[0]
            if "AUTONOMY_EDGE_TOOLS" in allow
            else True
        )
        required[f"catalog_not_{snake}"] = snake not in named
    missing = [name for name, ok in required.items() if not ok]
    return {
        "ok": not missing,
        "required": required,
        "missing": missing,
        "catalog_tool_count": len(named),
        "forbidden_present": sorted(n for n in FORBIDDEN_MCP_TOOL_NAMES if n in named),
        "mcp_alongside_expected": list(MCP_ALONGSIDE),
    }


def check_gate_markers() -> dict[str, Any]:
    text = PLAYBOOK_PATH.read_text(encoding="utf-8") if PLAYBOOK_PATH.is_file() else ""
    required = {
        "playbook_z3": "Z3" in text,
        "playbook_bmc": "BMC" in text,
        "playbook_decoder": "decoder" in text.lower() or "DECODER" in text,
        "playbook_not_disable": "do not disable" in text.lower()
        or "remain enabled" in text.lower()
        or "gates remain" in text.lower(),
    }
    missing = [name for name, ok in required.items() if not ok]
    return {"ok": not missing, "required": required, "missing": missing}


def resolve_symbotree_bin() -> str | None:
    env = os.environ.get("SYMBOTREE_BIN")
    if env and Path(env).is_file():
        return env
    which = shutil.which("symbotree")
    if which:
        return which
    candidates = [
        ROOT / "target" / "debug" / "symbotree",
        ROOT / "target" / "release" / "symbotree",
    ]
    for path in candidates:
        if path.is_file():
            return str(path)
    return None


def check_cli_help(with_cli: bool) -> dict[str, Any]:
    if not with_cli:
        return {
            "ok": True,
            "skipped": True,
            "detail": "CLI probe skipped (pass --with-cli to exercise)",
        }
    binary = resolve_symbotree_bin()
    if not binary:
        return {
            "ok": True,
            "skipped": True,
            "detail": "symbotree binary not found; structural checks only",
        }
    try:
        proc = subprocess.run(
            [binary, "--help"],
            cwd=ROOT,
            capture_output=True,
            text=True,
            timeout=60,
            check=False,
        )
    except (OSError, subprocess.TimeoutExpired) as exc:
        return {"ok": False, "skipped": False, "error": str(exc), "binary": binary}
    out = (proc.stdout or "") + (proc.stderr or "")
    required = {cmd: cmd in out for cmd in REQUIRED_CLI_COMMANDS}
    missing = [name for name, ok in required.items() if not ok]
    return {
        "ok": proc.returncode == 0 and not missing,
        "skipped": False,
        "binary": binary,
        "required": required,
        "missing": missing,
        "returncode": proc.returncode,
    }


def build_report(*, dry_run: bool, with_cli: bool) -> dict[str, Any]:
    manifest = load_manifest()
    playbook = check_playbook()
    man = check_manifest(manifest)
    cli_src = check_cli_source()
    mcp = check_mcp_catalog_minimal()
    gates = check_gate_markers()
    cli_help = check_cli_help(with_cli)
    chunks = {
        "playbook": playbook,
        "manifest": man,
        "cli_source": cli_src,
        "mcp_catalog_minimal": mcp,
        "gate_markers": gates,
        "cli_help": cli_help,
    }
    ok = all(chunk.get("ok") for chunk in chunks.values())
    return {
        "ok": ok,
        "ticket": "SELFOPT-1703",
        "mode": "dry-run-mock" if dry_run else "live-cli",
        "mcp_gap_bridge_smoke": True,
        "bridge_mode": "cursor_agent_playbook",
        "mcp_surface_growth": "none",
        "public_edge_allow_tools": "autonomy-edge",
        "widens_public_cloud_run": False,
        "requires_live_private_host": False,
        "never_disable_z3_bmc_decoder": True,
        "cli_bridges": list(REQUIRED_CLI_COMMANDS),
        "mcp_closed_loop_alongside": list(MCP_ALONGSIDE),
        "chunks": chunks,
    }


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--dry-run",
        action="store_true",
        help="Structural mock (default behavior; never needs private host)",
    )
    parser.add_argument(
        "--with-cli",
        action="store_true",
        help="Also probe symbotree --help when a binary is available",
    )
    parser.add_argument(
        "--json-out",
        type=Path,
        default=None,
        help="Optional path to write the JSON report",
    )
    args = parser.parse_args(argv)
    # Always structural; --dry-run is the advertised CI path.
    dry_run = True if args.dry_run or not args.with_cli else False
    if args.with_cli and not args.dry_run:
        dry_run = False
    report = build_report(dry_run=args.dry_run or dry_run, with_cli=args.with_cli)
    # Normalize mode label for validate script expectations.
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
