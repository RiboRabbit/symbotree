"""WORLD-3306 LangGraph world_validate — Living World Field epic close gate.

Mirrors platopt_validate / warm_sticky_validate cadence pattern.
Proves WORLD-3301..3306 evidence + KPI floors + edge isolation + clinic bridge
+ ultimate-epochs charter + catalog next_open(27) None + epic Complete.
Does not implement E1–E∞.
"""

from __future__ import annotations

import json
import re
from pathlib import Path
from typing import Any

from symbotree_orchestrator.catalog import load_catalog
from symbotree_orchestrator.world_clinic import (
    FROZEN_AUTONOMY_EDGE_TOOLS,
    run_clinic_bridge,
)

WORLD_TICKETS = {
    "WORLD-3301",
    "WORLD-3302",
    "WORLD-3303",
    "WORLD-3304",
    "WORLD-3305",
    "WORLD-3306",
}

IMPLEMENTED_WORLD = {
    "WORLD-3301",
    "WORLD-3302",
    "WORLD-3303",
    "WORLD-3304",
    "WORLD-3305",
    "WORLD-3306",
}

EPIC_REL = Path("docs/project-files/14-world/WORLD-3300-living-world-pack-context.md")
EPOCHS_REL = Path("docs/project-files/14-world/WORLD-3300-ultimate-epochs.md")
GATE_REL = Path("docs/project-files/14-world/WORLD-3306-clinic-ultimate-scope-gate.md")
EVIDENCE_3306_REL = Path("docs/project-files/14-world/WORLD-3306-gate-evidence.json")
EVIDENCE_3302_REL = Path("docs/project-files/14-world/WORLD-3302-kpi-evidence.json")
EVIDENCE_3303_REL = Path("docs/project-files/14-world/WORLD-3303-kpi-evidence.json")
EVIDENCE_3304_REL = Path("docs/project-files/14-world/WORLD-3304-kpi-evidence.json")
EVIDENCE_3305_REL = Path("docs/project-files/14-world/WORLD-3305-kpi-evidence.json")
VALIDATE_GATE_REL = Path("scripts/validate_world_living_field.sh")
CLINIC_PY_REL = Path(
    "python/symbotree_orchestrator/symbotree_orchestrator/world_clinic.py"
)
VALIDATE_PY_REL = Path(
    "python/symbotree_orchestrator/symbotree_orchestrator/world_validate.py"
)
ENTRY_REL = Path("scripts/cloud_run_entrypoint.sh")
ALLOW_REL = Path("crates/symbotree-daemon/src/allowlist.rs")
TICKETS_REL = Path("agents/tickets.yaml")

def _read(root: Path, rel: Path) -> str:
    return (root / rel).read_text(encoding="utf-8", errors="replace")


def _load_json(root: Path, rel: Path) -> tuple[dict[str, Any], list[str]]:
    if not (root / rel).is_file():
        return {}, [f"missing:{rel.as_posix()}"]
    try:
        data = json.loads(_read(root, rel))
    except json.JSONDecodeError as exc:
        return {}, [f"json:{exc}"]
    if not isinstance(data, dict):
        return {}, ["json:root_not_object"]
    return data, []


def _ticket_status_block(tickets: str, ticket_id: str, window: int = 600) -> str:
    needle = f"id: {ticket_id}"
    idx = tickets.find(needle)
    if idx < 0:
        return ""
    return tickets[idx : idx + window]


def _extract_edge_tools(allow_src: str) -> list[str]:
    m = re.search(
        r"pub const AUTONOMY_EDGE_TOOLS: &\[&str\] = &\[(.*?)\];",
        allow_src,
        re.DOTALL,
    )
    if not m:
        return []
    return re.findall(r'"([^"]+)"', m.group(1))


def check_prior_evidence(root: Path) -> dict[str, Any]:
    """WORLD-3301..3305 implemented docs + KPI evidence JSON present."""
    paths = [
        EPIC_REL,
        EPOCHS_REL,
        Path("docs/project-files/14-world/WORLD-3301-living-world-architecture-adr.md"),
        Path("docs/project-files/14-world/WORLD-3302-world-session-land-roam.md"),
        EVIDENCE_3302_REL,
        Path("docs/project-files/14-world/WORLD-3303-hierarchical-travel-corridor.md"),
        EVIDENCE_3303_REL,
        Path("docs/project-files/14-world/WORLD-3304-ontology-contextual-sigma.md"),
        EVIDENCE_3304_REL,
        Path("docs/project-files/14-world/WORLD-3305-diff-evolve-kpi-ratchet.md"),
        EVIDENCE_3305_REL,
        GATE_REL,
        EVIDENCE_3306_REL,
        VALIDATE_GATE_REL,
        CLINIC_PY_REL,
        VALIDATE_PY_REL,
    ]
    missing_files = [p.as_posix() for p in paths if not (root / p).is_file()]
    return {
        "ok": not missing_files,
        "missing_files": missing_files,
        "path": "docs/project-files/14-world/",
    }


