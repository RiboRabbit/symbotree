"""EPIC-000 catalog closure & regression-spot verification (LangGraph node).

When selection finds no open ticket (scoped phase empty, or whole catalog
empty), the orchestrator routes here instead of ending immediately.
Concurrent async checks confirm:

1. EPIC-000 priority order occupies IDs 1..47 (post-EPIC tickets may follow).
2. The EPIC-000 subset is fully implemented (AUTONOMY/OVERSEER may still be open).
3. Critical paths claimed by prior tickets still exist (no feature rework).
4. Optional apply-mode smoke fans a representative dispatch-node batch
   (structural / dry surfaces only) without blocking the event loop.
"""

from __future__ import annotations

import asyncio
from pathlib import Path
from typing import Any

from symbotree_orchestrator.bpftime_env import verify_bpftime_env
from symbotree_orchestrator.catalog import ACTIVE, load_catalog
from symbotree_orchestrator.release_artifacts import (
    _check_image_tags,
    _check_workflow_schema,
)

#: Canonical EPIC-000 roadmap order (priorities 1–47).
EPIC_000_TICKET_ORDER: tuple[str, ...] = (
    # Phase 1
    "SETUP-001",
    "SETUP-002",
    "SETUP-003",
    "QA-1201",
    "CI-1001",
    "CI-1002",
    "SETUP-005",
    "SETUP-004",
    # Phase 2
    "PARSER-101",
    "PARSER-102",
    "PARSER-103",
    "CACHE-201",
    "CACHE-202",
    "CACHE-203",
    "CACHE-204",
    "PARSER-104",
    # Phase 3
    "STREAM-301",
    "STREAM-302",
    "STREAM-303",
    "ENGINE-401",
    "ENGINE-402",
    "ENGINE-404",
    "ENGINE-403",
    "DECODER-501",
    "DECODER-502",
    "DECODER-503",
    "DECODER-504",
    "CLI-1101",
    "CLI-1102",
    "QA-1202",
    # Phase 4
    "INSTRUMENT-601",
    "INSTRUMENT-603",
    "INSTRUMENT-602",
    "INSTRUMENT-604",
    "OBS-1301",
    "CI-1003",
    "STREAM-304",
    # Phase 5
    "SECURITY-801",
    "SECURITY-802",
    "QUANT-901",
    "QUANT-902",
    "QUANT-903",
    "QUANT-904",
    "BOOTSTRAP-701",
    "BOOTSTRAP-702",
    "BOOTSTRAP-703",
    "CI-1004",
)

#: Paths whose presence locks critical prior-ticket invariants (spot-check only).
CRITICAL_INVARIANT_PATHS: dict[str, tuple[str, ...]] = {
    "PARSER-101": (
        "crates/symbotree-parser/",
        "samples/hello/corpus/",
    ),
    "CACHE-202": (
        "crates/symbotree-core/src/hash.rs",
        "crates/symbotree-cache/src/diff.rs",
        "crates/symbotree-cache/tests/differential_scan.rs",
    ),
    "DECODER-504": ("crates/symbotree-decoder/tests/ast_memory_rollback.rs",),
    "INSTRUMENT-604": ("crates/symbotree-instrument/tests/ring_buffer_telemetry.rs",),
    "QUANT-904": ("crates/symbotree-quant/tests/latency_profile.rs",),
    "BOOTSTRAP-701": ("crates/symbotree-bootstrap/tests/host_parse.rs",),
    "BOOTSTRAP-702": ("crates/symbotree-bootstrap/tests/self_optimize.rs",),
    "BOOTSTRAP-703": ("crates/symbotree-bootstrap/tests/self_host.rs",),
    "CI-1003": (
        ".github/workflows/ci.yml",
        "samples/sast/unsafe_exec.c",
        "python/symbotree_orchestrator/symbotree_orchestrator/sast_scan.py",
    ),
    "CI-1004": (
        ".github/workflows/release.yml",
        "Dockerfile",
        "scripts/package_release.sh",
        "scripts/validate_release_pipeline.sh",
    ),
    "SECURITY-801": ("crates/symbotree-sast/tests/supply_chain_audit.rs",),
    "SECURITY-802": ("crates/symbotree-sast/tests/vuln_patch.rs",),
    "SETUP-004": (
        "scripts/bootstrap_bpftime.sh",
        "scripts/verify_bpftime_env.sh",
        "samples/bpftime/",
        "python/symbotree_orchestrator/symbotree_orchestrator/bpftime_env.py",
    ),
}

CLOSURE_CHUNKS: list[str] = [
    "catalog_empty",
    "epic_order",
    "invariant_paths",
    "dispatch_smoke",
]


def _path_exists(root: Path, rel: str) -> bool:
    target = root / rel
    if rel.endswith("/"):
        return target.is_dir()
    return target.is_file() or target.is_dir()


#: Set form of EPIC-000 IDs for O(1) membership checks.
EPIC_000_TICKET_IDS: frozenset[str] = frozenset(EPIC_000_TICKET_ORDER)


