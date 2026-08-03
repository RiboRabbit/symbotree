"""Tests for the CTXPACK-1802/1902/2001/2002 LangGraph session-accounting node."""

from __future__ import annotations

import asyncio
from pathlib import Path

from symbotree_orchestrator import graph as graph_mod
from symbotree_orchestrator.catalog import repo_root_from
from symbotree_orchestrator.graph import session_accounting_validate_node
from symbotree_orchestrator.session_accounting import (
    BENCHMARK_FIXTURE_COUNT,
    DELIVERY_CHANNELS,
    FILE_REDUCTION_TARGET,
    MAX_BREAK_EVEN_TURN,
    PUBLIC_EDGE_TOOLS,
    SESSION_ACCOUNTING_CHUNKS,
    SESSION_REDUCTION_TARGET,
    SESSION_TASK_COUNT,
    check_cursor_config_contract,
    check_edge_and_catalog,
    check_prompt_pack_contract,
    check_real_repo_baseline,
    check_secret_hygiene,
    check_session_metrics,
    verify_session_accounting,
)


def test_session_accounting_node_also_covers_the_1902_economics():
    state = {
        "selected": {"id": "CTXPACK-1902"},
        "apply": False,
        "root": ".",
        "execution": {},
    }
    result = asyncio.run(session_accounting_validate_node(state))
    assert (
        "Skipped session accounting verification for CTXPACK-1902"
        in result["messages"][0]
    )


def test_session_accounting_node_noop_for_other_tickets():
    state = {
        "selected": {"id": "CTXPACK-1801"},
        "apply": True,
        "root": ".",
        "execution": {},
    }
    result = asyncio.run(session_accounting_validate_node(state))
    assert result == {}


def test_session_accounting_node_dry_run_skips():
    state = {
        "selected": {"id": "CTXPACK-1802"},
        "apply": False,
        "root": ".",
        "execution": {},
    }
    result = asyncio.run(session_accounting_validate_node(state))
    assert "Skipped session accounting" in result["messages"][0]


def test_session_accounting_node_apply(monkeypatch):
    async def fake_verify(_root: Path) -> dict:
        return {
            "ok": True,
            "skipped": False,
            "chunk_count": 5,
            "chunks": {},
            "ticket": "CTXPACK-1802",
            "session_reduction_ratio": 0.5188,
            "session_target": SESSION_REDUCTION_TARGET,
            "public_edge_allow_tools": "autonomy-edge",
            "widens_public_cloud_run": False,
            "requires_live_daemon": False,
            "catalog_epic": "CTXPACK-1800",
            "catalog_epic_complete": True,
            "catalog_next_open": None,
            "break_even_turn": 3,
            "first_turn_premium_tokens": 2149,
            "short_session_reduction_ratio": -0.355,
        }

    monkeypatch.setattr(graph_mod, "verify_session_accounting", fake_verify)
    state = {
        "selected": {"id": "CTXPACK-1802"},
        "apply": True,
        "root": ".",
        "execution": {"ok": True},
    }
    result = asyncio.run(session_accounting_validate_node(state))
    assert result["execution"]["session_accounting"]["ok"] is True
    assert "session accounting CTXPACK-1802" in result["messages"][0]
    assert "break_even_turn=3" in result["messages"][0]
    assert "epic=CTXPACK-1800" in result["messages"][0]
    assert "epic_complete=True" in result["messages"][0]
    assert "next_open=None" in result["messages"][0]


def test_cursor_config_contract_ok():
    root = repo_root_from(Path(__file__))
    result = check_cursor_config_contract(root)
    assert result["ok"] is True, result.get("missing")
    assert "symbotree-local" in result["servers"]
    assert "symbotree-cloud-run" in result["servers"]


def test_prompt_pack_contract_ok():
    root = repo_root_from(Path(__file__))
    result = check_prompt_pack_contract(root)
    assert result["ok"] is True, result.get("missing")


