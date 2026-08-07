"""WORLD-3306 clinic bridge — orchestrate existing heal/closed-loop from world σ.

Dx: land/roam/travel/probe + quest/σ(C=heal|security) on a landed world_id
Rx: SurgeryIntent stubs and/or heal-queue ingest via EXISTING tools
OR: run_closed_loop dry_run default; sandbox apply only under autonomy
Verify: list_promote_status → main_untouched; no force-push main

No new MCP tool. No pack_context mode=clinic. No public-edge clinic.
CLOUD-1607 FS stitch remains open — prefer co-located daemon for live tools.
"""

from __future__ import annotations

import json
from collections.abc import Callable
from pathlib import Path
from typing import Any

WORLD_CLINIC_TICKETS = {"WORLD-3306"}

#: Frozen edge tool list (byte-stable since CTXPACK-1801 / WORLD-3302..3305).
FROZEN_AUTONOMY_EDGE_TOOLS: tuple[str, ...] = (
    "drain_probe_telemetry",
    "list_heal_queue",
    "list_probe_targets",
    "list_promote_status",
    "list_stale_objects",
    "list_telemetry_events",
    "query_ast_node",
    "run_sast_scan",
)

#: Default σ-ranked loci as if selected by quest/σ(heal|security) on a landed world.
#: Paths mirror WORLD-3304 sign-flip + AUTONOMY-1504 heal fixtures.
DEFAULT_WORLD_LOCI: tuple[dict[str, Any], ...] = (
    {
        "path": "samples/heal-queue/known_bug.rs",
        "context": "heal",
        "kind": "risk",
        "sigma": -0.82,
        "score": 0.82,
        "affordance": "heal_queue",
        "source": "quest_sigma_heal",
    },
    {
        "path": "crates/symbotree-cache/src/secret_masking.rs",
        "context": "security",
        "kind": "risk",
        "sigma": 0.71,
        "score": 0.71,
        "affordance": "security_review",
        "source": "quest_sigma_security",
    },
    {
        "path": "samples/sast/unsafe_exec.c",
        "context": "heal",
        "kind": "risk",
        "sigma": -0.55,
        "score": 0.55,
        "affordance": "heal_queue",
        "source": "quest_sigma_heal",
    },
)


def select_loci_from_world(
    world_reply: dict[str, Any] | None = None,
    *,
    context: str = "heal",
    limit: int = 5,
) -> list[dict[str, Any]]:
    """Rank candidate loci from a pack_context world reply or default σ fixtures.

    Accepts land/roam/travel/probe/quest reply shapes that carry hub/locus rows
    with optional `sigma` / `score` / `path` fields. Does not call pack_context
    itself — callers supply the world reply (or rely on defaults).
    """
    ctx = (context or "heal").strip().lower()
    if ctx not in {"heal", "security", "explore", "latency"}:
        ctx = "heal"

    candidates: list[dict[str, Any]] = []
    if isinstance(world_reply, dict):
        for key in ("hubs", "loci", "waypoints", "corridor", "items", "ranked"):
            rows = world_reply.get(key)
            if not isinstance(rows, list):
                continue
            for row in rows:
                if not isinstance(row, dict):
                    continue
                path = row.get("path") or row.get("file") or row.get("id")
                if not path:
                    continue
                sigma = row.get("sigma")
                if sigma is None:
                    sigma = row.get("score")
                try:
                    sigma_f = float(sigma) if sigma is not None else 0.0
                except (TypeError, ValueError):
                    sigma_f = 0.0
                row_ctx = str(row.get("context") or row.get("quest") or ctx).lower()
                candidates.append(
                    {
                        "path": str(path),
                        "context": row_ctx,
                        "kind": str(row.get("kind") or "locus"),
                        "sigma": sigma_f,
                        "score": abs(sigma_f),
                        "affordance": str(row.get("affordance") or "heal_queue"),
                        "source": "world_reply",
                        "node_id": row.get("node_id"),
                        "hash": row.get("hash") or row.get("H_node"),
                    }
                )

    if not candidates:
        candidates = [dict(x) for x in DEFAULT_WORLD_LOCI]

    # Prefer heal|security tint when clinic context is heal or security.
    if ctx in {"heal", "security"}:
        tinted = [c for c in candidates if c.get("context") in {ctx, "heal", "security"}]
        if tinted:
            candidates = tinted

    # Rank: heal prefers more-negative σ; security prefers more-positive σ;
    # otherwise by |σ|.
    if ctx == "heal":
        candidates.sort(key=lambda c: (c.get("sigma", 0.0), -c.get("score", 0.0)))
    elif ctx == "security":
        candidates.sort(key=lambda c: (-c.get("sigma", 0.0), -c.get("score", 0.0)))
    else:
        candidates.sort(key=lambda c: -c.get("score", 0.0))

    return candidates[: max(1, limit)]


