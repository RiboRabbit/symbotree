"""Tests for the CTXPACK-1801/1803/1901/2001 LangGraph `pack_context` node."""

from __future__ import annotations

import asyncio
from pathlib import Path

from symbotree_orchestrator import graph as graph_mod
from symbotree_orchestrator.catalog import repo_root_from
from symbotree_orchestrator.graph import pack_context_validate_node
from symbotree_orchestrator.pack_context_validate import (
    BENCHMARK_FIXTURE_COUNT,
    CONFIG_CLIENTS,
    DELIVERY_CHANNELS,
    FILES_PER_LANGUAGE,
    PACK_CONTEXT_CHUNKS,
    PRE_CTXPACK_1801_EDGE_TOOLS,
    TYPESCRIPT_STREAM_KINDS,
    check_catalog_status,
    check_dispatch_and_budget_clamp,
    check_edge_invariant,
    check_edit_mode_resolution,
    check_heal_path_install_planner,
    check_heal_path_root_child_install,
    check_heal_path_surgery_install,
    check_language_coverage,
    check_multi_client_delivery,
    check_pack_path_dense_pagerank,
    check_secret_hygiene,
    check_tool_catalog_contract,
    verify_pack_context,
)


def test_pack_context_validate_node_noop_for_other_tickets():
    state = {
        "selected": {"id": "CTXPACK-1802"},
        "apply": True,
        "root": ".",
        "execution": {},
    }
    result = asyncio.run(pack_context_validate_node(state))
    assert result == {}


def test_pack_context_validate_node_dry_run_skips():
    state = {
        "selected": {"id": "CTXPACK-1801"},
        "apply": False,
        "root": ".",
        "execution": {},
    }
    result = asyncio.run(pack_context_validate_node(state))
    assert "Skipped pack_context" in result["messages"][0]


def test_pack_context_validate_node_also_covers_the_1803_bug_fix():
    state = {
        "selected": {"id": "CTXPACK-1803"},
        "apply": False,
        "root": ".",
        "execution": {},
    }
    result = asyncio.run(pack_context_validate_node(state))
    assert "Skipped pack_context verification for CTXPACK-1803" in result["messages"][0]


def test_pack_context_validate_node_apply(monkeypatch):
    async def fake_verify(_root: Path) -> dict:
        return {
            "ok": True,
            "skipped": False,
            "chunk_count": 5,
            "chunks": {},
            "ticket": "CTXPACK-1801",
            "tool_name": "pack_context",
            "public_edge_allow_tools": "autonomy-edge",
            "widens_public_cloud_run": False,
            "requires_live_daemon": False,
            "catalog_next_open": "CTXPACK-1802",
        }

    monkeypatch.setattr(graph_mod, "verify_pack_context", fake_verify)
    state = {
        "selected": {"id": "CTXPACK-1801"},
        "apply": True,
        "root": ".",
        "execution": {"ok": True},
    }
    result = asyncio.run(pack_context_validate_node(state))
    assert result["execution"]["pack_context"]["ok"] is True
    assert "pack_context CTXPACK-1801" in result["messages"][0]
    assert "next_open=CTXPACK-1802" in result["messages"][0]


def test_tool_catalog_contract_ok():
    root = repo_root_from(Path(__file__))
    result = check_tool_catalog_contract(root)
    assert result["ok"] is True, (result.get("missing"), result.get("secret_hits"))


