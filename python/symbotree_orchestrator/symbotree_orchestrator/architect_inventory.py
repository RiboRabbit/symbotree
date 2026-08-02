"""Async AUTONOMY-1503 architect capability inventory (LangGraph node).

Fans concurrent Principal-Architect analysis surfaces without blocking the
event loop:

* crate coverage / missing-crate detection
* CLI ``architect-inventory`` (host-parse fixture subset → H_node inventory)
* ASG fixture mapping (PARSER-104)
* SAST fixture scan (CI-1003)
* STREAM-304 benchmark smoke slice

Analysis only — no source mutation.
"""

from __future__ import annotations

import asyncio
import json
import shutil
from pathlib import Path
from typing import Any

from symbotree_orchestrator.asg_map import ASG_FIXTURE_FILES, dispatch_asg_map
from symbotree_orchestrator.benchmark_stream import (
    BENCHMARK_FIXTURE_FILES,
    dispatch_benchmark_stream,
)
from symbotree_orchestrator.parser_pool import locate_symbotree_binary
from symbotree_orchestrator.sast_scan import dispatch_unsafe_exec_sarif

#: First-party components required by the AUTONOMY-1503 DoD.
REQUIRED_COMPONENTS: list[tuple[str, str]] = [
    ("parser", "symbotree-parser"),
    ("cache", "symbotree-cache"),
    ("stream", "symbotree-stream"),
    ("engine", "symbotree-engine"),
    ("decoder", "symbotree-decoder"),
    ("instrument", "symbotree-instrument"),
    ("bootstrap", "symbotree-bootstrap"),
    ("sast", "symbotree-sast"),
    ("quant", "symbotree-quant"),
    ("cli", "symbotree-cli"),
    ("daemon", "symbotree-daemon"),
]

#: STREAM-304 slice kept small for inventory smoke (stable + fast).
INVENTORY_BENCHMARK_FILES: list[str] = [
    BENCHMARK_FIXTURE_FILES[0],  # r00
    BENCHMARK_FIXTURE_FILES[3],  # r03 inventory_svc
    BENCHMARK_FIXTURE_FILES[6],  # r06 rust
]

ARCHITECT_INVENTORY_CHUNKS: list[str] = [
    "crate_coverage",
    "host_parse_inventory",
    "asg_surfaces",
    "sast_surfaces",
    "benchmark_surfaces",
]


def _cargo_available() -> bool:
    return shutil.which("cargo") is not None


def _symbotree_cmd(root: Path) -> list[str] | None:
    binary = locate_symbotree_binary(root)
    if binary is not None:
        return [binary]
    if _cargo_available():
        return [
            "cargo",
            "run",
            "--quiet",
            "-p",
            "symbotree-cli",
            "--bin",
            "symbotree",
            "--",
        ]
    return None


def detect_missing_crates(root: Path) -> list[str]:
    """Return missing required crates as ``component (crate_name)`` labels."""
    missing: list[str] = []
    for component, crate_name in REQUIRED_COMPONENTS:
        crate_dir = root / "crates" / crate_name
        if not crate_dir.is_dir():
            missing.append(f"{component} ({crate_name})")
    return missing


def check_crate_coverage(root: Path) -> dict[str, Any]:
    """Structural missing-crate detection (fails the ticket when incomplete)."""
    missing = detect_missing_crates(root)
    present = []
    for component, crate_name in REQUIRED_COMPONENTS:
        crate_dir = root / "crates" / crate_name
        entry = None
        for name in ("lib.rs", "main.rs"):
            candidate = crate_dir / "src" / name
            if candidate.is_file():
                entry = str(candidate.relative_to(root))
                break
        present.append(
            {
                "component": component,
                "crate_name": crate_name,
                "present": crate_dir.is_dir(),
                "entrypoint": entry,
            }
        )
    return {
        "ok": not missing,
        "skipped": False,
        "required_count": len(REQUIRED_COMPONENTS),
        "present_count": sum(1 for p in present if p["present"]),
        "missing": missing,
        "components": present,
    }


async def dispatch_crate_coverage(
    root: Path,
    *,
    timeout_s: float = 30.0,
) -> dict[str, Any]:
    del timeout_s
    return await asyncio.to_thread(check_crate_coverage, root)


