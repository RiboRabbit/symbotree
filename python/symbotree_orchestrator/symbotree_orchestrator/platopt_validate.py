"""PLATOPT-3200 LangGraph validation chunks for MCP-strict platform self-heal.

Phase 25 / PLATOPT-320x only. Mirrors mcpops_validate / warm_sticky_validate
epic-gate pattern. Does not redesign policy or redo 3201..3204 campaigns.
"""

from __future__ import annotations

import json
from pathlib import Path
from typing import Any

from symbotree_orchestrator.catalog import load_catalog

PLATOPT_TICKETS = {
    "PLATOPT-3201",
    "PLATOPT-3202",
    "PLATOPT-3203",
    "PLATOPT-3204",
    "PLATOPT-3205",
    "PLATOPT-3206",
}

IMPLEMENTED_PLATOPT = {
    "PLATOPT-3201",
    "PLATOPT-3202",
    "PLATOPT-3203",
    "PLATOPT-3204",
    "PLATOPT-3205",
    "PLATOPT-3206",
}

EPIC_REL = Path(
    "docs/project-files/13-platopt/PLATOPT-3200-mcp-strict-platform-self-heal-optimize.md"
)
TICKET_3201_REL = Path(
    "docs/project-files/13-platopt/PLATOPT-3201-architect-mcp-inventory.md"
)
EVIDENCE_3201_REL = Path(
    "docs/project-files/13-platopt/PLATOPT-3201-inventory-evidence.json"
)
TICKET_3202_REL = Path(
    "docs/project-files/13-platopt/PLATOPT-3202-multi-signal-ingest.md"
)
EVIDENCE_3202_REL = Path(
    "docs/project-files/13-platopt/PLATOPT-3202-ingest-evidence.json"
)
TICKET_3203_REL = Path(
    "docs/project-files/13-platopt/PLATOPT-3203-probe-telemetry-ingest.md"
)
EVIDENCE_3203_REL = Path(
    "docs/project-files/13-platopt/PLATOPT-3203-probe-evidence.json"
)
TICKET_3204_REL = Path(
    "docs/project-files/13-platopt/PLATOPT-3204-component-closed-loop-campaign.md"
)
EVIDENCE_3204_REL = Path(
    "docs/project-files/13-platopt/PLATOPT-3204-campaign-evidence.json"
)
TICKET_3205_REL = Path(
    "docs/project-files/13-platopt/PLATOPT-3205-blast-radius-policy.md"
)
POLICY_REL = Path(".symbotree/platopt-policy.json")
POLICY_PY_REL = Path(
    "python/symbotree_orchestrator/symbotree_orchestrator/platopt_policy.py"
)
VALIDATE_POLICY_REL = Path("scripts/validate_platopt_policy.sh")
GATE_REL = Path(
    "docs/project-files/13-platopt/PLATOPT-3206-cadence-catalog-gate.md"
)
EVIDENCE_3206_REL = Path(
    "docs/project-files/13-platopt/PLATOPT-3206-gate-evidence.json"
)
VALIDATE_GATE_REL = Path("scripts/validate_platopt_cadence_gate.sh")
ENTRY_REL = Path("scripts/cloud_run_entrypoint.sh")
ALLOW_REL = Path("crates/symbotree-daemon/src/allowlist.rs")
TICKETS_REL = Path("agents/tickets.yaml")


def _read(root: Path, rel: Path) -> str:
    return (root / rel).read_text(encoding="utf-8", errors="replace")


def _load_json(root: Path, rel: Path) -> tuple[dict[str, Any], list[str]]:
    issues: list[str] = []
    if not (root / rel).is_file():
        return {}, [f"missing:{rel.as_posix()}"]
    try:
        data = json.loads(_read(root, rel))
    except json.JSONDecodeError as exc:
        return {}, [f"json:{exc}"]
    if not isinstance(data, dict):
        return {}, ["json:root_not_object"]
    return data, issues


def _ticket_status_block(tickets: str, ticket_id: str, window: int = 500) -> str:
    needle = f"id: {ticket_id}"
    if needle not in tickets:
        return ""
    start = tickets.index(needle)
    return tickets[start : start + window]


