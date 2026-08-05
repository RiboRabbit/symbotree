import asyncio
from pathlib import Path

import pytest

from symbotree_orchestrator.catalog import repo_root_from
from symbotree_orchestrator.graph import dispatch_parse_node, run_orchestrator
from symbotree_orchestrator.parser_pool import (
    FILES_PER_LANGUAGE,
    PARSER_FIXTURE_FILES,
    POLYGLOT_CORPUS_LANGUAGES,
    discover_polyglot_corpus,
    dispatch_parse_batch,
    dispatch_polyglot_corpus,
)


def _root():
    return repo_root_from(Path(__file__))


def test_dispatch_parse_batch_empty_files_is_noop():
    result = asyncio.run(dispatch_parse_batch(_root(), []))
    assert result["ok"] is True
    assert result["skipped"] is True


@pytest.mark.integration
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
    monkeypatch.setattr(parser_pool, "cargo_available", lambda: False)
    result = asyncio.run(dispatch_parse_batch(_root(), ["samples/hello/hello.py"]))
    assert result["ok"] is False
    assert result["skipped"] is True


def test_polyglot_corpus_has_ten_files_per_language():
    by_lang = discover_polyglot_corpus(_root())
    assert set(by_lang) == set(POLYGLOT_CORPUS_LANGUAGES)
    for language, files in by_lang.items():
        assert len(files) >= FILES_PER_LANGUAGE, language


def test_dispatch_polyglot_corpus_fans_per_language(monkeypatch):
    from symbotree_orchestrator import parser_pool

    seen: list[list[str]] = []

    async def fake_batch(root, files, *, threads=None, timeout_s=120.0):
        seen.append(list(files))
        return {
            "ok": True,
            "skipped": False,
            "succeeded": len(files),
            "total": len(files),
            "threads": threads,
        }

    monkeypatch.setattr(parser_pool, "dispatch_parse_batch", fake_batch)
    result = asyncio.run(dispatch_polyglot_corpus(_root(), threads=2))
    assert result["ok"] is True
    assert result["succeeded"] == result["total"]
    assert len(seen) == len(POLYGLOT_CORPUS_LANGUAGES)
    assert all(len(batch) >= FILES_PER_LANGUAGE for batch in seen)


def test_dispatch_parse_node_noop_for_non_parser_ticket():
    state = {"selected": {"id": "SETUP-001"}, "apply": True, "root": str(_root())}
    result = asyncio.run(dispatch_parse_node(state))
    assert result == {}


def test_dispatch_parse_node_skips_when_not_applying():
    state = {"selected": {"id": "PARSER-103"}, "apply": False, "root": str(_root())}
    result = asyncio.run(dispatch_parse_node(state))
    assert "Skipped" in " ".join(result["messages"])


@pytest.mark.integration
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
    assert "polyglot_corpus" not in result["execution"]


def test_dispatch_parse_node_fans_corpus_for_parser_101_apply(monkeypatch):
    from symbotree_orchestrator import graph as graph_mod
    from symbotree_orchestrator import parser_pool

    async def fake_batch(root, files, *, threads=None, timeout_s=120.0):
        return {
            "ok": True,
            "skipped": False,
            "succeeded": len(files),
            "total": len(files),
            "threads": threads,
        }

    # graph.py binds dispatch_parse_batch at import time; patch both sites.
    monkeypatch.setattr(parser_pool, "dispatch_parse_batch", fake_batch)
    monkeypatch.setattr(graph_mod, "dispatch_parse_batch", fake_batch)
    state = {
        "selected": {"id": "PARSER-101"},
        "apply": True,
        "root": str(_root()),
        "execution": {"ok": True, "mode": "apply"},
    }
    result = asyncio.run(dispatch_parse_node(state))
    assert result["execution"]["parse_dispatch"]["ok"] is True
    corpus = result["execution"]["polyglot_corpus"]
    assert corpus["ok"] is True
    assert corpus["succeeded"] == corpus["total"]
    assert any("polyglot corpus" in m for m in result["messages"])


@pytest.mark.integration
def test_run_orchestrator_dispatches_worker_pool_for_parser_103_apply():
    root = _root()
    state = run_orchestrator(root=root, ticket_id="PARSER-103", dry_run=False, apply=True)
    dispatch = state["execution"]["parse_dispatch"]
    assert dispatch["ok"] is True
    assert dispatch.get("succeeded") == len(PARSER_FIXTURE_FILES)
    assert any("worker pool" in m for m in state["messages"])
