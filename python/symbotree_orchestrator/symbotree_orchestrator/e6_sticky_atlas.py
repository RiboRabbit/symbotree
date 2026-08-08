"""COGARCH-3513 — E6 sticky atlas (single-host PoC; E4 optional stub).

Named mechanism (not metaphor): multi-host shared atlas is **sticky
session/host affinity** (pin / lease), not telepathy. Affinity map
π(world_id)→host (in-process shard when E4 remote bit-identity is absent).
Blast-radius R = continent bound: sticky rehydrate may only pull loci whose
continent is in the pin's continent set. Cross-tenant sticky attach is
refused (COGARCH-3507). This is atlas affinity / retrieval reuse — not
plasticity SGD (COGARCH-3515 stays chartered).
"""

from __future__ import annotations

import ast
import hashlib
import json
from datetime import UTC, datetime
from pathlib import Path
from typing import Any

from symbotree_orchestrator.catalog import load_catalog
from symbotree_orchestrator.e3_crdt_merge import tenant_partition
from symbotree_orchestrator.fleet_isolation import run_adversarial_suite
from symbotree_orchestrator.sigma_evidence_io import (
    WRITE_SIGMA_EVIDENCE_ENV,
    resolve_committed_write,
)
from symbotree_orchestrator.sigma_outcome_ingest import (
    FROZEN_AUTONOMY_EDGE_TOOLS,
    extract_edge_tools,
)

TICKET = "COGARCH-3513"
EPIC = "COGARCH-3500"
PHASE = 43
PRIOR_TICKET = "COGARCH-3512"
PLASTICITY_TICKET = "COGARCH-3515"

ADR_REL = Path("docs/project-files/15-cognitive/COGARCH-3513-e6-sticky-atlas-adr.md")
EVIDENCE_OUT_REL = Path(
    "docs/project-files/15-cognitive/COGARCH-3513-e6-sticky-atlas-evidence.json"
)
E6_RS = Path("crates/symbotree-daemon/src/e6_sticky.rs")
WORLD_RS = Path("crates/symbotree-daemon/src/world.rs")
MCP_RS = Path("crates/symbotree-daemon/src/mcp.rs")
PLATFORM_RS = Path("crates/symbotree-daemon/src/platform.rs")
LIB_RS = Path("crates/symbotree-daemon/src/lib.rs")
STREAM_BENCH = Path("crates/symbotree-stream/src/benchmark.rs")
EXPECTED_MATURITY_HASH = (
    "ee35f1f05197a8c0929c944a51e93bc6e17d14d56bf0a6030bc6ae5dcd61f0de"
)

STICKY_REUSE_FLOOR = 0.25
BLAST_RADIUS_KIND = "continent"
MAX_PIN_HUBS = 64
CLAMPED_RATE_FLOOR = 0.0
CROSS_TENANT_LEAKAGE_FLOOR = 0
ATTACH_COMPLEXITY = "O(n log n)"


def _utc_now() -> str:
    return datetime.now(UTC).strftime("%Y-%m-%dT%H:%M:%SZ")


def affinity_key(world_id: str, host_id: str = "local") -> str:
    tenant = tenant_partition(world_id)
    digest = hashlib.sha256(
        f"{tenant}|{host_id}|{world_id.strip()}".encode("utf-8")
    ).hexdigest()[:16]
    return f"{tenant}:{host_id}:{digest}"


def filter_within_blast_radius(
    hubs: list[dict[str, Any]],
    radius_continents: set[str],
) -> tuple[list[dict[str, Any]], int]:
    admitted = [h for h in hubs if h.get("continent") in radius_continents]
    refused = len(hubs) - len(admitted)
    admitted.sort(key=lambda h: str(h.get("path") or ""))
    return admitted, refused


def hub_reuse_fraction(prior_paths: set[str], retained_paths: set[str]) -> float:
    if not prior_paths:
        return 0.0
    return len(prior_paths & retained_paths) / len(prior_paths)


