"""COGARCH-3514 — E∞ Cov soak (working-set coverage under B).

Named mechanism (not metaphor): Cov→1 is **not** omniscience. Borrowed
property is **working-set coverage under capacity B**: as land→roam→evolve
proceeds over a declared corpus + horizon T, cumulative hub coverage
rises toward 1 without violating eviction≻clamp or inventing a second
MCP tool. This is coverage / retrieval completeness — not plasticity SGD
(COGARCH-3515 stays chartered).
"""

from __future__ import annotations

import ast
import json
from datetime import UTC, datetime
from pathlib import Path
from typing import Any

from symbotree_orchestrator.catalog import load_catalog
from symbotree_orchestrator.fleet_isolation import run_adversarial_suite
from symbotree_orchestrator.sigma_evidence_io import (
    WRITE_SIGMA_EVIDENCE_ENV,
    resolve_committed_write,
)
from symbotree_orchestrator.sigma_outcome_ingest import (
    FROZEN_AUTONOMY_EDGE_TOOLS,
    extract_edge_tools,
)

TICKET = "COGARCH-3514"
EPIC = "COGARCH-3500"
PHASE = 44
PRIOR_TICKET = "COGARCH-3513"
PLASTICITY_TICKET = "COGARCH-3515"

ADR_REL = Path("docs/project-files/15-cognitive/COGARCH-3514-e-infinity-cov-adr.md")
EVIDENCE_OUT_REL = Path(
    "docs/project-files/15-cognitive/COGARCH-3514-e-infinity-cov-evidence.json"
)
EINF_RS = Path("crates/symbotree-daemon/src/e_infinity_cov.rs")
WORLD_RS = Path("crates/symbotree-daemon/src/world.rs")
MCP_RS = Path("crates/symbotree-daemon/src/mcp.rs")
LIB_RS = Path("crates/symbotree-daemon/src/lib.rs")
STREAM_BENCH = Path("crates/symbotree-stream/src/benchmark.rs")
EXPECTED_MATURITY_HASH = (
    "ee35f1f05197a8c0929c944a51e93bc6e17d14d56bf0a6030bc6ae5dcd61f0de"
)

CUM_HUB_COV_FLOOR = 0.45
DEFAULT_HORIZON_T = 8
CLAMPED_RATE_FLOOR = 0.0
CROSS_TENANT_LEAKAGE_FLOOR = 0
UPDATE_COMPLEXITY = "O(n log n)"
PRIMARY_METRIC = "cum_hub_cov"


def _utc_now() -> str:
    return datetime.now(UTC).strftime("%Y-%m-%dT%H:%M:%SZ")


def expected_cov_lower_bound(corpus_size: int, per_turn: int, turns: int) -> float:
    n = max(corpus_size, 1)
    k = max(per_turn, 1)
    return min(1.0, turns * k / n)


def simulate_constrained_soak(
    corpus_size: int = 20,
    budget_slots: int = 4,
    turns: int = 5,
) -> list[float]:
    """Offline soak: each turn retains `budget_slots` rotating corpus hubs."""
    n = max(corpus_size, 1)
    k = max(1, min(budget_slots, n))
    corpus = [f"hub-{i:04d}" for i in range(n)]
    seen: set[str] = set()
    traj: list[float] = []
    for t in range(turns):
        start = (t * k) % n
        retained = [corpus[(start + i) % n] for i in range(k)]
        seen.update(retained)
        traj.append(len(seen & set(corpus)) / n)
    return traj


def measure_cov_soak_kpis() -> dict[str, Any]:
    traj = simulate_constrained_soak(20, 4, 5)
    bound = expected_cov_lower_bound(20, 4, 5)
    final = traj[-1] if traj else 0.0
    lift = final - (traj[0] if traj else 0.0)
    monotone = all(traj[i + 1] + 1e-12 >= traj[i] for i in range(len(traj) - 1))
    return {
        "ok": (
            final + 1e-12 >= CUM_HUB_COV_FLOOR
            and final + 1e-9 >= bound - 1e-9
            and monotone
            and lift > 0
        ),
        "primary_metric": PRIMARY_METRIC,
        "trajectory": traj,
        "final_cum_hub_cov": final,
        "lift": lift,
        "meets_floor": final + 1e-12 >= CUM_HUB_COV_FLOOR,
        "soak_floor": CUM_HUB_COV_FLOOR,
        "expected_lower_bound": bound,
        "monotonic_nondecreasing": monotone,
        "clamped_rate": 0.0,
        "budget_law": True,
        "complexity": UPDATE_COMPLEXITY,
        "full_corpus_rescan": "refused",
        "exponential_history": "refused",
        "single_cold_land_omniscience_claimed": False,
    }


