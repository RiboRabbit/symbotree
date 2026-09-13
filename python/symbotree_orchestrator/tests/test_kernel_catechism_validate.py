"""KERNEL-4200 charter validate tests (LOAD=0)."""

from __future__ import annotations

from pathlib import Path

from symbotree_orchestrator.catalog import is_allowed_successor_next_open, load_catalog
from symbotree_orchestrator.kernel_catechism_validate import (
    CHILD_TICKETS,
    EPIC,
    PHASE,
    SHIP_ORDER,
    verify_kernel_catechism,
    write_charter_evidence,
)


def _root() -> Path:
    here = Path(__file__).resolve()
    for p in [here, *here.parents]:
        if (p / "agents" / "tickets.yaml").is_file():
            return p
    return Path.cwd()


def test_kernel_catechism_charter_gate():
    root = _root()
    result = verify_kernel_catechism(root, ticket_id=EPIC)
    assert result["ok"] is True, result["errors"]
    assert result["mcp_tools_new"] == 0
    assert set(result["pending_children"]).issubset(set(CHILD_TICKETS))
    assert result["catechism_answers"] == 3000
    pending = result["pending_children"]
    expected_next = next((tid for tid in SHIP_ORDER if tid in pending), None)
    assert result["next_open_52"] == expected_next


def test_phase_52_catalog_shape():
    catalog = load_catalog(_root())
    tickets = {t.id: t for t in catalog.by_phase(PHASE)}
    assert tickets[EPIC].is_done
    assert tickets["KERNEL-4201"].is_done
    assert tickets["KERNEL-4202"].is_done
    assert tickets["KERNEL-4204"].is_done
    assert tickets["KERNEL-4205"].is_done
    for cid in CHILD_TICKETS:
        if cid in {"KERNEL-4201", "KERNEL-4202", "KERNEL-4204", "KERNEL-4205"}:
            continue
        assert tickets[cid].needs_work
    nxt = catalog.next_open(PHASE)
    assert nxt is not None and nxt.id == "KERNEL-4203"
    global_nxt = catalog.next_open()
    assert is_allowed_successor_next_open(None if global_nxt is None else global_nxt.id)


def test_kernel_4201_implemented_gate():
    root = _root()
    result = verify_kernel_catechism(root, ticket_id="KERNEL-4201")
    assert result["ok"] is True, result["errors"]
    assert result["mcp_tools_new"] == 0


def test_kernel_4202_implemented_gate():
    root = _root()
    result = verify_kernel_catechism(root, ticket_id="KERNEL-4202")
    assert result["ok"] is True, result["errors"]
    assert result["mcp_tools_new"] == 0
    assert result["next_open_52"] == "KERNEL-4203"


def test_kernel_4204_implemented_gate():
    root = _root()
    result = verify_kernel_catechism(root, ticket_id="KERNEL-4204")
    assert result["ok"] is True, result["errors"]
    assert result["mcp_tools_new"] == 0
    assert result["next_open_52"] == "KERNEL-4203"


def test_kernel_4205_implemented_gate():
    root = _root()
    result = verify_kernel_catechism(root, ticket_id="KERNEL-4205")
    assert result["ok"] is True, result["errors"]
    assert result["mcp_tools_new"] == 0
    assert result["next_open_52"] == "KERNEL-4203"


def test_charter_evidence_roundtrip():
    root = _root()
    path = write_charter_evidence(root)
    assert path.is_file()
    text = path.read_text(encoding="utf-8")
    assert "KERNEL-4201" in text
    assert "KERNEL-4202" in text
    assert "KERNEL-4204" in text
    assert "KERNEL-4205" in text
    assert '"ok": true' in text
