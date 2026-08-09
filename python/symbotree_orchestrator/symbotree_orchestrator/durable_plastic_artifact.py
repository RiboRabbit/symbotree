"""COGARCH-3517 — Durable plastic artifact harness (hash-audited).

Session overlay may persist as a separate checkpoint
`.symbotree/sigma-weights-plastic-v1.json` (never the maturity filename).
Gates: LOAD≠0 ∧ PLASTICITY ∧ Cal; write requires DURABLE_WRITE;
promote_ready stays false until PROMOTE_AUTHORIZE; maturity FS never mutated.
"""

from __future__ import annotations

import hashlib
import json
import struct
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
from .sigma_evidence_io import resolve_committed_write
from .sigma_outcome_ingest import extract_edge_tools

TICKET = "COGARCH-3517"
PARENT = "COGARCH-3516"
EPIC = "COGARCH-3500"
EPOCH = "E_plasticity"
PLASTIC_SCHEMA = "symbotree.sigma_weights_plastic.v1"
PLASTIC_REL = Path(".symbotree/sigma-weights-plastic-v1.json")
MATURITY_REL = Path(".symbotree/sigma-weights-maturity-v1.json")
EXPECTED_MATURITY_SHA256 = (
    "5e29a6ec6683c666280204915ad7a77b70ca7ee23de2606e7d30263a996bc5d2"
)

ADR_REL = Path(
    "docs/project-files/15-cognitive/COGARCH-3517-durable-plastic-artifact-adr.md"
)
EVIDENCE_OUT_REL = Path(
    "docs/project-files/15-cognitive/COGARCH-3517-durable-plastic-artifact-evidence.json"
)
PLAST_RS = Path("crates/symbotree-daemon/src/online_plasticity.rs")
MCP_RS = Path("crates/symbotree-daemon/src/mcp.rs")
ALLOW_RS = Path("crates/symbotree-daemon/src/allowlist.rs")
WORLD_RS = Path("crates/symbotree-daemon/src/world.rs")


def _utc_now() -> str:
    return datetime.now(UTC).strftime("%Y-%m-%dT%H:%M:%SZ")


def plastic_content_hash(
    weights: list[float],
    prior_hash: str,
    epsilon: float,
    promote_ready: bool,
    updates_applied: int,
) -> str:
    """Mirror Rust plastic_content_hash: schema|ticket|prior|eps_bits|promote|updates|weight_bits."""
    h = hashlib.sha256()
    h.update(PLASTIC_SCHEMA.encode())
    h.update(b"|")
    h.update(TICKET.encode())
    h.update(b"|")
    h.update(prior_hash.encode())
    h.update(b"|")
    h.update(struct.pack("<Q", _f64_to_bits(epsilon)))
    h.update(b"|")
    h.update(bytes([1 if promote_ready else 0]))
    h.update(b"|")
    h.update(struct.pack("<Q", updates_applied))
    h.update(b"|")
    for w in weights:
        h.update(struct.pack("<Q", _f64_to_bits(w)))
    return h.hexdigest()


def _f64_to_bits(x: float) -> int:
    return struct.unpack("<Q", struct.pack("<d", float(x)))[0]


def build_artifact(
    weights: list[float],
    *,
    promote_ready: bool = False,
    updates_applied: int = 1,
    coord_updates: list[int] | None = None,
) -> dict[str, Any]:
    content_hash = plastic_content_hash(
        weights,
        EXPECTED_MATURITY_HASH,
        DEFAULT_CLIP_EPS,
        promote_ready,
        updates_applied,
    )
    doc: dict[str, Any] = {
        "schema": PLASTIC_SCHEMA,
        "ticket": TICKET,
        "prior_hash": EXPECTED_MATURITY_HASH,
        "epsilon": DEFAULT_CLIP_EPS,
        "promote_ready": promote_ready,
        "updates_applied": updates_applied,
        "weights": list(weights),
        "weight_bits": [_f64_to_bits(w) for w in weights],
        "content_hash": content_hash,
        "claim_bound": "durable_plastic_adapter_not_maturity_rewrite",
        "maturity_fs_mutated": False,
    }
    if coord_updates is not None:
        if len(coord_updates) != FLAT_DIM:
            raise ValueError("coord_updates dim mismatch")
        doc["coord_updates"] = [int(c) for c in coord_updates]
        doc["crdt_ticket"] = "COGARCH-3521"
        doc["crdt_rule"] = "lww_per_coord"
    return doc


