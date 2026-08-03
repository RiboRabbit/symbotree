from pathlib import Path

from symbotree_orchestrator.catalog import repo_root_from
from symbotree_orchestrator.graph import plan_phase, run_orchestrator


def test_plan_phase_one():
    result = plan_phase(1, repo_root_from(Path(__file__)))
    assert result["summary"]["total"] >= 8
    ids = {p["ticket_id"] for p in result["plans"]}
    assert "SETUP-001" in ids
    assert "CI-1001" in ids


def test_run_orchestrator_setup_001_dry_run():
    root = repo_root_from(Path(__file__))
    state = run_orchestrator(root=root, ticket_id="SETUP-001", dry_run=True)
    assert state["selected"]["id"] == "SETUP-001"
    assert state["plan"]["ticket_id"] == "SETUP-001"
    assert state["execution"]["ok"] is True
    assert "Completed" in " ".join(state["messages"]) or state["execution"]["ok"]


def test_next_open_ticket_graph():
    root = repo_root_from(Path(__file__))
    # Phase 1 foundation tickets are implemented; empty selection → catalog_closure.
    state = run_orchestrator(root=root, phase=1, dry_run=True)
    assert state.get("selected") is None
    assert state.get("done") is True
    assert (state.get("execution") or {}).get("catalog_closure", {}).get("ok") is True
    # CTXPACK-1801..1804 and CTXPACK-1901..1904 shipped, so the full catalog has
    # nothing open either and falls through to the same closure regression.
    state = run_orchestrator(root=root, dry_run=True)
    assert state.get("selected") is None
    assert state.get("done") is True
    closure = (state.get("execution") or {}).get("catalog_closure", {})
    assert closure.get("ok") is True
    assert closure.get("chunks", {}).get("catalog_empty", {}).get("catalog_next_open") is None
