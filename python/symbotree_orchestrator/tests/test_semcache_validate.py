"""CACHE-4400 Phase 54 charter tests (LOAD=0)."""

from __future__ import annotations

from pathlib import Path

from symbotree_orchestrator.catalog import is_allowed_successor_next_open, load_catalog
from symbotree_orchestrator.habit_five_validate import verify_habit_five
from symbotree_orchestrator.kernel_catechism_validate import verify_kernel_catechism
from symbotree_orchestrator.semcache_validate import (
    CHILD_TICKETS,
    EPIC,
    PHASE,
    SHIP_ORDER,
    verify_semcache,
    write_semcache_evidence,
)


def _root() -> Path:
    here = Path(__file__).resolve()
    for p in [here, *here.parents]:
        if (p / "agents" / "tickets.yaml").is_file():
            return p
    return Path.cwd()


def test_semcache_charter_gate():
    root = _root()
    result = verify_semcache(root, ticket_id=EPIC)
    assert result["ok"] is True, result["errors"]
    assert result["mcp_tools_new"] == 0
    assert result["error_id_cap"] == 20
    assert result["next_open_52"] is None
    assert result["next_open_53"] is None
    assert "CACHE-4401" in result["implemented_children"]
    assert "CACHE-4402" in result["implemented_children"]
    assert "CACHE-4404" in result["implemented_children"]
    assert "CACHE-4403" in result["implemented_children"]
    assert set(result["pending_children"]).issubset(set(CHILD_TICKETS))
    pending = result["pending_children"]
    expected_next = next((tid for tid in SHIP_ORDER if tid in pending), None)
    assert result["next_open_54"] == expected_next
    assert result["next_open_54"] is None
    assert result["next_open_global"] is None
    assert "CACHE-4405" not in result["pending_children"]


def test_phase_54_catalog_shape():
    catalog = load_catalog(_root())
    tickets = {t.id: t for t in catalog.by_phase(PHASE)}
    assert tickets[EPIC].is_done
    assert tickets["CACHE-4401"].is_done
    assert tickets["CACHE-4402"].is_done
    assert tickets["CACHE-4404"].is_done
    assert tickets["CACHE-4403"].is_done
    assert tickets["CACHE-4405"].is_parked
    assert not tickets["CACHE-4405"].needs_work
    assert not tickets["CACHE-4405"].is_done
    for cid in CHILD_TICKETS:
        assert cid in tickets
    kids = [t.id for t in catalog.by_phase(PHASE) if t.id != EPIC]
    assert len(kids) == 5
    assert catalog.next_open(52) is None
    assert catalog.next_open(PHASE) is None
    global_nxt = catalog.next_open()
    assert global_nxt is None
    assert is_allowed_successor_next_open(None if global_nxt is None else global_nxt.id)
    assert is_allowed_successor_next_open("CACHE-4402")
    assert is_allowed_successor_next_open("CACHE-4405")
    assert is_allowed_successor_next_open("CACHE-4501")
    assert not is_allowed_successor_next_open("aes-gcm")


def test_semcache_4406_named_park_not_catalog_child():
    root = _root()
    result = verify_semcache(root, ticket_id=EPIC)
    assert result["ok"] is True, result["errors"]
    catalog = load_catalog(root)
    assert catalog.get("CACHE-4406") is None
    kids = [t.id for t in catalog.by_phase(PHASE) if t.id != EPIC]
    assert len(kids) == 5
    assert "CACHE-4406" not in kids


def test_phase_52_and_53_unstolen():
    root = _root()
    kernel = verify_kernel_catechism(root)
    assert kernel["ok"] is True, kernel["errors"]
    habit = verify_habit_five(root, ticket_id="CTXPACK-4300")
    assert habit["ok"] is True, habit["errors"]
    assert habit["next_open_53"] is None
    catalog = load_catalog(root)
    assert catalog.get("KERNEL-4206") is None
    assert catalog.get("CACHE-4406") is None
    charter = root / "docs/project-files/20-semcache/CACHE-4406-minhash-file-dedup.md"
    assert charter.is_file()
    parking = (root / "docs/project-files/20-semcache/CACHE-4400-parking-lot.md").read_text(
        encoding="utf-8"
    )
    assert "CACHE-4406" in parking
    assert "PARK-H-3" in parking
    assert "WORLD-4015" in parking
    assert "PARK-W-15" in parking
    charter_4015 = root / "docs/project-files/14-world/WORLD-4015-scip-ingest.md"
    assert charter_4015.is_file()
    assert catalog.get("WORLD-4015") is None


def test_semcache_4401_implemented_gate():
    root = _root()
    result = verify_semcache(root, ticket_id="CACHE-4401")
    assert result["ok"] is True, result["errors"]
    t = load_catalog(root).get("CACHE-4401")
    assert t is not None and t.is_done


def test_semcache_4402_implemented_gate():
    root = _root()
    result = verify_semcache(root, ticket_id="CACHE-4402")
    assert result["ok"] is True, result["errors"]
    t = load_catalog(root).get("CACHE-4402")
    assert t is not None and t.is_done


def test_semcache_4403_implemented_gate():
    root = _root()
    result = verify_semcache(root, ticket_id="CACHE-4403")
    assert result["ok"] is True, result["errors"]
    t = load_catalog(root).get("CACHE-4403")
    assert t is not None and t.is_done
    parked = load_catalog(root).get("CACHE-4405")
    assert parked is not None and parked.is_parked
    ghost = load_catalog(root).get("CACHE-4501")
    assert ghost is not None and ghost.is_done


def test_semcache_4404_implemented_gate():
    root = _root()
    result = verify_semcache(root, ticket_id="CACHE-4404")
    assert result["ok"] is True, result["errors"]
    t = load_catalog(root).get("CACHE-4404")
    assert t is not None and t.is_done


def test_semcache_evidence_roundtrip():
    root = _root()
    path = write_semcache_evidence(root)
    assert path.is_file()
    text = path.read_text(encoding="utf-8")
    assert "CACHE-4400" in text
    assert "CACHE-4402" in text
    assert "CTXPACK-4305" in text