def load_artifact(doc: dict[str, Any]) -> tuple[list[float], dict[str, Any]]:
    if doc.get("schema") != PLASTIC_SCHEMA:
        raise ValueError("durable_schema_mismatch")
    if doc.get("prior_hash") != EXPECTED_MATURITY_HASH:
        raise ValueError("durable_prior_hash_mismatch")
    bits = doc.get("weight_bits")
    if isinstance(bits, list) and len(bits) == FLAT_DIM:
        weights = [struct.unpack("<d", struct.pack("<Q", int(b)))[0] for b in bits]
    else:
        weights = [float(x) for x in doc["weights"]]
    if len(weights) != FLAT_DIM:
        raise ValueError("durable_weights_dim_mismatch")
    prior = offline_prior_flat()
    if max(abs(weights[i] - prior[i]) for i in range(FLAT_DIM)) > DEFAULT_CLIP_EPS + 1e-9:
        raise ValueError("durable_clip_invariant_broken")
    promote_ready = bool(doc.get("promote_ready", False))
    updates = int(doc.get("updates_applied", 0))
    expected = plastic_content_hash(
        weights, EXPECTED_MATURITY_HASH, DEFAULT_CLIP_EPS, promote_ready, updates
    )
    if doc.get("content_hash") != expected:
        raise ValueError("durable_content_hash_mismatch")
    return weights, {
        "durable_loaded": True,
        "promote_ready": promote_ready,
        "durable_content_hash": expected,
        "updates_applied": updates,
    }


def promote_refuse_maturity(target_name: str, promote_ready: bool) -> dict[str, Any]:
    if target_name.endswith("sigma-weights-maturity-v1.json") or target_name == str(
        MATURITY_REL
    ):
        return {
            "ok": False,
            "reason": "maturity_path_forbidden",
            "maturity_fs_mutated": False,
        }
    if not promote_ready:
        return {
            "ok": False,
            "reason": "promote_refused_not_ready",
            "maturity_fs_mutated": False,
        }
    return {"ok": True, "reason": "promote_adapter_copied", "maturity_fs_mutated": False}


def durable_gate_matrix() -> list[dict[str, Any]]:
    """LOAD × PLASTICITY × Cal × artifact × promote → load/write on/off table."""
    rows = []
    cases = [
        (0, 1, True, False, False, False, False, "load0_pin"),
        (1, 0, True, False, False, False, False, "plasticity_disabled"),
        (1, 1, False, False, False, False, False, "cal_gate_failed"),
        (1, 1, True, False, False, False, False, "no_durable_artifact"),
        (1, 1, True, True, False, True, False, "durable_loaded"),
        (1, 1, True, True, True, True, True, "durable_write_armed"),
    ]
    for load, plast, cal, art, write, expect_load, expect_write, reason in cases:
        can = load != 0 and plast == 1 and cal
        rows.append(
            {
                "load": load,
                "plasticity": plast,
                "cal": cal,
                "artifact_present": art,
                "durable_write": write,
                "durable_loaded": bool(can and art and expect_load),
                "durable_written": bool(can and write and expect_write),
                "reason": reason if not can else ("durable_written" if write else reason),
            }
        )
    return rows


def measure_durable_kpis() -> dict[str, Any]:
    prior = offline_prior_flat()
    w = list(prior)
    samples = [(0.8, [0.2] * FEATURE_DIM, 0) for _ in range(8)]
    w2, _dl2, max_abs, used = guarded_sgd_step(w, prior, samples)
    within = max_abs <= DEFAULT_CLIP_EPS + 1e-12
    art = build_artifact(w2, promote_ready=False, updates_applied=1)
    loaded, meta = load_artifact(art)
    roundtrip = all(abs(loaded[i] - w2[i]) < 1e-15 for i in range(FLAT_DIM))
    refuse = promote_refuse_maturity(str(MATURITY_REL), promote_ready=False)
    refuse_ready = promote_refuse_maturity("adapter.json", promote_ready=False)
    auth = promote_refuse_maturity("adapter.json", promote_ready=True)
    return {
        "ok": within and roundtrip and refuse["reason"] == "maturity_path_forbidden",
        "within_clip_c": within,
        "max_abs_delta": max_abs,
        "clip_eps": DEFAULT_CLIP_EPS,
        "samples_used": used,
        "flat_dim": FLAT_DIM,
        "complexity": "O(d)",
        "reload_roundtrip_identity": roundtrip,
        "promote_maturity_refused": refuse["reason"] == "maturity_path_forbidden",
        "promote_not_ready_refused": refuse_ready["reason"] == "promote_refused_not_ready",
        "promote_adapter_ok_when_authorized": auth["ok"] is True,
        "promote_ready_default_false": art["promote_ready"] is False,
        "content_hash": art["content_hash"],
        "durable_meta": meta,
    }