def test_dispatch_and_budget_clamp_ok():
    root = repo_root_from(Path(__file__))
    result = check_dispatch_and_budget_clamp(root)
    assert result["ok"] is True, (result.get("missing"), result.get("secret_hits"))
    required = result["required"]
    # CTXPACK-1903: no reply may be built to outgrow the clamp, and a bounded
    # one has to say what it is not showing plus how to narrow.
    assert required["index_reply_bounded"] is True
    assert required["hash_matches_bounded"] is True
    assert required["bounded_replies_report_totals"] is True
    assert required["bounded_replies_name_the_narrowing"] is True
    assert required["budget_fit_test_present"] is True
    assert required["complete_reply_test_present"] is True
    # CTXPACK-1904: comprehend applies rule R4b's own remedy, at the cutoffs the
    # rule names, and only announces it when it happened.
    assert required["threshold_fallbacks_match_r4b"] is True
    assert required["escalates_on_context_loss"] is True
    assert required["escalation_is_reported"] is True
    assert required["escalation_only_when_it_happened"] is True
    assert required["escalation_test_present"] is True
    # CTXPACK-1905: the same defect class in run_sast_scan, bounded in both
    # directions without changing the verdict, plus the dispatch-point guard.
    assert required["scan_results_bounded"] is True
    assert required["scan_node_ids_bounded"] is True
    assert required["scan_aggregates_cover_every_path"] is True
    assert required["scan_truncation_reported"] is True
    assert required["scan_budget_test_present"] is True
    assert required["dispatch_point_guard_present"] is True


def test_edit_mode_resolution_contract_ok():
    root = repo_root_from(Path(__file__))
    result = check_edit_mode_resolution(root)
    assert result["ok"] is True, result.get("missing")
    required = result["required"]
    # CTXPACK-1803: no first-match resolution, disambiguators on the one
    # existing schema, refusal instead of substitution, echoed identity.
    assert required["resolves_over_match_set"] is True
    assert required["no_first_match_resolution"] is True
    assert required["refuses_ambiguous_hash"] is True
    assert required["refusal_lists_candidates"] is True
    assert required["schema_offers_node_id"] is True
    assert required["echoes_hash_match_count"] is True
    # Untouched CTXPACK-1801 guarantees and the delivery follow-through.
    assert required["refuses_whole_file_edit"] is True
    assert required["masking_retained"] is True
    assert required["rules_pass_node_id"] is True
    assert required["prompt_pack_passes_node_id"] is True
    assert result["adds_mcp_tool"] is False
    assert result["changes_cache_hashing"] is False


def test_language_coverage_includes_typescript_and_tsx():
    root = repo_root_from(Path(__file__))
    result = check_language_coverage(root)
    assert result["ok"] is True, result.get("missing")
    required = result["required"]
    # CTXPACK-1901: both grammars reach Language, and .tsx stays distinct.
    assert required["typescript_grammar_wired"] is True
    assert required["tsx_grammar_wired"] is True
    assert required["typescript_variant"] is True
    assert required["tsx_variant"] is True
    assert required["from_path_extensions"] is True
    # No catch-all may silently degrade a language.
    assert required["cached_language_round_trip"] is True
    assert required["asg_symbol_kinds"] is True
    # Type shape survives thresholding, scoped to the TS grammars.
    assert required["typescript_kinds_classified"] is True
    assert result["unclassified_kinds"] == []
    assert len(TYPESCRIPT_STREAM_KINDS) >= 8
    assert required["type_contracts_anchored"] is True
    assert required["anchors_scoped_to_typescript"] is True
    # Corpus carries both variants; the STREAM-304 suite stays frozen.
    assert result["corpus_counts"] == {
        "typescript": FILES_PER_LANGUAGE,
        "tsx": FILES_PER_LANGUAGE,
    }
    assert result["benchmark_fixture_count"] == BENCHMARK_FIXTURE_COUNT
    assert required["no_typescript_benchmark_fixture"] is True
    assert result["expands_benchmark_suite"] is False
    assert result["requires_live_daemon"] is False


def test_secret_hygiene_ok():
    root = repo_root_from(Path(__file__))
    result = check_secret_hygiene(root)
    assert result["ok"] is True, (result.get("missing"), result.get("secret_hits"))


def test_edge_invariant_unchanged():
    root = repo_root_from(Path(__file__))
    result = check_edge_invariant(root)
    assert result["ok"] is True, result.get("missing")
    assert result["required"]["edge_tool_list_unchanged"] is True
    assert result["widens_public_cloud_run"] is False
    assert len(PRE_CTXPACK_1801_EDGE_TOOLS) == 8


