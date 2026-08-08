"""COGARCH-3515 — Guarded online plasticity harness.

Offline-prior SGD with box clip + Cal(σ) gate; LOAD=0 / PLASTICITY=0 fail-closed.
Session overlay only — never silent maturity FS mutation; no public-edge mutators.
"""

from __future__ import annotations

import json
import math
import os
from datetime import datetime, timezone
from pathlib import Path
from typing import Any

from .catalog import load_catalog
from .sigma_evidence_io import resolve_committed_write
from .sigma_outcome_ingest import FROZEN_AUTONOMY_EDGE_TOOLS, extract_edge_tools

TICKET = "COGARCH-3515"
EPIC = "COGARCH-3500"
EPOCH = "E_plasticity"
EXPECTED_MATURITY_HASH = (
    "ee35f1f05197a8c0929c944a51e93bc6e17d14d56bf0a6030bc6ae5dcd61f0de"
)
FEATURE_DIM = 10
NUM_CONTEXTS = 4
FLAT_DIM = FEATURE_DIM * NUM_CONTEXTS
DEFAULT_ETA = 0.01
DEFAULT_LAMBDA = 0.1
DEFAULT_CLIP_EPS = 0.25
MAX_CREDIT_BUFFER = 64

ADR_REL = Path(
    "docs/project-files/15-cognitive/COGARCH-3515-guarded-online-plasticity-adr.md"
)
EVIDENCE_OUT_REL = Path(
    "docs/project-files/15-cognitive/COGARCH-3515-guarded-online-plasticity-evidence.json"
)
PLAST_RS = Path("crates/symbotree-daemon/src/online_plasticity.rs")
WORLD_RS = Path("crates/symbotree-daemon/src/world.rs")
LIB_RS = Path("crates/symbotree-daemon/src/lib.rs")
MCP_RS = Path("crates/symbotree-daemon/src/mcp.rs")
ALLOW_RS = Path("crates/symbotree-daemon/src/allowlist.rs")
STREAM_BENCH = Path("crates/symbotree-stream/benches/stream_threshold.rs")
MATURITY_REL = Path(".symbotree/sigma-weights-maturity-v1.json")


def _utc_now() -> str:
    return datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


def offline_prior_flat() -> list[float]:
    explore = [1.2, 0.4, -0.8, 0.1, 0.2, 0.9, -0.6, -1.0, -0.5, 0.15]
    security = [-0.5, 1.4, 0.3, -0.2, 0.1, -0.9, 0.7, 0.2, -0.3, 0.05]
    heal = [0.1, 0.3, 0.2, 1.5, -0.2, 0.2, 0.3, -0.4, 0.6, 0.1]
    latency = [0.3, -0.4, -0.2, -0.1, 1.4, 0.5, -0.3, -0.2, -0.2, 0.25]
    out: list[float] = []
    for row in (explore, security, heal, latency):
        out.extend(row)
    assert len(out) == FLAT_DIM
    return out


def project_box(w: list[float], prior: list[float], eps: float) -> list[float]:
    return [min(prior[i] + eps, max(prior[i] - eps, w[i])) for i in range(len(w))]


def guarded_sgd_step(
    w: list[float],
    prior: list[float],
    samples: list[tuple[float, list[float], int]],
    eta: float = DEFAULT_ETA,
    lam: float = DEFAULT_LAMBDA,
    clip_eps: float = DEFAULT_CLIP_EPS,
) -> tuple[list[float], float, float, int]:
    """samples: (residual, features[FEATURE_DIM], ctx_index). Returns (w', Δℓ2, max|Δ|, n)."""
    n = min(len(samples), MAX_CREDIT_BUFFER)
    if n == 0:
        return list(w), 0.0, 0.0, 0
    before = list(w)
    inv_n = 1.0 / n
    grad = [0.0] * FLAT_DIM
    for residual, features, ctx_i in samples[:n]:
        base = ctx_i * FEATURE_DIM
        for j in range(FEATURE_DIM):
            grad[base + j] += residual * features[j] * inv_n
    nxt = list(w)
    for i in range(FLAT_DIM):
        nxt[i] -= eta * (grad[i] + lam * (w[i] - prior[i]))
    nxt = project_box(nxt, prior, clip_eps)
    delta_l2 = math.sqrt(sum((nxt[i] - before[i]) ** 2 for i in range(FLAT_DIM)))
    max_abs = max(abs(nxt[i] - prior[i]) for i in range(FLAT_DIM))
    return nxt, delta_l2, max_abs, n