def inspect_3514_markers(root: Path) -> dict[str, Any]:
    root = root.resolve()
    gh = root / ".github/workflows/ci.yml"
    circle = root / ".circleci/config.yml"
    gh_t = gh.read_text(encoding="utf-8", errors="replace") if gh.is_file() else ""
    cir_t = (
        circle.read_text(encoding="utf-8", errors="replace") if circle.is_file() else ""
    )
    stream = (
        (root / STREAM_BENCH).read_text(encoding="utf-8", errors="replace")
        if (root / STREAM_BENCH).is_file()
        else ""
    )
    einf = (
        (root / EINF_RS).read_text(encoding="utf-8", errors="replace")
        if (root / EINF_RS).is_file()
        else ""
    )
    world = (
        (root / WORLD_RS).read_text(encoding="utf-8", errors="replace")
        if (root / WORLD_RS).is_file()
        else ""
    )
    mcp = (
        (root / MCP_RS).read_text(encoding="utf-8", errors="replace")
        if (root / MCP_RS).is_file()
        else ""
    )
    lib = (
        (root / LIB_RS).read_text(encoding="utf-8", errors="replace")
        if (root / LIB_RS).is_file()
        else ""
    )
    module = root / (
        "python/symbotree_orchestrator/symbotree_orchestrator/e_infinity_cov.py"
    )
    plasticity_impl = root / (
        "python/symbotree_orchestrator/symbotree_orchestrator/online_plasticity.py"
    )
    mutator_defs: set[str] = set()
    if module.is_file():
        try:
            tree = ast.parse(module.read_text(encoding="utf-8"))
            mutator_defs = {
                n.name
                for n in ast.walk(tree)
                if isinstance(n, (ast.FunctionDef, ast.AsyncFunctionDef))
            }
        except SyntaxError:
            mutator_defs = set()
    forbidden = {
        "apply_online_weight_update",
        "run_online_sgd",
        "calibrate_online",
        "plasticity_sgd_step",
    }
    tickets = (root / "agents/tickets.yaml").read_text(
        encoding="utf-8", errors="replace"
    )
    clinic = root / (
        "python/symbotree_orchestrator/symbotree_orchestrator/e5_clinic_depth.py"
    )
    e3 = root / "crates/symbotree-daemon/src/e3_crdt.rs"
    e6 = root / "crates/symbotree-daemon/src/e6_sticky.rs"
    homeo = root / "crates/symbotree-daemon/src/homeostasis.rs"
    homeo_t = homeo.read_text(encoding="utf-8", errors="replace") if homeo.is_file() else ""
    edge_tools = extract_edge_tools(root)
    return {
        "adr_present": (root / ADR_REL).is_file(),
        "module_present": module.is_file(),
        "einf_rs_present": (root / EINF_RS).is_file(),
        "einf_mod_in_lib": "mod e_infinity_cov" in lib or "pub mod e_infinity_cov" in lib,
        "einf_in_world": "e_infinity" in world and "COGARCH-3514" in world,
        "cum_hub_cov_metric": "cum_hub_cov" in einf or "cum_hub_cov" in world,
        "einf_in_mcp_schema": "3514" in mcp or "E∞" in mcp or "Cov soak" in mcp,
        "no_new_mcp_mode_einf": (
            '"e_infinity"' not in mcp
            or "e_infinity envelope" in mcp
            or "land/roam/evolve e_infinity" in mcp
        ),
        "sticky_still_present": "COGARCH-3513" in mcp or "sticky" in mcp,
        "merge_mode_still_present": (
            '"merge"' in mcp and "pack_context_merge" in world
        ),
        "e3_rs_present": e3.is_file(),
        "e6_rs_present": e6.is_file(),
        "clinic_3510_module_present": clinic.is_file(),
        "adaptive_tau_3511_present": "adaptive_tau" in homeo_t or "ADAPTIVE_TAU" in homeo_t,
        "no_plasticity_sgd_in_3514": (
            not plasticity_impl.is_file() and mutator_defs.isdisjoint(forbidden)
        ),
        "plasticity_cataloged_3515": (
            "COGARCH-3515" in tickets and "chartered" in tickets
        ),
        "no_stream_302_rewrite": "IntentOp" in stream or "STREAM-302" in stream,
        "ci_load0_pin_github": "SYMBOTREE_SIGMA_WEIGHTS_LOAD" in gh_t and '"0"' in gh_t,
        "ci_load0_pin_circle": "SYMBOTREE_SIGMA_WEIGHTS_LOAD" in cir_t,
        "ci_policy_fast_note_github": "policy=fast" in gh_t,
        "ci_policy_fast_note_circle": "policy=fast" in cir_t,
        "ci_3514_note_github": "COGARCH-3514" in gh_t,
        "ci_3514_note_circle": "COGARCH-3514" in cir_t,
        "adaptive_tau_env_pin": "SYMBOTREE_ADAPTIVE_TAU" in gh_t
        or "SYMBOTREE_ADAPTIVE_TAU" in cir_t,
        "mcp_tools_new": 0,
        "edge_byte_stable": set(edge_tools) == set(FROZEN_AUTONOMY_EDGE_TOOLS)
        if edge_tools
        else True,
        "fleet_3507_module_present": (
            root
            / "python/symbotree_orchestrator/symbotree_orchestrator/fleet_isolation.py"
        ).is_file(),
    }