def test_catalog_status_marks_1801_implemented_and_tracks_next_open():
    root = repo_root_from(Path(__file__))
    result = check_catalog_status(root)
    assert result["ok"] is True, result.get("missing")
    assert result["required"]["ctxpack_1801_implemented"] is True
    assert result["required"]["ctxpack_1802_present"] is True
    assert result["required"]["ctxpack_1803_implemented"] is True
    assert result["required"]["ctxpack_1804_implemented"] is True
    # CTXPACK-1800 closed with CTXPACK-1804, CTXPACK-1900 with CTXPACK-1905,
    # CTXPACK-2100 / 2200 / 2300 complete.
    assert result["required"]["ctxpack_1900_epic_present"] is True
    assert result["required"]["ctxpack_1901_implemented"] is True
    assert result["required"]["ctxpack_1905_implemented"] is True
    assert result["required"]["ctxpack_2000_epic_present"] is True
    assert result["required"]["ctxpack_2001_implemented"] is True
    assert result["required"]["ctxpack_2002_implemented"] is True
    assert result["required"]["ctxpack_2003_implemented"] is True
    assert result["required"]["ctxpack_2100_epic_present"] is True
    assert result["required"]["ctxpack_2101_implemented"] is True
    assert result["required"]["ctxpack_2102_implemented"] is True
    assert result["required"]["ctxpack_2103_implemented"] is True
    assert result["required"]["ctxpack_2200_epic_present"] is True
    assert result["required"]["ctxpack_2201_implemented"] is True
    assert result["required"]["ctxpack_2202_implemented"] is True
    assert result["required"]["ctxpack_2203_implemented"] is True
    assert result["required"]["ctxpack_2300_epic_present"] is True
    assert result["required"]["ctxpack_2301_present"] is True
    assert result["required"]["ctxpack_2302_present"] is True
    assert result["required"]["ctxpack_2303_present"] is True
    assert result["required"]["ctxpack_2400_epic_present"] is True
    assert result["required"]["ctxpack_2401_present"] is True
    assert result["required"]["ctxpack_2401_implemented"] is True
    assert result["required"]["ctxpack_2402_present"] is True
    assert result["required"]["ctxpack_2402_implemented"] is True
    assert result["required"]["ctxpack_2403_present"] is True
    assert result["required"]["ctxpack_2403_implemented"] is True
    assert result["required"]["ctxpack_2500_epic_present"] is True
    assert result["required"]["ctxpack_2501_present"] is True
    assert result["required"]["ctxpack_2501_implemented"] is True
    assert result["required"]["ctxpack_2502_present"] is True
    assert result["required"]["ctxpack_2502_implemented"] is True
    assert result["required"]["ctxpack_2503_present"] is True
    assert result["required"]["ctxpack_2503_implemented"] is True
    assert result["required"]["ctxpack_2600_epic_present"] is True
    assert result["required"]["ctxpack_2601_present"] is True
    assert result["required"]["ctxpack_2601_implemented"] is True
    assert result["required"]["ctxpack_2602_present"] is True
    assert result["required"]["ctxpack_2602_implemented"] is True
    assert result["required"]["ctxpack_2603_present"] is True
    assert result["epic"] == "CTXPACK-2600"
    assert result["closed_epic"] == "CTXPACK-2500"
    assert result["next_open"] == "CTXPACK-2603"
    assert result["epic_complete"] is False


