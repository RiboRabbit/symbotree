"""CTXPACK-4300 habit-five structural validate — Phase 53 (LOAD=0).

Phase 52 KERNEL physics stays closed. Exactly five habit children.
Do not invent CTXPACK-2700. Successor prefix: CTXPACK-43.
"""

from __future__ import annotations

import json
from pathlib import Path
from typing import Any

from symbotree_orchestrator.catalog import (
    is_allowed_successor_next_open,
    load_catalog,
)

EPIC = "CTXPACK-4300"
PHASE = 53
KERNEL_PHASE = 52
CHILD_TICKETS = (
    "CTXPACK-4301",
    "CTXPACK-4302",
    "CTXPACK-4303",
    "CTXPACK-4304",
    "CTXPACK-4305",
)
SHIP_ORDER = CHILD_TICKETS

REQUIRED_DOCS = (
    Path("docs/project-files/08-ctxpack/CTXPACK-4300-habit-five-epic.md"),
    Path("docs/project-files/08-ctxpack/CTXPACK-4301-first-tool-telemetry-notes.md"),
    Path("docs/project-files/08-ctxpack/CTXPACK-4302-omitted-kinds-histogram-notes.md"),
    Path("docs/project-files/08-ctxpack/CTXPACK-4303-session-pack-reuse-notes.md"),
    Path("docs/project-files/08-ctxpack/CTXPACK-4304-would-have-raw-tokens-notes.md"),
    Path("docs/project-files/08-ctxpack/CTXPACK-4305-use-pack-context-refuse-notes.md"),
    Path("docs/project-files/19-kernel/KERNEL-4200-parking-lot.md"),
)

CATECHISM_NAMES = (
    "first_tool_telemetry",
    "omitted_kinds_histogram",
    "session_pack_reuse",
    "would_have_raw_tokens",
    "use_pack_context_refuse",
)


def _repo_root(start: Path | None = None) -> Path:
    cur = (start or Path.cwd()).resolve()
    for candidate in [cur, *cur.parents]:
        if (candidate / "agents" / "tickets.yaml").is_file():
            return candidate
    return cur


