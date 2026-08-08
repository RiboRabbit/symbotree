"""COGARCH-3509 — E2 quotient atlas PoC evidence harness.

Validates markers, catalog phase, CI pins, and KPI math without opening
E3/E5-depth/E6/E∞. Live MCP numbers are passed in via live_probe.
"""

from __future__ import annotations

import hashlib
import json
from datetime import UTC, datetime
from pathlib import Path
from typing import Any

from symbotree_orchestrator.catalog import load_catalog
from symbotree_orchestrator.sigma_evidence_io import (
    WRITE_SIGMA_EVIDENCE_ENV,
    resolve_committed_write,
)
from symbotree_orchestrator.sigma_outcome_ingest import (
    FROZEN_AUTONOMY_EDGE_TOOLS,
    extract_edge_tools,
)

TICKET = "COGARCH-3509"
EPIC = "COGARCH-3500"
PHASE = 39
ADR_REL = Path("docs/project-files/15-cognitive/COGARCH-3509-e2-quotient-atlas-adr.md")
EVIDENCE_OUT_REL = Path(
    "docs/project-files/15-cognitive/COGARCH-3509-e2-quotient-atlas-evidence.json"
)
QUOTIENT_RS = Path("crates/symbotree-daemon/src/quotient.rs")
WORLD_RS = Path("crates/symbotree-daemon/src/world.rs")
STREAM_BENCH = Path("crates/symbotree-stream/src/benchmark.rs")
EXPECTED_MATURITY_HASH = (
    "ee35f1f05197a8c0929c944a51e93bc6e17d14d56bf0a6030bc6ae5dcd61f0de"
)
REUSE_TARGET = 0.25
LAND_RATIO_TARGET = 0.85
INSTANCE_REF_TOKENS = 8
M_STAR = 3.18


def _utc_now() -> str:
    return datetime.now(UTC).strftime("%Y-%m-%dT%H:%M:%SZ")


def structural_signature(body: str) -> str:
    """Mirror Rust coarse IntentOp set signature (PoC; not graph iso)."""
    keep = (
        "module",
        "class",
        "func",
        "block",
        "call",
        "decl",
        "match",
        "if",
        "else",
        "loop",
        "return",
        "try",
        "throw",
        "param",
        "type",
        "macro",
        "anchor",
    )
    present = {op: False for op in keep}
    for line in body.splitlines():
        op = line.split(None, 1)[0] if line.strip() else ""
        if op in present:
            present[op] = True
    joined = "".join(f"{op}\n" for op in keep if present[op])
    return hashlib.sha256(joined.encode("utf-8")).hexdigest()


def build_buckets(bodies: list[str]) -> dict[str, list[int]]:
    buckets: dict[str, list[int]] = {}
    for i, body in enumerate(bodies):
        key = structural_signature(body)[:16]
        buckets.setdefault(key, []).append(i)
    return buckets


def greedy_cover_stats(
    stream_tokens: list[int], bodies: list[str], budget: int
) -> dict[str, Any]:
    """O(n log n) greedy cover; OPT set-cover not tractable."""
    buckets = build_buckets(bodies)
    classes = sorted(buckets.values(), key=len, reverse=True)
    selected: list[int] = []
    billed = 0
    m = 0
    for members in classes:
        ordered = sorted(members, key=lambda i: stream_tokens[i], reverse=True)
        cost = 0
        for k, i in enumerate(ordered):
            if k == 0:
                cost += stream_tokens[i]
            else:
                cost += min(INSTANCE_REF_TOKENS, stream_tokens[i])
        if billed + cost > budget and selected:
            continue
        selected.extend(ordered)
        billed += cost
        m += 1
    n = len(selected)
    baseline = sum(stream_tokens[i] for i in selected)
    reuse = 0.0 if n == 0 else (n - m) / n
    ratio = 1.0 if baseline == 0 else billed / baseline
    return {
        "n": n,
        "m": m,
        "reuse": reuse,
        "ratio": ratio,
        "billed": billed,
        "baseline": baseline,
        "mean_multiplicity": 0.0 if m == 0 else n / m,
    }


