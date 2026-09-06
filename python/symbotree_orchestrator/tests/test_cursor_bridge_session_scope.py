"""CTXPACK-1804: the stdio bridges scope `pack_context` to their own session.

`pack_context` sends the static STREAM-304 schema prefix once per `session_id`
and only references it afterwards, so two clients sharing one daemon must not
share a scope — the second would be told to cite a schema it never received.
The daemon cannot tell its callers apart (one stateless request per call), so
the bridges default the id per process.

These are pure argument-shaping tests: no daemon, no socket, no network.
"""

from __future__ import annotations

import importlib.util
import json
import sys
from pathlib import Path
from types import ModuleType

from symbotree_orchestrator.catalog import repo_root_from

ROOT = repo_root_from(Path(__file__))


def _load_bridge(name: str) -> ModuleType:
    """Import a `scripts/` bridge by path (they ship as standalone scripts)."""
    path = ROOT / "scripts" / f"{name}.py"
    spec = importlib.util.spec_from_file_location(name, path)
    assert spec and spec.loader, f"cannot load {path}"
    module = importlib.util.module_from_spec(spec)
    sys.modules[name] = module
    spec.loader.exec_module(module)
    return module


LOCAL = _load_bridge("cursor_local_mcp")
REMOTE = _load_bridge("cursor_remote_mcp")
BRIDGES = (LOCAL, REMOTE)


def test_pack_context_calls_get_this_bridges_session_scope():
    for bridge in BRIDGES:
        params = {"name": "pack_context", "arguments": {"path": "a.py", "mode": "comprehend"}}
        scoped = bridge.scope_pack_session("tools/call", params, "scope-1")
        assert scoped["arguments"]["session_id"] == "scope-1"
        # Other arguments survive, and the caller's dict is not mutated.
        assert scoped["arguments"]["path"] == "a.py"
        assert "session_id" not in params["arguments"]


def test_a_caller_supplied_session_id_always_wins():
    for bridge in BRIDGES:
        params = {
            "name": "pack_context",
            "arguments": {"path": "a.py", "session_id": "host-chat-7"},
        }
        scoped = bridge.scope_pack_session("tools/call", params, "scope-1")
        assert scoped["arguments"]["session_id"] == "host-chat-7"


def test_blank_session_ids_are_treated_as_absent():
    for bridge in BRIDGES:
        for blank in ("", "   "):
            params = {"name": "pack_context", "arguments": {"session_id": blank}}
            scoped = bridge.scope_pack_session("tools/call", params, "scope-1")
            assert scoped["arguments"]["session_id"] == "scope-1"


def test_alias_method_form_is_scoped_too():
    for bridge in BRIDGES:
        scoped = bridge.scope_pack_session("pack_context", {"path": "a.py"}, "scope-1")
        assert scoped["session_id"] == "scope-1"


def test_other_tools_are_passed_through_untouched():
    for bridge in BRIDGES:
        for method, params in (
            ("tools/call", {"name": "query_ast_node", "arguments": {"path": "a.py"}}),
            ("tools/list", {}),
            ("initialize", {}),
            ("query_ast_node", {"path": "a.py"}),
        ):
            assert bridge.scope_pack_session(method, params, "scope-1") == params


def test_missing_or_malformed_arguments_do_not_crash():
    for bridge in BRIDGES:
        assert bridge.scope_pack_session("tools/call", {"name": "pack_context"}, "s")[
            "arguments"
        ] == {"session_id": "s"}
        # A non-object `arguments` is replaced rather than indexed into.
        scoped = bridge.scope_pack_session(
            "tools/call", {"name": "pack_context", "arguments": "nope"}, "s"
        )
        assert scoped["arguments"] == {"session_id": "s"}


def test_each_bridge_process_gets_a_distinct_scope():
    for bridge in BRIDGES:
        ids = {bridge.default_session_id() for _ in range(50)}
        assert len(ids) == 50, "session scopes must not collide across processes"
        assert all(i.startswith(bridge.SESSION_ID_PREFIX + "-") for i in ids)


