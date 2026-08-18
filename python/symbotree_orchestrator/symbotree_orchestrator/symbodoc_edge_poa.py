"""SYMBODOC-3810 — Edge-case suite + end-state PoA (cite-and-verify).

Mirrors crates/symbotree-daemon/src/symbodoc_edge_poa.rs. Does not recook
SYMBODOC-3809-session-report.json. mcp_tools_new=0. Chaos concurrent-cite
quarantines with an explicit reason and is not in the EC 12/12 required set.
"""

from __future__ import annotations

import json
from pathlib import Path
from typing import Any

TICKET = "SYMBODOC-3810"
EPIC = "SYMBODOC-3800"
PHASE = 48
HISTORICAL_3809_RHO = 0.3836387434554974
SESSION_FLOOR = 0.40
EVIDENCE_REL = Path("docs/project-files/17-symbodoc/SYMBODOC-3810-endstate-poa-evidence.json")
SESSION_3810_REL = Path("docs/project-files/17-symbodoc/SYMBODOC-3810-session-report.json")
SESSION_3809_REL = Path("docs/project-files/17-symbodoc/SYMBODOC-3809-session-report.json")

REQUIRED_EC = tuple(f"EC{i}" for i in range(1, 13))
REQUIRED_V2 = (
    "V2_adaptive_prefix",
    "V2_must_anchor_99",
    "V2_threshold_floor_16",
    "V2_evolve_empty_delta",
)


def load_json(root: Path, rel: Path) -> dict[str, Any] | None:
    path = root / rel
    if not path.is_file():
        return None
    return json.loads(path.read_text(encoding="utf-8"))


def historical_3809_unmodified(root: Path) -> bool:
    text = (root / SESSION_3809_REL).read_text(encoding="utf-8")
    return (
        "0.3836387434554974" in text
        and '"ticket": "SYMBODOC-3809"' in text
        and '"meets_session_target": false' in text
        and '"dual_baseline_ok": true' in text
    )


def evaluate_committed_evidence(root: Path) -> dict[str, Any]:
    evidence = load_json(root, EVIDENCE_REL)
    session = load_json(root, SESSION_3810_REL)
    hist_ok = historical_3809_unmodified(root)
    if evidence is None:
        return {
            "gate_pass": False,
            "reason": "missing_poa_json",
            "historical_3809_unmodified": hist_ok,
        }
    rows = {row["id"]: row for row in evidence.get("rows", [])}
    residuals: list[str] = []
    for eid in REQUIRED_EC:
        st = (rows.get(eid) or {}).get("status")
        if st != "pass":
            residuals.append(f"{eid}:{st or 'missing'}")
    for vid in REQUIRED_V2:
        st = (rows.get(vid) or {}).get("status")
        if st != "pass":
            residuals.append(f"{vid}:{st or 'missing'}")
    rho = None
    dual = False
    hat = 0
    short = False
    if session is not None:
        rho = float(session.get("session_reduction_ratio") or 0)
        dual = bool(session.get("dual_baseline_ok"))
        hat = int(session.get("baseline_pages_per_turn") or 0)
        short = isinstance(session.get("short_session"), dict)
        if session.get("mcp_tools_new") != 0:
            residuals.append("mcp_tools_new")
    else:
        residuals.append("missing_3810_session_report")
    if not hist_ok:
        residuals.append("3809_mutated")
    if not short:
        residuals.append("short_session_omitted")
    rho_ok = dual and hat >= 2 and rho is not None and rho + 1e-15 >= SESSION_FLOOR
    if not rho_ok:
        residuals.append(f"rho={rho}")
    chaos = rows.get("CHAOS_concurrent_cite") or {}
    if chaos.get("status") not in {"pass", "quarantine", None}:
        residuals.append("chaos_concurrent_not_honest")
    gate = (
        not residuals
        and bool(evidence.get("gate_pass")) is True
        and int(evidence.get("mcp_tools_new") or 1) == 0
    )
    # Evidence gate_pass must match the recomputed predicate (no silent close).
    claimed = bool(evidence.get("gate_pass"))
    recomputed = (
        all((rows.get(i) or {}).get("status") == "pass" for i in REQUIRED_EC)
        and all((rows.get(i) or {}).get("status") == "pass" for i in REQUIRED_V2)
        and int(evidence.get("mcp_tools_new") or 1) == 0
        and hist_ok
        and short
        and rho_ok
    )
    if claimed != recomputed:
        residuals.append(f"claimed_gate_pass={claimed} recomputed={recomputed}")
        gate = False
    return {
        "ticket": TICKET,
        "epic": EPIC,
        "phase": PHASE,
        "gate_pass": gate and recomputed,
        "claimed_gate_pass": claimed,
        "recomputed_gate_pass": recomputed,
        "residuals": residuals,
        "session_rho": rho,
        "historical_3809_rho": HISTORICAL_3809_RHO,
        "dual_baseline_ok": dual,
        "hat_p": hat,
        "short_session_present": short,
        "historical_3809_unmodified": hist_ok,
        "mcp_tools_new": evidence.get("mcp_tools_new"),
    }
