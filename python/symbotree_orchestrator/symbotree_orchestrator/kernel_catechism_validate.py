"""KERNEL-4200 LangGraph structural validate — catechism kernel charter.

LOAD=0. No live daemon. Proves doctrine corpus + epic docs + Phase 52 catalog
shape + successor prefix. Child tickets may be implemented in ship order
(4201 → 4202 → 4204 → 4205 → 4203); the charter check does not require
them to stay pending.
"""

from __future__ import annotations

import json
import re
from pathlib import Path
from typing import Any

from symbotree_orchestrator.catalog import (
    is_allowed_successor_next_open,
    load_catalog,
)

EPIC = "KERNEL-4200"
PHASE = 52
CHILD_TICKETS = (
    "KERNEL-4201",
    "KERNEL-4202",
    "KERNEL-4203",
    "KERNEL-4204",
    "KERNEL-4205",
)

# Agent-loop track first; plane track (4203) last. Catalog next_open must
# follow this order among pending children.
SHIP_ORDER = (
    "KERNEL-4201",
    "KERNEL-4202",
    "KERNEL-4204",
    "KERNEL-4205",
    "KERNEL-4203",
)

REQUIRED_DOCS = (
    Path("docs/project-files/08-ctxpack/CTXPACK-pack-first-catechism-3000.md"),
    Path("docs/project-files/08-ctxpack/CTXPACK-pack-first-catechism-3000-answers.txt"),
    Path("docs/project-files/08-ctxpack/CTXPACK-pack-first-catechism-500.md"),
    Path("docs/project-files/19-kernel/KERNEL-4200-ultimate-catechism-kernel-epic.md"),
    Path("docs/project-files/19-kernel/KERNEL-4200-research-integration.md"),
    Path("docs/project-files/19-kernel/KERNEL-4200-parking-lot.md"),
    Path("docs/project-files/19-kernel/KERNEL-4201-one-parse-per-epoch-notes.md"),
    Path("docs/project-files/19-kernel/KERNEL-4202-bound-path-private-notes.md"),
    Path("docs/project-files/19-kernel/KERNEL-4203-public-bin-no-mutator-notes.md"),
    Path("docs/project-files/19-kernel/KERNEL-4204-error-id-table-20-notes.md"),
    Path("docs/project-files/19-kernel/KERNEL-4205-digest-id-required-notes.md"),
)

CATECHISM_NAMES = (
    "one_parse_per_epoch",
    "bound_path_private",
    "public_bin_no_mutator",
    "error_id_table_20",
    "digest_id_required",
)


def _repo_root(start: Path | None = None) -> Path:
    cur = (start or Path.cwd()).resolve()
    for candidate in [cur, *cur.parents]:
        if (candidate / "agents" / "tickets.yaml").is_file():
            return candidate
    return cur