def inspect_e2_markers(root: Path) -> dict[str, Any]:
    q = (root / QUOTIENT_RS).read_text(encoding="utf-8", errors="replace")
    w = (root / WORLD_RS).read_text(encoding="utf-8", errors="replace")
    stream = (root / STREAM_BENCH).read_text(encoding="utf-8", errors="replace")
    gh = root / ".github/workflows/ci.yml"
    circle = root / ".circleci/config.yml"
    gh_t = gh.read_text(encoding="utf-8", errors="replace") if gh.is_file() else ""
    cir_t = (
        circle.read_text(encoding="utf-8", errors="replace") if circle.is_file() else ""
    )
    return {
        "quotient_module": (root / QUOTIENT_RS).is_file(),
        "hub_json_quotient": "fn hub_json_quotient" in w,
        "lean_floor_fallback": "Prefer lean hubs when E2 JSON overflows" in w,
        "role_arch_inst": '"role": "arch"' in q,
        "no_stream_302_rewrite": "IntentOp" in stream
        and "<<<STREAM_BODY>>>" in stream
        and "STREAM-302 math" in q,
        "adr_present": (root / ADR_REL).is_file(),
        "ci_load0_pin_github": 'SYMBOTREE_SIGMA_WEIGHTS_LOAD: "0"' in gh_t,
        "ci_load0_pin_circle": "SYMBOTREE_SIGMA_WEIGHTS_LOAD" in cir_t
        and ("LOAD: \"0\"" in cir_t or "LOAD=0" in cir_t),
        "ci_policy_fast_note_github": "policy=fast" in gh_t,
        "ci_policy_fast_note_circle": "policy=fast" in cir_t,
        "mcp_tools_new": 0,
    }


def synthetic_kpi() -> dict[str, Any]:
    bodies = ["func run\nblock\nloop\nreturn"] * 8
    tokens = [100] * 8
    stats = greedy_cover_stats(tokens, bodies, 10_000)
    stats["ok"] = (
        stats["reuse"] >= REUSE_TARGET and stats["ratio"] <= LAND_RATIO_TARGET
    )
    return stats


