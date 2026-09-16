"""AGENT-3730 Phase 56 operator-complete Fluency validate (LOAD=0).

Phase 52/53/54/55 stay closed. CACHE-4405 and CACHE-4502–4505 stay parked.
Global next_open is AGENT-3734 until that ticket ships. No new MCP tool.
"""

from __future__ import annotations

import json
from pathlib import Path
from typing import Any

from symbotree_orchestrator.catalog import (
    is_allowed_successor_next_open,
    load_catalog,
)
from symbotree_orchestrator.completion_cache_validate import verify_completion_cache
from symbotree_orchestrator.habit_five_validate import verify_habit_five
from symbotree_orchestrator.kernel_catechism_validate import verify_kernel_catechism
from symbotree_orchestrator.semcache_validate import verify_semcache

EPIC = "AGENT-3730"
PHASE = 56
FIRST = "AGENT-3731"
CHILD_TICKETS = (
    "AGENT-3731",
    "AGENT-3732",
    "AGENT-3733",
    "AGENT-3734",
    "AGENT-3735",
)
SHIP_ORDER = CHILD_TICKETS
CLAIM_BOUND = "operator_complete_charter_ok"
PARKED_CACHE = (
    "CACHE-4405",
    "CACHE-4502",
    "CACHE-4503",
    "CACHE-4504",
    "CACHE-4505",
)

REQUIRED_DOCS = (
    Path("docs/project-files/16-agent-fluency/AGENT-3730-operator-complete-epic.md"),
    Path("docs/project-files/16-agent-fluency/AGENT-3730-parking-lot.md"),
    Path("docs/project-files/16-agent-fluency/AGENT-3731-negated-implement-steal.md"),
    Path("docs/project-files/16-agent-fluency/AGENT-3732-land-budget-floor.md"),
    Path("docs/project-files/16-agent-fluency/AGENT-3733-r1b-cheap-first.md"),
    Path("docs/project-files/16-agent-fluency/AGENT-3734-cloud-agent-pack-harbor.md"),
    Path("docs/project-files/16-agent-fluency/AGENT-3735-live-model-soak-label.md"),
)


def _repo_root(start: Path | None = None) -> Path:
    cur = (start or Path.cwd()).resolve()
    for candidate in [cur, *cur.parents]:
        if (candidate / "agents" / "tickets.yaml").is_file():
            return candidate
    return cur


def verify_fluency_ops(root: Path | None = None, ticket_id: str | None = None) -> dict[str, Any]:
    root = _repo_root(root)
    errors: list[str] = []
    catalog = load_catalog(root)

    for doc in REQUIRED_DOCS:
        if not (root / doc).is_file():
            errors.append(f"missing_doc:{doc}")

    if is_allowed_successor_next_open("retrieve_completion"):
        errors.append("retrieve_completion_must_not_be_successor")
    if not is_allowed_successor_next_open(FIRST):
        errors.append("successor_prefix_missing_AGENT-37")

    nxt52 = catalog.next_open(52)
    nxt53 = catalog.next_open(53)
    nxt54 = catalog.next_open(54)
    nxt55 = catalog.next_open(55)
    nxt56 = catalog.next_open(PHASE)
    nxt = catalog.next_open()
    if nxt52 is not None:
        errors.append(f"next_open_52_not_empty:{nxt52.id}")
    if nxt53 is not None:
        errors.append(f"next_open_53_not_empty:{nxt53.id}")
    if nxt54 is not None:
        errors.append(f"next_open_54_not_empty:{nxt54.id}")
    if nxt55 is not None:
        errors.append(f"next_open_55_not_empty:{nxt55.id}")

    epic = catalog.get(EPIC)
    if epic is None or not epic.is_done:
        errors.append("AGENT-3730_not_implemented")

    kids = [t.id for t in catalog.by_phase(PHASE) if t.id != EPIC]
    extra = sorted(set(kids) - set(CHILD_TICKETS))
    if extra:
        errors.append(f"sixth_or_unknown_child:{extra}")
    if len(kids) != 5:
        errors.append(f"phase_56_must_have_five_children:{kids}")

    pending = [t.id for t in catalog.by_phase(PHASE) if t.id != EPIC and t.needs_work]
    expected = next((tid for tid in SHIP_ORDER if tid in pending), None)
    got56 = None if nxt56 is None else nxt56.id
    if got56 != expected:
        errors.append(f"next_open_56:{got56}!=expected:{expected}")

    global_id = None if nxt is None else nxt.id
    if pending:
        if global_id != expected:
            errors.append(f"next_open_global:{global_id}!=expected:{expected}")
    elif global_id is not None and not is_allowed_successor_next_open(global_id):
        errors.append(f"successor_prefix_rejected:{global_id}")

    for tid in PARKED_CACHE:
        t = catalog.get(tid)
        if t is None or not t.is_parked:
            errors.append(f"{tid}_must_stay_parked")

    if catalog.get("CACHE-4506") is not None:
        errors.append("CACHE-4506_must_not_exist")

    prior = verify_completion_cache(root, ticket_id="CACHE-4500")
    if not prior.get("ok"):
        errors.append(f"phase_55_gate:{prior.get('errors')}")
    if prior.get("gate_pass") is True:
        errors.append("CACHE-4501_gate_pass_must_stay_false")

    kernel = verify_kernel_catechism(root)
    if not kernel.get("ok"):
        errors.append(f"phase_52_gate:{kernel.get('errors')}")
    habit = verify_habit_five(root, ticket_id="CTXPACK-4300")
    if not habit.get("ok"):
        errors.append(f"phase_53_gate:{habit.get('errors')}")
    sem = verify_semcache(root, ticket_id="CACHE-4400")
    if not sem.get("ok"):
        errors.append(f"phase_54_gate:{sem.get('errors')}")

    ok = not errors
    return {
        "ok": ok,
        "epic": EPIC,
        "phase": PHASE,
        "ticket_id": ticket_id or EPIC,
        "claim_bound": CLAIM_BOUND,
        "next_open_52": None if nxt52 is None else nxt52.id,
        "next_open_53": None if nxt53 is None else nxt53.id,
        "next_open_54": None if nxt54 is None else nxt54.id,
        "next_open_55": None if nxt55 is None else nxt55.id,
        "next_open_56": got56,
        "next_open_global": global_id,
        "pending_children": pending,
        "mcp_tools_new": 0,
        "error_id_cap": 20,
        "errors": errors,
    }


def write_fluency_ops_evidence(root: Path | None = None) -> Path:
    root = _repo_root(root)
    result = verify_fluency_ops(root, ticket_id=EPIC)
    out = root / "docs/project-files/16-agent-fluency/AGENT-3730-charter-evidence.json"
    out.write_text(json.dumps(result, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    return out