def test_pack_path_dense_pagerank_phase_c_freeze_landed():
    """CTXPACK-2303 landed: design + dense impl + freeze hold all hard."""
    root = repo_root_from(Path(__file__))
    result = check_pack_path_dense_pagerank(root)
    assert result["ok"] is True, result.get("missing")
    assert result["required"]["epic_doc_present"] is True
    assert result["required"]["ticket_docs_present"] is True
    assert result["required"]["phase21_catalog_present"] is True
    assert result["required"]["hashmap_pagerank_until_2302"] is True
    assert result["required"]["stream_302_pins_present"] is True
    assert result["required"]["ctxpack_2400_parked"] is True
    assert result["required"]["design_spike_landed"] is True
    assert result["required"]["dense_pagerank_implemented"] is True
    assert result["required"]["freeze_suite_dense_hold"] is True
    assert result["status_2301"] == "implemented"
    assert result["status_2302"] == "implemented"
    assert result["status_2303"] == "implemented"
    assert result["soft"] == []
    assert result["ctxpack_2301_ok"] is True
    assert result["ctxpack_2302_ok"] is True
    assert result["ctxpack_2303_ok"] is True


def test_heal_path_surgery_install_2403_landed():
    """CTXPACK-2403 landed: design + surgical commit + freeze hold all hard."""
    root = repo_root_from(Path(__file__))
    result = check_heal_path_surgery_install(root)
    assert result["ok"] is True, result.get("missing")
    assert result["required"]["epic_doc_present"] is True
    assert result["required"]["ticket_docs_present"] is True
    assert result["required"]["phase22_catalog_present"] is True
    assert result["required"]["install_subtree_primitive_present"] is True
    assert result["required"]["commit_still_upserts_until_2402"] is True
    assert result["required"]["design_spike_landed"] is True
    assert result["required"]["surgical_commit_implemented"] is True
    assert result["required"]["freeze_suite_surgery_hold"] is True
    assert result["status_2401"] == "implemented"
    assert result["status_2402"] == "implemented"
    assert result["status_2403"] == "implemented"
    assert result["soft"] == []
    assert result["ctxpack_2401_ok"] is True
    assert result["ctxpack_2402_ok"] is True
    assert result["ctxpack_2403_ok"] is True


def test_heal_path_root_child_install_2602_landed():
    """CTXPACK-2602 landed: design + L3d/L3e impl hard; freeze soft."""
    root = repo_root_from(Path(__file__))
    result = check_heal_path_root_child_install(root)
    assert result["ok"] is True, result.get("missing")
    assert result["required"]["epic_doc_present"] is True
    assert result["required"]["ticket_docs_present"] is True
    assert result["required"]["phase24_catalog_present"] is True
    assert result["required"]["design_spike_landed"] is True
    assert result["required"]["planner_implemented"] is True
    assert result["required"]["no_naive_root_install_as_dod"] is True
    assert result["status_2601"] == "implemented"
    assert result["status_2602"] == "implemented"
    assert result["status_2603"] == "pending"
    assert result["ctxpack_2601_ok"] is True
    assert result["ctxpack_2602_ok"] is True
    assert result["ctxpack_2603_ok"] is False
    assert "design_spike_landed" not in result["soft"]
    assert "planner_implemented" not in result["soft"]
    assert "freeze_suite_root_child_hold" in result["soft"]


def test_heal_path_install_planner_2503_landed():
    """CTXPACK-2503 landed: design + planner + freeze hold all hard."""
    root = repo_root_from(Path(__file__))
    result = check_heal_path_install_planner(root)
    assert result["ok"] is True, result.get("missing")
    assert result["required"]["epic_doc_present"] is True
    assert result["required"]["ticket_docs_present"] is True
    assert result["required"]["phase23_catalog_present"] is True
    assert result["required"]["design_spike_landed"] is True
    assert result["required"]["planner_implemented"] is True
    assert result["required"]["freeze_suite_planner_hold"] is True
    assert result["status_2501"] == "implemented"
    assert result["status_2502"] == "implemented"
    assert result["status_2503"] == "implemented"
    assert result["soft"] == []
    assert result["ctxpack_2501_ok"] is True
    assert result["ctxpack_2502_ok"] is True
    assert result["ctxpack_2503_ok"] is True


