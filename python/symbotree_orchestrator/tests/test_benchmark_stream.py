"""Tests for STREAM-304 token-reduction / TTFT LangGraph dispatch."""

from __future__ import annotations

import asyncio
from pathlib import Path

from symbotree_orchestrator import benchmark_stream
from symbotree_orchestrator.benchmark_stream import (
    BENCHMARK_FIXTURE_FILES,
    benchmark_files_concurrently,
    dispatch_benchmark_stream,
)
from symbotree_orchestrator.graph import BENCHMARK_STREAM_TICKETS, run_orchestrator


def test_dispatch_benchmark_stream_empty():
    result = asyncio.run(dispatch_benchmark_stream(Path("."), []))
    assert result["ok"] is True
    assert result["skipped"] is True


def test_dispatch_benchmark_stream_skips_without_binary(monkeypatch):
    monkeypatch.setattr(benchmark_stream, "locate_symbotree_binary", lambda _root: None)
    monkeypatch.setattr(benchmark_stream.shutil, "which", lambda _name: None)
    result = asyncio.run(dispatch_benchmark_stream(Path("."), BENCHMARK_FIXTURE_FILES))
    assert result["skipped"] is True
    assert result["ok"] is False


def test_benchmark_files_concurrently_fanout(monkeypatch):
    async def fake_dispatch(root, files, **_kwargs):
        return {
            "ok": True,
            "skipped": False,
            "files": files,
            "context_loss_errors": 0,
            "meets_reduction_target": True,
            "meets_prompt_cache_target": True,
            "all_accelerated": True,
            "prompt_cache_utilization": 0.93,
            "mean_ttft_speedup": 4.0,
            "token_reduction": {
                "total_source_tokens": 1000,
                "total_ranked_stream_tokens": 200,
                "reduction_ratio": 0.8,
                "prompt_cache_utilization": 0.93,
                "meets_reduction_target": True,
                "meets_prompt_cache_target": True,
                "context_loss_errors": 0,
                "fixture_count": len(files),
            },
            "prefill": {"all_accelerated": True, "mean_ttft_speedup": 4.0},
        }

    monkeypatch.setattr(benchmark_stream, "dispatch_benchmark_stream", fake_dispatch)
    result = asyncio.run(
        benchmark_files_concurrently(Path("."), BENCHMARK_FIXTURE_FILES, chunk_size=2)
    )
    assert result["ok"] is True
    assert result["chunk_count"] == 5
    assert result["fixture_count"] == 10
    assert result["meets_reduction_target"] is True
    assert result["meets_prompt_cache_target"] is True
    assert result["all_accelerated"] is True


def test_orchestrator_skips_benchmark_stream_on_dry_run():
    state = run_orchestrator(ticket_id="STREAM-304", dry_run=True, apply=False)
    assert "STREAM-304" in BENCHMARK_STREAM_TICKETS
    assert "benchmark_stream" not in (state.get("execution") or {})
