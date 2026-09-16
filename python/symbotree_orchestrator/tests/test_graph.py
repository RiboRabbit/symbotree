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
    # Global next_open may be a product-asked successor (KERNEL-42, CTXPACK-43, CACHE-44).
    # Empty selection → catalog_closure only when no successor is open.
    from symbotree_orchestrator.catalog import is_allowed_successor_next_open

    state = run_orchestrator(root=root, dry_run=True)
    selected = state.get("selected")
    if selected is None:
        assert state.get("done") is True
        assert (state.get("execution") or {}).get("catalog_closure", {}).get("ok") is True
    else:
        assert is_allowed_successor_next_open(selected.get("id"))
        sid = selected["id"]
        assert (
            sid.startswith("KERNEL-42")
            or sid.startswith("CTXPACK-43")
            or sid.startswith("CACHE-44")
            or sid.startswith("CACHE-45")
        )
    # Phase 47 alone has no open work after AGENT-3714 gate_pass.
    state = run_orchestrator(root=root, phase=47, dry_run=True)
    assert state.get("selected") is None
    assert state.get("done") is True
    # Phase 19 alone still has no open work.
    state = run_orchestrator(root=root, phase=19, dry_run=True)
    assert state.get("selected") is None
    assert state.get("done") is True
    assert (state.get("execution") or {}).get("catalog_closure", {}).get("ok") is True
    # Phase 20 alone still has no open work.
    state = run_orchestrator(root=root, phase=20, dry_run=True)
    assert state.get("selected") is None
    assert state.get("done") is True
    assert (state.get("execution") or {}).get("catalog_closure", {}).get("ok") is True
    # Phase 21 has no open work after CTXPACK-2303.
    state = run_orchestrator(root=root, phase=21, dry_run=True)
    assert state.get("selected") is None
    assert state.get("done") is True
    assert (state.get("execution") or {}).get("catalog_closure", {}).get("ok") is True
    # Phase 22 has no open work after CTXPACK-2403.
    state = run_orchestrator(root=root, phase=22, dry_run=True)
    assert state.get("selected") is None
    assert state.get("done") is True
    assert (state.get("execution") or {}).get("catalog_closure", {}).get("ok") is True
    # Phase 23 has no open work after CTXPACK-2503.
    state = run_orchestrator(root=root, phase=23, dry_run=True)
    assert state.get("selected") is None
    assert state.get("done") is True
    assert (state.get("execution") or {}).get("catalog_closure", {}).get("ok") is True
    # Phase 24 has no open work after CTXPACK-2603.
    state = run_orchestrator(root=root, phase=24, dry_run=True)
    assert state.get("selected") is None
    assert state.get("done") is True
    assert (state.get("execution") or {}).get("catalog_closure", {}).get("ok") is True
    # Phase 25 has no open work after PLATOPT-3206.
    state = run_orchestrator(root=root, phase=25, dry_run=True)
    assert state.get("selected") is None
    assert state.get("done") is True
    assert (state.get("execution") or {}).get("catalog_closure", {}).get("ok") is True
    # Phase 26 has no open work after TINF-3205 epic close.
    state = run_orchestrator(root=root, phase=26, dry_run=True)
    assert state.get("selected") is None
    assert state.get("done") is True
    assert (state.get("execution") or {}).get("catalog_closure", {}).get("ok") is True