def test_heal_path_install_planner_2502_landed():
    """CTXPACK-2502 artifacts remain; superseded once 2503 lands.

    Prefer test_heal_path_install_planner_2503_landed for current closeout.
    """
    root = repo_root_from(Path(__file__))
    result = check_heal_path_install_planner(root)
    assert result["ok"] is True, result.get("missing")
    assert result["required"]["epic_doc_present"] is True
    assert result["required"]["ticket_docs_present"] is True
    assert result["required"]["phase23_catalog_present"] is True
    assert result["required"]["design_spike_landed"] is True
    assert result["required"]["planner_implemented"] is True
    assert result["status_2501"] == "implemented"
    assert result["status_2502"] == "implemented"
    if result["status_2503"] == "implemented":
        assert result["required"]["freeze_suite_planner_hold"] is True
        assert result["ctxpack_2503_ok"] is True
        assert result["soft"] == []
    else:
        assert result["required"]["freeze_suite_planner_hold"] is False
        assert "freeze_suite_planner_hold" in result["soft"]
        assert result["ctxpack_2503_ok"] is False
    assert "planner_implemented" not in result["soft"]
    assert result["ctxpack_2501_ok"] is True
    assert result["ctxpack_2502_ok"] is True


def test_heal_path_install_planner_2501_landed():
    """CTXPACK-2501 artifacts remain; superseded once 2502/2503 land.

    Prefer test_heal_path_install_planner_2503_landed for current closeout.
    """
    root = repo_root_from(Path(__file__))
    result = check_heal_path_install_planner(root)
    assert result["ok"] is True, result.get("missing")
    assert result["required"]["epic_doc_present"] is True
    assert result["required"]["ticket_docs_present"] is True
    assert result["required"]["phase23_catalog_present"] is True
    assert result["required"]["design_spike_landed"] is True
    assert result["status_2501"] == "implemented"
    if result["status_2502"] == "implemented":
        assert result["required"]["planner_implemented"] is True
        assert result["ctxpack_2502_ok"] is True
        assert "planner_implemented" not in result["soft"]
    else:
        assert result["required"]["planner_implemented"] is False
        assert result["ctxpack_2502_ok"] is False
        assert "planner_implemented" in result["soft"]
    if result["status_2503"] == "implemented":
        assert result["required"]["freeze_suite_planner_hold"] is True
        assert result["ctxpack_2503_ok"] is True
        assert "freeze_suite_planner_hold" not in result["soft"]
    else:
        assert result["required"]["freeze_suite_planner_hold"] is False
        assert "freeze_suite_planner_hold" in result["soft"]
        assert result["ctxpack_2503_ok"] is False
    assert "design_spike_landed" not in result["soft"]
    assert result["ctxpack_2501_ok"] is True


def test_heal_path_surgery_install_2402_landed():
    """CTXPACK-2402 artifacts remain; superseded once 2403 lands.

    Prefer test_heal_path_surgery_install_2403_landed for closeout.
    """
    root = repo_root_from(Path(__file__))
    result = check_heal_path_surgery_install(root)
    assert result["ok"] is True, result.get("missing")
    assert result["required"]["epic_doc_present"] is True
    assert result["required"]["ticket_docs_present"] is True
    assert result["required"]["phase22_catalog_present"] is True
    assert result["required"]["install_subtree_primitive_present"] is True
    assert result["required"]["commit_still_upserts_until_2402"] is True
    assert result["required"]["design_spike_landed"] is True
    assert result["required"]["surgical_commit_implemented"] is True
    assert result["status_2401"] == "implemented"
    assert result["status_2402"] == "implemented"
    if result["status_2403"] == "implemented":
        assert result["required"]["freeze_suite_surgery_hold"] is True
        assert result["ctxpack_2403_ok"] is True
        assert result["soft"] == []
    else:
        assert result["required"]["freeze_suite_surgery_hold"] is False
        assert "freeze_suite_surgery_hold" in result["soft"]
        assert result["ctxpack_2403_ok"] is False
    assert "surgical_commit_implemented" not in result["soft"]
    assert "design_spike_landed" not in result["soft"]
    assert result["ctxpack_2401_ok"] is True
    assert result["ctxpack_2402_ok"] is True