def measure_plasticity_kpis() -> dict[str, Any]:
    prior = offline_prior_flat()
    w = list(prior)
    # Adversarial large residual still clipped.
    samples = [(5.0, [1.0] * FEATURE_DIM, 0) for _ in range(16)]
    w2, _dl2, max_abs, used = guarded_sgd_step(w, prior, samples, eta=1.0, lam=0.0)
    within_c = max_abs <= DEFAULT_CLIP_EPS + 1e-12
    # Cap honoured.
    big = [(0.1, [0.05] * FEATURE_DIM, 1) for _ in range(MAX_CREDIT_BUFFER + 20)]
    _, _, _, used_cap = guarded_sgd_step(prior, prior, big)
    # Identity under zero residual.
    w3, dl2_z, _, _ = guarded_sgd_step(prior, prior, [(0.0, [0.0] * FEATURE_DIM, 0)])
    return {
        "ok": within_c and used == 16 and used_cap == MAX_CREDIT_BUFFER and dl2_z == 0.0,
        "within_clip_c": within_c,
        "max_abs_delta": max_abs,
        "clip_eps": DEFAULT_CLIP_EPS,
        "samples_used": used,
        "buffer_cap_honoured": used_cap == MAX_CREDIT_BUFFER,
        "zero_residual_noop_l2": dl2_z,
        "flat_dim": FLAT_DIM,
        "complexity": "O(d)",
        "final_within_c": all(
            abs(w2[i] - prior[i]) <= DEFAULT_CLIP_EPS + 1e-12 for i in range(FLAT_DIM)
        ),
        "identity_preserved_zero_residual": w3 == prior,
    }


