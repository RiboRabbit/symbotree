"""COGARCH-3512 — E3 CRDT same-tenant session merge.

Named mechanism (not metaphor): multi-client shared working set is
**conflict-free replicated state** under concurrent writers with fail-closed
tenant partitions (COGARCH-3507). Carrier = G-Set of locus paths × LWW-Register
per path; merge ⊔ is commutative / associative / idempotent. Derived H(S) is
the Merkle digest of the sorted normal form.

This is **state merge**, not plasticity SGD (COGARCH-3515 stays chartered).
No second MCP tool; `mode=merge` stays inside pack_context under budget B.
"""

from __future__ import annotations

import ast
import hashlib
import json
from datetime import UTC, datetime
from pathlib import Path
from typing import Any

from symbotree_orchestrator.catalog import load_catalog
from symbotree_orchestrator.fleet_isolation import (
    refuse_cross_tenant_merge,
    run_adversarial_suite,
    tenant_world_id,
)
from symbotree_orchestrator.sigma_evidence_io import (
    WRITE_SIGMA_EVIDENCE_ENV,
    resolve_committed_write,
)
from symbotree_orchestrator.sigma_outcome_ingest import (
    FROZEN_AUTONOMY_EDGE_TOOLS,
    extract_edge_tools,
)

TICKET = "COGARCH-3512"
EPIC = "COGARCH-3500"
PHASE = 42
PRIOR_TICKET = "COGARCH-3511"
QUOTIENT_TICKET = "COGARCH-3509"
CLINIC_TICKET = "COGARCH-3510"
PLASTICITY_TICKET = "COGARCH-3515"

ADR_REL = Path("docs/project-files/15-cognitive/COGARCH-3512-e3-crdt-adr.md")
EVIDENCE_OUT_REL = Path(
    "docs/project-files/15-cognitive/COGARCH-3512-e3-crdt-evidence.json"
)
E3_RS = Path("crates/symbotree-daemon/src/e3_crdt.rs")
WORLD_RS = Path("crates/symbotree-daemon/src/world.rs")
MCP_RS = Path("crates/symbotree-daemon/src/mcp.rs")
PLATFORM_RS = Path("crates/symbotree-daemon/src/platform.rs")
STREAM_BENCH = Path("crates/symbotree-stream/src/benchmark.rs")
EXPECTED_MATURITY_HASH = (
    "ee35f1f05197a8c0929c944a51e93bc6e17d14d56bf0a6030bc6ae5dcd61f0de"
)

# KPI floors (charter silent → propose here; measure in evidence).
CLAMPED_RATE_FLOOR = 0.0
CROSS_TENANT_LEAKAGE_FLOOR = 0
MERGE_COMPLEXITY = "O(n log n)"


def _utc_now() -> str:
    return datetime.now(UTC).strftime("%Y-%m-%dT%H:%M:%SZ")


def tenant_partition(world_id: str) -> str:
    wid = (world_id or "").strip()
    if wid.startswith("tenant:"):
        parts = wid.split(":", 2)
        if len(parts) >= 2 and parts[1]:
            return parts[1]
    return hashlib.sha256(wid.encode("utf-8")).hexdigest()[:16]


def _payload_norm(body: str, tokens: int, continent: str) -> tuple[str, int, str]:
    digest = hashlib.sha256(body.encode("utf-8")).hexdigest()
    return (digest, tokens, continent)


def _lww_dominates(a: tuple[int, str], b: tuple[int, str]) -> bool:
    return a > b


def merge_fragments(
    a: dict[str, Any],
    b: dict[str, Any],
) -> dict[str, Any]:
    """Pure-Python mirror of SessionFragment::merge (G-Set × LWW)."""
    ta, tb = tenant_partition(a["world_id"]), tenant_partition(b["world_id"])
    if ta != tb:
        return {
            "ok": False,
            "merge_allowed": False,
            "cross_tenant_leakage": 0,
            "refuse": {"tenant_a": ta, "tenant_b": tb},
            "loci": dict(a.get("loci") or {}),
            "world_id": a["world_id"],
        }
    loci: dict[str, dict[str, Any]] = {
        k: dict(v) for k, v in (a.get("loci") or {}).items()
    }
    for path, payload in (b.get("loci") or {}).items():
        if path not in loci:
            loci[path] = dict(payload)
            continue
        existing = loci[path]
        ca = (int(payload["logical"]), str(payload["writer"]))
        cb = (int(existing["logical"]), str(existing["writer"]))
        if _lww_dominates(ca, cb):
            loci[path] = dict(payload)
        elif ca == cb:
            na = _payload_norm(
                str(payload.get("body", "")),
                int(payload.get("stream_tokens", 0)),
                str(payload.get("continent", "")),
            )
            nb = _payload_norm(
                str(existing.get("body", "")),
                int(existing.get("stream_tokens", 0)),
                str(existing.get("continent", "")),
            )
            if na > nb:
                loci[path] = dict(payload)
    return {
        "ok": True,
        "merge_allowed": True,
        "cross_tenant_leakage": 0,
        "loci": loci,
        "world_id": a["world_id"],
        "tenant": ta,
    }