def verify_kernel_catechism(
    root: Path | None = None,
    *,
    ticket_id: str | None = None,
) -> dict[str, Any]:
    """Structural gate for KERNEL-4200 charter (and Phase 52 catalog honesty)."""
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

    answers = root / REQUIRED_DOCS[1]
    nums: list[int] = []
    if answers.is_file():
        nums = [
            int(x)
            for x in re.findall(r"(?m)^(\d+)\. ", answers.read_text(encoding="utf-8"))
        ]
        if len(nums) != 3000:
            errors.append(f"catechism_answer_count:{len(nums)}!=3000")
        elif nums.count(1) != 6 or max(nums) != 500:
            errors.append(f"catechism_shape:ones={nums.count(1)} max={max(nums)}")

    epic_path = root / REQUIRED_DOCS[3]
    epic_txt = epic_path.read_text(encoding="utf-8") if epic_path.is_file() else ""
    for name in CATECHISM_NAMES:
        if name not in epic_txt:
            errors.append(f"epic_missing_catechism_name:{name}")

    catalog = load_catalog(root)
    phase_tickets = {t.id: t for t in catalog.by_phase(PHASE)}
    if EPIC not in phase_tickets:
        errors.append("catalog_missing_KERNEL-4200")
    elif not phase_tickets[EPIC].is_done:
        errors.append(f"charter_not_implemented:{phase_tickets[EPIC].status}")

    for cid in CHILD_TICKETS:
        if cid not in phase_tickets:
            errors.append(f"catalog_missing_{cid}")

    nxt52 = catalog.next_open(PHASE)
    nxt = catalog.next_open()
    if not is_allowed_successor_next_open(None if nxt is None else nxt.id):
        errors.append(f"successor_prefix_rejected:{None if nxt is None else nxt.id}")

    pending_kids = [
        t.id for t in catalog.by_phase(PHASE) if t.id != EPIC and t.needs_work
    ]
    implemented_kids = [
        t.id for t in catalog.by_phase(PHASE) if t.id != EPIC and t.is_done
    ]
    if len(pending_kids) > 5:
        errors.append(f"more_than_five_open_children:{pending_kids}")
    extra = sorted(set(pending_kids) - set(CHILD_TICKETS))
    if extra:
        errors.append(f"sixth_or_unknown_child:{extra}")

    expected_next = next((tid for tid in SHIP_ORDER if tid in pending_kids), None)
    got_next = None if nxt52 is None else nxt52.id
    if got_next != expected_next:
        errors.append(f"next_open_52:{got_next}!=expected:{expected_next}")

    if ticket_id == "KERNEL-4201":
        t4201 = phase_tickets.get("KERNEL-4201")
        if t4201 is None or t4201.needs_work:
            errors.append("KERNEL-4201_not_implemented")
        evidence = (
            root / "docs/project-files/19-kernel/KERNEL-4201-one-parse-per-epoch-evidence.json"
        )
        if not evidence.is_file():
            errors.append("missing_4201_evidence")

    if ticket_id == "KERNEL-4202":
        t4202 = phase_tickets.get("KERNEL-4202")
        if t4202 is None or t4202.needs_work:
            errors.append("KERNEL-4202_not_implemented")
        evidence = (
            root / "docs/project-files/19-kernel/KERNEL-4202-bound-path-private-evidence.json"
        )
        if not evidence.is_file():
            errors.append("missing_4202_evidence")

    if ticket_id == "KERNEL-4204":
        t4204 = phase_tickets.get("KERNEL-4204")
        if t4204 is None or t4204.needs_work:
            errors.append("KERNEL-4204_not_implemented")
        evidence = (
            root / "docs/project-files/19-kernel/KERNEL-4204-error-id-table-20-evidence.json"
        )
        table = root / "docs/project-files/19-kernel/KERNEL-4204-error-id-table-20.json"
        if not evidence.is_file():
            errors.append("missing_4204_evidence")
        if not table.is_file():
            errors.append("missing_4204_table")

    if ticket_id == "KERNEL-4205":
        t4205 = phase_tickets.get("KERNEL-4205")
        if t4205 is None or t4205.needs_work:
            errors.append("KERNEL-4205_not_implemented")
        evidence = (
            root / "docs/project-files/19-kernel/KERNEL-4205-digest-id-required-evidence.json"
        )
        if not evidence.is_file():
            errors.append("missing_4205_evidence")

    if ticket_id == "KERNEL-4203":
        t4203 = phase_tickets.get("KERNEL-4203")
        if t4203 is None or t4203.needs_work:
            errors.append("KERNEL-4203_not_implemented")
        evidence = (
            root / "docs/project-files/19-kernel/KERNEL-4203-public-bin-no-mutator-evidence.json"
        )
        if not evidence.is_file():
            errors.append("missing_4203_evidence")
        if pending_kids:
            errors.append(f"phase_52_still_has_pending_children:{pending_kids}")
        if got_next is not None:
            errors.append(f"next_open_52_not_empty:{got_next}")

    ok = not errors
    return {
        "ok": ok,
        "epic": EPIC,
        "phase": PHASE,
        "ticket_id": ticket_id or EPIC,
        "next_open_52": None if nxt52 is None else nxt52.id,
        "next_open_global": None if nxt is None else nxt.id,
        "pending_children": pending_kids,
        "implemented_children": implemented_kids,
        "mcp_tools_new": 0,
        "catechism_answers": len(nums),
        "errors": errors,
        "claim_bound": (
            "charter_ok iff corpus_3000 and epic_docs and phase_52 "
            "has KERNEL-4200 implemented and at most five children from the "
            "frozen set and next_open(52) follows ship order "
            "4201→4202→4204→4205→4203 and successor prefix allows KERNEL-42"
        ),
    }


async def verify_kernel_catechism_async(
    root: Path | None = None,
    *,
    ticket_id: str | None = None,
) -> dict[str, Any]:
    return verify_kernel_catechism(root, ticket_id=ticket_id)


def write_charter_evidence(root: Path | None = None) -> Path:
    root = _repo_root(root)
    result = verify_kernel_catechism(root, ticket_id=EPIC)
    out = root / "docs/project-files/19-kernel/KERNEL-4200-charter-evidence.json"
    out.write_text(json.dumps(result, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    return out