def verify_habit_five(
    root: Path | None = None,
    *,
    ticket_id: str | None = None,
) -> dict[str, Any]:
    root = _repo_root(root)
    errors: list[str] = []

    if ticket_id and ticket_id not in {EPIC, *CHILD_TICKETS}:
        return {
            "ok": False,
            "epic": EPIC,
            "errors": [f"unexpected_ticket:{ticket_id}"],
        }

    missing = [p.as_posix() for p in REQUIRED_DOCS if not (root / p).is_file()]
    if missing:
        errors.append(f"missing_docs:{missing}")

    epic_path = root / REQUIRED_DOCS[0]
    epic_txt = epic_path.read_text(encoding="utf-8") if epic_path.is_file() else ""
    for name in CATECHISM_NAMES:
        if name not in epic_txt:
            errors.append(f"epic_missing_catechism_name:{name}")
    if "ctxpack-2700" in epic_txt.lower() and "do not invent ctxpack-2700" not in epic_txt.lower():
        errors.append("invented_CTXPACK-2700")

    refuse_notes = root / REQUIRED_DOCS[5]
    if refuse_notes.is_file():
        text = refuse_notes.read_text(encoding="utf-8")
        if "capability_denied" not in text:
            errors.append("4305_missing_errorid_alias")
        if "cap stays **20**" not in text and "cap=20" not in text and "cap stays 20" not in text:
            errors.append("4305_missing_cap20")

    parking = root / REQUIRED_DOCS[6]
    if parking.is_file():
        ptxt = parking.read_text(encoding="utf-8")
        for section in (
            "Measurement track",
            "Later / KPI-gated",
            "Named absences",
            "Red greps",
        ):
            if section not in ptxt:
                errors.append(f"parking_missing:{section}")

    catalog = load_catalog(root)
    phase52 = {t.id: t for t in catalog.by_phase(KERNEL_PHASE)}
    if any(tid.startswith("CTXPACK-43") for tid in phase52):
        errors.append("habit_tickets_in_phase_52")
    nxt52 = catalog.next_open(KERNEL_PHASE)
    if nxt52 is not None:
        errors.append(f"next_open_52_not_empty:{nxt52.id}")

    phase_tickets = {t.id: t for t in catalog.by_phase(PHASE)}
    if EPIC not in phase_tickets:
        errors.append("catalog_missing_CTXPACK-4300")
    elif not phase_tickets[EPIC].is_done:
        errors.append(f"charter_not_implemented:{phase_tickets[EPIC].status}")

    for cid in CHILD_TICKETS:
        if cid not in phase_tickets:
            errors.append(f"catalog_missing_{cid}")

    kids = [t.id for t in catalog.by_phase(PHASE) if t.id != EPIC]
    extra = sorted(set(kids) - set(CHILD_TICKETS))
    if extra:
        errors.append(f"sixth_or_unknown_child:{extra}")
    if len(kids) > 5:
        errors.append(f"more_than_five_children:{kids}")

    pending_kids = [
        t.id for t in catalog.by_phase(PHASE) if t.id != EPIC and t.needs_work
    ]
    implemented_kids = [
        t.id for t in catalog.by_phase(PHASE) if t.id != EPIC and t.is_done
    ]
    expected_next = next((tid for tid in SHIP_ORDER if tid in pending_kids), None)
    nxt53 = catalog.next_open(PHASE)
    got_next = None if nxt53 is None else nxt53.id
    if got_next != expected_next:
        errors.append(f"next_open_53:{got_next}!=expected:{expected_next}")

    nxt = catalog.next_open()
    if not is_allowed_successor_next_open(None if nxt is None else nxt.id):
        errors.append(f"successor_prefix_rejected:{None if nxt is None else nxt.id}")

    if ticket_id == "CTXPACK-4301":
        t4301 = phase_tickets.get("CTXPACK-4301")
        if t4301 is None or t4301.needs_work:
            errors.append("CTXPACK-4301_not_implemented")
        evidence = (
            root
            / "docs/project-files/08-ctxpack/CTXPACK-4301-first-tool-telemetry-evidence.json"
        )
        if not evidence.is_file():
            errors.append("missing_4301_evidence")

    if ticket_id == "CTXPACK-4302":
        t4302 = phase_tickets.get("CTXPACK-4302")
        if t4302 is None or t4302.needs_work:
            errors.append("CTXPACK-4302_not_implemented")
        evidence = (
            root
            / "docs/project-files/08-ctxpack/CTXPACK-4302-omitted-kinds-histogram-evidence.json"
        )
        if not evidence.is_file():
            errors.append("missing_4302_evidence")

    if ticket_id == "CTXPACK-4303":
        t4303 = phase_tickets.get("CTXPACK-4303")
        if t4303 is None or t4303.needs_work:
            errors.append("CTXPACK-4303_not_implemented")
        evidence = (
            root
            / "docs/project-files/08-ctxpack/CTXPACK-4303-session-pack-reuse-evidence.json"
        )
        if not evidence.is_file():
            errors.append("missing_4303_evidence")

    if ticket_id == "CTXPACK-4304":
        t4304 = phase_tickets.get("CTXPACK-4304")
        if t4304 is None or t4304.needs_work:
            errors.append("CTXPACK-4304_not_implemented")
        evidence = (
            root
            / "docs/project-files/08-ctxpack/CTXPACK-4304-would-have-raw-tokens-evidence.json"
        )
        if not evidence.is_file():
            errors.append("missing_4304_evidence")

    if ticket_id == "CTXPACK-4305":
        t4305 = phase_tickets.get("CTXPACK-4305")
        if t4305 is None or t4305.needs_work:
            errors.append("CTXPACK-4305_not_implemented")
        evidence = (
            root
            / "docs/project-files/08-ctxpack/CTXPACK-4305-use-pack-context-refuse-evidence.json"
        )
        if not evidence.is_file():
            errors.append("missing_4305_evidence")
        refuse_src = root / "crates/symbotree-daemon/src/structured_refuse.rs"
        if refuse_src.is_file():
            rtxt = refuse_src.read_text(encoding="utf-8")
            if "use_pack_context_refuse" not in rtxt:
                errors.append("4305_missing_refuse_constructor")
            # Wire must not grow a 21st id named raw_too_large.
            if (
                "raw_too_large" in rtxt
                and "Q9" not in rtxt
                and "ErrorId::RawTooLarge" in rtxt
            ):
                errors.append("4305_invented_raw_too_large_error_id")

    ok = not errors
    return {
        "ok": ok,
        "epic": EPIC,
        "phase": PHASE,
        "ticket_id": ticket_id or EPIC,
        "next_open_52": None if nxt52 is None else nxt52.id,
        "next_open_53": got_next,
        "next_open_global": None if nxt is None else nxt.id,
        "pending_children": pending_kids,
        "implemented_children": implemented_kids,
        "mcp_tools_new": 0,
        "error_id_cap": 20,
        "errors": errors,
        "claim_bound": (
            "habit_five_ok iff phase_52 next_open empty and phase_53 has "
            "CTXPACK-4300 plus exactly five children and next_open(53) follows "
            "4301→4302→4303→4304→4305 and successor prefix allows CTXPACK-43"
        ),
    }


def write_habit_five_evidence(root: Path | None = None) -> Path:
    root = _repo_root(root)
    result = verify_habit_five(root, ticket_id=EPIC)
    out = root / "docs/project-files/08-ctxpack/CTXPACK-4300-charter-evidence.json"
    out.write_text(json.dumps(result, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    return out