def test_scopes_carry_no_secret_material():
    # The scope is echoed back by the daemon and lands in transcripts, so it
    # must be an opaque id, never a token or a path.
    for bridge in BRIDGES:
        scope = bridge.default_session_id()
        assert "/" not in scope and len(scope) <= 40


def test_token_candidates_prefer_env_then_file_then_cursor_env(tmp_path, monkeypatch):
    monkeypatch.delenv("SYMBOTREE_RPC_TOKEN", raising=False)
    token_file = tmp_path / "rpc-token"
    token_file.write_text("file-token\n", encoding="utf-8")
    env_bearer = tmp_path / "mcp.bearer"
    env_bearer.write_text("cursor-env-token\n", encoding="utf-8")
    monkeypatch.setattr(LOCAL, "cursor_env_token_files", lambda: [env_bearer])
    assert LOCAL.token_candidates(token_file) == ["file-token", "cursor-env-token"]
    monkeypatch.setenv("SYMBOTREE_RPC_TOKEN", "env-token")
    assert LOCAL.token_candidates(token_file) == [
        "env-token",
        "file-token",
        "cursor-env-token",
    ]


def test_probe_missing_socket_is_fail_closed(tmp_path, capsys):
    missing = tmp_path / "no.sock"
    token_file = tmp_path / "rpc-token"
    rc = LOCAL.main(
        [
            "--probe",
            "--socket",
            str(missing),
            "--token-file",
            str(token_file),
            "--workspace",
            str(ROOT),
        ]
    )
    assert rc == 2
    report = json.loads(capsys.readouterr().out)
    assert report["ok"] is False
    assert report["pack_context"] is False
    assert report["error"] == "no_socket"
    assert "token" not in json.dumps(report).lower()


def test_fluency_3722_print_config_ritual_on_every_client():
    """AGENT-3722 Phase 2: compile-first ritual travels with --print-config."""
    root = ROOT
    for client in LOCAL.CONFIG_CLIENTS:
        raw = LOCAL.config_snippet(root, client)
        parsed = json.loads(raw)
        ritual = parsed["fluency_ritual"]
        assert ritual["name"] == "Fluency"
        assert ritual["role"] == "compiler_colleague"
        assert ritual["mcp_tools_new"] == 0
        assert any("symbotree-mission-compiler" in step for step in ritual["compile_first"])
        assert "--last-reply" in ritual["after_each_reply"]
        assert ritual["card"].endswith("AGENT-3722-agent-affinity-card.md")
        assert "persona playbooks" in ritual["refuse"]
        assert "persona decision councils" in ritual["refuse"]
        assert "widening public autonomy-edge allowlists" in ritual["refuse"]
        assert ritual["self_evolve"][0].startswith("lexicon product-ask")
        assert any("ponytail" in step for step in ritual["self_evolve"])
        assert "SYMBOTREE_RPC_TOKEN=" not in raw
        assert "SYMBOTREE_ALLOW_TOOLS=all" not in raw
        dumped = json.dumps(ritual).lower()
        for banned in ("act as claude", "act as devin", "you are chatgpt"):
            assert banned not in dumped

    cursor = json.loads(LOCAL.config_snippet(root, "cursor"))
    entry = cursor["mcpServers"]["symbotree-local"]
    assert entry["command"] in ("python3", "python")
    assert any("${workspaceFolder}" in str(a) for a in entry["args"])
    assert "fluency_ritual" not in entry

    gemini = json.loads(LOCAL.config_snippet(root, "gemini"))["mcpServers"]["symbotree-local"]
    assert "type" not in gemini
    assert all("${workspaceFolder}" not in str(a) for a in gemini["args"])

    claude = json.loads(LOCAL.config_snippet(root, "claude"))["mcpServers"]["symbotree-local"]
    assert claude["type"] == "stdio"

    generic = json.loads(LOCAL.config_snippet(root, "generic"))
    assert generic["transport"] == "stdio"
    assert "fluency_ritual" in generic