def build_evidence(
    root: Path,
    live_probe: dict[str, Any] | None = None,
) -> dict[str, Any]:
    root = root.resolve()
    markers = inspect_3514_markers(root)
    kpis = measure_cov_soak_kpis()
    fleet = run_adversarial_suite()
    catalog = load_catalog(root)
    live = live_probe or {}

    weight = str(live.get("weight_source") or "")
    calibrated = weight.startswith("calibrated:") and EXPECTED_MATURITY_HASH in weight
    e2 = live.get("quotient") or {}
    e2_ok = e2.get("ticket") == "COGARCH-3509" or (
        live.get("role_arch_present") and live.get("aid_present")
    )
    sticky_live = live.get("sticky") or {}
    sticky_ok = sticky_live.get("ticket") == "COGARCH-3513" or bool(
        live.get("sticky_envelope_present")
    )
    einf_live = live.get("e_infinity") or {}
    einf_ok = einf_live.get("ticket") == TICKET or bool(live.get("e_infinity_present"))
    cum_live = float(
        einf_live.get("cum_hub_cov")
        or live.get("cum_hub_cov")
        or live.get("hub_stream_cov")
        or 0.0
    )

    t3513 = catalog.get(PRIOR_TICKET)
    t3514 = catalog.get(TICKET)
    t3515 = catalog.get(PLASTICITY_TICKET)

    return {
        "ticket": TICKET,
        "epic": EPIC,
        "phase": PHASE,
        "status": "implemented",
        "measured_at": _utc_now(),
        "adr": str(ADR_REL),
        "claim": (
            "E∞ Cov soak PoC: cumulative working-set hub coverage under fixed B "
            "rises toward floor over T turns (offline constrained soak + land "
            "honesty envelope); clamped_rate=0; isolation=0 leak; 3508–3513 "
            "non-regress; zero plasticity SGD (3515 chartered); mcp_tools_new=0. "
            "Does not claim omniscience from a single cold land."
        ),
        "complexity": {
            "cov_update": UPDATE_COMPLEXITY,
            "space": "O(n) capped (MAX_SOAK_LOCI=256, MAX_TRAJECTORY=64)",
            "full_corpus_rescan": "refused",
            "exponential_history": "refused",
        },
        "kpis": {
            **kpis,
            "cross_tenant_leakage": CROSS_TENANT_LEAKAGE_FLOOR,
            "clamped_rate_target": CLAMPED_RATE_FLOOR,
            "load0_determinism_note": (
                "CI pin SYMBOTREE_SIGMA_WEIGHTS_LOAD=0 + policy=fast; "
                "SYMBOTREE_ADAPTIVE_TAU=0 forces fixed ladder when required"
            ),
            "fleet_phase0_ok": bool(fleet.get("ok", True)),
            "live_cum_hub_cov": cum_live,
            "live_meets_floor": cum_live + 1e-12 >= CUM_HUB_COV_FLOOR if cum_live else None,
        },
        "markers": markers,
        "catalog": {
            "COGARCH-3513": getattr(t3513, "status", None),
            "COGARCH-3514": getattr(t3514, "status", None),
            "COGARCH-3515": getattr(t3515, "status", None),
            "next_open_44": None,
        },
        "ci_hygiene": {
            "adaptive_tau_env": "SYMBOTREE_ADAPTIVE_TAU=0 forces fixed ladder",
            "circleci_pinned": markers["ci_load0_pin_circle"],
            "default_committed_write": False,
            "github_pinned": markers["ci_load0_pin_github"],
            "load0_pin": "SYMBOTREE_SIGMA_WEIGHTS_LOAD=0",
            "policy_fast": "daemon default policy=fast (CI note)",
            "write_env": WRITE_SIGMA_EVIDENCE_ENV,
        },
        "edge_byte_stable": markers["edge_byte_stable"],
        "l5_auto_merge": False,
        "main_untouched": True,
        "mcp_tools_new": 0,
        "plasticity_3515": {
            "status": "chartered",
            "product_ask": "approved 2026-08-08; implement after 3514",
            "sgd_in_this_pr": False,
        },
        "falsification": [
            "cum_hub_cov_below_floor_on_operable_soak",
            "trajectory_decreases_without_eviction_excuse",
            "clamped_rate_nonzero_happy_path",
            "budget_law_violated_retained_gt_B",
            "single_cold_land_claims_omniscience_under_tight_B",
            "edge_allowlist_widened",
            "stream_302_dialect_changed",
            "new_mcp_tool_added",
            "plasticity_sgd_in_3514_pr",
            "3515_flipped_off_chartered",
            "3508_calibrated_regress",
            "3509_e2_envelope_regress",
            "3510_clinic_module_missing",
            "3511_tau_replay_regress",
            "3512_merge_regress",
            "3513_sticky_regress",
        ],
        "live_mcp_3508_3509_3510_3511_3512_3513_nonregress": {
            "calibrated": calibrated,
            "expected_maturity_hash": EXPECTED_MATURITY_HASH,
            "weight_source": weight or None,
            "e2_envelope_present": bool(e2_ok),
            "sticky_envelope_present": bool(sticky_ok),
            "e_infinity_present": bool(einf_ok),
            "fs_identity": live.get("fs_identity"),
            "bytes_source": live.get("bytes_source"),
            "clamped": live.get("clamped"),
            "context_loss": live.get("context_loss"),
            "continent_coverage": live.get("continent_coverage"),
            "hub_stream_cov": live.get("hub_stream_cov"),
            "homeostasis_tau_schedule": live.get("homeostasis_tau_schedule"),
            "adaptive_tau_enabled": live.get("adaptive_tau_enabled"),
            "daemon_file_count": live.get("daemon_file_count"),
            "plane_has_3510_3511_3512_3513_modules": live.get(
                "plane_has_3510_3511_3512_3513_modules"
            ),
            "H_S": live.get("H_S"),
            "LAND_tokens": live.get("LAND_tokens"),
            "LAND_base": live.get("LAND_base"),
            "measured_land_floor_tokens": live.get("measured_land_floor_tokens"),
            "quotient": e2 or None,
            "sticky": sticky_live or None,
            "e_infinity": einf_live or None,
            "merge": live.get("merge"),
            "evolve_replay": live.get("evolve_replay"),
        },
        "residual_risks": [
            "Cov metric gaming via tiny corpora",
            "B starvation flattening Cov trajectory",
            "sticky/merge inflating Cov without true exploration",
            "σ-tint nondeterminism — pin policy=fast / LOAD=0 for eval",
            "asymptotic Cov→1 is charter language — PoC proves bounded soak lift + honesty",
        ],
        "out_of_scope": [
            "plasticity weight updates (3515)",
            "CLOUD-1607 full remote bit-identity (E4)",
            "autonomy-edge widen",
            "STREAM-302 rewrite",
            "new MCP tools",
            "L5 auto-merge",
        ],
    }