def test_heal_path_surgery_install_2401_landed():
    """CTXPACK-2401 artifacts remain readable after later tickets land.

    Prefer test_heal_path_surgery_install_2403_landed for closeout.
    """
    root = repo_root_from(Path(__file__))
    result = check_heal_path_surgery_install(root)
    assert result["ok"] is True, result.get("missing")
    assert result["required"]["epic_doc_present"] is True
    assert result["required"]["ticket_docs_present"] is True
    assert result["required"]["phase22_catalog_present"] is True
    assert result["required"]["install_subtree_primitive_present"] is True
    assert result["required"]["commit_still_upserts_until_2402"] is True
    assert result["required"]["design_spike_landed"] is True
    assert result["status_2401"] == "implemented"
    if result["status_2402"] == "implemented":
        assert result["required"]["surgical_commit_implemented"] is True
        assert result["ctxpack_2402_ok"] is True
        assert "surgical_commit_implemented" not in result["soft"]
    else:
        assert result["required"]["surgical_commit_implemented"] is False
        assert result["ctxpack_2402_ok"] is False
        assert "surgical_commit_implemented" in result["soft"]
    if result["status_2403"] == "implemented":
        assert result["required"]["freeze_suite_surgery_hold"] is True
        assert result["ctxpack_2403_ok"] is True
        assert "freeze_suite_surgery_hold" not in result["soft"]
    else:
        assert result["required"]["freeze_suite_surgery_hold"] is False
        assert "freeze_suite_surgery_hold" in result["soft"]
        assert result["ctxpack_2403_ok"] is False
    assert "design_spike_landed" not in result["soft"]
    assert result["ctxpack_2401_ok"] is True


def test_verify_pack_context_ok():
    root = repo_root_from(Path(__file__))
    result = asyncio.run(verify_pack_context(root))
    assert result["ok"] is True, result
    assert result["chunk_count"] == len(PACK_CONTEXT_CHUNKS)
    assert result["tickets"] == [
        "CTXPACK-1801",
        "CTXPACK-1803",
        "CTXPACK-1901",
        "CTXPACK-2001",
        "CTXPACK-2101",
        "CTXPACK-2102",
        "CTXPACK-2103",
        "CTXPACK-2201",
        "CTXPACK-2202",
        "CTXPACK-2203",
        "CTXPACK-2301",
        "CTXPACK-2302",
        "CTXPACK-2303",
        "CTXPACK-2401",
        "CTXPACK-2402",
        "CTXPACK-2403",
        "CTXPACK-2501",
        "CTXPACK-2502",
        "CTXPACK-2503",
        "CTXPACK-2601",
        "CTXPACK-2602",
        "CTXPACK-2603",
    ]
    assert result["tool_name"] == "pack_context"
    assert result["edit_mode_resolution_ok"] is True
    assert result["language_coverage_ok"] is True
    assert result["packed_languages"] == ["typescript", "tsx"]
    assert result["multi_client_delivery_ok"] is True
    assert result["pack_path_hotpath_ok"] is True
    assert result["ctxpack_2101_ok"] is True
    assert result["delivery_clients"] == list(CONFIG_CLIENTS)
    assert result["delivery_billed_channel"] in DELIVERY_CHANNELS
    assert result["expands_benchmark_suite"] is False
    assert result["adds_mcp_tool"] is False
    assert result["migrates_mcp_protocol"] is False
    assert result["public_edge_allow_tools"] == "autonomy-edge"
    assert result["widens_public_cloud_run"] is False
    assert result["requires_live_daemon"] is False
    assert result["catalog_epic"] == "CTXPACK-2600"
    assert result["catalog_closed_epic"] == "CTXPACK-2500"
    assert result["catalog_epic_complete"] is False
    assert result["catalog_next_open"] == "CTXPACK-2603"
    assert result["ctxpack_2102_ok"] is True
    assert result["ctxpack_2103_ok"] is True
    assert result["pack_path_graph_fuse_ok"] is True
    assert result["ctxpack_2201_ok"] is True
    assert result["ctxpack_2202_ok"] is True
    assert result["ctxpack_2203_ok"] is True
    assert result["pack_path_dense_pagerank_ok"] is True
    assert result["ctxpack_2301_ok"] is True
    assert result["ctxpack_2302_ok"] is True
    assert result["ctxpack_2303_ok"] is True
    assert result["heal_path_surgery_install_ok"] is True
    assert result["ctxpack_2401_ok"] is True
    assert result["ctxpack_2402_ok"] is True
    assert result["ctxpack_2403_ok"] is True
    assert result["heal_path_install_planner_ok"] is True
    assert result["ctxpack_2501_ok"] is True
    assert result["ctxpack_2502_ok"] is True
    assert result["ctxpack_2503_ok"] is True
    assert result["heal_path_root_child_install_ok"] is True
    assert result["ctxpack_2601_ok"] is True
    assert result["ctxpack_2602_ok"] is True
    assert result["ctxpack_2603_ok"] is False