def check_catalog_empty(root: Path) -> dict[str, Any]:
    """Confirm EPIC-000 subset is fully implemented (post-EPIC work allowed).

    Post–EPIC-000 phases (e.g. AUTONOMY-1500) may still have ACTIVE tickets;
    closure only asserts the original roadmap IDs are done.
    """
    catalog = load_catalog(root)
    epic000 = [t for t in catalog.by_phase() if t.id in EPIC_000_TICKET_IDS]
    summary = {
        "total": len(epic000),
        "implemented": sum(1 for t in epic000 if t.status == "implemented"),
        "partial": sum(1 for t in epic000 if t.status == "partial"),
        "scaffolded": sum(1 for t in epic000 if t.status == "scaffolded"),
        "pending": sum(1 for t in epic000 if t.status == "pending"),
    }
    active = [t.id for t in epic000 if t.status.lower() in ACTIVE or t.needs_work]
    next_open_epic000 = next((t for t in epic000 if t.needs_work), None)
    catalog_next = catalog.next_open()
    return {
        "ok": next_open_epic000 is None
        and not active
        and summary["pending"] == 0
        and summary["scaffolded"] == 0
        and summary["partial"] == 0
        and summary["implemented"] == summary["total"]
        and summary["total"] == len(EPIC_000_TICKET_ORDER),
        "skipped": False,
        "next_open": None if next_open_epic000 is None else next_open_epic000.id,
        "catalog_next_open": None if catalog_next is None else catalog_next.id,
        "active": active,
        "summary": summary,
        "total": summary["total"],
        "catalog_total": len(catalog.tickets),
    }


def check_epic_order(root: Path) -> dict[str, Any]:
    """Confirm EPIC-000 IDs occupy priorities 1..47; post-EPIC tickets may follow."""
    catalog = load_catalog(root)
    ordered = catalog.by_phase()
    ids = [t.id for t in ordered]
    expected = list(EPIC_000_TICKET_ORDER)
    missing = [tid for tid in expected if tid not in ids]
    # Post-EPIC IDs (AUTONOMY-*, OVERSEER-*, …) are allowed after the prefix.
    prefix = ids[: len(expected)]
    order_ok = prefix == expected and not missing
    epic000 = [t for t in ordered if t.id in EPIC_000_TICKET_IDS]
    priority_ok = [t.priority for t in epic000] == list(range(1, len(expected) + 1))
    extras = [tid for tid in ids if tid not in EPIC_000_TICKET_IDS]
    extras_ok = all(t.priority > len(expected) for t in ordered if t.id not in EPIC_000_TICKET_IDS)
    return {
        "ok": order_ok and priority_ok and extras_ok and not missing,
        "skipped": False,
        "expected_count": len(expected),
        "actual_count": len(epic000),
        "catalog_total": len(ids),
        "order_ok": order_ok,
        "priority_ok": priority_ok,
        "extras_ok": extras_ok,
        "missing": missing,
        "extras": extras,
    }


def check_invariant_paths(root: Path) -> dict[str, Any]:
    """Spot-check that critical invariant paths from prior tickets remain."""
    details: dict[str, dict[str, Any]] = {}
    missing: list[str] = []
    for ticket_id, paths in CRITICAL_INVARIANT_PATHS.items():
        present = []
        absent = []
        for rel in paths:
            if _path_exists(root, rel):
                present.append(rel)
            else:
                absent.append(rel)
                missing.append(f"{ticket_id}:{rel}")
        details[ticket_id] = {"present": present, "absent": absent, "ok": not absent}
    return {
        "ok": not missing,
        "skipped": False,
        "missing": missing,
        "tickets": details,
        "ticket_count": len(CRITICAL_INVARIANT_PATHS),
    }


async def dispatch_closure_smoke(root: Path) -> dict[str, Any]:
    """Fan representative structural / dry dispatch checks concurrently.

    Uses existing CI-1004 schema helpers and SETUP-004 bpftime_env verify so
    apply-mode smoke exercises LangGraph async nodes without re-running the
    full cargo workspace suite or blocking the event loop.
    """
    workflow_task = asyncio.create_task(asyncio.to_thread(_check_workflow_schema, root))
    image_task = asyncio.create_task(asyncio.to_thread(_check_image_tags, root))
    bpftime_task = asyncio.create_task(verify_bpftime_env(root))
    workflow, image, bpftime = await asyncio.gather(workflow_task, image_task, bpftime_task)

    chunks = {
        "release_workflow_schema": workflow,
        "release_image_tags": image,
        "bpftime_env": bpftime,
    }
    # bpftime CLI may be absent outside the Dev Container; structural + skip OK.
    bpftime_ok = bool(bpftime.get("ok")) or bool(bpftime.get("skipped"))
    ok = bool(workflow.get("ok")) and bool(image.get("ok")) and bpftime_ok
    return {
        "ok": ok,
        "skipped": False,
        "chunk_count": len(chunks),
        "chunks": chunks,
        "bpftime_cli_present": bool(bpftime.get("cli_present")),
    }


async def verify_catalog_closure(
    root: Path,
    *,
    apply: bool = False,
) -> dict[str, Any]:
    """Run catalog-closure checks; optionally fan apply-mode dispatch smoke."""
    catalog_task = asyncio.create_task(asyncio.to_thread(check_catalog_empty, root))
    order_task = asyncio.create_task(asyncio.to_thread(check_epic_order, root))
    paths_task = asyncio.create_task(asyncio.to_thread(check_invariant_paths, root))

    catalog_empty, epic_order, invariant_paths = await asyncio.gather(
        catalog_task, order_task, paths_task
    )

    if apply:
        dispatch_smoke = await dispatch_closure_smoke(root)
    else:
        dispatch_smoke = {
            "ok": True,
            "skipped": True,
            "reason": "dry-run — dispatch smoke deferred to apply mode",
        }

    chunks = {
        "catalog_empty": catalog_empty,
        "epic_order": epic_order,
        "invariant_paths": invariant_paths,
        "dispatch_smoke": dispatch_smoke,
    }
    ok = all(bool(chunk.get("ok")) for chunk in chunks.values())
    return {
        "ok": ok,
        "skipped": False,
        "apply": apply,
        "chunk_count": len(chunks),
        "chunks": chunks,
        "closed": bool(catalog_empty.get("ok")),
        "epic_ticket_count": epic_order.get("actual_count"),
    }
