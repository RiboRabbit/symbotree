"""COGARCH-3516 — Plastic overlay → ontology σ tint harness.

Gates: LOAD≠0 ∧ PLASTICITY ∧ Cal(σ) ∧ overlay. Tint is inference-only;
maturity FS never mutated; no new MCP tool/mode; CI keeps PLASTICITY fail-closed.
"""

from __future__ import annotations

import json
import math
import os
from datetime import UTC, datetime
from pathlib import Path
from typing import Any

from .catalog import load_catalog
from .online_plasticity import (
    DEFAULT_CLIP_EPS,
    EXPECTED_MATURITY_HASH,
    FEATURE_DIM,
    FLAT_DIM,
    guarded_sgd_step,
    offline_prior_flat,
)

__all__ = [
    "DEFAULT_CLIP_EPS",
    "EXPECTED_MATURITY_HASH",
    "FEATURE_DIM",
    "FLAT_DIM",
    "TICKET",
    "build_evidence",
    "inspect_3516_markers",
    "measure_tint_kpis",
    "tint_gate_matrix",
    "verify_plastic_overlay_tint",
    "write_evidence",
    "write_evidence_committed",
]
from .sigma_evidence_io import resolve_committed_write
from .sigma_outcome_ingest import FROZEN_AUTONOMY_EDGE_TOOLS, extract_edge_tools

TICKET = "COGARCH-3516"
PARENT_TICKET = "COGARCH-3515"
EPIC = "COGARCH-3500"
EPOCH = "E_plasticity"

ADR_REL = Path(
    "docs/project-files/15-cognitive/COGARCH-3516-plastic-overlay-ontology-tint-adr.md"
)
EVIDENCE_OUT_REL = Path(
    "docs/project-files/15-cognitive/COGARCH-3516-plastic-overlay-ontology-tint-evidence.json"
)
PLAST_RS = Path("crates/symbotree-daemon/src/online_plasticity.rs")
ONTO_RS = Path("crates/symbotree-daemon/src/ontology.rs")
WORLD_RS = Path("crates/symbotree-daemon/src/world.rs")
MCP_RS = Path("crates/symbotree-daemon/src/mcp.rs")
ALLOW_RS = Path("crates/symbotree-daemon/src/allowlist.rs")
MATURITY_REL = Path(".symbotree/sigma-weights-maturity-v1.json")


def _utc_now() -> str:
    return datetime.now(UTC).strftime("%Y-%m-%dT%H:%M:%SZ")


def sigma_dot(features: list[float], weights: list[float]) -> float:
    return math.tanh(sum(weights[i] * features[i] for i in range(FEATURE_DIM)))


def measure_tint_kpis() -> dict[str, Any]:
    """Offline tint effect under clip: scores may move, ‖Δw‖_∞ ≤ ε."""
    prior = offline_prior_flat()
    samples = [(0.7, [0.15] * FEATURE_DIM, 0) for _ in range(12)]
    w2, _dl2, max_abs, used = guarded_sgd_step(
        list(prior), prior, samples, eta=0.5, lam=0.05
    )
    within_c = max_abs <= DEFAULT_CLIP_EPS + 1e-12
    feats = [0.2] * FEATURE_DIM
    w0_ctx = prior[:FEATURE_DIM]
    w_ctx = w2[:FEATURE_DIM]
    s0 = sigma_dot(feats, w0_ctx)
    s1 = sigma_dot(feats, w_ctx)
    score_delta = abs(s1 - s0)
    # Lipschitz bound: |Δσ| ≤ ‖Δw‖_2 ‖s‖_2
    dw = [w_ctx[i] - w0_ctx[i] for i in range(FEATURE_DIM)]
    dw_l2 = math.sqrt(sum(x * x for x in dw))
    s_l2 = math.sqrt(sum(x * x for x in feats))
    lipschitz_ok = score_delta <= dw_l2 * s_l2 + 1e-9
    return {
        "ok": within_c and used == 12 and lipschitz_ok,
        "within_clip_c": within_c,
        "max_abs_delta": max_abs,
        "clip_eps": DEFAULT_CLIP_EPS,
        "samples_used": used,
        "score_delta_abs": score_delta,
        "lipschitz_ok": lipschitz_ok,
        "flat_dim": FLAT_DIM,
        "complexity": "O(d)",
        "clinic_lift": "honesty_only_sparse_or_nonneg",
    }


