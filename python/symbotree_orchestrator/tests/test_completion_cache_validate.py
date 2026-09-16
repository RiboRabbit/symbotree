"""CACHE-4500 Phase 55 ghost-meter tests (LOAD=0)."""

from __future__ import annotations

from pathlib import Path

from symbotree_orchestrator.catalog import is_allowed_successor_next_open, load_catalog
from symbotree_orchestrator.completion_cache_validate import (
    CHILD_TICKETS,
    CLAIM_BOUND,
    EPIC,
    GHOST,
    PARKED_ON_STOP,
    PHASE,
    PROMOTE_MIN_N,
    PROMOTE_MIN_WOULD_HIT_RATE,
    verify_completion_cache,
    write_completion_cache_evidence,
)
from symbotree_orchestrator.habit_five_validate import verify_habit_five
from symbotree_orchestrator.kernel_catechism_validate import verify_kernel_catechism
from symbotree_orchestrator.semcache_validate import verify_semcache


def _root() -> Path:
    here = Path(__file__).resolve()
    for p in [here, *here.parents]:
        if (p / "agents" / "tickets.yaml").is_file():
            return p
    return Path.cwd()


def test_completion_cache_charter_gate():
    root = _root()
    result = verify_completion_cache(root, ticket_id=EPIC)
    assert result["ok"] is True, result["errors"]
    assert result["mcp_tools_new"] == 0
    assert result["error_id_cap"] == 20
    assert result["next_open_52"] is None
    assert result["next_open_53"] is None
    assert result["next_open_54"] is None
    assert result["next_open_55"] is None
    assert result["next_open_global"] == "AGENT-3735"
    assert result["gate_pass"] is False
    assert result["claim_bound"] == CLAIM_BOUND
    assert result["source"] == "mock"
    assert result["n"] == 26
    assert result["hits"] == 4
    assert result["would_hit_rate"] < PROMOTE_MIN_WOULD_HIT_RATE
    assert result["n"] < PROMOTE_MIN_N


def test_phase_55_catalog_shape():
    catalog = load_catalog(_root())
    tickets = {t.id: t for t in catalog.by_phase(PHASE)}
    assert tickets[EPIC].is_done
    assert tickets[GHOST].is_done
    for kid in PARKED_ON_STOP:
        assert tickets[kid].is_parked
        assert not tickets[kid].needs_work
    for cid in CHILD_TICKETS:
        assert cid in tickets
    kids = [t.id for t in catalog.by_phase(PHASE) if t.id != EPIC]
    assert len(kids) == 5
    assert catalog.next_open(52) is None
    assert catalog.next_open(53) is None
    assert catalog.next_open(54) is None
    assert catalog.next_open(PHASE) is None
    assert catalog.next_open().id == "AGENT-3735"
    assert catalog.get("CACHE-4405").is_parked
    assert is_allowed_successor_next_open("CACHE-4501")
    assert is_allowed_successor_next_open("CACHE-4502")
    assert not is_allowed_successor_next_open("retrieve_completion")


def test_prior_phases_unstolen():
    root = _root()
    kernel = verify_kernel_catechism(root)
    assert kernel["ok"] is True, kernel["errors"]
    habit = verify_habit_five(root, ticket_id="CTXPACK-4300")
    assert habit["ok"] is True, habit["errors"]
    sem = verify_semcache(root, ticket_id="CACHE-4400")
    assert sem["ok"] is True, sem["errors"]
    catalog = load_catalog(root)
    assert catalog.get("CACHE-4405").is_parked
    assert catalog.get("CACHE-4506") is None


def test_completion_4501_implemented_gate():
    root = _root()
    result = verify_completion_cache(root, ticket_id="CACHE-4501")
    assert result["ok"] is True, result["errors"]
    t = load_catalog(root).get("CACHE-4501")
    assert t is not None and t.is_done
    assert result["gate_pass"] is False
    assert result["source"] == "mock"


def test_completion_cache_evidence_roundtrip():
    root = _root()
    path = write_completion_cache_evidence(root)
    assert path.is_file()
    text = path.read_text(encoding="utf-8")
    assert "CACHE-4500" in text
    assert "CACHE-4501" in text
    assert '"ok": true' in text
    assert '"gate_pass": false' in text
    assert CLAIM_BOUND in text
