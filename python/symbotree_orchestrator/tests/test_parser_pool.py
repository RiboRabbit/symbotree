import asyncio
from pathlib import Path

from symbotree_orchestrator.catalog import repo_root_from
from symbotree_orchestrator.graph import dispatch_parse_node, run_orchestrator
from symbotree_orchestrator.parser_pool import PARSER_FIXTURE_FILES, dispatch_parse_batch


def _root():
    return repo_root_from(Path(__file__))


def test_dispatch_parse_batch_empty_files_is_noop():
    result = asyncio.run(dispatch_parse_batch(_root(), []))
    assert result["ok"] is True
    assert result["skipped"] is True


def test_dispatch_parse_batch_uses_cpu_worker_pool_binary():
    root = _root()
    result = asyncio.run(dispatch_parse_batch(root, PARSER_FIXTURE_FILES, threads=4))
    assert result["skipped"] is False, result
    assert result["ok"] is True, result
    assert result.get("succeeded") == len(PARSER_FIXTURE_FILES)
    assert result.get("threads") == 4


def test_dispatch_parse_batch_reports_missing_toolchain(monkeypatch):
    from symbotree_orchestrator import parser_pool

    monkeypatch.setattr(parser_pool, "locate_symbotree_binary", lambda root: None)
    monkeypatch.setattr(parser_pool.shutil, "which", lambda name: None)
    result = asyncio.run(dispatch_parse_batch(_root(), ["samples/hello/hello.py"]))
    assert result["ok"] is False
    assert result["skipped"] is True


def test_dispatch_parse_node_noop_for_non_parser_ticket():
    state = {"selected": {"id": "SETUP-001"}, "apply": True, "root": str(_root())}
    result = asyncio.run(dispatch_parse_node(state))
    assert result == {}


def test_dispatch_parse_node_skips_when_not_applying():
    state = {"selected": {"id": "PARSER-103"}, "apply": False, "root": str(_root())}
    result = asyncio.run(dispatch_parse_node(state))
    assert "Skipped" in " ".join(result["messages"])


def test_dispatch_parse_node_dispatches_for_parser_103_apply():
    state = {
        "selected": {"id": "PARSER-103"},
        "apply": True,
        "root": str(_root()),
        "execution": {"ok": True, "mode": "apply"},
    }
    result = asyncio.run(dispatch_parse_node(state))
    dispatch = result["execution"]["parse_dispatch"]
    assert dispatch["ok"] is True
    assert dispatch.get("succeeded") == len(PARSER_FIXTURE_FILES)
    # Prior execution fields survive the merge.
    assert result["execution"]["mode"] == "apply"


def test_run_orchestrator_dispatches_worker_pool_for_parser_103_apply():
    root = _root()
    state = run_orchestrator(root=root, ticket_id="PARSER-103", dry_run=False, apply=True)
    dispatch = state["execution"]["parse_dispatch"]
    assert dispatch["ok"] is True
    assert dispatch.get("succeeded") == len(PARSER_FIXTURE_FILES)
    assert any("worker pool" in m for m in state["messages"])