def check_kpi_floors(root: Path) -> dict[str, Any]:
    """Prove KPI floors from 3302–3305 evidence JSON (or explicit waiver)."""
    issues: list[str] = []
    waivers: list[str] = []
    measured: dict[str, Any] = {}

    ev2, e2i = _load_json(root, EVIDENCE_3302_REL)
    ev3, e3i = _load_json(root, EVIDENCE_3303_REL)
    ev4, e4i = _load_json(root, EVIDENCE_3304_REL)
    ev5, e5i = _load_json(root, EVIDENCE_3305_REL)
    for label, errs in (
        ("3302", e2i),
        ("3303", e3i),
        ("3304", e4i),
        ("3305", e5i),
    ):
        issues.extend(f"{label}:{x}" for x in errs)

    # LAND*/B ≤ 0.35, hub_stream_cov ≥ 0.45 (3302)
    land = ev2.get("land") if isinstance(ev2.get("land"), dict) else {}
    floors2 = ev2.get("floors") if isinstance(ev2.get("floors"), dict) else {}
    land_over_b = land.get("LAND_star_over_B")
    hub_cov = land.get("hub_stream_cov")
    land_max = floors2.get("LAND_star_over_B", 0.35)
    hub_min = floors2.get("hub_stream_cov", 0.45)
    measured["LAND_star_over_B"] = land_over_b
    measured["hub_stream_cov"] = hub_cov
    if land_over_b is None or float(land_over_b) > float(land_max):
        issues.append(f"LAND*/B={land_over_b} exceeds floor {land_max}")
    if hub_cov is None or float(hub_cov) < float(hub_min):
        issues.append(f"hub_stream_cov={hub_cov} below floor {hub_min}")

    # Travel*/η (3303)
    travel = ev3.get("travel") if isinstance(ev3.get("travel"), dict) else {}
    floors3 = ev3.get("floors") if isinstance(ev3.get("floors"), dict) else {}
    mean_tt = travel.get("mean_Travel_tokens")
    mean_eta = travel.get("mean_eta")
    max_tb = travel.get("max_Travel_over_B")
    measured["mean_Travel_tokens"] = mean_tt
    measured["mean_eta"] = mean_eta
    measured["max_Travel_over_B"] = max_tb
    if mean_tt is None or float(mean_tt) > float(floors3.get("mean_Travel_tokens", 120)):
        issues.append(f"mean_Travel_tokens={mean_tt} exceeds floor")
    if mean_eta is None or float(mean_eta) < float(floors3.get("mean_eta", 10.0)):
        issues.append(f"mean_eta={mean_eta} below floor")
    if max_tb is None or float(max_tb) > float(floors3.get("Travel_over_B", 0.05)):
        issues.append(f"Travel/B={max_tb} exceeds floor")

    # σ sign-flip (3304)
    sigma = ev4.get("sigma") if isinstance(ev4.get("sigma"), dict) else {}
    flip = sigma.get("sign_flip_fixture") if isinstance(sigma.get("sign_flip_fixture"), dict) else {}
    measured["sigma_sign_flip"] = bool(flip)
    if not flip:
        # 3305 regression may also attest
        ont = ev5.get("ontology_regression_3304")
        if not (isinstance(ont, dict) and ont.get("sigma_sign_flip")):
            issues.append("sigma_sign_flip missing from 3304/3305 evidence")

    # evolve patch/B + session envelope + RepoFitRatio (3305)
    evolve = ev5.get("evolve") if isinstance(ev5.get("evolve"), dict) else {}
    fixture = (
        evolve.get("fixture_R_le_5")
        if isinstance(evolve.get("fixture_R_le_5"), dict)
        else {}
    )
    patch_over = fixture.get("patch_over_B")
    patch_max = fixture.get("floor_patch_over_B_max", 0.05)
    measured["patch_over_B"] = patch_over
    if patch_over is None or float(patch_over) > float(patch_max):
        issues.append(f"evolve patch/B={patch_over} exceeds {patch_max}")
    if not fixture.get("pass", False):
        issues.append("evolve fixture_R_le_5.pass != true")

    envelope = (
        ev5.get("session_envelope")
        if isinstance(ev5.get("session_envelope"), dict)
        else {}
    )
    red = envelope.get("session_reduction_ratio")
    be = envelope.get("break_even_turn")
    floors_env = (
        envelope.get("floors") if isinstance(envelope.get("floors"), dict) else {}
    )
    measured["session_reduction_ratio"] = red
    measured["break_even_turn"] = be
    if red is None or float(red) < float(floors_env.get("session_reduction_min", 0.55)):
        issues.append(f"session reduction={red} below 0.55")
    if be is None or int(be) > int(floors_env.get("break_even_max", 3)):
        issues.append(f"break_even_turn={be} exceeds 3")

    ratchet = (
        ev5.get("real_repo_ratchet_vs_ctxpack_2002")
        if isinstance(ev5.get("real_repo_ratchet_vs_ctxpack_2002"), dict)
        else {}
    )
    measured["repo_fit_ratio"] = ratchet.get("repo_fit_ratio")
    measured["travel_mandatory"] = ratchet.get("travel_mandatory")
    measured["clamped_count"] = ratchet.get("clamped_count")
    measured["context_loss_count"] = ratchet.get("context_loss_count")
    if not ratchet.get("travel_mandatory"):
        issues.append("RepoFitRatio travel_mandatory != true")
    if ratchet.get("clamped_count") not in (0, 0.0):
        issues.append(f"clamped_count={ratchet.get('clamped_count')} != 0")
    if ratchet.get("context_loss_count") not in (0, 0.0):
        issues.append(f"context_loss_count={ratchet.get('context_loss_count')} != 0")
    if not ratchet.get("pass", False):
        issues.append("real_repo_ratchet pass != true")

    # Allowlist attested across evidence
    for label, ev in (("3302", ev2), ("3303", ev3), ("3304", ev4), ("3305", ev5)):
        edge_ok = ev.get("autonomy_edge_allows_pack_context")
        if edge_ok is None and isinstance(ev.get("allowlist"), dict):
            edge_ok = ev["allowlist"].get("autonomy_edge_allows_pack_context")
        if edge_ok is not False:
            issues.append(f"{label}: autonomy_edge_allows_pack_context must be false")

    return {
        "ok": not issues,
        "issues": issues,
        "waivers": waivers,
        "measured": measured,
        "path": EVIDENCE_3305_REL.as_posix(),
    }


