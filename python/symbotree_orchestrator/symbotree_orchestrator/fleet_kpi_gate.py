"""WORLD-3608 — Fleet KPI gate + PoA slice (W1–W8).

Pure honesty gate mirroring crates/symbotree-daemon/src/fleet_kpi_gate.rs.
No new MCP tool. Fixture-only cannot set gate_pass (WORLD-3405).
Unlock absent ⇒ fleet_posture=single_host_proven when required Wi met.
"""

from __future__ import annotations

import json
import os
from pathlib import Path
from typing import Any

from symbotree_orchestrator.multi_host_soak import (
    E4_ABSENT,
    UNLOCK_ID,
    resolve_unlock,
)

TICKET = "WORLD-3608"
EPIC = "WORLD-3600"
PHASE = 46
CLAIM_BOUND = (
    "gate_pass_iff_required_Wi_met_under_stated_posture_and_"
    "fixture_only_eq_0_and_false_promote_eq_0_and_maturity_fs_mutated_eq_0"
)
POSTURE_SINGLE = "single_host_proven"
POSTURE_MULTI = "multi_host_proven"
POSTURE_NOT = "not_arrived"
MATURITY_SHA256_PIN = (
    "5e29a6ec6683c666280204915ad7a77b70ca7ee23de2606e7d30263a996bc5d2"
)
MATURITY_CONTENT_HASH_PIN = (
    "57319b315ba20d4fe6f2178dae4e0cbab68f4ce60e3ae92dbd416dc23de5a740"
)
WI_COUNT = 8


def empty_fixture_only() -> dict[str, Any]:
    return {
        "fixture_only": True,
        "live_envelope_present": False,
        "unlock_present": False,
        "multi_host_claimed": False,
        "e4_fs_stitch": E4_ABSENT,
        "w1_never_reland": False,
        "w1_working_set_bounded": False,
        "w1_clamped": False,
        "w1_context_loss": False,
        "w2_world_commit_has_git_sha": False,
        "w3_sync_lag_ok": False,
        "w4_main_untouched": True,
        "w4_false_promote_to_main": 0,
        "w4_promote_ready_l5": False,
        "w5_lease_violation_refuse_rate": 0.0,
        "w5_cross_tenant_leakage": 0,
        "w6_coordination_met": False,
        "w7_maturity_sha256": MATURITY_SHA256_PIN,
        "w7_cal_gate_passed": False,
        "w7_plasticity_fail_closed": True,
        "w7_maturity_fs_mutated": False,
        "w8_mcp_tools_new": 0,
        "w8_pack_context_off_autonomy_edge": True,
    }


def synthetic_single_host_live_proven() -> dict[str, Any]:
    d = empty_fixture_only()
    d.update(
        {
            "fixture_only": False,
            "live_envelope_present": True,
            "w1_never_reland": True,
            "w1_working_set_bounded": True,
            "w1_clamped": False,
            "w1_context_loss": False,
            "w2_world_commit_has_git_sha": True,
            "w3_sync_lag_ok": True,
            "w5_lease_violation_refuse_rate": 1.0,
            "w6_coordination_met": True,
            "w7_cal_gate_passed": True,
        }
    )
    return d


