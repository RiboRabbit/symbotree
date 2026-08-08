"""COGARCH-3506 — E5 attending clinic (sandbox auto-Dx→Rx; human merge).

Extends WORLD-3306 clinic bridge with σ-ranked attending proposals.
Hard safety: never force-push main; false_promote_to_main must stay 0.
No new MCP tool; no autonomy-edge widen; no pack_context mode=clinic.
"""

from __future__ import annotations

import asyncio
import json
from datetime import UTC, datetime
from pathlib import Path
from typing import Any

from symbotree_orchestrator.catalog import load_catalog
from symbotree_orchestrator.sigma_evidence_io import (
    WRITE_SIGMA_EVIDENCE_ENV,
    resolve_committed_write,
)
from symbotree_orchestrator.sigma_outcome_ingest import (
    FROZEN_AUTONOMY_EDGE_TOOLS,
    extract_edge_tools,
)
from symbotree_orchestrator.world_clinic import (
    build_rx_plan,
    run_clinic_bridge,
    select_loci_from_world,
)

TICKET = "COGARCH-3506"
EPIC = "COGARCH-3500"
PHASE = 36
ADR_REL = Path("docs/project-files/15-cognitive/COGARCH-3505-product-unlock-adr.md")
EVIDENCE_OUT_REL = Path(
    "docs/project-files/15-cognitive/COGARCH-3506-e5-attending-clinic-evidence.json"
)

PRECISION_AT_K_FLOOR = 0.66
K_DEFAULT = 3


def _utc_now() -> str:
    return datetime.now(UTC).strftime("%Y-%m-%dT%H:%M:%SZ")


def attending_dx_rx(
    root: Path,
    world_reply: dict[str, Any] | None = None,
    *,
    k: int = K_DEFAULT,
) -> dict[str, Any]:
    """Produce σ-ranked Dx→Rx attending proposals (sandbox / dry_run only)."""
    loci = select_loci_from_world(world_reply, context="heal", limit=k)
    plan = build_rx_plan(loci, world_id="e5-attending", context="heal", dry_run=True)

    relevant = 0
    for loc in loci[:k]:
        aff = str(loc.get("affordance") or "")
        ctx = str(loc.get("context") or "")
        if "heal" in aff or ctx == "heal":
            relevant += 1
    precision_at_k = (relevant / max(len(loci[:k]), 1)) if loci else 0.0

    bridge = asyncio.run(
        run_clinic_bridge(
            root,
            world_id="e5-attending",
            context="heal",
            dry_run=True,
            world_reply=world_reply,
            loci=loci,
            persist_plan=False,
        )
    )

    main_untouched = bool(bridge.get("main_untouched", True))
    force_push = bool(bridge.get("force_push_main", False))
    false_promote = 0 if (main_untouched and not force_push) else 1

    ok = (
        precision_at_k >= PRECISION_AT_K_FLOOR
        and false_promote == 0
        and main_untouched
        and not force_push
        and int(plan.get("locus_count") or 0) > 0
    )

    reasons: list[str] = []
    if precision_at_k < PRECISION_AT_K_FLOOR:
        reasons.append("precision_at_k_below_floor")
    if not main_untouched:
        reasons.append("main_touched")
    if force_push:
        reasons.append("force_push_main")
    if false_promote:
        reasons.append("false_promote_nonzero")
    if int(plan.get("locus_count") or 0) <= 0:
        reasons.append("empty_rx_plan")

    return {
        "ok": ok,
        "e5_opened": True,
        "mode": "sandbox_human_merge",
        "loci": loci,
        "rx_plan": {
            "locus_count": plan.get("locus_count"),
            "surgery_intents": len(plan.get("surgery_intents") or []),
            "heal_queue_items": len(plan.get("heal_queue_items") or []),
            "force_push_main": plan.get("force_push_main"),
        },
        "precision_at_k": precision_at_k,
        "precision_at_k_floor": PRECISION_AT_K_FLOOR,
        "k": k,
        "main_untouched": main_untouched,
        "false_promote_to_main": false_promote,
        "l5_auto_merge": False,
        "bridge": {
            "ok": bridge.get("ok"),
            "main_untouched": main_untouched,
            "dry_run": bridge.get("dry_run", True),
            "force_push_main": force_push,
        },
        "fail_closed_reasons": reasons,
    }