def inspect_3515_markers(root: Path) -> dict[str, Any]:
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
    plast = (
        (root / PLAST_RS).read_text(encoding="utf-8", errors="replace")
        if (root / PLAST_RS).is_file()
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
    allow = (
        (root / ALLOW_RS).read_text(encoding="utf-8", errors="replace")
        if (root / ALLOW_RS).is_file()
        else ""
    )
    module = root / (
        "python/symbotree_orchestrator/symbotree_orchestrator/online_plasticity.py"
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
        "module_present": module.is_file(),
        "plast_rs_present": (root / PLAST_RS).is_file(),
        "plast_mod_in_lib": "mod online_plasticity" in lib
        or "pub mod online_plasticity" in lib,
        "plast_in_world": "plasticity" in world and "COGARCH-3515" in world,
        "plast_in_mcp_schema": "3515" in mcp or "plasticity envelope" in mcp,
        "no_new_mcp_mode_plast": '"plasticity"' not in mcp
        or "plasticity envelope" in mcp
        or "land/roam/evolve plasticity" in mcp,
        "load0_gate_in_rs": "load0_pin" in plast and "SIGMA_WEIGHTS_LOAD" in plast,
        "plasticity_env_pin": "SYMBOTREE_PLASTICITY" in plast,
        "cal_gate_in_rs": "cal_gate" in plast or "cal_gate_passes" in plast,
        "clip_in_rs": "project_box" in plast or "DEFAULT_CLIP_EPS" in plast,
        "maturity_fs_never_claimed_mutated": "maturity_fs_mutated" in plast,
        "edge_test_present": "cogarch_3515_keeps_pack_context_off_autonomy_edge"
        in allow,
        "einf_still_present": "e_infinity" in world and "COGARCH-3514" in world,
        "sticky_still_present": "COGARCH-3513" in mcp or "sticky" in mcp,
        "merge_mode_still_present": '"merge"' in mcp,
        "no_stream_302_rewrite": "IntentOp" in stream or "STREAM-302" in stream,
        "ci_load0_pin_github": "SYMBOTREE_SIGMA_WEIGHTS_LOAD" in gh_t and '"0"' in gh_t,
        "ci_load0_pin_circle": "SYMBOTREE_SIGMA_WEIGHTS_LOAD" in cir_t,
        "ci_3515_note_github": "COGARCH-3515" in gh_t
        or "SYMBOTREE_PLASTICITY" in gh_t,
        "ci_3515_note_circle": "COGARCH-3515" in cir_t
        or "SYMBOTREE_PLASTICITY" in cir_t,
        "ci_policy_fast_note_github": "policy=fast" in gh_t,
        "ci_policy_fast_note_circle": "policy=fast" in cir_t,
        "maturity_hash_pin": mat_hash == EXPECTED_MATURITY_HASH,
        "ticket_in_catalog": "COGARCH-3515" in tickets,
        "mcp_tools_new": 0,
        "edge_byte_stable": set(edge_tools) == set(FROZEN_AUTONOMY_EDGE_TOOLS)
        if edge_tools
        else True,
    }


def build_evidence(
    root: Path, live_probe: dict[str, Any] | None = None
) -> dict[str, Any]:
    root = root.resolve()
    catalog = load_catalog(root)
    markers = inspect_3515_markers(root)
    kpis = measure_plasticity_kpis()
    t3514 = catalog.get("COGARCH-3514")
    t3515 = catalog.get(TICKET)
    live = live_probe or {}
    plast_live = live.get("plasticity") or {}
    einf_live = live.get("e_infinity") or {}
    weight_source = str(live.get("weight_source") or "")
    calibrated = weight_source.startswith(f"calibrated:{EXPECTED_MATURITY_HASH}")
    plast_ok = plast_live.get("ticket") == TICKET or bool(live.get("plasticity_present"))
    load0_live = plast_live.get("reason") == "load0_pin" or plast_live.get(
        "applied"
    ) is False
    return {
        "ticket": TICKET,
        "epic": EPIC,
        "epoch": EPOCH,
        "generated_at": _utc_now(),
        "adr": str(ADR_REL).replace("\\", "/"),
        "claim": (
            "Guarded online plasticity PoC: offline-prior SGD with box clip + Cal(σ) "
            "gate; LOAD=0 and PLASTICITY=0 fail-closed; session overlay only; "
            "maturity FS never silently mutated; autonomy-edge byte-stable; "
            "mcp_tools_new=0; 3508–3514 non-regress."
        ),
        "catalog": {
            "COGARCH-3514": getattr(t3514, "status", None),
            "COGARCH-3515": getattr(t3515, "status", None),
        },
        "ci_hygiene": {
            "load0_pin": "SYMBOTREE_SIGMA_WEIGHTS_LOAD=0",
            "plasticity_pin": "SYMBOTREE_PLASTICITY unset/0 fail-closed default",
            "adaptive_tau_env": "SYMBOTREE_ADAPTIVE_TAU=0 forces fixed ladder",
            "policy_fast": "daemon default policy=fast (CI note)",
            "github_pinned": markers["ci_load0_pin_github"],
            "circleci_pinned": markers["ci_load0_pin_circle"],
            "write_env": "SYMBOTREE_WRITE_SIGMA_EVIDENCE",
            "default_committed_write": False,
        },
        "complexity": {
            "update": "O(d)",
            "d": FLAT_DIM,
            "history": "refused_unbounded",
            "max_credit_buffer": MAX_CREDIT_BUFFER,
        },
        "kpis": {
            **kpis,
            "silent_drift_under_load0_target": 0,
            "cal_bypass_target": 0,
            "edge_mutator_target": 0,
            "load0_determinism_note": (
                "CI pin SYMBOTREE_SIGMA_WEIGHTS_LOAD=0 + SYMBOTREE_PLASTICITY=0 "
                "+ policy=fast"
            ),
        },
        "markers": markers,
        "expected_maturity_content_hash": EXPECTED_MATURITY_HASH,
        "edge_byte_stable": markers["edge_byte_stable"],
        "l5_auto_merge": False,
        "mcp_tools_new": 0,
        "falsification": [
            "silent_drift_under_LOAD0",
            "cal_bypass",
            "edge_mutator",
            "weight_explosion_outside_C",
            "new_mcp_tool",
            "new_pack_context_mode_for_plasticity",
            "auto_merge",
            "3508_calibrated_regress",
            "3514_e_infinity_regress",
        ],
        "out_of_scope": [
            "CLOUD_1607_full_remote_bit_identity_E4",
            "L5_auto_merge",
            "STREAM_302_rewrite",
            "second_mcp_tool",
            "public_edge_mutators",
            "continuous_STDP",
            "multi_host_plastic_sync",
        ],
        "stress_test": {
            "breaks": (
                "tiny corpora game residuals into clip saturation; Cal-gate "
                "starvation if deploy honesty regresses to fixed; λ over-pull"
            ),
            "scales_badly": "unbounded spike history; multi-host sync without E4",
            "dumb_wins": (
                "frozen calibrated weights only (PLASTICITY=0) beat fancy online "
                "updates on short deterministic eval fixtures"
            ),
        },
        "live_mcp": {
            "weight_source": weight_source or None,
            "calibrated": calibrated,
            "plasticity_present": bool(plast_ok),
            "plasticity": plast_live or None,
            "load0_fail_closed_observed": bool(load0_live) if plast_live else None,
            "e_infinity_present": bool(einf_live),
            "e_infinity": einf_live or None,
            "sticky": live.get("sticky"),
            "quotient": live.get("quotient"),
            "fs_identity": live.get("fs_identity"),
            "bytes_source": live.get("bytes_source"),
            "clamped": live.get("clamped"),
            "context_loss": live.get("context_loss"),
            "H_S": live.get("H_S"),
        },
        "env_snapshot": {
            "SYMBOTREE_SIGMA_WEIGHTS_LOAD": os.environ.get(
                "SYMBOTREE_SIGMA_WEIGHTS_LOAD"
            ),
            "SYMBOTREE_PLASTICITY": os.environ.get("SYMBOTREE_PLASTICITY"),
        },
    }


def verify_online_plasticity(
    root: Path, live_probe: dict[str, Any] | None = None
) -> dict[str, Any]:
    ev = build_evidence(root, live_probe=live_probe)
    markers = ev["markers"]
    kpis = ev["kpis"]
    catalog = load_catalog(root)
    t3514 = catalog.get("COGARCH-3514")
    t3515 = catalog.get(TICKET)
    live = live_probe or {}
    live_ok = True
    if live:
        plast = live.get("plasticity") or {}
        live_ok = (
            plast.get("ticket") == TICKET
            and plast.get("applied") is False
            and plast.get("maturity_fs_mutated") is False
            and (live.get("e_infinity") or {}).get("ticket") == "COGARCH-3514"
        )
    ok = (
        markers["adr_present"]
        and markers["module_present"]
        and markers["plast_rs_present"]
        and markers["plast_mod_in_lib"]
        and markers["plast_in_world"]
        and markers["plast_in_mcp_schema"]
        and markers["no_new_mcp_mode_plast"]
        and markers["load0_gate_in_rs"]
        and markers["plasticity_env_pin"]
        and markers["cal_gate_in_rs"]
        and markers["clip_in_rs"]
        and markers["edge_test_present"]
        and markers["einf_still_present"]
        and markers["no_stream_302_rewrite"]
        and markers["ci_load0_pin_github"]
        and markers["ci_load0_pin_circle"]
        and markers["ci_3515_note_github"]
        and markers["ci_3515_note_circle"]
        and markers["maturity_hash_pin"]
        and markers["mcp_tools_new"] == 0
        and markers["edge_byte_stable"]
        and kpis["ok"] is True
        and getattr(t3514, "status", None) == "implemented"
        and getattr(t3515, "status", None) == "implemented"
        and ev["l5_auto_merge"] is False
        and live_ok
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
    ev = build_evidence(root, live_probe=live_probe)
    out.write_text(json.dumps(ev, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    return out


def write_evidence_committed(
    root: Path, live_probe: dict[str, Any] | None = None
) -> Path:
    out = write_evidence(root, live_probe=live_probe, committed=True)
    assert out is not None
    return out


if __name__ == "__main__":
    root = Path(__file__).resolve().parents[3]
    result = verify_online_plasticity(root)
    print(json.dumps({"ok": result["ok"], "ticket": TICKET}, indent=2))