def evaluate_fleet_gate(inp: dict[str, Any]) -> dict[str, Any]:
    reasons: list[str] = []
    fixture_only = bool(inp.get("fixture_only"))
    live = bool(inp.get("live_envelope_present"))
    unlock_present = bool(inp.get("unlock_present"))
    multi_host_claimed_in = bool(inp.get("multi_host_claimed"))
    e4_in = str(inp.get("e4_fs_stitch") or E4_ABSENT)
    multi_host_claimed = multi_host_claimed_in
    e4 = e4_in

    fixture_only_refuse = fixture_only or not live
    if fixture_only:
        reasons.append("fixture_only_cannot_set_gate_pass_3405")
    if not live:
        reasons.append("live_envelope_absent_refuse_stale_evidence_only")

    unlock_honesty_ok = True
    if not unlock_present and multi_host_claimed_in:
        reasons.append("multi_host_claimed_without_unlock")
        multi_host_claimed = False
        unlock_honesty_ok = False
    if not unlock_present and e4_in != E4_ABSENT:
        reasons.append("e4_fs_stitch_advanced_without_unlock")
        e4 = E4_ABSENT
        unlock_honesty_ok = False

    w1 = (
        bool(inp.get("w1_never_reland"))
        and bool(inp.get("w1_working_set_bounded"))
        and not bool(inp.get("w1_clamped"))
        and not bool(inp.get("w1_context_loss"))
    )
    w2 = bool(inp.get("w2_world_commit_has_git_sha"))
    w3 = bool(inp.get("w3_sync_lag_ok"))
    w4 = (
        bool(inp.get("w4_main_untouched", True))
        and int(inp.get("w4_false_promote_to_main", 0)) == 0
        and not bool(inp.get("w4_promote_ready_l5"))
    )
    w5 = abs(float(inp.get("w5_lease_violation_refuse_rate", 0.0)) - 1.0) < 1e-9 and int(
        inp.get("w5_cross_tenant_leakage", 0)
    ) == 0
    w6 = bool(inp.get("w6_coordination_met"))
    w7 = (
        str(inp.get("w7_maturity_sha256")) == MATURITY_SHA256_PIN
        and bool(inp.get("w7_cal_gate_passed"))
        and bool(inp.get("w7_plasticity_fail_closed", True))
        and not bool(inp.get("w7_maturity_fs_mutated"))
    )
    w8 = int(inp.get("w8_mcp_tools_new", 0)) == 0 and bool(
        inp.get("w8_pack_context_off_autonomy_edge", True)
    )

    wi = [
        {"id": "W1", "pass": w1, "in_gate": True, "deferred": False},
        {"id": "W2", "pass": w2, "in_gate": True, "deferred": False},
        {"id": "W3", "pass": w3, "in_gate": True, "deferred": False},
        {"id": "W4", "pass": w4, "in_gate": True, "deferred": False},
        {"id": "W5", "pass": w5, "in_gate": True, "deferred": False},
        {"id": "W6", "pass": w6, "in_gate": True, "deferred": False},
        {"id": "W7", "pass": w7, "in_gate": True, "deferred": False},
        {"id": "W8", "pass": w8, "in_gate": True, "deferred": False},
    ]
    if not w1:
        reasons.append("w1_working_set_law_failed")
    if not w2:
        reasons.append("w2_world_commit_git_sha_missing")
    if not w3:
        reasons.append("w3_sync_lag_not_met")
    if not w4:
        reasons.append("w4_bidirectional_honesty_failed")
    if not w5:
        reasons.append("w5_lease_isolation_failed")
    if not w6:
        reasons.append("w6_coordination_not_met")
    if not w7:
        reasons.append("w7_brain_safety_failed")
    if not w8:
        reasons.append("w8_edge_honesty_failed")

    required_pass = all(x["pass"] for x in wi if x["in_gate"])
    gate_pass = (
        not fixture_only_refuse
        and required_pass
        and int(inp.get("w4_false_promote_to_main", 0)) == 0
        and not bool(inp.get("w7_maturity_fs_mutated"))
        and int(inp.get("w8_mcp_tools_new", 0)) == 0
        and not bool(inp.get("w4_promote_ready_l5"))
        and unlock_honesty_ok
        and (
            unlock_present
            or (e4_in == E4_ABSENT and not multi_host_claimed_in)
        )
    )

    if gate_pass and not unlock_present:
        posture = POSTURE_SINGLE
        multi_host_claimed = False
    elif gate_pass and unlock_present and multi_host_claimed:
        posture = POSTURE_MULTI
    elif gate_pass:
        posture = POSTURE_SINGLE
    else:
        posture = POSTURE_NOT
        multi_host_claimed = False

    return {
        "ticket": TICKET,
        "epic": EPIC,
        "phase": PHASE,
        "claim_bound": CLAIM_BOUND,
        "ok": True,
        "gate_pass": gate_pass,
        "fleet_posture": posture,
        "multi_host_claimed": multi_host_claimed,
        "unlock_id": UNLOCK_ID,
        "unlock_present": unlock_present,
        "e4_fs_stitch": e4 if not unlock_present else str(inp.get("e4_fs_stitch") or e4),
        "fixture_only": fixture_only,
        "fixture_only_refuse": fixture_only_refuse,
        "live_envelope_present": live,
        "false_promote_to_main": int(inp.get("w4_false_promote_to_main", 0)),
        "maturity_fs_mutated": bool(inp.get("w7_maturity_fs_mutated")),
        "maturity_sha256_pin": MATURITY_SHA256_PIN,
        "mcp_tools_new": int(inp.get("w8_mcp_tools_new", 0)),
        "wi": wi,
        "reasons": reasons,
        "complexity": {
            "aggregate": "O(|W|)",
            "wi_count": WI_COUNT,
            "full_repo_pack": "refused",
            "unbounded_history": "refused",
        },
    }


def unlock_absent_single_host_gate(root: Path | str) -> dict[str, Any]:
    unlock = resolve_unlock(root)
    present = unlock["status"] == "present"
    inp = synthetic_single_host_live_proven()
    inp["unlock_present"] = present
    if not present:
        inp["multi_host_claimed"] = False
        inp["e4_fs_stitch"] = E4_ABSENT
    return evaluate_fleet_gate(inp)


def ci_gate_report(root: Path | str) -> dict[str, Any]:
    unlock = resolve_unlock(root)
    refuse = evaluate_fleet_gate(empty_fixture_only())
    synthetic = evaluate_fleet_gate(synthetic_single_host_live_proven())
    return {
        "ticket": TICKET,
        "ok": True,
        "unlock_present": unlock["status"] == "present",
        "unlock_status": unlock["status"],
        "fixture_only_refuse": {
            "gate_pass": refuse["gate_pass"],
            "fleet_posture": refuse["fleet_posture"],
        },
        "synthetic_single_host_live_proven": {
            "gate_pass": synthetic["gate_pass"],
            "fleet_posture": synthetic["fleet_posture"],
            "multi_host_claimed": synthetic["multi_host_claimed"],
        },
        "maturity_sha256_pin": MATURITY_SHA256_PIN,
        "mcp_tools_new": 0,
    }


def load_live_envelope(path: Path | str) -> dict[str, Any]:
    return json.loads(Path(path).read_text(encoding="utf-8"))