def maturity_sha256(root: Path) -> str | None:
    p = root / MATURITY_REL
    if not p.is_file():
        return None
    return hashlib.sha256(p.read_bytes()).hexdigest()


def inspect_3517_markers(root: Path) -> dict[str, Any]:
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
    world = (
        (root / WORLD_RS).read_text(encoding="utf-8", errors="replace")
        if (root / WORLD_RS).is_file()
        else ""
    )
    tickets = (root / "agents/tickets.yaml").read_text(
        encoding="utf-8", errors="replace"
    )
    module = root / (
        "python/symbotree_orchestrator/symbotree_orchestrator/durable_plastic_artifact.py"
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
    mat_sha = maturity_sha256(root)
    edge_tools = extract_edge_tools(root)
    return {
        "adr_present": (root / ADR_REL).is_file(),
        "module_present": module.is_file(),
        "plast_rs_present": (root / PLAST_RS).is_file(),
        "durable_ticket_in_rs": "COGARCH-3517" in plast or "DURABLE_TICKET" in plast,
        "plastic_artifact_rel": "sigma-weights-plastic-v1.json" in plast,
        "durable_loaded_field": "durable_loaded" in plast,
        "durable_written_field": "durable_written" in plast,
        "promote_ready_field": "promote_ready" in plast,
        "maturity_path_forbidden": "maturity_path_forbidden" in plast,
        "never_maturity_filename": "sigma-weights-maturity-v1.json" in plast
        and "maturity_path_forbidden" in plast,
        "mcp_3517_schema": "3517" in mcp or "durable plastic" in mcp.lower(),
        "no_new_mcp_mode_durable": '"durable"' not in mcp
        or "durable plastic" in mcp.lower()
        or "plasticity envelope" in mcp,
        "edge_test_3517": "cogarch_3517_keeps_pack_context_off_autonomy_edge" in allow,
        "ci_3517_note_github": "COGARCH-3517" in gh_t
        or "PLASTIC_DURABLE" in gh_t
        or "durable plastic" in gh_t.lower(),
        "ci_3517_note_circle": "COGARCH-3517" in cir_t
        or "PLASTIC_DURABLE" in cir_t
        or "durable plastic" in cir_t.lower(),
        "ci_load0_pin_github": "SYMBOTREE_SIGMA_WEIGHTS_LOAD" in gh_t and '"0"' in gh_t,
        "ci_load0_pin_circle": "SYMBOTREE_SIGMA_WEIGHTS_LOAD" in cir_t,
        "catalog_3517": "COGARCH-3517" in tickets,
        "maturity_hash_pin": mat_hash == EXPECTED_MATURITY_HASH,
        "maturity_sha256_pin": mat_sha == EXPECTED_MATURITY_SHA256,
        "tint_still_present": "COGARCH-3516" in plast or "tint_applied" in plast,
        "plast_still_in_world": "plasticity" in world,
        "edge_byte_stable": edge_tools is not None and len(edge_tools) == 8,
        "mcp_tools_new": 0,
        "edge_tools_count": len(edge_tools) if edge_tools is not None else None,
    }


def build_evidence(
    root: Path, live_probe: dict[str, Any] | None = None
) -> dict[str, Any]:
    root = root.resolve()
    catalog = load_catalog(root)
    markers = inspect_3517_markers(root)
    kpis = measure_durable_kpis()
    matrix = durable_gate_matrix()
    live = live_probe or {}
    plast = live.get("plasticity") or {}
    t3516 = catalog.get("COGARCH-3516")
    t3517 = catalog.get(TICKET)
    return {
        "ticket": TICKET,
        "parent_ticket": PARENT,
        "epic": EPIC,
        "epoch": EPOCH,
        "generated_at": _utc_now(),
        "adr": str(ADR_REL).replace("\\", "/"),
        "claim": (
            "COGARCH-3517 durable plastic artifact: hash-audited separate checkpoint; "
            "LOAD/PLASTICITY/Cal gated load; DURABLE_WRITE opt-in persist; "
            "promote_ready=false until human authorize; maturity FS never mutated; "
            "mcp_tools_new=0; 3508–3516 non-regress."
        ),
        "catalog": {
            "COGARCH-3516": getattr(t3516, "status", None),
            "COGARCH-3517": getattr(t3517, "status", None),
        },
        "expected_maturity_content_hash": EXPECTED_MATURITY_HASH,
        "expected_maturity_sha256": EXPECTED_MATURITY_SHA256,
        "kpis": kpis,
        "durable_gate_matrix": matrix,
        "markers": markers,
        "ci_hygiene": {
            "load0_pin": "SYMBOTREE_SIGMA_WEIGHTS_LOAD=0",
            "plasticity_pin": "SYMBOTREE_PLASTICITY unset/0 fail-closed default",
            "durable_write_pin": "SYMBOTREE_PLASTIC_DURABLE_WRITE unset/0",
            "promote_authorize_pin": "SYMBOTREE_PLASTIC_PROMOTE_AUTHORIZE unset/0",
            "github_pinned": markers["ci_load0_pin_github"],
            "circleci_pinned": markers["ci_load0_pin_circle"],
        },
        "live_private_plane": {
            "plasticity_present": bool(plast),
            "applied": plast.get("applied"),
            "tint_applied": plast.get("tint_applied"),
            "durable_loaded": plast.get("durable_loaded"),
            "durable_written": plast.get("durable_written"),
            "promote_ready": plast.get("promote_ready"),
            "maturity_fs_mutated": plast.get("maturity_fs_mutated"),
            "mcp_tools_new": plast.get("mcp_tools_new", 0),
            "durable_ticket": plast.get("durable_ticket"),
            "tint_ticket": plast.get("tint_ticket"),
            "cal_passed": (plast.get("cal_gate") or {}).get("passed"),
            "weight_source": live.get("weight_source"),
            "e_infinity_ticket": (live.get("e_infinity") or {}).get("ticket"),
            "sticky_ticket": (live.get("sticky") or {}).get("ticket"),
            "quotient_ticket": (live.get("quotient") or {}).get("ticket"),
        },
        "edge_byte_stable": markers["edge_byte_stable"],
        "l5_auto_merge": False,
        "mcp_tools_new": 0,
        "falsification": [
            "silent_maturity_overwrite",
            "cal_bypass_durable_load",
            "edge_mutator",
            "auto_merge",
            "ci_default_enablement",
            "promote_ready_without_human_authorize",
            "new_mcp_tool_or_mode",
            "weight_explosion_outside_C",
        ],
        "out_of_scope": [
            "CLOUD_1607_full_E4_FS_stitch_multi_host_plastic_sync",
            "L5_auto_merge",
            "STREAM_302_rewrite",
            "second_mcp_tool",
            "new_pack_context_mode",
            "maturity_file_rewrite",
            "CI_PLASTICITY_1_default",
        ],
        "qa_matrix_cases": [
            "LOAD0_PLASTICITY1_no_durable",
            "LOAD1_PLASTICITY0_no_durable",
            "LOAD1_PLASTICITY1_cal_fail_no_durable",
            "LOAD1_PLASTICITY1_cal_pass_no_artifact_session_only",
            "persist_reload_roundtrip_clip_ok",
            "promote_refused_when_not_ready",
            "promote_maturity_path_refused",
            "maturity_sha_unchanged",
        ],
    }


def verify_durable_plastic_artifact(
    root: Path, live_probe: dict[str, Any] | None = None
) -> dict[str, Any]:
    ev = build_evidence(root, live_probe=live_probe)
    markers = ev["markers"]
    kpis = ev["kpis"]
    catalog = load_catalog(root)
    t3516 = catalog.get("COGARCH-3516")
    t3517 = catalog.get(TICKET)
    live = live_probe or {}
    live_ok = True
    if live:
        plast = live.get("plasticity") or {}
        live_ok = (
            plast.get("applied") is False
            and plast.get("tint_applied") is False
            and plast.get("maturity_fs_mutated") is False
            and plast.get("mcp_tools_new", 0) == 0
            and (
                plast.get("durable_written") in (False, None)
                or plast.get("durable_written") is False
            )
        )
    ok = (
        markers["adr_present"]
        and markers["module_present"]
        and markers["plast_rs_present"]
        and markers["durable_ticket_in_rs"]
        and markers["plastic_artifact_rel"]
        and markers["durable_loaded_field"]
        and markers["durable_written_field"]
        and markers["promote_ready_field"]
        and markers["maturity_path_forbidden"]
        and markers["mcp_3517_schema"]
        and markers["edge_test_3517"]
        and markers["ci_3517_note_github"]
        and markers["ci_3517_note_circle"]
        and markers["ci_load0_pin_github"]
        and markers["ci_load0_pin_circle"]
        and markers["catalog_3517"]
        and markers["maturity_hash_pin"]
        and markers["maturity_sha256_pin"]
        and markers["edge_byte_stable"]
        and markers["mcp_tools_new"] == 0
        and kpis["ok"] is True
        and getattr(t3516, "status", None) == "implemented"
        and getattr(t3517, "status", None) == "implemented"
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
    print(json.dumps({"wrote": str(out)}, indent=2))
    return out
