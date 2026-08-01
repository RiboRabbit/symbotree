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
    nxt = catalog.next_open(1)
    # Phase 1 should still have scaffolded/partial/pending work (e.g. SETUP-004)
    assert nxt is not None