def check_edge_unchanged(root: Path) -> dict[str, Any]:
    """Prove AUTONOMY_EDGE_TOOLS byte-stable; pack_context denied on edge."""
    missing_files = [
        p.as_posix() for p in (ENTRY_REL, ALLOW_REL) if not (root / p).is_file()
    ]
    entry = _read(root, ENTRY_REL) if (root / ENTRY_REL).is_file() else ""
    allow = _read(root, ALLOW_REL) if (root / ALLOW_REL).is_file() else ""
    missing_symbols: list[str] = []
    if "autonomy-edge" not in entry:
        missing_symbols.append("entry:autonomy-edge")
    if "ALLOW_TOOLS=all" in entry or "allow-tools all" in entry:
        missing_symbols.append("entry:must-not-allow-tools-all")
    if "AUTONOMY_EDGE_TOOLS" not in allow:
        missing_symbols.append("allow:AUTONOMY_EDGE_TOOLS")
    if "EDGE_MUTATOR_DENYLIST" not in allow:
        missing_symbols.append("allow:EDGE_MUTATOR_DENYLIST")
    if "pack_context" not in allow:
        missing_symbols.append("allow:pack_context (autonomy)")
    if "world_3306_keeps_pack_context_off_autonomy_edge" not in allow:
        missing_symbols.append("allow:world_3306_keeps_pack_context_off_autonomy_edge")

    edge_tools = sorted(_extract_edge_tools(allow))
    expected = sorted(FROZEN_AUTONOMY_EDGE_TOOLS)
    if edge_tools != expected:
        missing_symbols.append(f"allow:EDGE_TOOLS_drift actual={edge_tools}")
    if "pack_context" in edge_tools:
        missing_symbols.append("allow:pack_context_must_stay_off_edge")

    return {
        "ok": not missing_files and not missing_symbols,
        "missing_files": missing_files,
        "missing_symbols": missing_symbols,
        "edge_tools": edge_tools,
        "path": ALLOW_REL.as_posix(),
    }