def check_inventory_attested(root: Path) -> dict[str, Any]:
    """Prove PLATOPT-3201 L0 inventory evidence covers §2.4 components."""
    paths = (TICKET_3201_REL, EVIDENCE_3201_REL, EPIC_REL, TICKETS_REL)
    missing_files = [p.as_posix() for p in paths if not (root / p).is_file()]
    ticket_doc = (
        _read(root, TICKET_3201_REL) if (root / TICKET_3201_REL).is_file() else ""
    )
    tickets = _read(root, TICKETS_REL) if (root / TICKETS_REL).is_file() else ""
    evidence, evidence_issues = _load_json(root, EVIDENCE_3201_REL)

    if evidence and not evidence_issues:
        if evidence.get("ticket") != "PLATOPT-3201":
            evidence_issues.append("evidence.ticket!=PLATOPT-3201")
        coverage = (evidence.get("summary") or {}).get("component_coverage") or {}
        expected = coverage.get("expected") or []
        covered = coverage.get("covered") or []
        gaps = coverage.get("gaps")
        if not expected:
            evidence_issues.append("coverage.expected empty")
        if gaps not in ([], None) and gaps:
            evidence_issues.append(f"coverage.gaps={gaps!r}")
        if set(expected) - set(covered):
            evidence_issues.append("coverage.expected not subset of covered")
        remaining = (evidence.get("summary") or {}).get("context_loss_remaining")
        if remaining not in ([], None) and remaining:
            evidence_issues.append("context_loss_remaining non-empty")

    required = [
        ("ticket", ticket_doc, "Implemented"),
        ("ticket", ticket_doc, "pack_context"),
        ("tickets", tickets, "id: PLATOPT-3201"),
        ("tickets", tickets, "PLATOPT-3201-inventory-evidence.json"),
    ]
    missing_symbols = [
        f"{label}:{sym}" for label, text, sym in required if sym not in text
    ]
    block = _ticket_status_block(tickets, "PLATOPT-3201")
    if block and "status: implemented" not in block:
        missing_symbols.append("tickets:PLATOPT-3201 status: implemented")

    return {
        "ok": not missing_files and not missing_symbols and not evidence_issues,
        "missing_files": missing_files,
        "missing_symbols": missing_symbols,
        "evidence_issues": evidence_issues,
        "path": EVIDENCE_3201_REL.as_posix(),
    }


def check_ingest_attested(root: Path) -> dict[str, Any]:
    """Prove PLATOPT-3202 multi-signal ingest → heal queue."""
    paths = (TICKET_3202_REL, EVIDENCE_3202_REL, EPIC_REL, TICKETS_REL)
    missing_files = [p.as_posix() for p in paths if not (root / p).is_file()]
    ticket_doc = (
        _read(root, TICKET_3202_REL) if (root / TICKET_3202_REL).is_file() else ""
    )
    tickets = _read(root, TICKETS_REL) if (root / TICKETS_REL).is_file() else ""
    evidence, evidence_issues = _load_json(root, EVIDENCE_3202_REL)

    item_count = None
    if evidence and not evidence_issues:
        if evidence.get("ticket") != "PLATOPT-3202":
            evidence_issues.append("evidence.ticket!=PLATOPT-3202")
        first_pass = (evidence.get("ingest") or {}).get("first_pass") or {}
        if first_pass.get("ok") is not True:
            evidence_issues.append("ingest.first_pass.ok!=true")
        item_count = (evidence.get("list") or {}).get("item_count")
        if not isinstance(item_count, int) or item_count < 1:
            evidence_issues.append("list.item_count<1")

    required = [
        ("ticket", ticket_doc, "Implemented"),
        ("ticket", ticket_doc, "ingest_heal_queue"),
        ("tickets", tickets, "id: PLATOPT-3202"),
        ("tickets", tickets, "PLATOPT-3202-ingest-evidence.json"),
    ]
    missing_symbols = [
        f"{label}:{sym}" for label, text, sym in required if sym not in text
    ]
    block = _ticket_status_block(tickets, "PLATOPT-3202")
    if block and "status: implemented" not in block:
        missing_symbols.append("tickets:PLATOPT-3202 status: implemented")

    return {
        "ok": not missing_files and not missing_symbols and not evidence_issues,
        "missing_files": missing_files,
        "missing_symbols": missing_symbols,
        "evidence_issues": evidence_issues,
        "item_count": item_count,
        "path": EVIDENCE_3202_REL.as_posix(),
    }