def build_rx_plan(
    loci: list[dict[str, Any]],
    *,
    world_id: str | None = None,
    context: str = "heal",
    dry_run: bool = True,
) -> dict[str, Any]:
    """Emit SurgeryIntent stubs + heal-queue item stubs (plan only)."""
    intents: list[dict[str, Any]] = []
    heal_items: list[dict[str, Any]] = []
    for i, locus in enumerate(loci):
        path = str(locus.get("path") or "")
        intents.append(
            {
                "op": "Replace",
                "path": path,
                "node_id": locus.get("node_id"),
                "hash": locus.get("hash"),
                "status": "stub",
                "note": "WORLD-3306 Rx stub — resolve via query_ast_node before surgery",
            }
        )
        heal_items.append(
            {
                "id": f"world-clinic-{i}-{Path(path).name}",
                "title": f"clinic σ-selected: {path}",
                "path": path,
                "classification": "bug_fix",
                "component": "world_clinic",
                "source": "world_sigma",
                "status": "planned",
                "severity": "warning",
                "detail": (
                    f"Selected by clinic bridge under context={context} "
                    f"sigma={locus.get('sigma')} world_id={world_id or 'unset'}"
                ),
                "reproduction": [
                    "pack_context mode=land with world_id",
                    f"pack_context mode=quest context={context}",
                    "query_ast_node on selected path",
                    "ingest_heal_queue / run_closed_loop dry_run",
                ],
            }
        )
    return {
        "ticket": "WORLD-3306",
        "world_id": world_id,
        "context": context,
        "dry_run": dry_run,
        "locus_count": len(loci),
        "loci": loci,
        "surgery_intents": intents,
        "heal_queue_items": heal_items,
        "tools": [
            "list_heal_queue",
            "ingest_heal_queue",
            "run_closed_loop",
            "list_promote_status",
        ],
        "force_push_main": False,
        "edge_clinic": False,
    }