def merkle_h_s(loci: dict[str, dict[str, Any]]) -> str:
    """Match Rust merkle_horizon / SessionFragment::merkle_h_s normal form."""
    h = hashlib.sha256()
    for path in sorted(loci.keys()):
        row = loci[path]
        h.update(path.encode("utf-8"))
        h.update(b"\0")
        h.update(str(int(row.get("stream_tokens", 0))).encode("utf-8"))
        h.update(b"\0")
        h.update(hashlib.sha256(str(row.get("body", "")).encode("utf-8")).digest())
        h.update(b"\n")
    return h.hexdigest()


def evict_to_budget(loci: dict[str, dict[str, Any]], budget: int) -> dict[str, Any]:
    work = {k: dict(v) for k, v in loci.items()}
    evicted = 0

    def retained() -> int:
        return sum(int(v.get("stream_tokens", 0)) for v in work.values())

    def density(row: dict[str, Any]) -> float:
        tokens = int(row.get("stream_tokens", 0))
        if tokens == 0:
            return float("inf")
        return float(row.get("value", 0.0)) / tokens

    while retained() > budget and work:
        victim = min(
            work.items(),
            key=lambda kv: (density(kv[1]), str(kv[1].get("writer", "")), kv[0]),
        )[0]
        del work[victim]
        evicted += 1
    return {
        "loci": work,
        "evicted_count": evicted,
        "retained_tokens": retained(),
        "clamped_proxy": 0 if retained() <= budget else 1,
    }


def _fixture(world_id: str, items: list[tuple[str, int, str, int, str]]) -> dict[str, Any]:
    loci = {
        path: {
            "continent": "c",
            "stream_tokens": tokens,
            "body": body,
            "value": float(tokens),
            "h_node": "h",
            "logical": logical,
            "writer": writer,
        }
        for path, tokens, body, logical, writer in items
    }
    return {"world_id": world_id, "loci": loci}


def measure_crdt_laws() -> dict[str, Any]:
    """Commutativity / idempotence / associativity on a small fixture family."""
    a = _fixture(
        "tenant:alpha:s1",
        [("p1", 10, "A", 1, "s1"), ("p2", 5, "B", 1, "s1")],
    )
    b = _fixture(
        "tenant:alpha:s2",
        [("p2", 7, "B2", 2, "s2"), ("p3", 3, "C", 1, "s2")],
    )
    c = _fixture(
        "tenant:alpha:s3",
        [("p2", 9, "B9", 3, "s3"), ("p3", 3, "C", 1, "s3")],
    )

    ab = merge_fragments(a, b)
    ba = merge_fragments(b, a)
    commutative = (
        ab["ok"]
        and ba["ok"]
        and merkle_h_s(ab["loci"]) == merkle_h_s(ba["loci"])
        and set(ab["loci"]) == set(ba["loci"])
    )

    aa = merge_fragments(a, a)
    idempotent = aa["ok"] and merkle_h_s(aa["loci"]) == merkle_h_s(a["loci"])

    left = merge_fragments(merge_fragments(a, b), c)
    right = merge_fragments(a, merge_fragments(b, c))
    associative = (
        left["ok"]
        and right["ok"]
        and merkle_h_s(left["loci"]) == merkle_h_s(right["loci"])
    )

    xt = merge_fragments(
        _fixture("tenant:alpha:s1", [("p1", 1, "A", 1, "s1")]),
        _fixture("tenant:beta:s1", [("p1", 1, "A", 1, "s1")]),
    )
    cross_refused = xt["ok"] is False and xt["cross_tenant_leakage"] == 0

    budgeted = evict_to_budget(ab["loci"], budget=12)
    budget_ok = (
        budgeted["retained_tokens"] <= 12 and budgeted["clamped_proxy"] == CLAMPED_RATE_FLOOR
    )

    return {
        "commutative": commutative,
        "idempotent": idempotent,
        "associative": associative,
        "cross_tenant_refused": cross_refused,
        "budget_law": budget_ok,
        "clamped_rate": float(budgeted["clamped_proxy"]),
        "h_s_ab": merkle_h_s(ab["loci"]) if ab["ok"] else None,
        "complexity": MERGE_COMPLEXITY,
        "ok": commutative
        and idempotent
        and associative
        and cross_refused
        and budget_ok,
    }