def check_probe_attested(root: Path) -> dict[str, Any]:
    """Prove PLATOPT-3203 live probe → telemetry → queue attestation."""
    paths = (TICKET_3203_REL, EVIDENCE_3203_REL, EPIC_REL, TICKETS_REL)
    missing_files = [p.as_posix() for p in paths if not (root / p).is_file()]
    ticket_doc = (
        _read(root, TICKET_3203_REL) if (root / TICKET_3203_REL).is_file() else ""
    )
    tickets = _read(root, TICKETS_REL) if (root / TICKETS_REL).is_file() else ""
    evidence, evidence_issues = _load_json(root, EVIDENCE_3203_REL)

    live = None
    bpftime_available = None
    if evidence and not evidence_issues:
        if evidence.get("ticket") != "PLATOPT-3203":
            evidence_issues.append("evidence.ticket!=PLATOPT-3203")
        honesty = evidence.get("honesty") or {}
        live = honesty.get("live")
        bpftime_available = honesty.get("bpftime_available")
        if live is not True:
            evidence_issues.append("honesty.live!=true")
        if bpftime_available is not True:
            evidence_issues.append("honesty.bpftime_available!=true")
        attach = evidence.get("attach") or {}
        if attach.get("ok") is not True:
            evidence_issues.append("attach.ok!=true")

    required = [
        ("ticket", ticket_doc, "Implemented"),
        ("ticket", ticket_doc, "bpftime"),
        ("ticket", ticket_doc, "live"),
        ("tickets", tickets, "id: PLATOPT-3203"),
        ("tickets", tickets, "PLATOPT-3203-probe-evidence.json"),
    ]
    missing_symbols = [
        f"{label}:{sym}" for label, text, sym in required if sym not in text
    ]
    block = _ticket_status_block(tickets, "PLATOPT-3203")
    if block and "status: implemented" not in block:
        missing_symbols.append("tickets:PLATOPT-3203 status: implemented")

    return {
        "ok": not missing_files and not missing_symbols and not evidence_issues,
        "missing_files": missing_files,
        "missing_symbols": missing_symbols,
        "evidence_issues": evidence_issues,
        "live": live,
        "bpftime_available": bpftime_available,
        "path": EVIDENCE_3203_REL.as_posix(),
    }


def check_campaign_attested(root: Path) -> dict[str, Any]:
    """Prove PLATOPT-3204 closed-loop dry_run → sandbox; ≥3 crates."""
    paths = (TICKET_3204_REL, EVIDENCE_3204_REL, EPIC_REL, TICKETS_REL)
    missing_files = [p.as_posix() for p in paths if not (root / p).is_file()]
    ticket_doc = (
        _read(root, TICKET_3204_REL) if (root / TICKET_3204_REL).is_file() else ""
    )
    tickets = _read(root, TICKETS_REL) if (root / TICKETS_REL).is_file() else ""
    evidence, evidence_issues = _load_json(root, EVIDENCE_3204_REL)

    main_untouched = None
    platform_crates_ge_3 = None
    if evidence and not evidence_issues:
        if evidence.get("ticket") != "PLATOPT-3204":
            evidence_issues.append("evidence.ticket!=PLATOPT-3204")
        summary = evidence.get("summary") or {}
        main_untouched = summary.get("main_untouched")
        platform_crates_ge_3 = summary.get("platform_crates_ge_3")
        if main_untouched is not True:
            evidence_issues.append("summary.main_untouched!=true")
        if platform_crates_ge_3 is not True:
            evidence_issues.append("summary.platform_crates_ge_3!=true")
        if summary.get("force_push_main") is not False:
            evidence_issues.append("summary.force_push_main!=false")
        demo_apply = (evidence.get("demo") or {}).get("apply") or {}
        platform_apply = (evidence.get("platform") or {}).get("apply") or {}
        if demo_apply.get("ok") is not True:
            evidence_issues.append("demo.apply.ok!=true")
        if platform_apply.get("ok") is not True:
            evidence_issues.append("platform.apply.ok!=true")
        if demo_apply.get("main_untouched") is not True:
            evidence_issues.append("demo.apply.main_untouched!=true")
        if platform_apply.get("main_untouched") is not True:
            evidence_issues.append("platform.apply.main_untouched!=true")

    required = [
        ("ticket", ticket_doc, "Implemented"),
        ("ticket", ticket_doc, "run_closed_loop"),
        ("ticket", ticket_doc, "main_untouched"),
        ("tickets", tickets, "id: PLATOPT-3204"),
        ("tickets", tickets, "PLATOPT-3204-campaign-evidence.json"),
    ]
    missing_symbols = [
        f"{label}:{sym}" for label, text, sym in required if sym not in text
    ]
    block = _ticket_status_block(tickets, "PLATOPT-3204")
    if block and "status: implemented" not in block:
        missing_symbols.append("tickets:PLATOPT-3204 status: implemented")

    return {
        "ok": not missing_files and not missing_symbols and not evidence_issues,
        "missing_files": missing_files,
        "missing_symbols": missing_symbols,
        "evidence_issues": evidence_issues,
        "main_untouched": main_untouched,
        "platform_crates_ge_3": platform_crates_ge_3,
        "path": EVIDENCE_3204_REL.as_posix(),
    }


