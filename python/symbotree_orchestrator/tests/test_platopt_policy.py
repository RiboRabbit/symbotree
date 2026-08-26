"""PLATOPT-3205 blast-radius policy governor tests."""

from __future__ import annotations

from pathlib import Path

import pytest

from symbotree_orchestrator.catalog import load_catalog, repo_root_from
from symbotree_orchestrator.platopt_policy import (
    POLICY_REL,
    assert_apply_in_policy,
    check_policy_artifact,
    evaluate_apply,
    extract_fs_identity_from_mcp_reply,
    load_platopt_policy,
    record_fs_identity_evidence,
    run_closed_loop_preflight,
)


def _root() -> Path:
    return repo_root_from(Path(__file__))


def test_policy_artifact_committed_and_valid():
    root = _root()
    assert (root / POLICY_REL).is_file()
    check = check_policy_artifact(root)
    assert check["ok"] is True, check
    assert check["l5_auto_merge"] is False
    assert "force_push_main" in check["hard_denies"]
    assert "public_edge_widen" in check["hard_denies"]
    assert "stream_302_reopen" in check["hard_denies"]
    assert "allow_tools_all_on_public_edge" in check["hard_denies"]


def test_load_policy_includes_3201_components():
    policy = load_platopt_policy(_root())
    comps = set(policy["allowed_components"])
    for required in (
        "core",
        "parser",
        "cache",
        "stream",
        "engine",
        "decoder",
        "daemon",
        "cli",
        "instrument",
        "sast",
        "bootstrap",
        "quant",
        "orchestrator",
    ):
        assert required in comps


def test_in_policy_apply_allowed():
    root = _root()
    policy = load_platopt_policy(root)
    result = evaluate_apply(
        policy,
        files=["crates/symbotree-parser/src/lib.rs"],
        intents=["intent-1"],
        components=["parser"],
        classification="bug_fix",
        force_push_main=False,
        fs_identity="local",
    )
    assert result["allowed"] is True, result
    assert result["reasons"] == []
    assert result["fs_identity"] == "local"


def test_refuse_over_file_cap():
    policy = load_platopt_policy(_root())
    max_files = int(policy["blast_radius"]["max_files_per_apply"])
    files = [f"crates/symbotree-parser/src/f{i}.rs" for i in range(max_files + 1)]
    result = evaluate_apply(
        policy,
        files=files,
        intents=["i1"],
        components=["parser"],
        classification="bug_fix",
        fs_identity="local",
    )
    assert result["allowed"] is False
    assert any(r.startswith("max_files_per_apply:") for r in result["reasons"])


def test_refuse_over_intent_cap():
    policy = load_platopt_policy(_root())
    max_intents = int(policy["blast_radius"]["max_intents_per_apply"])
    result = evaluate_apply(
        policy,
        files=["crates/symbotree-engine/src/lib.rs"],
        intents=[f"intent-{i}" for i in range(max_intents + 1)],
        components=["engine"],
        classification="performance_optimize",
        fs_identity="local",
    )
    assert result["allowed"] is False
    assert any(r.startswith("max_intents_per_apply:") for r in result["reasons"])


def test_refuse_denied_component():
    policy = load_platopt_policy(_root())
    result = evaluate_apply(
        policy,
        files=["third_party/evil/src/lib.rs"],
        intents=["i1"],
        components=["not-a-first-party-crate"],
        classification="bug_fix",
        fs_identity="local",
    )
    assert result["allowed"] is False
    assert "denied_component:not-a-first-party-crate" in result["reasons"]


def test_refuse_edge_widen_and_allow_tools_all():
    policy = load_platopt_policy(_root())
    widen = evaluate_apply(
        policy,
        files=["crates/symbotree-daemon/src/rpc.rs"],
        intents=["i1"],
        components=["daemon"],
        classification="bug_fix",
        public_edge_widen=True,
        fs_identity="local",
    )
    assert widen["allowed"] is False
    assert "hard_deny:public_edge_widen" in widen["reasons"]

    allow_all = evaluate_apply(
        policy,
        files=["crates/symbotree-daemon/src/rpc.rs"],
        intents=["i1"],
        components=["daemon"],
        classification="bug_fix",
        allow_tools_all_on_public_edge=True,
        fs_identity="local",
    )
    assert allow_all["allowed"] is False
    assert "hard_deny:allow_tools_all_on_public_edge" in allow_all["reasons"]


