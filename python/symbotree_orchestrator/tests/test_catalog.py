from pathlib import Path

from symbotree_orchestrator.catalog import load_catalog, repo_root_from


def test_repo_root_detection():
    root = repo_root_from(Path(__file__))
    assert (root / "agents" / "tickets.yaml").exists()


def test_catalog_loads_phases():
    catalog = load_catalog(repo_root_from(Path(__file__)))
    assert catalog.version == 1
    assert catalog.get("SETUP-001") is not None
    assert catalog.get("PARSER-101") is not None
    summary = catalog.summary(1)
    assert summary["total"] >= 8
    # Phase 1 foundation tickets (SETUP-001..005, QA-1201, CI-1001..1002) are done.
    assert catalog.next_open(1) is None
    assert catalog.get("SETUP-004") is not None
    assert catalog.get("SETUP-004").status == "implemented"
    assert catalog.get("PARSER-101") is not None
    assert catalog.get("PARSER-101").status == "implemented"
    # EPIC-000 catalog is fully implemented; no open tickets remain.
    assert catalog.next_open() is None