def test_threshold_floor_contract_is_present_and_sized_by_measurement():
    """CTXPACK-2003: a single guard under CTXPACK-1904's ladder."""
    root = repo_root_from(Path(__file__))
    result = check_dispatch_and_budget_clamp(root)
    assert result["ok"] is True, result.get("missing")
    required = result["required"]
    # The floor lives where the cutoff is applied, so every caller agrees.
    assert required["threshold_floor_in_rank"] is True
    # N is justified by recorded measurements, not taste.
    assert required["threshold_floor_sized_by_measurement"] is True
    # Reported only when it applied, so unfloored replies stay byte-for-byte.
    assert required["threshold_floor_reported_only_when_applied"] is True
    # The floor and the CTXPACK-1904 ladder never both apply to one file.
    assert required["threshold_floor_and_ladder_never_fight"] is True
    # And the named repro plus the frozen-suite guard are both present.
    assert required["threshold_floor_repro_test_present"] is True
    assert required["threshold_floor_frozen_suite_guard"] is True
    # CTXPACK-1904's ladder itself is untouched.
    assert required["threshold_fallbacks_match_r4b"] is True
    assert required["escalation_only_when_it_happened"] is True


def test_multi_client_delivery_generates_and_bills_every_channel():
    """CTXPACK-2001: the discipline travels, generated from one source."""
    root = repo_root_from(Path(__file__))
    result = check_multi_client_delivery(root)
    assert result["ok"] is True, result.get("missing")
    assert result["config_errors"] == []
    assert result["drifted_rules"] == []
    assert result["secret_hits"] == []
    assert result["clients"] == list(CONFIG_CLIENTS)
    assert result["requires_live_daemon"] is False
    assert result["adds_mcp_tool"] is False
    assert result["migrates_mcp_protocol"] is False

    # Every channel is measured, and the report bills the most expensive one.
    tokens = result["channel_tokens"]
    assert set(tokens) == set(DELIVERY_CHANNELS)
    assert all(isinstance(count, int) and count > 0 for count in tokens.values())
    assert result["packed_rules_tokens"] == max(tokens.values())
    assert result["billed_channel"] in DELIVERY_CHANNELS
    assert tokens[result["billed_channel"]] == result["packed_rules_tokens"]

    # Each client's config shape is valid for that client, not merely present.
    required = result["required"]
    assert required["cursor_shape_unchanged"] is True
    assert required["gemini_shape_valid"] is True
    assert required["claude_shape_requires_stdio_type"] is True
    assert required["generic_shape_states_transport"] is True
    assert required["committed_claude_config"] is True
    assert required["memory_file_not_drifted"] is True
    assert required["no_secret_in_snippets"] is True
