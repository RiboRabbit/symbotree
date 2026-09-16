"""AGENT-3730 Phase 56 operator-complete Fluency tests (LOAD=0)."""

from __future__ import annotations

from pathlib import Path

from symbotree_orchestrator.catalog import is_allowed_successor_next_open, load_catalog
from symbotree_orchestrator.fluency_ops_validate import (
    CHILD_TICKETS,
    CLAIM_BOUND,
    EPIC,
    FIRST,
    PHASE,
    verify_fluency_ops,
    write_fluency_ops_evidence,
)


def _root() -> Path:
    here = Path(__file__).resolve()
    for p in [here, *here.parents]:
        if (p / "agents" / "tickets.yaml").is_file():
            return p
    return Path.cwd()


def test_fluency_ops_charter_gate():
    root = _root()
    result = verify_fluency_ops(root, ticket_id=EPIC)
    assert result["ok"] is True, result["errors"]
    assert result["mcp_tools_new"] == 0
    assert result["error_id_cap"] == 20
    assert result["next_open_52"] is None
    assert result["next_open_53"] is None
    assert result["next_open_54"] is None
    assert result["next_open_55"] is None
    assert result["next_open_56"] is None
    assert result["next_open_global"] is None
    assert result["claim_bound"] == CLAIM_BOUND


def test_phase_56_catalog_shape():
    catalog = load_catalog(_root())
    tickets = {t.id: t for t in catalog.by_phase(PHASE)}
    assert tickets[EPIC].is_done
    for cid in CHILD_TICKETS:
        assert cid in tickets
    kids = [t.id for t in catalog.by_phase(PHASE) if t.id != EPIC]
    assert len(kids) == 5
    assert catalog.next_open(47) is None
    assert catalog.next_open(52) is None
    assert catalog.next_open(53) is None
    assert catalog.next_open(54) is None
    assert catalog.next_open(55) is None
    assert catalog.next_open(PHASE) is None
    assert catalog.next_open() is None
    assert catalog.get("AGENT-3731").is_done is True
    assert catalog.get("AGENT-3732").is_done is True
    assert catalog.get("AGENT-3733").is_done is True
    assert catalog.get("AGENT-3734").is_done is True
    assert catalog.get("AGENT-3735").is_done is True
    assert catalog.get("CACHE-4405").is_parked
    assert catalog.get("CACHE-4502").is_parked
    assert catalog.get("CACHE-4506") is None
    assert is_allowed_successor_next_open(FIRST)
    assert not is_allowed_successor_next_open("retrieve_completion")


def test_fluency_ops_evidence_roundtrip():
    root = _root()
    path = write_fluency_ops_evidence(root)
    assert path.is_file()
    text = path.read_text(encoding="utf-8")
    assert "AGENT-3730" in text
    assert '"next_open_56": null' in text
    assert '"ok": true' in text
    assert CLAIM_BOUND in text
