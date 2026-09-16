"""AGENT-3734 cloud_agent_pack_harbor: sock up before handoff, no second daemon."""

from __future__ import annotations

import json
import os
import signal
import subprocess
import time
from pathlib import Path

import pytest

from symbotree_orchestrator.catalog import repo_root_from

ROOT = repo_root_from(Path(__file__))
START = ROOT / "scripts" / "cursor_cloud_start.sh"
BRIDGE = ROOT / "scripts" / "cursor_local_mcp.py"
AGENTS = ROOT / "AGENTS.md"
FLUENCY = ROOT / ".cursor" / "rules" / "fluency.mdc"
PACK_RULES = ROOT / ".cursor" / "rules" / "symbotree-pack-context.mdc"
ENVDOC = ROOT / "docs" / "project-files" / "06-cloud-hosted" / "CLOUD-1608-environment-install.md"
ENTRY = ROOT / "scripts" / "cloud_run_entrypoint.sh"


def test_start_bakes_unix_soak_not_stdio_autostart():
    text = START.read_text(encoding="utf-8")
    assert "ensure_symbotreed.sh" in text
    assert "--ensure-soak" in text
    assert "cursor_local_mcp.py" in text
    assert "--no-autostart" not in text
    assert "SYMBOTREE_ALLOW_TOOLS=all" not in text
    assert "asyncio.start_server" not in text


def test_agents_md_is_not_a_probe_ritual():
    text = AGENTS.read_text(encoding="utf-8")
    assert "already-up" in text
    assert "--rpc tools/call --no-autostart" in text
    assert "Before the first source read" not in text
    assert "session ritual" in text
    assert "fail-closed" in text
    assert "Never put the bearer" in text
    assert "model prompt" in text
    assert "SYMBOTREE_ALLOW_TOOLS=all" in text  # prohibition
    assert "probe once:" not in text.lower()


def test_fluency_and_pack_rules_use_already_up_soak():
    fluency = FLUENCY.read_text(encoding="utf-8")
    rules = PACK_RULES.read_text(encoding="utf-8")
    assert "Already-up local MCP soak" in fluency
    assert "Before the first source read" not in fluency
    assert "--rpc tools/call --no-autostart" in fluency
    assert "session ritual" in fluency
    assert "already-up soak" in rules
    assert "cursor_cloud_start.sh" in rules
    assert "session ritual" in rules


def test_env_doc_names_mcp_sock_and_start():
    text = ENVDOC.read_text(encoding="utf-8")
    assert "cursor_cloud_start.sh" in text
    assert "mcp.sock" in text
    assert "--ensure-soak" in text
    assert ".cursor/environment.json" in text


def test_no_repo_environment_json_and_edge_unchanged():
    assert not (ROOT / ".cursor" / "environment.json").is_file()
    entry = ENTRY.read_text(encoding="utf-8")
    assert "ALLOW_TOOLS=all" not in entry
    assert "allow-tools all" not in entry


def test_ensure_soak_flag_never_prints_bearer_help():
    help_text = subprocess.check_output(
        ["python3", str(BRIDGE), "--help"],
        cwd=str(ROOT),
        text=True,
    )
    assert "--ensure-soak" in help_text
    assert "Never prints the bearer" in help_text
    dumped = help_text.lower()
    assert "bearer token value" not in dumped


@pytest.mark.integration
def test_ensure_soak_isolated_one_daemon(tmp_path):
    import importlib.util
    import sys

    spec = importlib.util.spec_from_file_location("cursor_local_mcp", BRIDGE)
    assert spec and spec.loader
    bridge = importlib.util.module_from_spec(spec)
    sys.modules["cursor_local_mcp_3734"] = bridge
    spec.loader.exec_module(bridge)

    cmd = bridge.locate_symbotreed(ROOT)
    if cmd is None or cmd[0] == "cargo":
        pytest.skip("needs a built symbotreed")
    sock = tmp_path / "mcp.sock"
    token_file = tmp_path / "rpc-token"
    argv = [
        "--ensure-soak",
        "--socket",
        str(sock),
        "--token-file",
        str(token_file),
        "--workspace",
        str(ROOT),
    ]
    first_out = subprocess.check_output(
        ["python3", str(BRIDGE), *argv],
        cwd=str(ROOT),
        text=True,
    )
    first = json.loads(first_out)
    pid = first.get("pid")
    try:
        assert first["ok"] is True
        assert first["pack_context"] is True
        assert first["started"] is True
        assert isinstance(pid, int) and pid > 0
        inode = first["socket_inode"]
        assert isinstance(inode, int)
        assert "token" not in first
        assert "SYMBOTREE_RPC_TOKEN=" not in first_out

        probe = subprocess.check_output(
            [
                "python3",
                str(BRIDGE),
                "--probe",
                "--no-autostart",
                "--socket",
                str(sock),
                "--token-file",
                str(token_file),
                "--workspace",
                str(ROOT),
            ],
            cwd=str(ROOT),
            text=True,
        )
        probed = json.loads(probe)
        assert probed["ok"] is True
        assert probed["pack_context"] is True
        os.kill(pid, 0)

        second_out = subprocess.check_output(
            ["python3", str(BRIDGE), *argv],
            cwd=str(ROOT),
            text=True,
        )
        second = json.loads(second_out)
        assert second["ok"] is True
        assert second["pack_context"] is True
        assert second["started"] is False
        assert second["pid"] is None
        assert second["socket_inode"] == inode
        os.kill(pid, 0)
    finally:
        if isinstance(pid, int) and pid > 0:
            try:
                os.kill(pid, signal.SIGTERM)
            except ProcessLookupError:
                pid = None
            if pid is not None:
                for _ in range(25):
                    try:
                        os.kill(pid, 0)
                    except ProcessLookupError:
                        break
                    time.sleep(0.05)
                else:
                    try:
                        os.kill(pid, signal.SIGKILL)
                    except ProcessLookupError:
                        pass