def check_ultimate_epochs(root: Path) -> dict[str, Any]:
    """Ultimate-epochs.md committed with E1–E∞ names (charter only)."""
    missing_files = [EPOCHS_REL.as_posix()] if not (root / EPOCHS_REL).is_file() else []
    text = _read(root, EPOCHS_REL) if not missing_files else ""
    missing_symbols: list[str] = []
    for marker in ("E0", "E1", "E2", "E3", "E4", "E5", "E6"):
        if marker not in text:
            missing_symbols.append(f"epochs:{marker}")
    if "E∞" not in text and "E_inf" not in text and "Infinite" not in text:
        missing_symbols.append("epochs:E∞")
    if "product ask" not in text.lower() and "product-gated" not in text.lower():
        missing_symbols.append("epochs:product-gated opening rule")
    # Freeze status
    if "Charter" not in text and "Frozen" not in text and "freeze" not in text.lower():
        missing_symbols.append("epochs:charter/freeze status")
    return {
        "ok": not missing_files and not missing_symbols,
        "missing_files": missing_files,
        "missing_symbols": missing_symbols,
        "path": EPOCHS_REL.as_posix(),
    }


def check_clinic_bridge(root: Path) -> dict[str, Any]:
    """Clinic bridge module + dry_run path emits main_untouched."""
    missing_files = [
        p.as_posix()
        for p in (CLINIC_PY_REL, VALIDATE_PY_REL, VALIDATE_GATE_REL)
        if not (root / p).is_file()
    ]
    clinic_src = _read(root, CLINIC_PY_REL) if (root / CLINIC_PY_REL).is_file() else ""
    missing_symbols: list[str] = []
    for sym in (
        "run_clinic_bridge",
        "select_loci_from_world",
        "list_heal_queue",
        "run_closed_loop",
        "list_promote_status",
        "main_untouched",
        "dry_run",
    ):
        if sym not in clinic_src:
            missing_symbols.append(f"clinic:{sym}")
    # Must not invent a pack_context mode=clinic (orchestration only).
    if re.search(r'mode\s*=\s*["\']clinic["\']', clinic_src):
        missing_symbols.append("clinic:must_not_add_mode_clinic")

    return {
        "ok": not missing_files and not missing_symbols,
        "missing_files": missing_files,
        "missing_symbols": missing_symbols,
        "path": CLINIC_PY_REL.as_posix(),
    }


async def check_clinic_dry_run(root: Path) -> dict[str, Any]:
    """Execute offline clinic dry_run orchestration and assert main_untouched."""
    result = await run_clinic_bridge(
        root,
        world_id="world-3306-validate",
        context="heal",
        dry_run=True,
        persist_plan=True,
    )
    issues: list[str] = []
    if not result.get("ok"):
        issues.append(f"clinic_bridge_ok=false detail={result.get('detail')}")
    if not result.get("main_untouched"):
        issues.append("main_untouched=false")
    if result.get("force_push_main"):
        issues.append("force_push_main=true")
    if not result.get("dry_run"):
        issues.append("dry_run=false")
    if int(result.get("locus_count") or 0) < 1:
        issues.append("no loci selected from world σ")
    return {
        "ok": not issues,
        "issues": issues,
        "clinic": {
            "ok": result.get("ok"),
            "locus_count": result.get("locus_count"),
            "main_untouched": result.get("main_untouched"),
            "dry_run": result.get("dry_run"),
            "tools_used": result.get("tools_used"),
            "rx_plan_path": result.get("rx_plan_path"),
        },
        "path": CLINIC_PY_REL.as_posix(),
    }