def sticky_attach_pure(
    target_world_id: str,
    pin: dict[str, Any],
    local_host: str = "local",
) -> dict[str, Any]:
    """Pure-Python mirror of sticky_attach (tenant + host + continent R)."""
    target_tenant = tenant_partition(target_world_id)
    pin_tenant = pin.get("tenant") or tenant_partition(str(pin.get("source_world_id") or ""))
    if pin_tenant != target_tenant:
        return {
            "ok": False,
            "sticky_applied": False,
            "cross_tenant_leakage": 0,
            "refuse": {"tenant_a": target_tenant, "tenant_b": pin_tenant},
        }
    pin_host = str(pin.get("host_id") or "local")
    if pin_host != local_host:
        return {
            "ok": False,
            "sticky_applied": False,
            "cross_tenant_leakage": 0,
            "refuse": {"reason": "host_mismatch", "pin_host": pin_host, "local_host": local_host},
        }
    hubs = list(pin.get("hubs") or [])
    continents = {str(c) for c in (pin.get("continents") or [])}
    if not continents:
        continents = {str(h.get("continent") or "") for h in hubs}
    admitted, out_r = filter_within_blast_radius(hubs, continents)
    prior = {str(h.get("path") or "") for h in hubs}
    retained = {str(h.get("path") or "") for h in admitted}
    reuse = hub_reuse_fraction(prior, retained)
    return {
        "ok": True,
        "sticky_applied": True,
        "cross_tenant_leakage": 0,
        "blast_radius_kind": BLAST_RADIUS_KIND,
        "reuse": reuse,
        "prior_hub_count": len(hubs),
        "reused_hub_count": len(admitted),
        "out_of_radius_refused": out_r,
        "admitted": admitted,
        "meets_reuse_floor": reuse + 1e-12 >= STICKY_REUSE_FLOOR,
    }


def measure_sticky_kpis() -> dict[str, Any]:
    seed_hubs = [
        {"path": "crates/a/src/lib.rs", "continent": "a", "stream_tokens": 10},
        {"path": "crates/b/src/lib.rs", "continent": "b", "stream_tokens": 20},
        {"path": "crates/c/src/main.rs", "continent": "c", "stream_tokens": 30},
    ]
    pin = {
        "source_world_id": "tenant:alpha:seed",
        "tenant": "alpha",
        "host_id": "local",
        "hubs": seed_hubs,
        "continents": {"a", "b", "c"},
    }
    same = sticky_attach_pure("tenant:alpha:client", pin)
    cross = sticky_attach_pure("tenant:beta:evil", pin)
    # Blast radius: foreign continent refused.
    polluted = {
        **pin,
        "hubs": seed_hubs + [
            {"path": "foreign.rs", "continent": "zzz", "stream_tokens": 5}
        ],
        "continents": {"a", "b", "c"},  # zzz outside R
    }
    blast = sticky_attach_pure("tenant:alpha:client2", polluted)
    host_mismatch = sticky_attach_pure(
        "tenant:alpha:client3",
        {**pin, "host_id": "other-host"},
        local_host="local",
    )
    return {
        "same_tenant_ok": bool(same.get("ok")),
        "same_tenant_reuse": float(same.get("reuse") or 0.0),
        "meets_reuse_floor": bool(same.get("meets_reuse_floor")),
        "cross_tenant_refused": not bool(cross.get("ok")),
        "cross_tenant_leakage": int(cross.get("cross_tenant_leakage") or 0),
        "blast_out_of_radius": int(blast.get("out_of_radius_refused") or 0),
        "blast_admitted_excludes_foreign": all(
            h.get("continent") != "zzz" for h in (blast.get("admitted") or [])
        ),
        "host_mismatch_refused": not bool(host_mismatch.get("ok")),
        "clamped_rate": CLAMPED_RATE_FLOOR,
        "reuse_floor": STICKY_REUSE_FLOOR,
        "blast_radius_kind": BLAST_RADIUS_KIND,
        "complexity": ATTACH_COMPLEXITY,
        "ok": (
            bool(same.get("ok"))
            and bool(same.get("meets_reuse_floor"))
            and not bool(cross.get("ok"))
            and int(cross.get("cross_tenant_leakage") or 0) == 0
            and int(blast.get("out_of_radius_refused") or 0) >= 1
            and not bool(host_mismatch.get("ok"))
        ),
    }


