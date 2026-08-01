import asyncio
from pathlib import Path

from symbotree_orchestrator import differential_scan
from symbotree_orchestrator.catalog import repo_root_from
from symbotree_orchestrator.differential_scan import (
    CACHE_SCAN_FIXTURE_FILES,
    dispatch_differential_scan,
    scan_files_concurrently,
)
from symbotree_orchestrator.graph import run_orchestrator


def test_scan_fixtures_exist():
    root = repo_root_from(Path(__file__))
    for relative in CACHE_SCAN_FIXTURE_FILES:
        assert (root / relative).exists(), relative


def test_empty_file_list_is_a_no_op():
    result = asyncio.run(dispatch_differential_scan(Path("."), []))
    assert result["ok"] is True
    assert result["skipped"] is True


def test_missing_toolchain_is_reported_without_raising(monkeypatch):
    monkeypatch.setattr(differential_scan, "locate_symbotree_binary", lambda _root: None)
    monkeypatch.setattr(differential_scan.shutil, "which", lambda _name: None)
    result = asyncio.run(dispatch_differential_scan(Path("."), ["samples/hello/hello.py"]))
    assert result["ok"] is False
    assert result["skipped"] is True


def test_scan_fans_out_across_concurrent_chunks(monkeypatch):
    """The batch is split into chunks that are awaited concurrently."""
    seen: list[list[str]] = []

    async def fake_dispatch(_root, files, **_kwargs):
        seen.append(files)
        await asyncio.sleep(0)
        return {
            "ok": True,
            "skipped": False,
            "changed_files": 1,
            "invalidated": [{"path": files[0], "changed_subtrees": 2}],
        }

    monkeypatch.setattr(differential_scan, "dispatch_differential_scan", fake_dispatch)
    result = asyncio.run(
        scan_files_concurrently(Path("."), ["a.py", "b.py", "c.py", "d.py"], chunk_size=2)
    )

    assert seen == [["a.py", "b.py"], ["c.py", "d.py"]]
    assert result["ok"] is True
    assert result["chunk_count"] == 2
    assert result["changed_files"] == 2
    assert len(result["invalidated"]) == 2


def test_cache_202_dry_run_skips_the_scan_node():
    root = repo_root_from(Path(__file__))
    state = run_orchestrator(root=root, ticket_id="CACHE-202", dry_run=True)
    assert state["selected"]["id"] == "CACHE-202"
    assert any("Skipped differential scan" in message for message in state["messages"])


def test_non_cache_ticket_does_not_trigger_the_scan_node():
    root = repo_root_from(Path(__file__))
    state = run_orchestrator(root=root, ticket_id="SETUP-001", dry_run=True)
    assert not any("differential scan" in message for message in state["messages"])