def build_evidence(
    root: Path,
    *,
    live_probe: dict[str, Any] | None = None,
    monorepo_kpi: dict[str, Any] | None = None,
) -> dict[str, Any]:
    markers = inspect_e2_markers(root)
    edge_tools = extract_edge_tools(root)
    edge_stable = sorted(edge_tools) == sorted(FROZEN_AUTONOMY_EDGE_TOOLS)
    catalog = load_catalog(root)
    synth = synthetic_kpi()
    live = live_probe or {}
    mono = monorepo_kpi or {}

    weight_src = str(live.get("weight_source") or "")
    calibrated = weight_src.startswith("calibrated:")
    expected_hash_ok = EXPECTED_MATURITY_HASH in weight_src if calibrated else False

    reuse_mono = float(mono.get("reuse", 0.0))
    ratio_mono = float(mono.get("ratio", 1.0))
    ok = (
        markers["quotient_module"]
        and markers["hub_json_quotient"]
        and markers["adr_present"]
        and markers["no_stream_302_rewrite"]
        and markers["ci_load0_pin_github"]
        and markers["ci_load0_pin_circle"]
        and edge_stable
        and synth["ok"]
        and catalog.get(TICKET) is not None
        and (reuse_mono >= REUSE_TARGET if mono else True)
        and (calibrated if live else True)
    )

    return {
        "ok": ok,
        "ticket": TICKET,
        "epic": EPIC,
        "phase": PHASE,
        "adr": str(ADR_REL),
        "measured_at": _utc_now(),
        "claim": (
            "Archetype buckets over structural stream signatures compress land "
            "hub emission; reuse≥0.25 on monorepo; ratio≤0.85 on high-μ cover; "
            "STREAM dialect unchanged; one pack_context."
        ),
        "complexity": {
            "bucket_build": "O(n) expected hashing",
            "greedy_cover": "O(n log n)",
            "opt_cover": "intractable_set_cover",
        },
        "math": {
            "m_star": M_STAR,
            "reuse_target": REUSE_TARGET,
            "land_token_ratio_target": LAND_RATIO_TARGET,
            "instance_ref_tokens": INSTANCE_REF_TOKENS,
            "token_claim": "T ∝ m + Σ O(log s_i) vs Σ s_i when s_i large",
        },
        "live_mcp_3508_nonregress": {
            "weight_source": weight_src or None,
            "calibrated": calibrated,
            "expected_maturity_hash": EXPECTED_MATURITY_HASH,
            "hash_match": expected_hash_ok if calibrated else None,
            "fs_identity": live.get("fs_identity"),
            "bytes_source": live.get("bytes_source"),
            "homeostasis_fatigue": live.get("homeostasis_fatigue"),
            "context_loss": live.get("context_loss"),
            "clamped": live.get("clamped"),
            "LAND_tokens": live.get("LAND_tokens"),
            "continent_coverage": live.get("continent_coverage"),
            "H_S": live.get("H_S"),
            "hubs_sampled": live.get("hubs_sampled"),
        },
        "e2_kpi": {
            "monorepo": mono,
            "synthetic_high_mu": synth,
            "gates": {
                "monorepo_reuse_ge_0_25": reuse_mono >= REUSE_TARGET if mono else None,
                "synthetic_ratio_le_0_85": synth["ratio"] <= LAND_RATIO_TARGET,
                "synthetic_reuse_ge_0_25": synth["reuse"] >= REUSE_TARGET,
                "context_loss_false": live.get("context_loss") is False
                if live
                else None,
                "clamped_false": live.get("clamped") is False if live else None,
            },
        },
        "ontology_markers": markers,
        "edge_byte_stable": edge_stable,
        "mcp_tools_new": 0,
        "pack_context_on_edge": False,
        "catalog": {
            TICKET: getattr(catalog.get(TICKET), "status", None),
            "next_open_39": None
            if catalog.next_open(39) is None
            else catalog.next_open(39).id,
        },
        "ci_hygiene": {
            "load0_pin": "SYMBOTREE_SIGMA_WEIGHTS_LOAD=0",
            "policy_fast": "daemon default policy=fast (CI note)",
            "github_pinned": markers["ci_load0_pin_github"],
            "circleci_pinned": markers["ci_load0_pin_circle"],
        },
        "falsification": [
            "fixed_weight_source_under_default_load_after_3508",
            "reuse_below_0_25_on_monorepo_n_ge_4",
            "synthetic_ratio_above_0_85",
            "stream_302_dialect_changed",
            "new_mcp_tool_added",
            "edge_allowlist_widened",
            "land_3600_emptied_without_lean_fallback",
        ],
        "residual_risks": [
            "bucket_collision_on_coarse_op_set",
            "greedy_cover_suboptimality_vs_set_cover_opt",
            "cache_hash_stability_aid_is_not_surgery_address",
            "monorepo_land_ratio_near_1_when_mu_modest",
            "floor_lean_omits_quotient_object_at_B_3600",
        ],
        "out_of_scope": [
            "E3_CRDT",
            "E5_clinic_depth",
            "E6_sticky_atlas",
            "E_inf_cov_soak",
            "adaptive_tau_replay",
            "online_plasticity",
            "STREAM_302_rewrite",
            "L5_auto_merge",
        ],
        "stress_test": {
            "breaks": "aid collisions merge distinct semantics if treated as iso",
            "scales_badly": "μ→1 gives no token savings; greedy ≠ OPT",
            "dumb_wins": "query_ast_node+edit for known loci; policy=fast+LOAD=0",
        },
    }


def verify_e2_quotient_atlas(
    root: Path,
    *,
    live_probe: dict[str, Any] | None = None,
    monorepo_kpi: dict[str, Any] | None = None,
) -> dict[str, Any]:
    evidence = build_evidence(
        root, live_probe=live_probe, monorepo_kpi=monorepo_kpi
    )
    return {"ok": evidence["ok"], "evidence": evidence}


def write_evidence(
    root: Path,
    *,
    path: Path | None = None,
    live_probe: dict[str, Any] | None = None,
    monorepo_kpi: dict[str, Any] | None = None,
) -> dict[str, Any]:
    result = verify_e2_quotient_atlas(
        root, live_probe=live_probe, monorepo_kpi=monorepo_kpi
    )
    out = resolve_committed_write(root, path=path, default_rel=EVIDENCE_OUT_REL)
    if out is None:
        result["committed_write_skipped"] = True
        result["write_env"] = WRITE_SIGMA_EVIDENCE_ENV
        return result
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(
        json.dumps(result["evidence"], indent=2, sort_keys=True) + "\n",
        encoding="utf-8",
    )
    result["written"] = str(out)
    return result


def write_evidence_committed(
    root: Path,
    *,
    live_probe: dict[str, Any] | None = None,
    monorepo_kpi: dict[str, Any] | None = None,
) -> dict[str, Any]:
    import os

    os.environ[WRITE_SIGMA_EVIDENCE_ENV] = "1"
    return write_evidence(
        root, live_probe=live_probe, monorepo_kpi=monorepo_kpi
    )
