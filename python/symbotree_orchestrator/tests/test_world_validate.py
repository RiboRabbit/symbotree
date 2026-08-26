"""WORLD-3306 clinic bridge + world_validate tests."""

from __future__ import annotations

import asyncio
from pathlib import Path

from symbotree_orchestrator.catalog import load_catalog
from symbotree_orchestrator.world_clinic import (
    FROZEN_AUTONOMY_EDGE_TOOLS,
    build_rx_plan,
    run_clinic_bridge,
    select_loci_from_world,
)
from symbotree_orchestrator.world_validate import verify_world


def _root() -> Path:
    return Path(__file__).resolve().parents[3]


def test_select_loci_from_default_sigma_heal():
    loci = select_loci_from_world(None, context="heal", limit=3)
    assert len(loci) >= 1
    assert loci[0]["path"]
    # heal prefers negative σ first among defaults
    assert loci[0]["context"] in {"heal", "security"}


def test_select_loci_from_world_reply_ranks_sigma():
    reply = {
        "hubs": [
            {"path": "a.rs", "sigma": -0.1, "context": "heal"},
            {"path": "b.rs", "sigma": -0.9, "context": "heal"},
            {"path": "c.rs", "sigma": 0.5, "context": "security"},
        ]
    }
    loci = select_loci_from_world(reply, context="heal", limit=2)
    assert loci[0]["path"] == "b.rs"
    assert loci[0]["sigma"] == -0.9


def test_build_rx_plan_emits_intent_stubs():
    loci = select_loci_from_world(None, context="heal", limit=2)
    plan = build_rx_plan(loci, world_id="w1", context="heal", dry_run=True)
    assert plan["dry_run"] is True
    assert plan["force_push_main"] is False
    assert plan["edge_clinic"] is False
    assert len(plan["surgery_intents"]) == len(loci)
    assert len(plan["heal_queue_items"]) == len(loci)


def test_clinic_bridge_dry_run_main_untouched():
    # Use repo root so default loci paths are meaningful; plan writes under .symbotree
    root = _root()
    result = asyncio.run(
        run_clinic_bridge(root, world_id="test-clinic", context="heal", dry_run=True)
    )
    assert result["ok"] is True
    assert result["dry_run"] is True
    assert result["main_untouched"] is True
    assert result["force_push_main"] is False
    assert result["locus_count"] >= 1
    assert "list_heal_queue" in result["tools_used"]
    assert "run_closed_loop" in result["tools_used"]
    assert "list_promote_status" in result["tools_used"]


def test_clinic_bridge_with_injected_tools():
    root = _root()

    async def fake_list_heal(**_kwargs):
        return {"ok": True, "tool": "list_heal_queue", "item_count": 0, "items": []}

    async def fake_ingest(**_kwargs):
        return {"ok": True, "tool": "ingest_heal_queue", "planned_items": 2}

    async def fake_closed(**_kwargs):
        return {
            "ok": True,
            "tool": "run_closed_loop",
            "mode": "dry-run",
            "dry_run": True,
            "main_untouched": True,
            "force_push_main": False,
        }

    async def fake_promote(**_kwargs):
        return {
            "ok": True,
            "tool": "list_promote_status",
            "status": {
                "main_untouched": True,
                "mode": "dry-run",
                "force_push_main": False,
            },
        }

    result = asyncio.run(
        run_clinic_bridge(
            root,
            context="security",
            dry_run=True,
            list_heal_queue_fn=fake_list_heal,
            ingest_heal_queue_fn=fake_ingest,
            run_closed_loop_fn=fake_closed,
            list_promote_status_fn=fake_promote,
        )
    )
    assert result["ok"] is True
    assert result["main_untouched"] is True
    assert result["tool_trace"]["run_closed_loop"]["main_untouched"] is True
    assert result["tool_trace"]["list_promote_status"]["status"]["main_untouched"] is True


def test_clinic_bridge_refuses_apply():
    root = _root()
    result = asyncio.run(run_clinic_bridge(root, dry_run=False))
    assert result["ok"] is False
    assert result["main_untouched"] is True


def test_world_validate_noop_for_other_tickets():
    root = _root()
    result = asyncio.run(verify_world(root, ticket_id="PLATOPT-3206"))
    assert result["ok"] is True
    assert result["skipped"] is True


def test_world_validate_3306_closes_epic():
    root = _root()
    result = asyncio.run(verify_world(root, ticket_id="WORLD-3306"))
    assert result["ok"] is True, result
    assert result["skipped"] is False
    assert result["chunk_count"] >= 6
    for name, chunk in result["chunks"].items():
        assert chunk.get("ok") is True, (name, chunk)
    closed = result["chunks"]["epic_closed"]
    assert closed["catalog_next_open_phase27"] is None
    nxt = closed["catalog_next_open"]
    from symbotree_orchestrator.catalog import is_allowed_successor_next_open

    assert is_allowed_successor_next_open(nxt)
    for tid in (
        "WORLD-3301",
        "WORLD-3302",
        "WORLD-3303",
        "WORLD-3304",
        "WORLD-3305",
        "WORLD-3306",
    ):
        assert closed["statuses"][tid] == "implemented"
    edge = result["chunks"]["edge_unchanged"]
    assert edge["edge_tools"] == sorted(FROZEN_AUTONOMY_EDGE_TOOLS)
    assert "pack_context" not in edge["edge_tools"]
    clinic = result["chunks"]["clinic_dry_run"]["clinic"]
    assert clinic["main_untouched"] is True
    assert clinic["dry_run"] is True


def test_catalog_phase27_empty_after_3306():
    catalog = load_catalog()
    assert catalog.get("WORLD-3306").status == "implemented"
    assert catalog.get("WORLD-3306").is_done is True
    assert catalog.next_open(27) is None
    # Product-asked Phase 47 fluency (or legacy E4) may be global next_open.
    nxt = catalog.next_open()
    from symbotree_orchestrator.catalog import is_allowed_successor_next_open

    assert is_allowed_successor_next_open(None if nxt is None else nxt.id)
