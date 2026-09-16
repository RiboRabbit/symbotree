from pathlib import Path

from symbotree_orchestrator.catalog import (
    is_allowed_successor_next_open,
    load_catalog,
    repo_root_from,
)


def test_repo_root_detection():
    root = repo_root_from(Path(__file__))
    assert (root / "agents" / "tickets.yaml").exists()


def test_catalog_loads_phases():
    catalog = load_catalog(repo_root_from(Path(__file__)))
    assert catalog.version == 1
    assert catalog.get("SETUP-001") is not None
    assert catalog.get("PARSER-101") is not None
    summary = catalog.summary(1)
    assert summary["total"] >= 8
    # Phase 1 foundation tickets (SETUP-001..005, QA-1201, CI-1001..1002) are done.
    assert catalog.next_open(1) is None
    assert catalog.get("SETUP-004") is not None
    assert catalog.get("SETUP-004").status == "implemented"
    assert catalog.get("PARSER-101") is not None
    assert catalog.get("PARSER-101").status == "implemented"
    # EPIC-000 phases 1–5 are fully implemented; AUTONOMY-1503 done → next is 1504.
    assert catalog.next_open(5) is None
    assert catalog.get("AUTONOMY-1501") is not None
    assert catalog.get("AUTONOMY-1501").status == "implemented"
    assert catalog.get("AUTONOMY-1502") is not None
    assert catalog.get("AUTONOMY-1502").status == "implemented"
    assert catalog.get("AUTONOMY-1503") is not None
    assert catalog.get("AUTONOMY-1503").status == "implemented"
    assert catalog.get("AUTONOMY-1504") is not None
    assert catalog.get("AUTONOMY-1504").status == "implemented"
    assert catalog.get("AUTONOMY-1505") is not None
    assert catalog.get("AUTONOMY-1505").status == "implemented"
    assert catalog.get("AUTONOMY-1506") is not None
    assert catalog.get("AUTONOMY-1506").status == "implemented"
    assert catalog.get("CLOUD-1601") is not None
    assert catalog.get("CLOUD-1601").status == "implemented"
    assert catalog.get("CLOUD-1602") is not None
    assert catalog.get("CLOUD-1602").status == "implemented"
    assert catalog.get("CLOUD-1603") is not None
    assert catalog.get("CLOUD-1603").status == "implemented"
    assert catalog.get("CLOUD-1604") is not None
    assert catalog.get("CLOUD-1604").status == "implemented"
    assert catalog.get("CLOUD-1605") is not None
    assert catalog.get("CLOUD-1605").status == "implemented"
    assert catalog.get("CLOUD-1606") is not None
    assert catalog.get("CLOUD-1606").status == "implemented"
    # SELFOPT-1706 complete → SELFOPT-1700 closed; no pending SELFOPT tickets.
    assert catalog.get("SELFOPT-1701") is not None
    assert catalog.get("SELFOPT-1701").status == "implemented"
    assert catalog.get("SELFOPT-1702") is not None
    assert catalog.get("SELFOPT-1702").status == "implemented"
    assert catalog.get("SELFOPT-1703") is not None
    assert catalog.get("SELFOPT-1703").status == "implemented"
    assert catalog.get("SELFOPT-1704") is not None
    assert catalog.get("SELFOPT-1704").status == "implemented"
    assert catalog.get("SELFOPT-1705") is not None
    assert catalog.get("SELFOPT-1705").status == "implemented"
    assert catalog.get("SELFOPT-1706") is not None
    assert catalog.get("SELFOPT-1706").status == "implemented"
    # CTXPACK-1801..1804 complete → CTXPACK-1800 closed. CTXPACK-1900
    # continued the epic and is complete too: TypeScript/TSX coverage
    # (CTXPACK-1901), measured session economics (CTXPACK-1902) and the two
    # readiness bugs (CTXPACK-1903 / CTXPACK-1905 bounded replies,
    # CTXPACK-1904 snippet thresholds), so nothing is open.
    assert catalog.get("CTXPACK-1801") is not None
    assert catalog.get("CTXPACK-1801").status == "implemented"
    assert catalog.get("CTXPACK-1802") is not None
    assert catalog.get("CTXPACK-1802").status == "implemented"
    assert catalog.get("CTXPACK-1803") is not None
    assert catalog.get("CTXPACK-1803").status == "implemented"
    assert catalog.get("CTXPACK-1804") is not None
    assert catalog.get("CTXPACK-1804").status == "implemented"
    assert catalog.get("CTXPACK-1901") is not None
    assert catalog.get("CTXPACK-1901").status == "implemented"
    assert catalog.get("CTXPACK-1901").epic == "CTXPACK-1900"
    assert catalog.get("CTXPACK-1902") is not None
    assert catalog.get("CTXPACK-1902").status == "implemented"
    assert catalog.get("CTXPACK-1902").epic == "CTXPACK-1900"
    assert catalog.get("CTXPACK-1903") is not None
    assert catalog.get("CTXPACK-1903").status == "implemented"
    assert catalog.get("CTXPACK-1904") is not None
    assert catalog.get("CTXPACK-1904").status == "implemented"
    assert catalog.get("CTXPACK-1904").epic == "CTXPACK-1900"
    assert catalog.get("CTXPACK-1905") is not None
    assert catalog.get("CTXPACK-1905").status == "implemented"
    # CTXPACK-2200 complete: 2201..2203 implemented; CTXPACK-2300 opens next.
    assert catalog.get("CTXPACK-2001") is not None
    assert catalog.get("CTXPACK-2001").status == "implemented"
    assert catalog.get("CTXPACK-2001").epic == "CTXPACK-2000"
    assert catalog.get("CTXPACK-2002") is not None
    assert catalog.get("CTXPACK-2002").status == "implemented"
    assert catalog.get("CTXPACK-2002").epic == "CTXPACK-2000"
    assert catalog.get("CTXPACK-2003") is not None
    assert catalog.get("CTXPACK-2003").status == "implemented"
    assert catalog.get("CTXPACK-2003").epic == "CTXPACK-2000"
    assert catalog.get("CTXPACK-2101") is not None
    assert catalog.get("CTXPACK-2101").status == "implemented"
    assert catalog.get("CTXPACK-2101").epic == "CTXPACK-2100"
    assert catalog.get("CTXPACK-2102") is not None
    assert catalog.get("CTXPACK-2102").status == "implemented"
    assert catalog.get("CTXPACK-2103").status == "implemented"
    assert catalog.get("CTXPACK-2201") is not None
    assert catalog.get("CTXPACK-2201").status == "implemented"
    assert catalog.get("CTXPACK-2201").epic == "CTXPACK-2200"
    assert catalog.get("CTXPACK-2202").status == "implemented"
    assert catalog.get("CTXPACK-2203").status == "implemented"
    # Phase 14 / TINF-2501 (infra n1.yml) is implemented; does not steal next_open.
    assert catalog.get("TINF-2501") is not None
    assert catalog.get("TINF-2501").status == "implemented"
    assert catalog.get("TINF-2501").epic == "TINF-2500"
    # Phase 15–18 / CIOPS cinf + local act: DISCONTINUED (historical implemented).
    assert catalog.get("CIOPS-2601") is not None
    assert catalog.get("CIOPS-2601").status == "implemented"
    assert catalog.get("CIOPS-2601").epic == "CIOPS-2600"
    assert catalog.get("CIOPS-2602").status == "implemented"
    assert catalog.get("CIOPS-2603").status == "implemented"
    assert catalog.get("CIOPS-2604").status == "implemented"
    assert catalog.get("CIOPS-2701") is not None
    assert catalog.get("CIOPS-2701").status == "implemented"
    assert catalog.get("CIOPS-2701").epic == "CIOPS-2700"
    assert catalog.get("CIOPS-2702").status == "implemented"
    assert catalog.get("CIOPS-2703").status == "implemented"
    assert catalog.get("CIOPS-2704").status == "implemented"
    assert catalog.get("CIOPS-2705").status == "implemented"
    assert catalog.get("CIOPS-2706").status == "implemented"
    assert catalog.next_open(16) is None
    assert catalog.get("CIOPS-2801") is not None
    assert catalog.get("CIOPS-2801").status == "implemented"
    assert catalog.get("CIOPS-2801").epic == "CIOPS-2800"
    assert catalog.next_open(17) is None
    assert catalog.get("CIOPS-2901") is not None
    assert catalog.get("CIOPS-2901").status == "implemented"
    assert catalog.get("CIOPS-2901").epic == "CIOPS-2900"
    assert catalog.get("CIOPS-2902") is not None
    assert catalog.get("CIOPS-2902").status == "implemented"
    assert catalog.next_open(18) is None
    # Phase 19 / MCPOPS-3000 on tinf: complete (3001/3002 cancelled; 3003..3005
    # implemented). Phase 20 / TINF-3100 (live bpftime on tinf) is complete.
    assert catalog.get("MCPOPS-3001") is not None
    assert catalog.get("MCPOPS-3001").status == "cancelled"
    assert catalog.get("MCPOPS-3001").epic == "MCPOPS-3000"
    assert catalog.get("MCPOPS-3001").is_done is True
    assert catalog.get("MCPOPS-3002") is not None
    assert catalog.get("MCPOPS-3002").status == "cancelled"
    assert catalog.get("MCPOPS-3002").is_done is True
    assert catalog.get("MCPOPS-3003") is not None
    assert catalog.get("MCPOPS-3003").status == "implemented"
    assert catalog.get("MCPOPS-3003").is_done is True
    assert catalog.get("MCPOPS-3004").status == "implemented"
    assert catalog.get("MCPOPS-3004").is_done is True
    assert catalog.get("MCPOPS-3005").status == "implemented"
    assert catalog.get("MCPOPS-3005").is_done is True
    assert catalog.next_open(19) is None
    assert catalog.get("TINF-3101") is not None
    assert catalog.get("TINF-3101").status == "implemented"
    assert catalog.get("TINF-3101").epic == "TINF-3100"
    assert catalog.get("TINF-3101").is_done is True
    assert catalog.get("TINF-3102").status == "implemented"
    assert catalog.get("TINF-3102").is_done is True
    assert catalog.get("TINF-3103").status == "implemented"
    assert catalog.get("TINF-3103").is_done is True
    assert catalog.get("TINF-3104").status == "implemented"
    assert catalog.get("TINF-3104").is_done is True
    assert catalog.next_open(20) is None
    assert catalog.next_open(21) is None
    assert catalog.next_open(22) is None
    assert catalog.next_open(23) is None
    assert catalog.next_open(24) is None
    # Phase 25 / PLATOPT-3200: 3201..3206 done; next_open(25) None.
    assert catalog.get("PLATOPT-3201") is not None
    assert catalog.get("PLATOPT-3201").status == "implemented"
    assert catalog.get("PLATOPT-3201").epic == "PLATOPT-3200"
    assert catalog.get("PLATOPT-3201").is_done is True
    assert catalog.get("PLATOPT-3202").status == "implemented"
    assert catalog.get("PLATOPT-3202").is_done is True
    assert catalog.get("PLATOPT-3203").status == "implemented"
    assert catalog.get("PLATOPT-3203").is_done is True
    assert catalog.get("PLATOPT-3204").status == "implemented"
    assert catalog.get("PLATOPT-3204").is_done is True
    assert catalog.get("PLATOPT-3205").status == "implemented"
    assert catalog.get("PLATOPT-3205").is_done is True
    assert catalog.get("PLATOPT-3206") is not None
    assert catalog.get("PLATOPT-3206").status == "implemented"
    assert catalog.get("PLATOPT-3206").is_done is True
    assert catalog.next_open(25) is None
    # Phase 26 / TINF-3200 warm sticky host — 3201..3205 done; epic Complete;
    # next_open(26) None. Global next_open None after Phase 25 close.
    assert catalog.get("TINF-3201") is not None
    assert catalog.get("TINF-3201").status == "implemented"
    assert catalog.get("TINF-3201").epic == "TINF-3200"
    assert catalog.get("TINF-3201").is_done is True
    assert catalog.get("TINF-3202").status == "implemented"
    assert catalog.get("TINF-3202").is_done is True
    assert catalog.get("TINF-3203").status == "implemented"
    assert catalog.get("TINF-3203").is_done is True
    assert catalog.get("TINF-3204").status == "implemented"
    assert catalog.get("TINF-3204").is_done is True
    assert catalog.get("TINF-3205").status == "implemented"
    assert catalog.get("TINF-3205").is_done is True
    assert catalog.next_open(26) is None
    # Phase 27 WORLD-3300 Complete; Phase 28 E4 closed (CLOUD-1609 done).
    assert catalog.next_open(27) is None
    assert catalog.next_open(28) is None
    # Phase 47 Ultimate Agent Fluency closed on AGENT-3714 gate_pass.
    assert catalog.next_open(47) is None
    nxt = catalog.next_open()
    if nxt is not None and str(nxt.id).startswith("AGENT-37"):
        assert str(nxt.id).startswith("AGENT-373"), nxt.id
    assert catalog.get("AGENT-3701").status == "implemented"
    assert catalog.get("AGENT-3702").status == "implemented"
    assert catalog.get("AGENT-3703").status == "implemented"
    assert catalog.get("AGENT-3704").status == "implemented"
    assert catalog.get("AGENT-3705").status == "implemented"
    assert catalog.get("AGENT-3706").status == "implemented"
    assert catalog.get("AGENT-3707").status == "implemented"
    assert catalog.get("AGENT-3708").status == "implemented"
    assert catalog.get("AGENT-3709").status == "implemented"
    assert catalog.get("AGENT-3710").status == "implemented"
    assert catalog.get("AGENT-3711").status == "implemented"
    assert catalog.get("AGENT-3712").status == "live_proven_post_redeploy"
    assert catalog.get("AGENT-3713").status == "live_proven_post_redeploy"
    assert catalog.get("AGENT-3714").status == "implemented"
    assert catalog.get("AGENT-3714").is_done is True
    assert catalog.next_open(47) is None
    assert catalog.get("CLOUD-1607").status == "implemented"
    assert catalog.get("CLOUD-1608").status == "implemented"
    assert catalog.get("CLOUD-1609").status == "implemented"
    assert catalog.get("CLOUD-1610").status == "implemented"
    assert catalog.get("WORLD-3301").status == "implemented"
    assert catalog.get("WORLD-3301").epic == "WORLD-3300"
    assert catalog.get("WORLD-3302").status == "implemented"
    assert catalog.get("WORLD-3303").status == "implemented"
    assert catalog.get("WORLD-3305").status == "implemented"
    assert catalog.get("WORLD-3306").status == "implemented"
    assert catalog.get("CTXPACK-2301") is not None
    assert catalog.get("CTXPACK-2301").status == "implemented"
    assert catalog.get("CTXPACK-2301").epic == "CTXPACK-2300"
    assert catalog.get("CTXPACK-2302").status == "implemented"
    assert catalog.get("CTXPACK-2303").status == "implemented"
    assert catalog.get("CTXPACK-2401").status == "implemented"
    assert catalog.get("CTXPACK-2401").epic == "CTXPACK-2400"
    assert catalog.get("CTXPACK-2402").status == "implemented"
    assert catalog.get("CTXPACK-2403").status == "implemented"
    assert catalog.get("CTXPACK-2501").status == "implemented"
    assert catalog.get("CTXPACK-2501").epic == "CTXPACK-2500"
    assert catalog.get("CTXPACK-2502").status == "implemented"
    assert catalog.get("CTXPACK-2503").status == "implemented"
    assert catalog.get("CTXPACK-2601").status == "implemented"
    assert catalog.get("CTXPACK-2601").epic == "CTXPACK-2600"
    assert catalog.get("CTXPACK-2602").status == "implemented"
    assert catalog.get("CTXPACK-2603").status == "implemented"
    # Phase 29–32: E1 Cal / Phase 5 homeostasis / PoA aggregator closed.
    assert catalog.get("WORLD-3406").status == "implemented"
    assert catalog.get("COGARCH-3500").status == "implemented"
    assert catalog.get("COGARCH-3501").status == "implemented"
    assert catalog.get("COGARCH-3502").status == "implemented"
    assert catalog.get("COGARCH-3502").epic == "COGARCH-3500"
    assert catalog.next_open(29) is None
    assert catalog.next_open(31) is None
    assert catalog.next_open(32) is None
    # Phase 48 SymboDoc claim packing closed; Phase 49 cite-span + journal closed.
    assert catalog.next_open(48) is None
    assert catalog.get("SYMBODOC-3810").status == "implemented"
    assert catalog.get("SYMBODOC-3901") is not None
    assert catalog.get("SYMBODOC-3901").epic == "SYMBODOC-3900"
    assert catalog.get("SYMBODOC-3901").status == "accepted"
    assert catalog.get("SYMBODOC-3902").status == "implemented"
    assert catalog.get("SYMBODOC-3903").status == "implemented"
    assert catalog.get("SYMBODOC-3904").status == "implemented"
    assert catalog.next_open(49) is None
    assert catalog.get("AGENT-3717") is not None
    assert catalog.get("AGENT-3717").epic == "AGENT-3700"
    assert catalog.get("AGENT-3717").status == "implemented"
    assert catalog.get("AGENT-3717").is_done is True
    assert catalog.get("AGENT-3718") is not None
    assert catalog.get("AGENT-3718").epic == "AGENT-3700"
    assert catalog.get("AGENT-3718").status == "implemented"
    assert catalog.get("AGENT-3718").is_done is True
    assert catalog.get("AGENT-3720") is not None
    assert catalog.get("AGENT-3720").epic == "AGENT-3700"
    assert catalog.get("AGENT-3720").status == "implemented"
    assert catalog.get("AGENT-3720").is_done is True
    assert catalog.next_open(50) is None
    # Phase 51 BREF: 4001–4008 implemented; next_open(51)=None (no WORLD-4009).
    # phase_51_complete ⇔ gate_pass; LOAD=0 fixture-only keeps gate_pass false.
    assert catalog.get("WORLD-4001") is not None
    assert catalog.get("WORLD-4001").epic == "WORLD-4000"
    assert catalog.get("WORLD-4001").status == "implemented"
    assert catalog.get("WORLD-4001").is_done is True
    assert catalog.get("WORLD-4002").status == "implemented"
    assert catalog.get("WORLD-4002").is_done is True
    assert catalog.get("WORLD-4003").status == "implemented"
    assert catalog.get("WORLD-4003").is_done is True
    assert catalog.get("WORLD-4004").status == "implemented"
    assert catalog.get("WORLD-4004").is_done is True
    assert catalog.get("WORLD-4005").status == "implemented"
    assert catalog.get("WORLD-4005").is_done is True
    assert catalog.get("WORLD-4006").status == "implemented"
    assert catalog.get("WORLD-4006").is_done is True
    assert catalog.get("WORLD-4007").status == "implemented"
    assert catalog.get("WORLD-4007").is_done is True
    assert catalog.get("WORLD-4008").status == "implemented"
    assert catalog.get("WORLD-4008").is_done is True
    assert catalog.get("WORLD-4009") is None
    assert catalog.next_open(51) is None
    nxt = catalog.next_open()
    assert is_allowed_successor_next_open(None if nxt is None else nxt.id)
    assert is_allowed_successor_next_open("WORLD-4002")
    assert is_allowed_successor_next_open("WORLD-4003")
    assert is_allowed_successor_next_open("WORLD-4004")
    assert is_allowed_successor_next_open("WORLD-4005")
    assert is_allowed_successor_next_open("WORLD-4006")
    assert is_allowed_successor_next_open("WORLD-4007")
    assert is_allowed_successor_next_open("WORLD-4008")
    assert is_allowed_successor_next_open(None)
    assert is_allowed_successor_next_open("CTXPACK-4301")
    assert is_allowed_successor_next_open("CTXPACK-4302")
    assert is_allowed_successor_next_open("CTXPACK-4303")
    assert is_allowed_successor_next_open("CTXPACK-4304")
    assert is_allowed_successor_next_open("CTXPACK-4305")
    assert is_allowed_successor_next_open("CACHE-4400")
    assert is_allowed_successor_next_open("CACHE-4402")
    assert is_allowed_successor_next_open("CACHE-4501")
    assert not is_allowed_successor_next_open("CTXPACK-2700")
    assert not is_allowed_successor_next_open("STREAM-302")
    assert catalog.next_open(52) is None
    assert catalog.get("CTXPACK-4300") is not None
    assert catalog.get("CTXPACK-4300").is_done is True
    assert catalog.get("CTXPACK-4301").is_done is True
    assert catalog.get("CTXPACK-4302").is_done is True
    assert catalog.get("CTXPACK-4303").is_done is True
    assert catalog.get("CTXPACK-4304").is_done is True
    assert catalog.next_open(53) is None
    assert catalog.get("CACHE-4400") is not None
    assert catalog.get("CACHE-4400").is_done is True
    assert catalog.get("CACHE-4401").is_done is True
    assert catalog.next_open(54) is None
    assert catalog.get("CACHE-4403").is_done is True
    assert catalog.get("CACHE-4405").is_parked is True
    assert catalog.get("CACHE-4500").is_done is True
    assert catalog.get("CACHE-4501").is_done is True
    assert catalog.get("CACHE-4502").is_parked is True
    assert catalog.get("CACHE-4503").is_parked is True
    assert catalog.get("CACHE-4504").is_parked is True
    assert catalog.get("CACHE-4505").is_parked is True
    assert catalog.next_open(55) is None
    assert catalog.next_open(56) is None
    assert catalog.next_open(57) is None
    assert catalog.next_open() is None
    assert catalog.get("AGENT-3730").is_done is True
    assert catalog.get("AGENT-3731").is_done is True
    assert catalog.get("AGENT-3732").is_done is True
    assert catalog.get("AGENT-3733").is_done is True
    assert catalog.get("AGENT-3734").is_done is True
    assert catalog.get("AGENT-3735").is_done is True
    assert catalog.get("AGENT-3735").needs_work is False
    assert catalog.get("AGENT-3736") is None
    assert catalog.get("CTXPACK-4310") is not None
    assert catalog.get("CTXPACK-4310").is_done is True
    assert catalog.get("CTXPACK-4310").needs_work is False
    assert is_allowed_successor_next_open("CTXPACK-4310")
    assert is_allowed_successor_next_open("AGENT-3735")
    from symbotree_orchestrator.bref_fleet_gate import load0_gate

    gate = load0_gate()
    assert gate["gate_pass"] is False
    assert gate["phase_51_complete"] is False
    assert gate["phase_51_complete"] == gate["gate_pass"]