def test_refuse_force_push_and_stream_reopen():
    policy = load_platopt_policy(_root())
    force = evaluate_apply(
        policy,
        files=["crates/symbotree-bootstrap/src/closed_loop.rs"],
        intents=["i1"],
        components=["bootstrap"],
        classification="bug_fix",
        force_push_main=True,
        fs_identity="local",
    )
    assert force["allowed"] is False
    assert "hard_deny:force_push_main" in force["reasons"]

    stream = evaluate_apply(
        policy,
        files=["crates/symbotree-stream/src/serialize.rs"],
        intents=["i1"],
        components=["stream"],
        classification="performance_optimize",
        reopen_stream_302=True,
        fs_identity="local",
    )
    assert stream["allowed"] is False
    assert "hard_deny:stream_302_reopen" in stream["reasons"]

    schema = evaluate_apply(
        policy,
        files=["crates/symbotree-stream/src/serialize.rs"],
        intents=["i1"],
        components=["stream"],
        classification="bug_fix",
        pack_context_schema_reopen=True,
        fs_identity="local",
    )
    assert schema["allowed"] is False
    assert "hard_deny:pack_context_schema_reopen" in schema["reasons"]


def test_refuse_path_deny_allowlist_and_rank():
    policy = load_platopt_policy(_root())
    allowlist = evaluate_apply(
        policy,
        files=["crates/symbotree-daemon/src/allowlist.rs"],
        intents=["i1"],
        components=["daemon"],
        classification="bug_fix",
        fs_identity="local",
    )
    assert allowlist["allowed"] is False
    assert any(r.startswith("path_deny_prefix:") for r in allowlist["reasons"])

    rank = evaluate_apply(
        policy,
        files=["crates/symbotree-stream/src/rank.rs"],
        intents=["i1"],
        components=["stream"],
        classification="performance_optimize",
        fs_identity="local",
    )
    assert rank["allowed"] is False


def test_refuse_architectural_debt_apply_and_l5():
    policy = load_platopt_policy(_root())
    debt = evaluate_apply(
        policy,
        files=["crates/symbotree-core/src/lib.rs"],
        intents=["i1"],
        components=["core"],
        classification="architectural_debt",
        fs_identity="local",
    )
    assert debt["allowed"] is False
    assert "classification_not_applyable:architectural_debt" in debt["reasons"]

    l5 = evaluate_apply(
        policy,
        files=["crates/symbotree-core/src/lib.rs"],
        intents=["i1"],
        components=["core"],
        classification="bug_fix",
        l5_auto_merge=True,
        fs_identity="local",
    )
    assert l5["allowed"] is False
    assert "hard_deny:l5_unattended_merge" in l5["reasons"]


def test_assert_apply_raises_on_refuse():
    root = _root()
    with pytest.raises(PermissionError, match="refused"):
        assert_apply_in_policy(
            root,
            files=["crates/symbotree-parser/src/lib.rs"],
            intents=["i1"],
            components=["parser"],
            classification="bug_fix",
            force_push_main=True,
            fs_identity="local",
        )


def test_run_closed_loop_preflight_ok():
    result = run_closed_loop_preflight(
        _root(),
        files=["crates/symbotree-instrument/src/lib.rs"],
        intents=["i1"],
        components=["instrument"],
        classification="bug_fix",
        fs_identity="local",
    )
    assert result["allowed"] is True, result