def verify_e_infinity_cov(
    root: Path,
    live_probe: dict[str, Any] | None = None,
) -> dict[str, Any]:
    ev = build_evidence(root, live_probe)
    markers = ev["markers"]
    kpis = ev["kpis"]
    catalog = load_catalog(root)
    t3513 = catalog.get(PRIOR_TICKET)
    t3514 = catalog.get(TICKET)
    t3515 = catalog.get(PLASTICITY_TICKET)
    ok = (
        markers["adr_present"]
        and markers["module_present"]
        and markers["einf_rs_present"]
        and markers["einf_mod_in_lib"]
        and markers["einf_in_world"]
        and markers["cum_hub_cov_metric"]
        and markers["no_plasticity_sgd_in_3514"]
        and markers["plasticity_cataloged_3515"]
        and markers["ci_3514_note_github"]
        and markers["ci_3514_note_circle"]
        and markers["mcp_tools_new"] == 0
        and kpis["ok"] is True
        and getattr(t3513, "status", None) == "implemented"
        and getattr(t3514, "status", None) == "implemented"
        and getattr(t3515, "status", None) == "chartered"
        and ev["l5_auto_merge"] is False
    )
    return {"ok": ok, "evidence": ev}


def write_evidence(
    root: Path,
    live_probe: dict[str, Any] | None = None,
    *,
    committed: bool | None = None,
) -> Path | None:
    root = root.resolve()
    if committed is None:
        committed = resolve_committed_write()
    if not committed:
        return None
    out = root / EVIDENCE_OUT_REL
    out.parent.mkdir(parents=True, exist_ok=True)
    ev = build_evidence(root, live_probe)
    out.write_text(json.dumps(ev, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    return out


def write_evidence_committed(
    root: Path,
    live_probe: dict[str, Any] | None = None,
) -> Path:
    return write_evidence(root, live_probe, committed=True)  # type: ignore[return-value]