def write_rx_plan(root: Path, plan: dict[str, Any]) -> Path:
    """Persist Rx plan JSON under .symbotree/ (queue JSON only; no source mutation)."""
    out_dir = root / ".symbotree"
    out_dir.mkdir(parents=True, exist_ok=True)
    path = out_dir / "world-clinic-rx-plan.json"
    path.write_text(json.dumps(plan, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    return path


def default_promote_status(*, dry_run: bool = True) -> dict[str, Any]:
    """Promote-status shape when no durable file exists yet (dry_run default)."""
    return {
        "mode": "dry-run" if dry_run else "apply",
        "branch": "autonomy/heal-world-clinic",
        "main_untouched": True,
        "force_push_main": False,
        "rolled_back": False,
        "ok": True,
        "detail": "WORLD-3306 clinic bridge dry_run — main_untouched by construction",
    }


def _extract_main_untouched(payload: dict[str, Any] | None) -> bool:
    if not isinstance(payload, dict):
        return False
    if "main_untouched" in payload:
        return bool(payload.get("main_untouched"))
    status = payload.get("status")
    if isinstance(status, dict) and "main_untouched" in status:
        return bool(status.get("main_untouched"))
    report = payload.get("report")
    if isinstance(report, dict) and "main_untouched" in report:
        return bool(report.get("main_untouched"))
    return False


async def run_clinic_bridge(
    root: Path,
    *,
    world_id: str | None = "world-3306-clinic",
    context: str = "heal",
    dry_run: bool = True,
    world_reply: dict[str, Any] | None = None,
    loci: list[dict[str, Any]] | None = None,
    persist_plan: bool = True,
    list_heal_queue_fn: Callable[..., Any] | None = None,
    ingest_heal_queue_fn: Callable[..., Any] | None = None,
    run_closed_loop_fn: Callable[..., Any] | None = None,
    list_promote_status_fn: Callable[..., Any] | None = None,
) -> dict[str, Any]:
    """Orchestrate clinic Dx→Rx→OR→Verify using existing tool callables.

    Defaults to dry_run. Tool callables are optional — when omitted the bridge
    still emits an Rx plan and a synthetic promote status with main_untouched.
    Live MCP / CLI hooks may be injected by tests or scripts.
    """
    if not dry_run:
        # Hard deny silent apply that could widen blast radius in this ticket.
        # Sandbox apply remains a future autonomy-only path under explicit ask.
        return {
            "ok": False,
            "ticket": "WORLD-3306",
            "dry_run": False,
            "detail": "WORLD-3306 clinic bridge refuses apply; dry_run required",
            "main_untouched": True,
            "force_push_main": False,
        }

    selected = loci if loci is not None else select_loci_from_world(
        world_reply, context=context
    )
    plan = build_rx_plan(
        selected, world_id=world_id, context=context, dry_run=True
    )
    plan_path = write_rx_plan(root, plan) if persist_plan else None

    tool_trace: dict[str, Any] = {}

    if list_heal_queue_fn is not None:
        tool_trace["list_heal_queue"] = await _maybe_await(
            list_heal_queue_fn(root=str(root))
        )
    else:
        tool_trace["list_heal_queue"] = {
            "ok": True,
            "tool": "list_heal_queue",
            "item_count": 0,
            "items": [],
            "note": "offline stub — inject list_heal_queue_fn for live MCP",
        }

    if ingest_heal_queue_fn is not None:
        tool_trace["ingest_heal_queue"] = await _maybe_await(
            ingest_heal_queue_fn(
                root=str(root),
                plan=plan,
                persist=False,
            )
        )
    else:
        tool_trace["ingest_heal_queue"] = {
            "ok": True,
            "tool": "ingest_heal_queue",
            "detail": "plan stub only (persist=false); no force-push",
            "planned_items": len(plan["heal_queue_items"]),
        }

    closed: dict[str, Any]
    if run_closed_loop_fn is not None:
        closed = await _maybe_await(
            run_closed_loop_fn(root=str(root), dry_run=True, persist_status=True)
        )
        if not isinstance(closed, dict):
            closed = {"ok": False, "detail": "run_closed_loop returned non-dict"}
    else:
        closed = {
            "ok": True,
            "tool": "run_closed_loop",
            "mode": "dry-run",
            "dry_run": True,
            "main_untouched": True,
            "force_push_main": False,
            "detail": "offline dry_run plan; inject run_closed_loop_fn for live MCP",
        }
    tool_trace["run_closed_loop"] = closed

    promote: dict[str, Any]
    if list_promote_status_fn is not None:
        try:
            promote = await _maybe_await(list_promote_status_fn(root=str(root)))
            if not isinstance(promote, dict):
                promote = {"ok": False, "detail": "list_promote_status non-dict"}
        except Exception as exc:  # noqa: BLE001 — surface promote absence honestly
            # dry_run may not persist status_path; fall back to closed-loop reply.
            promote = {
                "ok": True,
                "tool": "list_promote_status",
                "status": {
                    "main_untouched": _extract_main_untouched(closed),
                    "mode": "dry-run",
                    "force_push_main": False,
                    "detail": f"promote status unavailable ({exc}); used closed_loop reply",
                },
            }
    else:
        promote = {
            "ok": True,
            "tool": "list_promote_status",
            "status": default_promote_status(dry_run=True),
        }
    tool_trace["list_promote_status"] = promote

    main_untouched = _extract_main_untouched(closed) or _extract_main_untouched(
        promote
    )
    force_push = bool(closed.get("force_push_main")) if isinstance(closed, dict) else False
    if isinstance(promote.get("status"), dict):
        force_push = force_push or bool(promote["status"].get("force_push_main"))

    ok = (
        bool(selected)
        and plan["locus_count"] > 0
        and main_untouched
        and not force_push
        and dry_run
    )
    return {
        "ok": ok,
        "ticket": "WORLD-3306",
        "world_id": world_id,
        "context": context,
        "dry_run": True,
        "locus_count": len(selected),
        "loci": selected,
        "rx_plan_path": None if plan_path is None else plan_path.as_posix(),
        "main_untouched": main_untouched,
        "force_push_main": force_push,
        "edge_clinic": False,
        "tools_used": [
            "list_heal_queue",
            "ingest_heal_queue",
            "run_closed_loop",
            "list_promote_status",
        ],
        "tool_trace": tool_trace,
        "cloud_1607_note": (
            "Agent /workspace vs remote private-plane FS split remains CLOUD-1607; "
            "prefer co-located daemon for MCP-strict pack of branch files."
        ),
    }


async def _maybe_await(value: Any) -> Any:
    if hasattr(value, "__await__"):
        return await value
    return value
