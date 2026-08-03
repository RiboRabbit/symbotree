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
    # CTXPACK-2000 (phase 11) is open past CTXPACK-2001, so the full catalog
    # selects again instead of falling through to the closure regression.
    state = run_orchestrator(root=root, dry_run=True)
    assert state["selected"]["id"] == "CTXPACK-2002"
    assert state["plan"]["ticket_id"] == "CTXPACK-2002"
    assert state["plan"]["epic"] == "CTXPACK-2000"
    # A pending ticket declares the artifacts it will create, so the dry run
    # reports not-ok and names exactly those as missing.
    missing = [c["path"] for c in state["execution"]["path_checks"] if not c["exists"]]
    assert state["execution"]["ok"] is False
    assert missing and all("2002" in path or "real_repo_baseline" in path for path in missing)