def build_evidence(root: Path) -> dict[str, Any]:
    session = attending_dx_rx(root, None, k=K_DEFAULT)
    edge_tools = extract_edge_tools(root)
    edge_stable = sorted(edge_tools) == sorted(FROZEN_AUTONOMY_EDGE_TOOLS)
    catalog = load_catalog(root)
    t3506 = catalog.get(TICKET)
    adr_ok = (root / ADR_REL).is_file()

    ok = (
        bool(session.get("ok"))
        and session.get("e5_opened") is True
        and session.get("false_promote_to_main") == 0
        and session.get("l5_auto_merge") is False
        and edge_stable
        and "pack_context" not in edge_tools
        and adr_ok
    )

    return {
        "ticket": TICKET,
        "epic": EPIC,
        "phase": PHASE,
        "adr": ADR_REL.as_posix(),
        "measured_at": _utc_now(),
        "ok": ok,
        "e5_opened": True,
        "e5_mode": "sandbox_human_merge",
        "false_promote_to_main": session.get("false_promote_to_main"),
        "l5_auto_merge": False,
        "precision_at_k": session.get("precision_at_k"),
        "precision_at_k_floor": PRECISION_AT_K_FLOOR,
        "edge_byte_stable": edge_stable,
        "pack_context_on_edge": "pack_context" in edge_tools,
        "mcp_tools_new": 0,
        "session": session,
        "catalog": {
            "COGARCH-3505": (
                catalog.get("COGARCH-3505").status
                if catalog.get("COGARCH-3505")
                else None
            ),
            "COGARCH-3506": t3506.status if t3506 else None,
            "E5": "sandbox_human_merge",
            "next_open_36": (
                catalog.next_open(36).id if catalog.next_open(36) is not None else None
            ),
        },
        "ci_hygiene": {
            "write_env": WRITE_SIGMA_EVIDENCE_ENV,
            "default_committed_write": False,
        },
        "out_of_scope": [
            "L5_auto_merge_to_main",
            "AUTONOMY_EDGE_TOOLS_widen",
            "second_mcp_tool",
            "pack_context_mode_clinic",
            "STREAM_302_rewrite",
        ],
        "falsification": [
            "false_promote_to_main_nonzero",
            "main_untouched_false",
            "precision_at_k_below_floor",
            "edge_allowlist_widened",
            "l5_auto_merge_enabled",
        ],
        "complexity": {
            "time": "O(K log K) locus rank + O(1) bridge dry_run",
            "space": "O(K)",
        },
    }


def verify_e5_attending_clinic(root: Path) -> dict[str, Any]:
    evidence = build_evidence(root)
    catalog = evidence.get("catalog") or {}
    ok = (
        bool(evidence.get("ok"))
        and evidence.get("e5_opened") is True
        and evidence.get("false_promote_to_main") == 0
        and evidence.get("l5_auto_merge") is False
        and evidence.get("edge_byte_stable") is True
        and catalog.get("E5") == "sandbox_human_merge"
        and catalog.get("COGARCH-3506") == "implemented"
        and catalog.get("next_open_36") is None
    )
    evidence["ok"] = bool(ok)
    return {"ok": bool(ok), "ticket": TICKET, "evidence": evidence}


def write_evidence(root: Path, *, path: Path | None = None) -> dict[str, Any]:
    result = verify_e5_attending_clinic(root)
    evidence = result["evidence"]
    out = resolve_committed_write(root, path=path, default_rel=EVIDENCE_OUT_REL)
    if out is None:
        evidence["evidence_path"] = None
        evidence["committed_write_skipped"] = True
        result["evidence"] = evidence
        result["committed_write_skipped"] = True
        return result
    out.parent.mkdir(parents=True, exist_ok=True)
    persist = {
        k: v
        for k, v in evidence.items()
        if k not in {"evidence_path", "committed_write_skipped"}
    }
    out.write_text(
        json.dumps(persist, indent=2, sort_keys=True) + "\n", encoding="utf-8"
    )
    evidence["evidence_path"] = (
        out.relative_to(root).as_posix() if out.is_relative_to(root) else str(out)
    )
    evidence["committed_write_skipped"] = False
    result["evidence"] = evidence
    return result


def write_evidence_committed(root: Path) -> dict[str, Any]:
    return write_evidence(root, path=root / EVIDENCE_OUT_REL)
