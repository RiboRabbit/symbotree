"""CTXPACK-4300 habit-five charter tests (LOAD=0)."""

from __future__ import annotations

from pathlib import Path

from symbotree_orchestrator.catalog import is_allowed_successor_next_open, load_catalog
from symbotree_orchestrator.habit_five_validate import (
    CHILD_TICKETS,
    EPIC,
    PHASE,
    SHIP_ORDER,
    verify_habit_five,
    write_habit_five_evidence,
)
from symbotree_orchestrator.kernel_catechism_validate import (
    PHASE as KERNEL_PHASE,
)
from symbotree_orchestrator.kernel_catechism_validate import (
    verify_kernel_catechism,
)


def _root() -> Path:
    here = Path(__file__).resolve()
    for p in [here, *here.parents]:
        if (p / "agents" / "tickets.yaml").is_file():
            return p
    return Path.cwd()


def test_habit_five_charter_gate():
    root = _root()
    result = verify_habit_five(root, ticket_id=EPIC)
    assert result["ok"] is True, result["errors"]
    assert result["mcp_tools_new"] == 0
    assert result["error_id_cap"] == 20
    assert result["next_open_52"] is None
    assert set(result["pending_children"]).issubset(set(CHILD_TICKETS))
    pending = result["pending_children"]
    expected_next = next((tid for tid in SHIP_ORDER if tid in pending), None)
    assert result["next_open_53"] == expected_next


def test_phase_53_catalog_shape():
    catalog = load_catalog(_root())
    tickets = {t.id: t for t in catalog.by_phase(PHASE)}
    assert tickets[EPIC].is_done
    assert tickets["CTXPACK-4301"].is_done
    assert tickets["CTXPACK-4302"].is_done
    assert tickets["CTXPACK-4303"].is_done
    assert tickets["CTXPACK-4304"].is_done
    assert tickets["CTXPACK-4305"].is_done
    for cid in CHILD_TICKETS:
        assert cid in tickets
    kids = [t.id for t in catalog.by_phase(PHASE) if t.id != EPIC]
    assert len(kids) == 5
    assert catalog.next_open(KERNEL_PHASE) is None
    nxt = catalog.next_open(PHASE)
    assert nxt is None
    global_nxt = catalog.next_open()
    assert is_allowed_successor_next_open(None if global_nxt is None else global_nxt.id)
    assert is_allowed_successor_next_open("CTXPACK-4303")
    assert is_allowed_successor_next_open("CTXPACK-4304")
    assert is_allowed_successor_next_open("CTXPACK-4305")


def test_phase_52_stays_closed():
    root = _root()
    kernel = verify_kernel_catechism(root)
    assert kernel["ok"] is True, kernel["errors"]
    assert kernel["next_open_52"] is None
    catalog = load_catalog(root)
    assert catalog.get("KERNEL-4206") is None
    assert catalog.get("CTXPACK-2700") is None


def test_habit_4301_implemented_gate():
    root = _root()
    result = verify_habit_five(root, ticket_id="CTXPACK-4301")
    assert result["ok"] is True, result["errors"]
    assert result["mcp_tools_new"] == 0


def test_habit_4302_implemented_gate():
    root = _root()
    result = verify_habit_five(root, ticket_id="CTXPACK-4302")
    assert result["ok"] is True, result["errors"]
    assert result["mcp_tools_new"] == 0
    assert result["error_id_cap"] == 20
    catalog = load_catalog(root)
    t = catalog.get("CTXPACK-4302")
    assert t is not None and t.is_done


def test_habit_4303_implemented_gate():
    root = _root()
    result = verify_habit_five(root, ticket_id="CTXPACK-4303")
    assert result["ok"] is True, result["errors"]
    assert result["mcp_tools_new"] == 0
    assert result["error_id_cap"] == 20
    catalog = load_catalog(root)
    t = catalog.get("CTXPACK-4303")
    assert t is not None and t.is_done
    assert result["next_open_53"] is None


def test_habit_4304_implemented_gate():
    root = _root()
    result = verify_habit_five(root, ticket_id="CTXPACK-4304")
    assert result["ok"] is True, result["errors"]
    assert result["mcp_tools_new"] == 0
    assert result["error_id_cap"] == 20
    catalog = load_catalog(root)
    t = catalog.get("CTXPACK-4304")
    assert t is not None and t.is_done
    assert result["next_open_53"] is None


def test_habit_4305_implemented_gate():
    root = _root()
    result = verify_habit_five(root, ticket_id="CTXPACK-4305")
    assert result["ok"] is True, result["errors"]
    assert result["mcp_tools_new"] == 0
    assert result["error_id_cap"] == 20
    catalog = load_catalog(root)
    t = catalog.get("CTXPACK-4305")
    assert t is not None and t.is_done
    assert result["next_open_53"] is None
    assert result["next_open_52"] is None
    assert catalog.get("CTXPACK-2700") is None
    assert catalog.get("CTXPACK-4306") is None


def test_habit_five_evidence_roundtrip():
    root = _root()
    path = write_habit_five_evidence(root)
    assert path.is_file()
    text = path.read_text(encoding="utf-8")
    assert "CTXPACK-4300" in text
    assert "CTXPACK-4301" in text
    assert '"ok": true' in text
    assert '"next_open_52": null' in text
    assert '"next_open_53": null' in text