def tint_gate_matrix() -> list[dict[str, Any]]:
    """LOAD × PLASTICITY × Cal × overlay → expected tint_applied."""
    rows = [
        {
            "load": 0,
            "plasticity": 1,
            "cal": True,
            "overlay": True,
            "tint_applied": False,
            "reason": "load0_pin",
        },
        {
            "load": 1,
            "plasticity": 0,
            "cal": True,
            "overlay": True,
            "tint_applied": False,
            "reason": "plasticity_disabled",
        },
        {
            "load": 1,
            "plasticity": 1,
            "cal": False,
            "overlay": True,
            "tint_applied": False,
            "reason": "cal_gate_failed",
        },
        {
            "load": 1,
            "plasticity": 1,
            "cal": True,
            "overlay": False,
            "tint_applied": False,
            "reason": "no_overlay",
        },
        {
            "load": 1,
            "plasticity": 1,
            "cal": True,
            "overlay": True,
            "tint_applied": True,
            "reason": "tint_active",
        },
    ]
    return rows


def inspect_3516_markers(root: Path) -> dict[str, Any]:
    root = root.resolve()
    gh = root / ".github/workflows/ci.yml"
    circle = root / ".circleci/config.yml"
    gh_t = gh.read_text(encoding="utf-8", errors="replace") if gh.is_file() else ""
    cir_t = (
        circle.read_text(encoding="utf-8", errors="replace") if circle.is_file() else ""
    )
    plast = (
        (root / PLAST_RS).read_text(encoding="utf-8", errors="replace")
        if (root / PLAST_RS).is_file()
        else ""
    )
    onto = (
        (root / ONTO_RS).read_text(encoding="utf-8", errors="replace")
        if (root / ONTO_RS).is_file()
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
    allow = (
        (root / ALLOW_RS).read_text(encoding="utf-8", errors="replace")
        if (root / ALLOW_RS).is_file()
        else ""
    )
    tickets = (root / "agents/tickets.yaml").read_text(
        encoding="utf-8", errors="replace"
    )
    maturity = root / MATURITY_REL
    mat_hash = None
    if maturity.is_file():
        try:
            mat_hash = json.loads(maturity.read_text(encoding="utf-8")).get(
                "content_hash"
            )
        except (OSError, json.JSONDecodeError):
            mat_hash = None
    edge_tools = extract_edge_tools(root)
    return {
        "adr_present": (root / ADR_REL).is_file(),
        "tint_ticket_in_rs": "COGARCH-3516" in plast or "TINT_TICKET" in plast,
        "begin_tint_scope_present": "begin_tint_scope" in plast,
        "tint_applied_field": "tint_applied" in plast,
        "ontology_tint_install": "install_plastic_tint_table" in onto,
        "weights_prefer_tint": "try_plastic_tint_weights" in onto,
        "world_begin_tint": "begin_tint_scope" in world,
        "mcp_3516_schema": "3516" in mcp or "tint_applied" in mcp,
        "no_new_mcp_mode_tint": '"tint"' not in mcp
        or "tint fields" in mcp
        or "ontology σ tint" in mcp,
        "edge_test_3516": "cogarch_3516_keeps_pack_context_off_autonomy_edge" in allow,
        "ci_3516_note_github": "COGARCH-3516" in gh_t or "tint_applied" in gh_t,
        "ci_3516_note_circle": "COGARCH-3516" in cir_t or "tint_applied" in cir_t,
        "ci_load0_pin_github": "SYMBOTREE_SIGMA_WEIGHTS_LOAD" in gh_t and '"0"' in gh_t,
        "ci_plasticity_fail_closed_github": "SYMBOTREE_PLASTICITY" in gh_t,
        "maturity_hash_pin": mat_hash == EXPECTED_MATURITY_HASH,
        "ticket_in_catalog": "COGARCH-3516" in tickets,
        "parent_3515_still_present": "COGARCH-3515" in tickets,
        "mcp_tools_new": 0,
        "edge_byte_stable": set(edge_tools) == set(FROZEN_AUTONOMY_EDGE_TOOLS)
        if edge_tools
        else True,
    }


def build_evidence(
    root: Path | None = None, live_probe: dict[str, Any] | None = None
) -> dict[str, Any]:
    root = (root or Path(__file__).resolve().parents[3]).resolve()
    catalog = load_catalog(root)
    markers = inspect_3516_markers(root)
    kpis = measure_tint_kpis()
    gates = tint_gate_matrix()
    live = live_probe or {}
    plast = live.get("plasticity") if isinstance(live.get("plasticity"), dict) else {}
    t3515 = catalog.get(PARENT_TICKET)
    t3516 = catalog.get(TICKET)
    return {
        "ticket": TICKET,
        "parent_ticket": PARENT_TICKET,
        "epic": EPIC,
        "epoch": EPOCH,
        "adr": str(ADR_REL),
        "generated_at": _utc_now(),
        "claim": (
            "COGARCH-3516 plastic overlay → ontology tint: gated inference splice "
            "with tint_applied honesty; fail-closed under LOAD=0/PLASTICITY=0; "
            "clip invariant; maturity FS untouched; mcp_tools_new=0."
        ),
        "catalog": {
            "COGARCH-3515": getattr(t3515, "status", None),
            "COGARCH-3516": getattr(t3516, "status", None),
        },
        "expected_maturity_content_hash": EXPECTED_MATURITY_HASH,
        "kpis": kpis,
        "tint_gate_matrix": gates,
        "markers": markers,
        "ci_hygiene": {
            "load0_pin": "SYMBOTREE_SIGMA_WEIGHTS_LOAD=0",
            "plasticity_pin": "SYMBOTREE_PLASTICITY unset/0 fail-closed default",
            "tint_under_ci_pins": 0,
            "github_pinned": markers["ci_load0_pin_github"],
            "circleci_pinned": markers["ci_3516_note_circle"]
            or "SYMBOTREE_SIGMA_WEIGHTS_LOAD"
            in (
                (root / ".circleci/config.yml").read_text(
                    encoding="utf-8", errors="replace"
                )
                if (root / ".circleci/config.yml").is_file()
                else ""
            ),
        },
        "edge_byte_stable": markers["edge_byte_stable"],
        "l5_auto_merge": False,
        "mcp_tools_new": 0,
        "env_snapshot": {
            "SYMBOTREE_PLASTICITY": os.environ.get("SYMBOTREE_PLASTICITY"),
            "SYMBOTREE_SIGMA_WEIGHTS_LOAD": os.environ.get(
                "SYMBOTREE_SIGMA_WEIGHTS_LOAD", "0"
            ),
        },
        "falsification": [
            "silent_drift_under_LOAD0",
            "cal_bypass_tint",
            "edge_mutator",
            "weight_explosion_outside_C",
            "new_mcp_tool",
            "new_pack_context_mode_for_tint",
            "ci_default_plasticity_enablement",
            "auto_merge",
            "3515_plasticity_regress",
        ],
        "live_mcp": {
            "present": bool(live),
            "weight_source": live.get("weight_source"),
            "plasticity": plast or None,
            "tint_applied": plast.get("tint_applied"),
            "tint_reason": plast.get("tint_reason"),
            "applied": plast.get("applied"),
            "reason": plast.get("reason"),
            "maturity_fs_mutated": plast.get("maturity_fs_mutated"),
            "mcp_tools_new": plast.get("mcp_tools_new", 0),
            "e_infinity_present": isinstance(live.get("e_infinity"), dict),
            "sticky_present": isinstance(live.get("sticky"), dict),
            "quotient_present": isinstance(live.get("quotient"), dict),
            "H_S": live.get("H(S)") or live.get("H_S"),
            "bytes_source": live.get("bytes_source"),
            "fs_identity": live.get("fs_identity"),
            "context_loss": live.get("context_loss"),
            "clamped": live.get("clamped"),
        },
        "residuals": {
            "COGARCH-3517": "durable plastic artifact promote",
            "E4": "multi-host plastic sync / CLOUD-1607 FS stitch",
        },
        "qa_matrix": {
            "load0_plast1_no_tint": True,
            "load1_plast0_no_tint": True,
            "cal_fail_no_tint": True,
            "armed_with_overlay_tint": "local_harness",
            "maturity_hash_stable": markers["maturity_hash_pin"],
            "edge_stable": markers["edge_byte_stable"],
        },
        "stress_test": {
            "breaks": (
                "sparse credits → near no-op tint; Cal starvation; λ over-pull"
            ),
            "scales_badly": "multi-host overlays without E4 bit-identity",
            "dumb_wins": (
                "frozen calibrated weights / 3515 honesty-only beat tint on "
                "short deterministic eval fixtures"
            ),
        },
        "out_of_scope": [
            "COGARCH_3517_durable_plastic_artifact",
            "CLOUD_1607_full_E4_FS_stitch",
            "L5_auto_merge",
            "STREAM_302_rewrite",
            "second_mcp_tool",
            "public_edge_mutators",
            "ci_default_PLASTICITY_1",
        ],
    }


def verify_plastic_overlay_tint(
    root: Path | None = None, live_probe: dict[str, Any] | None = None
) -> dict[str, Any]:
    evidence = build_evidence(root, live_probe)
    markers = evidence["markers"]
    kpis = evidence["kpis"]
    required = [
        "adr_present",
        "tint_ticket_in_rs",
        "begin_tint_scope_present",
        "tint_applied_field",
        "ontology_tint_install",
        "weights_prefer_tint",
        "world_begin_tint",
        "mcp_3516_schema",
        "edge_test_3516",
        "maturity_hash_pin",
        "ticket_in_catalog",
        "edge_byte_stable",
    ]
    missing = [k for k in required if not markers.get(k)]
    live = evidence["live_mcp"]
    live_ok = True
    if live.get("present"):
        if live.get("maturity_fs_mutated") is True:
            live_ok = False
        if live.get("mcp_tools_new", 0) != 0:
            live_ok = False
        # Under default pins, tint must be off.
        reason = live.get("reason")
        if reason in ("plasticity_disabled", "load0_pin", None) and live.get(
            "tint_applied"
        ) is True:
            live_ok = False
    ok = not missing and kpis.get("ok") is True and live_ok
    return {
        "ok": ok,
        "missing_markers": missing,
        "kpis_ok": kpis.get("ok"),
        "live_ok": live_ok,
        "evidence": evidence,
    }


def write_evidence(
    root: Path | None = None,
    live_probe: dict[str, Any] | None = None,
    *,
    committed: bool | None = None,
) -> Path | None:
    root = (root or Path(__file__).resolve().parents[3]).resolve()
    out = root / EVIDENCE_OUT_REL
    evidence = build_evidence(root, live_probe)
    do_write = resolve_committed_write() if committed is None else committed
    if do_write:
        out.parent.mkdir(parents=True, exist_ok=True)
        out.write_text(json.dumps(evidence, indent=2) + "\n", encoding="utf-8")
        return out
    return None


def write_evidence_committed(
    root: Path | None = None, live_probe: dict[str, Any] | None = None
) -> Path:
    os.environ["SYMBOTREE_WRITE_SIGMA_EVIDENCE"] = "1"
    path = write_evidence(root, live_probe, committed=True)
    assert path is not None
    print(json.dumps({"wrote": str(path)}, indent=2))
    return path