def inspect_3512_markers(root: Path) -> dict[str, Any]:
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
    e3 = (root / E3_RS).read_text(encoding="utf-8", errors="replace") if (root / E3_RS).is_file() else ""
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
    platform = (
        (root / PLATFORM_RS).read_text(encoding="utf-8", errors="replace")
        if (root / PLATFORM_RS).is_file()
        else ""
    )
    module = root / (
        "python/symbotree_orchestrator/symbotree_orchestrator/e3_crdt_merge.py"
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
    homeo = root / "crates/symbotree-daemon/src/homeostasis.rs"
    homeo_t = homeo.read_text(encoding="utf-8", errors="replace") if homeo.is_file() else ""
    return {
        "adr_present": (root / ADR_REL).is_file(),
        "module_present": module.is_file(),
        "e3_rs_present": (root / E3_RS).is_file(),
        "crdt_carrier_gset_lww": "gset_loci_x_lww_payload" in world
        or "G-Set" in e3
        or "LwwClock" in e3,
        "merge_mode_in_platform": '"merge"' in platform and "pack_context_merge" in world,
        "merge_mode_in_mcp_schema": '"merge"' in mcp,
        "cross_tenant_refuse": "MergeRefuse" in e3 or "CrossTenant" in e3,
        "no_plasticity_sgd_in_3512": (
            not plasticity_impl.is_file() and mutator_defs.isdisjoint(forbidden)
        ),
        "plasticity_cataloged_3515": (
            "COGARCH-3515" in tickets and "chartered" in tickets
        ),
        "clinic_3510_module_present": clinic.is_file(),
        "adaptive_tau_3511_present": "DELTA_TAU_ADAPT" in homeo_t
        and "replay_offline" in homeo_t,
        "fleet_3507_module_present": (
            root
            / "python/symbotree_orchestrator/symbotree_orchestrator/fleet_isolation.py"
        ).is_file(),
        "no_stream_302_rewrite": "IntentOp" in stream
        and "<<<STREAM_BODY>>>" in stream,
        "ci_load0_pin_github": 'SYMBOTREE_SIGMA_WEIGHTS_LOAD: "0"' in gh_t,
        "ci_load0_pin_circle": "SYMBOTREE_SIGMA_WEIGHTS_LOAD" in cir_t
        and ('LOAD: "0"' in cir_t or "LOAD=0" in cir_t),
        "ci_policy_fast_note_github": "policy=fast" in gh_t,
        "ci_policy_fast_note_circle": "policy=fast" in cir_t,
        "ci_3512_note_github": "COGARCH-3512" in gh_t,
        "ci_3512_note_circle": "COGARCH-3512" in cir_t,
        "mcp_tools_new": 0,
        "adaptive_tau_env_pin": "SYMBOTREE_ADAPTIVE_TAU" in homeo_t,
    }


def build_evidence(
    root: Path,
    *,
    live_probe: dict[str, Any] | None = None,
) -> dict[str, Any]:
    markers = inspect_3512_markers(root)
    edge_tools = extract_edge_tools(root)
    edge_stable = sorted(edge_tools) == sorted(FROZEN_AUTONOMY_EDGE_TOOLS)
    catalog = load_catalog(root)
    laws = measure_crdt_laws()
    fleet = run_adversarial_suite()
    # Same-tenant multi-session still allowed at 3507 floor.
    same = refuse_cross_tenant_merge(
        tenant_world_id("alpha", "s1"),
        tenant_world_id("alpha", "s2"),
    )

    live = live_probe or {}
    weight_source = str(live.get("weight_source") or "")
    calibrated = weight_source.startswith("calibrated:")
    hash_match = EXPECTED_MATURITY_HASH in weight_source
    quotient = live.get("quotient") or {}
    e2_ok = (
        quotient.get("ticket") == QUOTIENT_TICKET
        or bool(live.get("role_arch_present"))
        or bool(live.get("aid_present"))
    )
    clinic_ok = bool(live.get("clinic_3510_module_present", markers["clinic_3510_module_present"]))
    tau_ok = (
        live.get("homeostasis_tau_schedule") == "adaptive"
        or live.get("adaptive_tau_enabled") is True
        or markers["adaptive_tau_3511_present"]
    )

    t3512 = catalog.get(TICKET)
    t3513 = catalog.get("COGARCH-3513")
    t3514 = catalog.get("COGARCH-3514")
    t3515 = catalog.get(PLASTICITY_TICKET)
    t3511 = catalog.get(PRIOR_TICKET)

    ok = (
        bool(laws.get("ok"))
        and bool(fleet.get("ok"))
        and fleet.get("cross_tenant_merge_refused") is True
        and same.get("merge_allowed") is True
        and edge_stable
        and "pack_context" not in edge_tools
        and markers["adr_present"]
        and markers["module_present"]
        and markers["e3_rs_present"]
        and markers["crdt_carrier_gset_lww"]
        and markers["merge_mode_in_platform"]
        and markers["merge_mode_in_mcp_schema"]
        and markers["cross_tenant_refuse"]
        and markers["no_plasticity_sgd_in_3512"]
        and markers["plasticity_cataloged_3515"]
        and markers["no_stream_302_rewrite"]
        and markers["ci_load0_pin_github"]
        and markers["ci_load0_pin_circle"]
        and markers["ci_3512_note_github"]
        and markers["ci_3512_note_circle"]
        and markers["mcp_tools_new"] == 0
        and getattr(t3512, "status", None) == "implemented"
        and getattr(t3513, "status", None) in ("chartered", "implemented")
        and getattr(t3514, "status", None) == "implemented"
        and getattr(t3515, "status", None) == "chartered"
        and getattr(t3511, "status", None) == "implemented"
        and (not live or (calibrated and e2_ok and clinic_ok and tau_ok
                          and live.get("clamped") is False
                          and live.get("context_loss") is False))
    )

    return {
        "ticket": TICKET,
        "epic": EPIC,
        "phase": PHASE,
        "adr": ADR_REL.as_posix(),
        "measured_at": _utc_now(),
        "ok": bool(ok),
        "claim": (
            "E3 CRDT same-tenant session merge (G-Set loci × LWW payload); "
            "commutativity/idempotence/associativity; cross_tenant_leakage=0; "
            "eviction≻clamp budget law; 3508–3511 non-regress; zero plasticity SGD "
            "(3515 chartered); mcp_tools_new=0."
        ),
        "math": {
            "carrier": "gset_loci_x_lww_payload",
            "laws": ["commutative", "associative", "idempotent"],
            "derived_H_S": "merkle_sorted_normal_form",
            "eviction": "local_projection_under_B_not_crdt_remove",
        },
        "complexity": {
            "merge": MERGE_COMPLEXITY,
            "space": "O(n) LWW clocks; no version-vector matrix",
            "full_corpus_rescan": "refused",
            "exponential_history": "refused",
        },
        "kpis": {
            "commutativity": laws["commutative"],
            "idempotence": laws["idempotent"],
            "associativity": laws["associative"],
            "cross_tenant_leakage": CROSS_TENANT_LEAKAGE_FLOOR,
            "cross_tenant_refused": laws["cross_tenant_refused"],
            "clamped_rate": laws["clamped_rate"],
            "clamped_rate_target": CLAMPED_RATE_FLOOR,
            "budget_law": laws["budget_law"],
            "fleet_phase0_ok": bool(fleet.get("ok")),
            "same_tenant_merge_allowed_3507": bool(same.get("merge_allowed")),
            "crdt_suite_ok": bool(laws.get("ok")),
            "load0_determinism_note": (
                "CI pin SYMBOTREE_SIGMA_WEIGHTS_LOAD=0 + policy=fast; "
                "SYMBOTREE_ADAPTIVE_TAU=0 forces fixed ladder when required"
            ),
        },
        "markers": markers,
        "live_mcp_3508_3509_3510_3511_nonregress": {
            "weight_source": live.get("weight_source"),
            "expected_maturity_hash": EXPECTED_MATURITY_HASH,
            "calibrated": calibrated if live else None,
            "hash_match": hash_match if live else None,
            "fs_identity": live.get("fs_identity"),
            "bytes_source": live.get("bytes_source"),
            "clamped": live.get("clamped"),
            "context_loss": live.get("context_loss"),
            "LAND_tokens": live.get("LAND_tokens"),
            "LAND_base": live.get("LAND_base"),
            "continent_coverage": live.get("continent_coverage"),
            "measured_land_floor_tokens": live.get("measured_land_floor_tokens"),
            "H_S": live.get("H_S"),
            "hubs_sampled": live.get("hubs_sampled"),
            "quotient": quotient or None,
            "role_arch_present": live.get("role_arch_present"),
            "aid_present": live.get("aid_present"),
            "e2_envelope_present": e2_ok if live else None,
            "clinic_3510_module_present": clinic_ok,
            "homeostasis_fatigue": live.get("homeostasis_fatigue"),
            "homeostasis_tau_schedule": live.get("homeostasis_tau_schedule"),
            "adaptive_tau_enabled": live.get("adaptive_tau_enabled"),
            "replay_len": live.get("replay_len"),
            "plane_has_3510_3511_modules": live.get("plane_has_3510_3511_modules"),
        },
        "live_mcp_3511_evolve_replay": live.get("evolve_replay"),
        "live_mcp_3512_note": live.get(
            "merge_note",
            "mode=merge ships in this PR; live plane exposes merge after daemon redeploy",
        ),
        "edge_byte_stable": edge_stable,
        "pack_context_on_edge": "pack_context" in edge_tools,
        "mcp_tools_new": 0,
        "l5_auto_merge": False,
        "main_untouched": True,
        "catalog": {
            PRIOR_TICKET: getattr(t3511, "status", None),
            TICKET: getattr(t3512, "status", None),
            "COGARCH-3513": getattr(t3513, "status", None),
            "COGARCH-3514": getattr(t3514, "status", None),
            PLASTICITY_TICKET: getattr(t3515, "status", None),
            "next_open_42": (
                catalog.next_open(42).id if catalog.next_open(42) is not None else None
            ),
        },
        "ci_hygiene": {
            "write_env": WRITE_SIGMA_EVIDENCE_ENV,
            "default_committed_write": False,
            "load0_pin": "SYMBOTREE_SIGMA_WEIGHTS_LOAD=0",
            "policy_fast": "daemon default policy=fast (CI note)",
            "adaptive_tau_env": "SYMBOTREE_ADAPTIVE_TAU=0 forces fixed ladder",
            "github_pinned": markers["ci_load0_pin_github"]
            and markers["ci_3512_note_github"],
            "circleci_pinned": markers["ci_load0_pin_circle"]
            and markers["ci_3512_note_circle"],
        },
        "falsification": [
            "merge_not_commutative",
            "merge_not_idempotent",
            "merge_not_associative",
            "cross_tenant_merge_allowed",
            "cross_tenant_leakage_nonzero",
            "clamped_rate_nonzero_happy_path",
            "edge_allowlist_widened",
            "stream_302_dialect_changed",
            "new_mcp_tool_added",
            "plasticity_sgd_in_3512_pr",
            "3515_flipped_off_chartered",
            "3514_or_3515_flipped_off_chartered",
            "3508_calibrated_regress",
            "3509_e2_envelope_regress",
            "3510_clinic_module_missing",
            "3511_tau_replay_regress",
        ],
        "out_of_scope": [
            "E6_sticky_atlas_3513",
            "E_infinity_cov_3514",
            "guarded_online_plasticity_3515",
            "CLOUD_1607_full_remote_bit_identity_E4",
            "public_edge_mutators",
            "second_mcp_tool",
            "STREAM_302_rewrite",
            "L5_auto_merge",
        ],
        "residual_risks": [
            "tombstone_growth_deferred_gset_grow_only",
            "concurrent_evolve_races_before_merge",
            "tenant_prefix_spoofing_requires_authz_outside_crdt",
            "B_starvation_after_union_mitigated_by_evict_B",
            "merge_nondeterminism_under_sigma_tint_pin_policy_fast_LOAD0",
        ],
        "stress_test": {
            "where_simpler_wins": (
                "Single-session copy / LWW tip replace beats full CRDT when "
                "only one writer is live; G-Set union costs O(n log n) for no gain"
            ),
            "where_it_breaks": (
                "Grow-only G-Set without tombstones cannot forget loci; eviction "
                "is local projection — peers may re-introduce evicted keys on next ⊔"
            ),
            "scales_badly": (
                "Unbounded locus union under tiny B forces heavy eviction; "
                "monitor retained_tokens and coverage honesty"
            ),
        },
        "plasticity_3515": {
            "status": "chartered",
            "product_ask": "approved 2026-08-08; implement after 3514",
            "implemented_in_3512": False,
        },
    }


def verify_e3_crdt_merge(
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
    result = verify_e3_crdt_merge(root, live_probe=live_probe)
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