def test_session_metrics_meet_the_dod():
    root = repo_root_from(Path(__file__))
    result = check_session_metrics(root)
    assert result["ok"] is True, result.get("missing")
    assert result["session_reduction_ratio"] >= SESSION_REDUCTION_TARGET
    assert result["min_file_reduction_ratio"] >= FILE_REDUCTION_TARGET
    assert result["fixture_count"] == BENCHMARK_FIXTURE_COUNT
    assert result["task_count"] == SESSION_TASK_COUNT


def test_session_metrics_measure_the_ctxpack_1902_economics():
    root = repo_root_from(Path(__file__))
    result = check_session_metrics(root)
    assert result["ok"] is True, result.get("missing")
    required = result["required"]
    # The harness measures the crossover instead of describing it.
    assert required["harness_measures_economics"] is True
    assert required["harness_replays_short_session"] is True
    assert required["first_turn_premium_measured"] is True
    assert required["break_even_turn_measured"] is True
    assert required["break_even_turn_named"] is True
    assert required["cumulative_totals_reconcile"] is True
    assert required["short_session_arm_reported"] is True
    assert required["first_call_threshold_measured"] is True
    assert required["first_call_threshold_auditable"] is True
    # Packing starts behind and catches up early enough to justify default-on.
    assert result["first_turn_premium_tokens"] > 0
    assert 1 <= result["break_even_turn"] <= MAX_BREAK_EVEN_TURN
    assert result["cumulative_net_tokens_at_end"] > 0
    # The losing case is a measured row, not a caveat.
    assert result["short_session_reduction_ratio"] < 0.0
    assert result["first_call_break_even_raw_tokens"] > 0
    # The suite shape is frozen; this ticket added fields, not turns.
    assert required["task_count_frozen"] is True
    assert required["fixture_count_frozen"] is True
    assert required["three_billing_views"] is True
    # And the guidance actually reaches a client, as a carve-out from R2.
    assert required["rules_state_break_even"] is True
    assert required["rules_keep_r2_default"] is True
    assert required["prompt_pack_states_break_even"] is True
    assert required["prompt_pack_flags_the_anti_pattern"] is True
    assert required["doc_documents_economics"] is True


def test_real_repo_baseline_sits_beside_the_frozen_synthetic_suite():
    """CTXPACK-2002: an addition, defined by rule, ratcheted, and scoped."""
    root = repo_root_from(Path(__file__))
    result = check_real_repo_baseline(root)
    assert result["ok"] is True, result.get("missing")
    required = result["required"]

    # A second artifact, not a replacement.
    assert required["synthetic_suite_still_ten_fixtures"] is True
    assert required["synthetic_suite_still_twelve_turns"] is True
    assert required["no_corpus_file_from_the_frozen_suite"] is True
    assert result["replaces_synthetic_suite"] is False

    # Corpus by rule, with every exclusion justified inside the artifact.
    assert required["corpus_defined_by_rule"] is True
    assert required["exclusions_justified"] is True
    assert result["excluded_count"] > 0

    # Distribution rather than an aggregate, per language and overall.
    assert required["reports_the_distribution"] is True
    assert required["names_the_worst_files"] is True
    assert len(result["languages"]) > 1
    assert result["file_count"] >= 100

    # The headline: the first escalation and clamp counts on real code.
    assert required["records_escalation_counts"] is True
    assert required["records_clamp_count"] is True
    assert result["clamped_count"] == 0
    assert isinstance(result["escalated_count"], int)
    assert all(cutoff in {"60", "40"} for cutoff in result["escalation_cutoffs"])

    # Ratchet, not target.
    assert required["ratchet_assertion_exists"] is True
    assert required["ratchet_is_proven_to_fail"] is True
    assert required["existing_target_not_weakened"] is True
    assert required["fast_path_documented"] is True
    assert result["ratchet_tolerance"] > 0.0

    # Scope, stated where the numbers are quoted, and never as an upper bound.
    assert required["evidence_scope_in_artifact"] is True
    assert result["missing_scope_docs"] == []
    assert result["upper_bound_claims"] == []


