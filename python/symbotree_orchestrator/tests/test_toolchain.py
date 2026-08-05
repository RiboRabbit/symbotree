"""Unit tests for the shared live-toolchain gate."""

from __future__ import annotations

from pathlib import Path

from symbotree_orchestrator import toolchain
from symbotree_orchestrator.parser_pool import locate_symbotree_binary
from symbotree_orchestrator.rpc_daemon import locate_symbotreed_binary


def test_live_tools_enabled_by_default(monkeypatch):
    monkeypatch.delenv(toolchain.SKIP_LIVE_ENV, raising=False)
    assert toolchain.live_tools_enabled() is True


def test_skip_live_disables_cargo_and_binaries(monkeypatch, tmp_path: Path):
    monkeypatch.setenv(toolchain.SKIP_LIVE_ENV, "1")
    monkeypatch.setattr(toolchain.shutil, "which", lambda _name: "/usr/bin/cargo")
    assert toolchain.live_tools_enabled() is False
    assert toolchain.cargo_available() is False
    assert locate_symbotree_binary(tmp_path) is None
    assert locate_symbotreed_binary(tmp_path) is None