def check_policy_governor(root: Path) -> dict[str, Any]:
    """Prove PLATOPT-3205 blast-radius policy artifact + refuse path."""
    paths = (
        TICKET_3205_REL,
        POLICY_REL,
        POLICY_PY_REL,
        VALIDATE_POLICY_REL,
        EPIC_REL,
        TICKETS_REL,
    )
    missing_files = [p.as_posix() for p in paths if not (root / p).is_file()]
    ticket_doc = (
        _read(root, TICKET_3205_REL) if (root / TICKET_3205_REL).is_file() else ""
    )
    policy_py = _read(root, POLICY_PY_REL) if (root / POLICY_PY_REL).is_file() else ""
    tickets = _read(root, TICKETS_REL) if (root / TICKETS_REL).is_file() else ""
    policy, evidence_issues = _load_json(root, POLICY_REL)

    if policy and not evidence_issues:
        if policy.get("l5_auto_merge") is not False:
            evidence_issues.append("policy.l5_auto_merge!=false")
        blast = policy.get("blast_radius") or {}
        for key in (
            "max_files_per_apply",
            "max_intents_per_apply",
            "max_components_per_apply",
        ):
            if not isinstance(blast.get(key), int) or blast.get(key) < 1:
                evidence_issues.append(f"blast_radius.{key} invalid")
        denies = policy.get("hard_denies") or []
        for deny in (
            "public_edge_widen",
            "force_push_main",
            "stream_302_reopen",
            "l5_unattended_merge",
            "fs_identity_plane_split_apply",
            "fs_identity_missing_apply",
        ):
            if deny not in denies:
                evidence_issues.append(f"hard_denies missing {deny}")
        if not policy.get("allowed_components"):
            evidence_issues.append("allowed_components empty")
        fs_cfg = policy.get("fs_identity") if isinstance(policy.get("fs_identity"), dict) else {}
        if "local" not in (fs_cfg.get("allowed_for_local_bytes_apply") or []):
            evidence_issues.append("fs_identity.allowed missing local")
        if fs_cfg.get("missing_is_refuse") is not True:
            evidence_issues.append("fs_identity.missing_is_refuse!=true")

    required = [
        ("ticket", ticket_doc, "Implemented"),
        ("ticket", ticket_doc, "platopt-policy.json"),
        ("ticket", ticket_doc, "CLOUD-1610"),
        ("policy_py", policy_py, "evaluate_apply"),
        ("policy_py", policy_py, "load_platopt_policy"),
        ("policy_py", policy_py, "record_fs_identity_evidence"),
        ("tickets", tickets, "id: PLATOPT-3205"),
        ("tickets", tickets, "platopt-policy.json"),
    ]
    missing_symbols = [
        f"{label}:{sym}" for label, text, sym in required if sym not in text
    ]
    block = _ticket_status_block(tickets, "PLATOPT-3205")
    if block and "status: implemented" not in block:
        missing_symbols.append("tickets:PLATOPT-3205 status: implemented")

    return {
        "ok": not missing_files and not missing_symbols and not evidence_issues,
        "missing_files": missing_files,
        "missing_symbols": missing_symbols,
        "evidence_issues": evidence_issues,
        "path": POLICY_REL.as_posix(),
    }


def check_cadence_runbook(root: Path) -> dict[str, Any]:
    """Prove PLATOPT-3206 L4 cadence runbook + triage + L5 parked."""
    paths = (GATE_REL, EPIC_REL, TICKETS_REL)
    missing_files = [p.as_posix() for p in paths if not (root / p).is_file()]
    gate = _read(root, GATE_REL) if (root / GATE_REL).is_file() else ""
    tickets = _read(root, TICKETS_REL) if (root / TICKETS_REL).is_file() else ""

    required = [
        ("gate", gate, "Implemented"),
        ("gate", gate, "L4"),
        ("gate", gate, "L5"),
        ("gate", gate, "Failure triage"),
        ("gate", gate, "human merge"),
        ("gate", gate, "agent-local"),
        ("gate", gate, "MagicDNS"),
        ("gate", gate, "platopt_validate"),
        ("gate", gate, "validate_platopt_cadence_gate"),
        ("gate", gate, "next_open(25)"),
        ("tickets", tickets, "id: PLATOPT-3206"),
    ]
    missing_symbols = [
        f"{label}:{sym}" for label, text, sym in required if sym not in text
    ]

    return {
        "ok": not missing_files and not missing_symbols,
        "missing_files": missing_files,
        "missing_symbols": missing_symbols,
        "path": GATE_REL.as_posix(),
    }