async def dispatch_host_parse_inventory(
    root: Path,
    *,
    timeout_s: float = 900.0,
) -> dict[str, Any]:
    """CLI path: architect-inventory emits stable capability + risk JSON."""
    cmd_prefix = _symbotree_cmd(root)
    if cmd_prefix is None:
        return {
            "ok": False,
            "skipped": True,
            "reason": "neither a built symbotree binary nor cargo is available",
        }

    cache = root / ".symbotree" / "architect-inventory-orchestrator.db"
    args = [
        *cmd_prefix,
        "--format",
        "json",
        "--cache",
        str(cache),
        "--no-vault",
        "architect-inventory",
        "--root",
        str(root),
        "--threads",
        "2",
        "--require-dod",
        "true",
    ]
    try:
        proc = await asyncio.create_subprocess_exec(
            *args,
            cwd=root,
            stdout=asyncio.subprocess.PIPE,
            stderr=asyncio.subprocess.PIPE,
        )
        stdout, stderr = await asyncio.wait_for(proc.communicate(), timeout=timeout_s)
    except (OSError, TimeoutError) as exc:
        return {
            "ok": False,
            "skipped": False,
            "reason": str(exc),
            "cmd": args,
        }

    text = stdout.decode("utf-8", "replace")
    err = stderr.decode("utf-8", "replace")[-6000:]
    inventory: dict[str, Any] | None = None
    try:
        doc = json.loads(text)
        inventory = doc.get("inventory") or doc
    except json.JSONDecodeError:
        pass

    ok = bool(proc.returncode == 0 and inventory and inventory.get("ok"))
    component_count = len((inventory or {}).get("components") or [])
    finding_count = len((inventory or {}).get("findings") or [])
    findings = (inventory or {}).get("findings") or []
    linked = sum(1 for f in findings if f.get("path") and f.get("h_node"))
    return {
        "ok": ok and component_count == len(REQUIRED_COMPONENTS) and linked > 0,
        "skipped": False,
        "cmd": args,
        "returncode": proc.returncode,
        "stderr": err,
        "component_count": component_count,
        "finding_count": finding_count,
        "h_node_linked_findings": linked,
        "missing_crates": (inventory or {}).get("missing_crates") or [],
        "fixture_subset": (inventory or {}).get("fixture_subset") or [],
        "inventory": inventory,
    }


async def dispatch_asg_surfaces(
    root: Path,
    *,
    timeout_s: float = 300.0,
) -> dict[str, Any]:
    """Fan PARSER-104 ASG fixture mapping into the inventory analysis."""
    cache = str(root / ".symbotree" / "architect-inventory-asg.db")
    result = await dispatch_asg_map(
        root,
        ASG_FIXTURE_FILES,
        cache=cache,
        cache_write=True,
        timeout_s=timeout_s,
    )
    if result.get("skipped"):
        return result
    connections = result.get("connections") or []
    edge_count = int(result.get("edge_count") or 0)
    has_handler_link = any(
        "Handler" in str(c) and "MemoryPointer" in str(c) for c in connections
    )
    result["ok"] = bool(result.get("ok")) and (edge_count > 0 or has_handler_link)
    result["has_handler_memory_link"] = has_handler_link
    result["component"] = "parser"
    return result


async def dispatch_sast_surfaces(
    root: Path,
    *,
    timeout_s: float = 300.0,
) -> dict[str, Any]:
    """Fan CI-1003 SAST fixture scan (unsafe vs baseline) for inventory risks."""
    result = await dispatch_unsafe_exec_sarif(root, timeout_s=timeout_s)
    result["component"] = "sast"
    return result


async def dispatch_benchmark_surfaces(
    root: Path,
    *,
    timeout_s: float = 300.0,
) -> dict[str, Any]:
    """Fan a STREAM-304 benchmark slice for optimization-candidate signals."""
    cache = str(root / ".symbotree" / "architect-inventory-bench.db")
    result = await dispatch_benchmark_stream(
        root,
        INVENTORY_BENCHMARK_FILES,
        cache=cache,
        timeout_s=timeout_s,
    )
    if result.get("skipped"):
        return result
    result["component"] = "stream"
    result["fixture_count"] = len(INVENTORY_BENCHMARK_FILES)
    return result


async def verify_architect_inventory(root: Path) -> dict[str, Any]:
    """Concurrently verify AUTONOMY-1503 inventory surfaces without blocking."""
    coverage_task = asyncio.create_task(dispatch_crate_coverage(root))
    inventory_task = asyncio.create_task(dispatch_host_parse_inventory(root))
    asg_task = asyncio.create_task(dispatch_asg_surfaces(root))
    sast_task = asyncio.create_task(dispatch_sast_surfaces(root))
    bench_task = asyncio.create_task(dispatch_benchmark_surfaces(root))

    coverage, inventory, asg, sast, bench = await asyncio.gather(
        coverage_task, inventory_task, asg_task, sast_task, bench_task
    )

    chunks = {
        "crate_coverage": coverage,
        "host_parse_inventory": inventory,
        "asg_surfaces": asg,
        "sast_surfaces": sast,
        "benchmark_surfaces": bench,
    }

    # Missing crates always fail the ticket (structural).
    structural_ok = bool(coverage.get("ok"))
    inventory_skipped = bool(inventory.get("skipped"))
    optional = [asg, sast, bench]
    optional_ok = all(
        bool(c.get("ok")) for c in optional if not c.get("skipped")
    ) or all(bool(c.get("skipped")) for c in optional)

    if inventory_skipped:
        ok = structural_ok and optional_ok
    else:
        ok = (
            structural_ok
            and bool(inventory.get("ok"))
            and optional_ok
        )

    skipped = inventory_skipped and all(
        bool(c.get("skipped")) for c in (asg, sast, bench)
    )

    return {
        "ok": ok,
        "skipped": skipped and not structural_ok,
        "chunk_count": len(chunks),
        "chunks": chunks,
        "structural_ok": structural_ok,
        "missing_crates": coverage.get("missing") or [],
        "component_count": inventory.get("component_count")
        or coverage.get("present_count")
        or 0,
        "finding_count": inventory.get("finding_count") or 0,
        "h_node_linked_findings": inventory.get("h_node_linked_findings") or 0,
        "inventory": inventory.get("inventory"),
    }