def test_cloud_1610_refuse_plane_split_and_missing():
    """CLOUD-1610: refuse apply when identity is plane_split or missing."""
    policy = load_platopt_policy(_root())
    split = evaluate_apply(
        policy,
        files=["crates/symbotree-parser/src/lib.rs"],
        intents=["i1"],
        components=["parser"],
        classification="bug_fix",
        fs_identity="plane_split",
    )
    assert split["allowed"] is False
    assert "hard_deny:fs_identity_plane_split_apply" in split["reasons"]

    missing = evaluate_apply(
        policy,
        files=["crates/symbotree-parser/src/lib.rs"],
        intents=["i1"],
        components=["parser"],
        classification="bug_fix",
    )
    assert missing["allowed"] is False
    assert "hard_deny:fs_identity_missing_apply" in missing["reasons"]

    session_ok = evaluate_apply(
        policy,
        files=["crates/symbotree-parser/src/lib.rs"],
        intents=["i1"],
        components=["parser"],
        classification="bug_fix",
        fs_identity="session",
    )
    assert session_ok["allowed"] is True, session_ok

    # Remote plane + committed fixtures may opt out of local-bytes requirement.
    remote_ok = evaluate_apply(
        policy,
        files=["crates/symbotree-parser/src/lib.rs"],
        intents=["i1"],
        components=["parser"],
        classification="bug_fix",
        fs_identity="plane_split",
        requires_local_or_session_bytes=False,
    )
    assert remote_ok["allowed"] is True, remote_ok


def test_cloud_1610_mcp_reply_and_evidence_recording():
    policy = load_platopt_policy(_root())
    reply = {
        "ok": True,
        "fs_identity": "local",
        "plane_root_redacted": "…/workspace",
        "agent_workspace_redacted": "…/workspace",
        "fs_identity_detection": "env_override",
    }
    extracted = extract_fs_identity_from_mcp_reply(reply)
    assert extracted["fs_identity"] == "local"
    assert extracted["plane_root_redacted"] == "…/workspace"

    via_reply = evaluate_apply(
        policy,
        files=["crates/symbotree-parser/src/lib.rs"],
        intents=["i1"],
        components=["parser"],
        classification="bug_fix",
        mcp_reply=reply,
    )
    assert via_reply["allowed"] is True, via_reply
    assert via_reply["fs_identity"] == "local"

    evidence = record_fs_identity_evidence({"ticket": "CLOUD-1610"}, mcp_reply=reply)
    assert evidence["fs_identity"]["fs_identity"] == "local"
    assert evidence["fs_identity"]["missing"] is False
    assert evidence["plane_root_redacted"] == "…/workspace"

    split_reply = {"ok": True, "fs_identity": "plane_split", "plane_root_redacted": "…/plane/root"}
    split_ev = record_fs_identity_evidence({}, mcp_reply=split_reply)
    assert split_ev["fs_identity"]["fs_identity"] == "plane_split"
    preflight = run_closed_loop_preflight(
        _root(),
        files=["crates/symbotree-parser/src/lib.rs"],
        intents=["i1"],
        components=["parser"],
        classification="bug_fix",
        mcp_reply=split_reply,
    )
    assert preflight["allowed"] is False
    assert "hard_deny:fs_identity_plane_split_apply" in preflight["reasons"]


def test_policy_artifact_includes_fs_identity_gate():
    check = check_policy_artifact(_root())
    assert check["ok"] is True, check
    assert check["fs_identity"]["ok"] is True
    assert "local" in check["fs_identity"]["allowed_for_local_bytes_apply"]
    assert "fs_identity_plane_split_apply" in check["hard_denies"]
    assert "fs_identity_missing_apply" in check["hard_denies"]


def test_catalog_phase25_closed_after_3206():
    """After 3206 is implemented, Phase 25 next_open is None; epic Complete."""
    catalog = load_catalog()
    assert catalog.get("PLATOPT-3205").status == "implemented"
    assert catalog.get("PLATOPT-3205").is_done is True
    assert catalog.get("PLATOPT-3206").status == "implemented"
    assert catalog.get("PLATOPT-3206").is_done is True
    assert catalog.next_open(25) is None
    nxt = catalog.next_open()
    from symbotree_orchestrator.catalog import is_allowed_successor_next_open

    assert is_allowed_successor_next_open(None if nxt is None else nxt.id)
    # Phase 26 sticky-host remains closed; do not reopen.
    assert catalog.next_open(26) is None