def check_attestation_index(root: Path) -> dict[str, Any]:
    """Prove PLATOPT-3206 gate evidence JSON indexes 3201..3205."""
    paths = (EVIDENCE_3206_REL, GATE_REL, TICKETS_REL)
    missing_files = [p.as_posix() for p in paths if not (root / p).is_file()]
    evidence, evidence_issues = _load_json(root, EVIDENCE_3206_REL)
    tickets = _read(root, TICKETS_REL) if (root / TICKETS_REL).is_file() else ""

    if evidence and not evidence_issues:
        if evidence.get("ticket") != "PLATOPT-3206":
            evidence_issues.append("evidence.ticket!=PLATOPT-3206")
        if evidence.get("ok") is not True:
            evidence_issues.append("evidence.ok!=true")
        if evidence.get("l5_auto_merge") is not False:
            evidence_issues.append("evidence.l5_auto_merge!=false")
        if evidence.get("public_edge_unchanged") is not True:
            evidence_issues.append("evidence.public_edge_unchanged!=true")
        atts = evidence.get("attestations") or {}
        for tid in (
            "PLATOPT-3201",
            "PLATOPT-3202",
            "PLATOPT-3203",
            "PLATOPT-3204",
            "PLATOPT-3205",
        ):
            entry = atts.get(tid) or {}
            if entry.get("ok") is not True:
                evidence_issues.append(f"attestations.{tid}.ok!=true")
            rel = entry.get("path")
            if not rel or not (root / rel).is_file():
                evidence_issues.append(f"attestations.{tid}.path missing")
        catalog = evidence.get("catalog") or {}
        if catalog.get("next_open_25") is not None:
            evidence_issues.append("catalog.next_open_25!=null")
        if catalog.get("phase_27_invented") is not False:
            evidence_issues.append("catalog.phase_27_invented!=false")

    required = [
        ("tickets", tickets, "PLATOPT-3206-gate-evidence.json"),
    ]
    missing_symbols = [
        f"{label}:{sym}" for label, text, sym in required if sym not in text
    ]

    return {
        "ok": not missing_files and not missing_symbols and not evidence_issues,
        "missing_files": missing_files,
        "missing_symbols": missing_symbols,
        "evidence_issues": evidence_issues,
        "path": EVIDENCE_3206_REL.as_posix(),
    }