def test_secret_hygiene_ok():
    root = repo_root_from(Path(__file__))
    result = check_secret_hygiene(root)
    assert result["ok"] is True, (result.get("missing"), result.get("secret_hits"))
    assert result["secret_hits"] == []
    assert result["allow_all_grants"] == []


def test_edge_invariants_and_catalog_closure():
    root = repo_root_from(Path(__file__))
    result = check_edge_and_catalog(root)
    assert result["ok"] is True, result.get("missing")
    assert result["edge_tools"] == sorted(PUBLIC_EDGE_TOOLS)
    assert "pack_context" not in result["edge_tools"]
    assert result["required"]["ctxpack_1804_implemented"] is True
    # CTXPACK-1800/1900/2000 are closed; CTXPACK-2100 is open with next_open
    # CTXPACK-2102 until 2102/2103 land. This node reports pending rather than
    # requiring an empty catalog.
    assert result["pending_ctxpack"] == ["CTXPACK-2102", "CTXPACK-2103"]
    assert result["next_open"] == "CTXPACK-2102"
    assert result["widens_public_cloud_run"] is False


def test_verify_session_accounting_ok():
    root = repo_root_from(Path(__file__))
    result = asyncio.run(verify_session_accounting(root))
    assert result["ok"] is True, result
    assert result["chunk_count"] == len(SESSION_ACCOUNTING_CHUNKS)
    assert result["ticket"] == "CTXPACK-1802"
    assert result["tool_name"] == "pack_context"
    assert result["mcp_surface_growth"] == "none"
    assert result["public_edge_allow_tools"] == "autonomy-edge"
    assert result["widens_public_cloud_run"] is False
    assert result["requires_live_daemon"] is False
    assert result["requires_gpu"] is False
    assert result["context_loss"] is False
    assert result["session_reduction_ratio"] >= SESSION_REDUCTION_TARGET
    assert result["catalog_epic"] == "CTXPACK-2100"
    assert result["catalog_epic_complete"] is False
    assert result["catalog_next_open"] == "CTXPACK-2102"
    # CTXPACK-2002: the real-code baseline is reported beside the synthetic one.
    assert result["real_repo_baseline_ok"] is True
    assert result["real_repo_file_count"] >= 100
    assert len(result["real_repo_languages"]) > 1
    assert result["real_repo_clamped_count"] == 0
    assert result["replaces_synthetic_suite"] is False
    # CTXPACK-2001: the rules premium is billed on its costliest delivery path.
    tokens = result["delivery_channel_tokens"]
    assert set(tokens) == set(DELIVERY_CHANNELS)
    assert result["packed_rules_tokens"] == max(tokens.values())
    assert result["billed_channel"] in DELIVERY_CHANNELS


def test_session_metrics_bill_every_delivery_channel():
    """CTXPACK-2001: one client's guidance is no longer the whole measurement."""
    root = repo_root_from(Path(__file__))
    result = check_session_metrics(root)
    assert result["ok"] is True, result.get("missing")
    required = result["required"]
    assert required["harness_bills_every_delivery_channel"] is True
    assert required["delivery_channels_measured"] is True
    assert required["packed_rules_tokens_is_channel_max"] is True
    assert required["billed_channel_named"] is True
    # A rule that quotes a measured number must quote the measured number.
    assert required["rules_quote_the_measured_break_even"] is True
    assert required["doc_documents_delivery_channels"] is True
    tokens = result["delivery_channel_tokens"]
    assert set(tokens) == set(DELIVERY_CHANNELS)
    assert all(isinstance(count, int) and count > 0 for count in tokens.values())
    assert result["packed_rules_tokens"] == max(tokens.values())