def check_epic_closed(root: Path) -> dict[str, Any]:
    """WORLD-3306 implemented; next_open(27) None; epic Complete; no Phase 28+."""
    missing_files = [
        p.as_posix()
        for p in (EPIC_REL, GATE_REL, VALIDATE_GATE_REL, TICKETS_REL, EPOCHS_REL)
        if not (root / p).is_file()
    ]
    epic = _read(root, EPIC_REL) if (root / EPIC_REL).is_file() else ""
    gate = _read(root, GATE_REL) if (root / GATE_REL).is_file() else ""
    tickets = _read(root, TICKETS_REL) if (root / TICKETS_REL).is_file() else ""

    catalog = load_catalog(root)
    next_open = catalog.next_open()
    next_open_id = None if next_open is None else next_open.id
    phase27 = catalog.next_open(27)
    phase27_id = None if phase27 is None else phase27.id

    status_issues: list[str] = []
    statuses: dict[str, str | None] = {}
    for tid in sorted(WORLD_TICKETS):
        ticket = catalog.get(tid)
        status = None if ticket is None else ticket.status
        statuses[tid] = status
        if ticket is None:
            status_issues.append(f"missing:{tid}")
            continue
        if tid in IMPLEMENTED_WORLD and status != "implemented":
            status_issues.append(f"{tid}:expected implemented got {status}")

    required = [
        ("epic", epic, "Complete"),
        ("epic", epic, "WORLD-3306"),
        ("epic", epic, "E0"),
        ("gate", gate, "Implemented"),
        ("gate", gate, "next_open(27)"),
        ("gate", gate, "world_validate"),
        ("gate", gate, "validate_world_living_field"),
        ("gate", gate, "clinic"),
        ("tickets", tickets, "id: WORLD-3306"),
        ("tickets", tickets, "world_validate"),
        ("tickets", tickets, "validate_world_living_field"),
    ]
    missing_symbols = [
        f"{label}:{sym}" for label, text, sym in required if sym not in text
    ]
    block = _ticket_status_block(tickets, "WORLD-3306")
    if block and "status: implemented" not in block:
        missing_symbols.append("tickets:WORLD-3306 status: implemented")

    if phase27_id is not None:
        status_issues.append(f"catalog.next_open(27)={phase27_id}")
    # Phase 28 CLOUD-1607 E4 and/or Phase 47 AGENT-3700 fluency may be open by
    # product ask; only CLOUD-16* / AGENT-370* allowed as global next_open after
    # WORLD close (no silent STREAM/heal reopen).
    allowed_successor = next_open_id is None or str(next_open_id).startswith(
        "CLOUD-16"
    ) or str(next_open_id).startswith("AGENT-370")
    if not allowed_successor:
        status_issues.append(f"catalog.next_open()={next_open_id}")

    return {
        "ok": not missing_files
        and not missing_symbols
        and not status_issues
        and phase27_id is None
        and allowed_successor,
        "missing_files": missing_files,
        "missing_symbols": missing_symbols,
        "status_issues": status_issues,
        "statuses": statuses,
        "catalog_next_open": next_open_id,
        "catalog_next_open_phase27": phase27_id,
        "path": EPIC_REL.as_posix(),
    }


async def verify_world(
    root: Path, ticket_id: str | None = None
) -> dict[str, Any]:
    """LangGraph world_validate entrypoint (noop for non-WORLD tickets)."""
    tid = (ticket_id or "").upper()
    if tid and tid not in WORLD_TICKETS:
        return {
            "ok": True,
            "skipped": True,
            "reason": f"noop for ticket {ticket_id}",
            "chunk_count": 0,
            "chunks": {},
        }

    chunks: dict[str, Any] = {
        "prior_evidence": check_prior_evidence(root),
        "kpi_floors": check_kpi_floors(root),
        "edge_unchanged": check_edge_unchanged(root),
        "ultimate_epochs": check_ultimate_epochs(root),
        "clinic_bridge": check_clinic_bridge(root),
        "clinic_dry_run": await check_clinic_dry_run(root),
        "epic_closed": check_epic_closed(root),
    }
    # WORLD-3301..3305 tickets only need structural prior/edge; full epic close
    # runs for WORLD-3306 (or when ticket_id omitted).
    if tid and tid != "WORLD-3306":
        # Soft: earlier tickets are already implemented; still allow verify.
        selected = {
            "prior_evidence": chunks["prior_evidence"],
            "edge_unchanged": chunks["edge_unchanged"],
        }
        ok = all(bool(c.get("ok")) for c in selected.values())
        return {
            "ok": ok,
            "skipped": False,
            "ticket": tid,
            "chunk_count": len(selected),
            "chunks": selected,
        }

    ok = all(bool(c.get("ok")) for c in chunks.values())
    return {
        "ok": ok,
        "skipped": False,
        "ticket": "WORLD-3306",
        "chunk_count": len(chunks),
        "chunks": chunks,
    }