def check_edge_unchanged(root: Path) -> dict[str, Any]:
    """Prove public Cloud Run autonomy-edge allowlist unchanged."""
    missing_files = [
        p.as_posix()
        for p in (ENTRY_REL, ALLOW_REL)
        if not (root / p).is_file()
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

    return {
        "ok": not missing_files and not missing_symbols,
        "missing_files": missing_files,
        "missing_symbols": missing_symbols,
        "path": ENTRY_REL.as_posix(),
    }


def check_epic_closed(root: Path) -> dict[str, Any]:
    """PLATOPT-3206: all platopt tickets done; phase 25 next_open is None."""
    missing_files = [
        p.as_posix()
        for p in (EPIC_REL, GATE_REL, VALIDATE_GATE_REL, TICKETS_REL)
        if not (root / p).is_file()
    ]
    epic = _read(root, EPIC_REL) if (root / EPIC_REL).is_file() else ""
    gate = _read(root, GATE_REL) if (root / GATE_REL).is_file() else ""
    tickets = _read(root, TICKETS_REL) if (root / TICKETS_REL).is_file() else ""

    catalog = load_catalog(root)
    next_open = catalog.next_open()
    next_open_id = None if next_open is None else next_open.id
    phase25 = catalog.next_open(25)
    phase25_id = None if phase25 is None else phase25.id
    phase26 = catalog.next_open(26)
    phase26_id = None if phase26 is None else phase26.id

    status_issues: list[str] = []
    statuses: dict[str, str | None] = {}
    for tid in sorted(PLATOPT_TICKETS):
        ticket = catalog.get(tid)
        status = None if ticket is None else ticket.status
        statuses[tid] = status
        if ticket is None:
            status_issues.append(f"missing:{tid}")
            continue
        if tid in IMPLEMENTED_PLATOPT and status != "implemented":
            status_issues.append(f"{tid}:expected implemented got {status}")

    required = [
        ("epic", epic, "Complete"),
        ("epic", epic, "PLATOPT-3206"),
        ("gate", gate, "Implemented"),
        ("gate", gate, "next_open(25)"),
        ("gate", gate, "inventory_attested"),
        ("gate", gate, "ingest_attested"),
        ("gate", gate, "probe_attested"),
        ("gate", gate, "campaign_attested"),
        ("gate", gate, "policy_governor"),
        ("gate", gate, "cadence_runbook"),
        ("gate", gate, "attestation_index"),
        ("gate", gate, "edge_unchanged"),
        ("gate", gate, "epic_closed"),
        ("tickets", tickets, "id: PLATOPT-3206"),
        ("tickets", tickets, "platopt_validate"),
        ("tickets", tickets, "validate_platopt_cadence_gate"),
    ]
    missing_symbols = [
        f"{label}:{sym}" for label, text, sym in required if sym not in text
    ]
    block = _ticket_status_block(tickets, "PLATOPT-3206")
    if block and "status: implemented" not in block:
        missing_symbols.append("tickets:PLATOPT-3206 status: implemented")

    if phase25_id is not None:
        status_issues.append(f"catalog.next_open(25)={phase25_id}")
    if phase26_id is not None:
        status_issues.append(f"catalog.next_open(26)={phase26_id}")
    # Phase 27 WORLD-3300 / Phase 28 CLOUD-1607 E4 / Phase 47 AGENT-3700 may be
    # open by product ask. Only WORLD-330* / CLOUD-16* / AGENT-370* allowed as
    # global next_open after PLATOPT close.
    if next_open_id is not None and not (
        str(next_open_id).startswith("WORLD-330")
        or str(next_open_id).startswith("CLOUD-16")
        or str(next_open_id).startswith("AGENT-370")
    ):
        status_issues.append(f"catalog.next_open()={next_open_id}")

    successor_ok = next_open_id is None or str(next_open_id).startswith(
        "WORLD-330"
    ) or str(next_open_id).startswith("CLOUD-16") or str(next_open_id).startswith(
        "AGENT-370"
    )
    return {
        "ok": not missing_files
        and not missing_symbols
        and not status_issues
        and phase25_id is None
        and phase26_id is None
        and successor_ok,
        "missing_files": missing_files,
        "missing_symbols": missing_symbols,
        "status_issues": status_issues,
        "statuses": statuses,
        "catalog_next_open": next_open_id,
        "catalog_next_open_phase25": phase25_id,
        "catalog_next_open_phase26": phase26_id,
        "path": EPIC_REL.as_posix(),
    }


async def verify_platopt(
    root: Path, ticket_id: str | None = None
) -> dict[str, Any]:
    tid = (ticket_id or "").upper()
    if tid and tid not in PLATOPT_TICKETS:
        return {
            "ok": True,
            "skipped": True,
            "reason": f"noop for ticket {ticket_id}",
            "chunk_count": 0,
            "chunks": {},
        }

    chunks: dict[str, Any] = {}
    if tid in ("", "PLATOPT-3201", "PLATOPT-3206"):
        chunks["inventory_attested"] = check_inventory_attested(root)

    if tid in ("", "PLATOPT-3202", "PLATOPT-3206"):
        chunks["ingest_attested"] = check_ingest_attested(root)

    if tid in ("", "PLATOPT-3203", "PLATOPT-3206"):
        chunks["probe_attested"] = check_probe_attested(root)

    if tid in ("", "PLATOPT-3204", "PLATOPT-3206"):
        chunks["campaign_attested"] = check_campaign_attested(root)

    if tid in ("", "PLATOPT-3205", "PLATOPT-3206"):
        chunks["policy_governor"] = check_policy_governor(root)

    if tid in ("", "PLATOPT-3206"):
        chunks["cadence_runbook"] = check_cadence_runbook(root)
        chunks["attestation_index"] = check_attestation_index(root)
        chunks["edge_unchanged"] = check_edge_unchanged(root)
        chunks["epic_closed"] = check_epic_closed(root)

    ok = all(bool(c.get("ok")) for c in chunks.values()) if chunks else False
    return {
        "ok": ok,
        "skipped": False,
        "ticket_id": tid or None,
        "chunk_count": len(chunks),
        "chunks": chunks,
    }