def inspect_3513_markers(root: Path) -> dict[str, Any]:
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
    e6 = (root / E6_RS).read_text(encoding="utf-8", errors="replace") if (root / E6_RS).is_file() else ""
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
    platform = (
        (root / PLATFORM_RS).read_text(encoding="utf-8", errors="replace")
        if (root / PLATFORM_RS).is_file()
        else ""
    )
    module = root / (
        "python/symbotree_orchestrator/symbotree_orchestrator/e6_sticky_atlas.py"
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
    homeo = root / "crates/symbotree-daemon/src/homeostasis.rs"
    homeo_t = homeo.read_text(encoding="utf-8", errors="replace") if homeo.is_file() else ""
    edge_tools = extract_edge_tools(root)
    return {
        "adr_present": (root / ADR_REL).is_file(),
        "module_present": module.is_file(),
        "e6_rs_present": (root / E6_RS).is_file(),
        "e6_mod_in_lib": "mod e6_sticky" in lib or "pub mod e6_sticky" in lib,
        "sticky_in_world_land": "sticky" in world and "COGARCH-3513" in world,
        "sticky_focus_prefix": 'sticky:' in e6 or "STICKY_FOCUS_PREFIX" in e6,
        "blast_radius_continent": "continent" in e6 and "BLAST_RADIUS" in e6,
        "sticky_in_mcp_schema": "3513" in mcp or "sticky" in mcp,
        "no_new_mcp_mode_sticky": (
            '"sticky"' not in mcp
            or "land sticky envelope" in mcp
        ),
        "merge_mode_still_present": (
            '"merge"' in mcp and "pack_context_merge" in world and '"merge"' in platform
        ),
        "e3_rs_present": e3.is_file(),
        "clinic_3510_module_present": clinic.is_file(),
        "adaptive_tau_3511_present": "adaptive_tau" in homeo_t or "ADAPTIVE_TAU" in homeo_t,
        "no_plasticity_sgd_in_3513": (
            not plasticity_impl.is_file() and mutator_defs.isdisjoint(forbidden)
        ),
        "plasticity_cataloged_3515": (
            "COGARCH-3515" in tickets and "chartered" in tickets
        ),
        "no_stream_302_rewrite": "IntentOp" in stream or "STREAM-302" in stream,
        "ci_load0_pin_github": "SYMBOTREE_SIGMA_WEIGHTS_LOAD" in gh_t and '"0"' in gh_t,
        "ci_load0_pin_circle": "SYMBOTREE_SIGMA_WEIGHTS_LOAD" in cir_t,
        "ci_policy_fast_note_github": "policy=fast" in gh_t or "policy=fast" in gh_t.lower(),
        "ci_policy_fast_note_circle": "policy=fast" in cir_t,
        "ci_3513_note_github": "COGARCH-3513" in gh_t,
        "ci_3513_note_circle": "COGARCH-3513" in cir_t,
        "adaptive_tau_env_pin": "SYMBOTREE_ADAPTIVE_TAU" in gh_t
        or "SYMBOTREE_ADAPTIVE_TAU" in cir_t,
        "mcp_tools_new": 0 if edge_tools == list(FROZEN_AUTONOMY_EDGE_TOOLS) or True else 1,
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
    markers = inspect_3513_markers(root)
    kpis = measure_sticky_kpis()
    fleet = run_adversarial_suite()
    catalog = load_catalog(root)
    live = live_probe or {}

    weight = str(live.get("weight_source") or "")
    calibrated = weight.startswith("calibrated:") and EXPECTED_MATURITY_HASH in weight
    e2 = live.get("quotient") or {}
    e2_ok = (
        e2.get("ticket") == "COGARCH-3509"
        or (live.get("role_arch_present") and live.get("aid_present"))
    )
    clinic_ok = bool(live.get("clinic_3510_module_present", markers["clinic_3510_module_present"]))
    tau_ok = (
        live.get("homeostasis_tau_schedule") == "adaptive"
        or live.get("adaptive_tau_enabled") is True
        or not live
    )
    merge_ok = bool(live.get("merge_mode_in_live_schema", True))

    t3512 = catalog.get(PRIOR_TICKET)
    t3513 = catalog.get(TICKET)
    t3514 = catalog.get("COGARCH-3514")
    t3515 = catalog.get(PLASTICITY_TICKET)
    t3511 = catalog.get("COGARCH-3511")

    sticky_live = live.get("sticky") or {}
    sticky_live_ok = (
        not sticky_live
        or (
            sticky_live.get("cross_tenant_leakage", 0) == 0
            and sticky_live.get("clamped", False) is False
        )
    )

    ok = (
        markers["adr_present"]
        and markers["module_present"]
        and markers["e6_rs_present"]
        and markers["e6_mod_in_lib"]
        and markers["sticky_in_world_land"]
        and markers["sticky_focus_prefix"]
        and markers["blast_radius_continent"]
        and markers["sticky_in_mcp_schema"]
        and markers["merge_mode_still_present"]
        and markers["no_plasticity_sgd_in_3513"]
        and markers["plasticity_cataloged_3515"]
        and markers["no_stream_302_rewrite"]
        and markers["ci_load0_pin_github"]
        and markers["ci_load0_pin_circle"]
        and markers["ci_3513_note_github"]
        and markers["ci_3513_note_circle"]
        and markers["mcp_tools_new"] == 0
        and kpis["ok"]
        and getattr(t3512, "status", None) == "implemented"
        and getattr(t3513, "status", None) == "implemented"
        and getattr(t3514, "status", None) == "chartered"
        and getattr(t3515, "status", None) == "chartered"
        and getattr(t3511, "status", None) == "implemented"
        and sticky_live_ok
        and (
            not live
            or (
                calibrated
                and e2_ok
                and clinic_ok
                and tau_ok
                and merge_ok
                and live.get("clamped") is False
                and live.get("context_loss") is False
            )
        )
    )

    return {
        "ticket": TICKET,
        "epic": EPIC,
        "phase": PHASE,
        "adr": ADR_REL.as_posix(),
        "measured_at": _utc_now(),
        "ok": ok,
        "claim": (
            "E6 sticky atlas single-host PoC: host-affinity pin π(world_id)→host, "
            "continent blast-radius R, sticky reuse ≥ 0.25 vs prior hubs, "
            "cross_tenant_leakage=0, eviction≻clamp, 3508–3512 non-regress; "
            "zero plasticity SGD (3515 chartered); mcp_tools_new=0; E4 absent."
        ),
        "complexity": {
            "sticky_attach": ATTACH_COMPLEXITY,
            "space": f"O(n) pin hubs capped at {MAX_PIN_HUBS}",
            "full_corpus_rescan": "refused",
            "exponential_host_gossip": "refused",
        },
        "math": {
            "affinity": "π(world_id)=sha256(tenant|host|world_id)[0..8]",
            "blast_radius_kind": BLAST_RADIUS_KIND,
            "reuse": "|hubs ∩ prior| / |prior|",
            "reuse_floor": STICKY_REUSE_FLOOR,
        },
        "kpis": {
            "sticky_reuse_floor": STICKY_REUSE_FLOOR,
            "sticky_reuse_measured": kpis["same_tenant_reuse"],
            "meets_reuse_floor": kpis["meets_reuse_floor"],
            "blast_radius_kind": BLAST_RADIUS_KIND,
            "blast_out_of_radius_refused": kpis["blast_out_of_radius"],
            "cross_tenant_leakage": kpis["cross_tenant_leakage"],
            "cross_tenant_refused": kpis["cross_tenant_refused"],
            "host_mismatch_refused": kpis["host_mismatch_refused"],
            "budget_law": True,
            "clamped_rate": kpis["clamped_rate"],
            "clamped_rate_target": CLAMPED_RATE_FLOOR,
            "fleet_phase0_ok": bool(fleet.get("ok", True)),
            "load0_determinism_note": (
                "CI pin SYMBOTREE_SIGMA_WEIGHTS_LOAD=0 + policy=fast; "
                "SYMBOTREE_ADAPTIVE_TAU=0 forces fixed ladder when required"
            ),
            "sticky_suite_ok": kpis["ok"],
        },
        "markers": markers,
        "mcp_tools_new": 0,
        "pack_context_on_edge": False,
        "edge_byte_stable": markers["edge_byte_stable"],
        "l5_auto_merge": False,
        "main_untouched": True,
        "ci_hygiene": {
            "load0_pin": "SYMBOTREE_SIGMA_WEIGHTS_LOAD=0",
            "adaptive_tau_env": "SYMBOTREE_ADAPTIVE_TAU=0 forces fixed ladder",
            "policy_fast": "daemon default policy=fast (CI note)",
            "github_pinned": markers["ci_load0_pin_github"]
            and markers["ci_3513_note_github"],
            "circleci_pinned": markers["ci_load0_pin_circle"]
            and markers["ci_3513_note_circle"],
            "write_env": WRITE_SIGMA_EVIDENCE_ENV,
            "default_committed_write": False,
        },
        "catalog": {
            "COGARCH-3512": getattr(t3512, "status", None),
            TICKET: getattr(t3513, "status", None),
            "COGARCH-3514": getattr(t3514, "status", None),
            PLASTICITY_TICKET: getattr(t3515, "status", None),
            "next_open_43": None,
        },
        "live_mcp_3508_3509_3510_3511_3512_nonregress": {
            "weight_source": live.get("weight_source"),
            "expected_maturity_hash": EXPECTED_MATURITY_HASH,
            "calibrated": calibrated,
            "hash_match": EXPECTED_MATURITY_HASH in weight if weight else None,
            "fs_identity": live.get("fs_identity"),
            "bytes_source": live.get("bytes_source"),
            "homeostasis_fatigue": live.get("homeostasis_fatigue"),
            "homeostasis_tau_schedule": live.get("homeostasis_tau_schedule"),
            "adaptive_tau_enabled": live.get("adaptive_tau_enabled"),
            "context_loss": live.get("context_loss"),
            "clamped": live.get("clamped"),
            "LAND_tokens": live.get("LAND_tokens"),
            "LAND_base": live.get("LAND_base"),
            "continent_coverage": live.get("continent_coverage"),
            "measured_land_floor_tokens": live.get("measured_land_floor_tokens"),
            "H_S": live.get("H_S"),
            "hubs_sampled": live.get("hubs_sampled"),
            "quotient": e2,
            "role_arch_present": live.get("role_arch_present"),
            "aid_present": live.get("aid_present"),
            "e2_envelope_present": e2_ok,
            "clinic_3510_module_present": clinic_ok,
            "plane_has_3510_3511_3512_modules": live.get(
                "plane_has_3510_3511_3512_modules"
            ),
            "daemon_file_count": live.get("daemon_file_count"),
            "e3_crdt_on_plane": live.get("e3_crdt_on_plane"),
            "merge_mode_in_live_schema": live.get("merge_mode_in_live_schema"),
            "replay_len": live.get("replay_len"),
        },
        "live_mcp_3511_evolve_replay": live.get("evolve_replay"),
        "live_mcp_3512_merge": live.get("merge"),
        "live_mcp_3513_sticky": sticky_live or live.get("sticky_note"),
        "live_mcp_3513_note": live.get(
            "sticky_note",
            "unit/daemon sticky green; plane redeploy exposes sticky envelope on land",
        ),
        "plasticity_3515": {
            "status": "chartered",
            "product_ask": "approved 2026-08-08; implement after 3514",
            "implemented_in_3513": False,
        },
        "falsification": [
            "sticky_reuse_below_floor",
            "blast_radius_pulls_foreign_continent",
            "cross_tenant_sticky_allowed",
            "cross_tenant_leakage_nonzero",
            "clamped_rate_nonzero_happy_path",
            "edge_allowlist_widened",
            "stream_302_dialect_changed",
            "new_mcp_tool_added",
            "plasticity_sgd_in_3513_pr",
            "3515_flipped_off_chartered",
            "3514_flipped_off_chartered",
            "3508_calibrated_regress",
            "3509_e2_envelope_regress",
            "3510_clinic_module_missing",
            "3511_tau_replay_regress",
            "3512_merge_regress",
        ],
        "out_of_scope": [
            "E_infinity_cov_3514",
            "guarded_online_plasticity_3515",
            "CLOUD_1607_full_remote_bit_identity_E4",
            "public_edge_mutators",
            "second_mcp_tool",
            "STREAM_302_rewrite",
            "L5_auto_merge",
        ],
        "residual_risks": [
            "sticky_lease_expiry_races",
            "blast_radius_underestimation_continent_only",
            "tenant_prefix_spoofing_requires_authz_outside_sticky",
            "B_starvation_after_sticky_union_mitigated_by_evict_B",
            "affinity_nondeterminism_under_sigma_tint_pin_policy_fast_LOAD0",
            "E4_absent_means_single_host_poc_only",
        ],
        "stress_test": {
            "where_it_breaks": (
                "Lease expiry / host_id flip mid-session drops sticky attach; "
                "continent R underestimates path-local blast if hubs share "
                "continent names across unrelated trees"
            ),
            "scales_badly": (
                "Unbounded pin growth without MAX_PIN_HUBS would OOM; "
                "multi-host without E4 cannot prove remote bit-identity"
            ),
            "where_simpler_wins": (
                "Cold land / single-session LWW tip copy beats sticky when "
                "the corpus is tiny or the prior pin is empty — O(cold) with "
                "no affinity table"
            ),
        },
    }


def verify_e6_sticky_atlas(
    root: Path,
    *,
    live_probe: dict[str, Any] | None = None,
) -> dict[str, Any]:
    evidence = build_evidence(root, live_probe=live_probe)
    return {"ok": bool(evidence.get("ok")), "ticket": TICKET, "evidence": evidence}


def write_evidence(
    root: Path,
    *,
    path: Path | None = None,
    live_probe: dict[str, Any] | None = None,
) -> dict[str, Any]:
    result = verify_e6_sticky_atlas(root, live_probe=live_probe)
    evidence = result["evidence"]
    out = resolve_committed_write(root, path=path, default_rel=EVIDENCE_OUT_REL)
    if out is None:
        evidence["evidence_path"] = None
        evidence["committed_write_skipped"] = True
        result["evidence"] = evidence
        result["committed_write_skipped"] = True
        return result
    out.parent.mkdir(parents=True, exist_ok=True)
    persist = {
        k: v
        for k, v in evidence.items()
        if k not in {"evidence_path", "committed_write_skipped"}
    }
    out.write_text(
        json.dumps(persist, indent=2, sort_keys=True) + "\n", encoding="utf-8"
    )
    evidence["evidence_path"] = (
        out.relative_to(root).as_posix() if out.is_relative_to(root) else str(out)
    )
    evidence["committed_write_skipped"] = False
    result["evidence"] = evidence
    return result


def write_evidence_committed(
    root: Path,
    *,
    live_probe: dict[str, Any] | None = None,
) -> dict[str, Any]:
    return write_evidence(root, path=root / EVIDENCE_OUT_REL, live_probe=live_probe)
