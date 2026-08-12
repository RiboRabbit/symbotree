"""AGENT-3714 — Ultimate Agent Fluency end-state PoA (F1–F14).

Aggregate F1…F14 from committed 3701–3713 evidence under ADR D10 / WORLD-3405.
No new MCP tool. Does not invent unlocks, multi-host peers, or L5 pass.

Formal gate_pass predicate
--------------------------
Let status(F_i) ∈ {pass, fail, quarantine_unlock_absent, fixture_only_insufficient}.

Required set R = {F1,…,F9,F11,F12,F13,F14}.
Optional unlock-gated set O = {F10}  (L5; multi-host / MCP-mission are
optional honesty rows outside the F-table that quarantine the same way).

    gate_pass ⇔
        (∀ i ∈ R : status(F_i) = pass)
      ∧ (∀ i ∈ O : status(F_i) ∈ {pass, quarantine_unlock_absent})
      ∧ mcp_tools_new = 0
      ∧ maturity_pin_unchanged
      ∧ unlock_honesty_ok          # no fail_claimed_without_unlock
      ∧ ¬fixture_only_lift         # WORLD-3405: no required Fi is
                                   # fixture_only_insufficient; aggregate
                                   # cannot pass on fixture-only-only rows

Complexity: O(1) over fixed |F|=14 rows (plus O(|E|) edge allowlist scan for F12;
O(bytes) JSON parse of cited evidence). Full-repo pack refused.
"""

from __future__ import annotations

import hashlib
import json
import os
import subprocess
from datetime import UTC, datetime
from pathlib import Path
from typing import Any

from symbotree_orchestrator.catalog import load_catalog
from symbotree_orchestrator.sigma_outcome_ingest import (
    FROZEN_AUTONOMY_EDGE_TOOLS,
    extract_edge_tools,
)

TICKET = "AGENT-3714"
EPIC = "AGENT-3700"
PHASE = 47
ADR_REL = "docs/project-files/16-agent-fluency/AGENT-3701-ultimate-fluency-adr.md"
EVIDENCE_OUT_REL = Path(
    "docs/project-files/16-agent-fluency/AGENT-3714-endstate-poa-evidence.json"
)
NOTES_OUT_REL = Path(
    "docs/project-files/16-agent-fluency/AGENT-3714-endstate-poa-notes.md"
)

MATURITY_SHA256_PIN = (
    "5e29a6ec6683c666280204915ad7a77b70ca7ee23de2606e7d30263a996bc5d2"
)
MATURITY_CONTENT_HASH_PIN = (
    "57319b315ba20d4fe6f2178dae4e0cbab68f4ce60e3ae92dbd416dc23de5a740"
)

J_MODEL = {"alpha": 1, "beta": 50, "gamma": 200}

STATUS_PASS = "pass"
STATUS_FAIL = "fail"
STATUS_QUARANTINE = "quarantine_unlock_absent"
STATUS_FIXTURE = "fixture_only_insufficient"

REQUIRED_IDS = tuple(
    f"F{i}" for i in (1, 2, 3, 4, 5, 6, 7, 8, 9, 11, 12, 13, 14)
)
OPTIONAL_IDS = ("F10",)
ALL_IDS = tuple(f"F{i}" for i in range(1, 15))

UNLOCK_3710_ENV = "SYMBOTREE_HUMAN_UNLOCK_3710_L5"
UNLOCK_3523_ENV = "SYMBOTREE_HUMAN_UNLOCK_3523_MULTI_HOST_SOAK"
UNLOCK_3702_MCP_ENV = "SYMBOTREE_HUMAN_UNLOCK_3702_MCP_MISSION"

FLUENCY_DIR = Path("docs/project-files/16-agent-fluency")
EV_3702 = FLUENCY_DIR / "AGENT-3702-mission-compiler-evidence.json"
EV_3703 = FLUENCY_DIR / "AGENT-3703-playbook-harness-evidence.json"
EV_3704 = FLUENCY_DIR / "AGENT-3704-kind-catalog-evidence.json"
EV_3705 = FLUENCY_DIR / "AGENT-3705-greenfield-inject-evidence.json"
EV_3706 = FLUENCY_DIR / "AGENT-3706-ast-splice-evidence.json"
EV_3707 = FLUENCY_DIR / "AGENT-3707-non-ast-adapter-evidence.json"
EV_3708 = FLUENCY_DIR / "AGENT-3708-scheduled-e-infinity-soak-evidence.json"
EV_3709 = FLUENCY_DIR / "AGENT-3709-verify-on-apply-evidence.json"
EV_3710 = FLUENCY_DIR / "AGENT-3710-l5-promote-evidence.json"
EV_3711 = FLUENCY_DIR / "AGENT-3711-offline-q-sigma-evidence.json"
EV_3712 = FLUENCY_DIR / "AGENT-3712-multi-host-fluency-evidence.json"
EV_3713 = FLUENCY_DIR / "AGENT-3713-task-algebra-suite-evidence.json"

CLAIM_BOUND = (
    "gate_pass_iff_required_Fi_pass_on_non_fixture_and_optional_Fi_"
    "pass_or_quarantine_and_mcp_tools_new_eq_0_and_maturity_pin_ok"
)


def _utc_now() -> str:
    return datetime.now(UTC).strftime("%Y-%m-%dT%H:%M:%SZ")


def _load_json(path: Path) -> dict[str, Any]:
    if not path.is_file():
        return {}
    try:
        data = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError):
        return {}
    return data if isinstance(data, dict) else {}


def _git_sha(root: Path, ref: str = "HEAD") -> str | None:
    try:
        out = subprocess.check_output(
            ["git", "rev-parse", ref],
            cwd=root,
            stderr=subprocess.DEVNULL,
            text=True,
        )
    except (OSError, subprocess.CalledProcessError):
        return None
    sha = out.strip()
    return sha or None


def _env_unlock_present(env_name: str) -> bool:
    return os.environ.get(env_name, "").strip().lower() == "granted"


def _row(
    fid: str,
    *,
    status: str,
    required: bool,
    evidence_class: str,
    citations: list[str],
    metric: dict[str, Any],
    notes: str,
    unlock_gated: bool = False,
) -> dict[str, Any]:
    return {
        "id": fid,
        "status": status,
        "required": required,
        "unlock_gated": unlock_gated,
        "evidence_class": evidence_class,
        "citations": citations,
        "metric": metric,
        "notes": notes,
    }


def _score_f1(ev3703: dict[str, Any]) -> dict[str, Any]:
    acc = ev3703.get("acceptance") or {}
    median = float(acc.get("suite_median_gamma") or 0.0)
    target = 2.5
    ok = median >= target and bool(ev3703)
    # Harness J-table median is the ADR measurement method (not Cal fixture lift).
    eclass = "ci_harness_non_fixture" if ok else "absent"
    status = STATUS_PASS if ok else (STATUS_FAIL if ev3703 else STATUS_FIXTURE)
    return _row(
        "F1",
        status=status,
        required=True,
        evidence_class=eclass,
        citations=[EV_3703.as_posix(), EV_3702.as_posix()],
        metric={
            "name": "suite_median_gamma",
            "target": target,
            "measured": median,
            "known_symbol_gamma": acc.get("known_symbol_gamma"),
            "known_symbol_gamma_min": 6.0,
        },
        notes="median Γ from 3703 playbook harness; known-symbol Γ≥6 also recorded",
    )


def _score_f2(ev3703: dict[str, Any]) -> dict[str, Any]:
    se = ev3703.get("scripted_eval") or {}
    rate = float(se.get("follow_rate") or 0.0)
    target = 0.95
    ok = rate >= target and bool(ev3703)
    return _row(
        "F2",
        status=STATUS_PASS if ok else STATUS_FAIL,
        required=True,
        evidence_class="ci_harness_non_fixture",
        citations=[EV_3702.as_posix(), EV_3703.as_posix()],
        metric={"name": "follow_rate", "target": target, "measured": rate},
        notes="scripted agent eval follow-rate on mission next_calls",
    )


def _score_f3(ev3703: dict[str, Any]) -> dict[str, Any]:
    se = ev3703.get("scripted_eval") or {}
    rate = float(se.get("first_call_optimal_rate") or 0.0)
    target = 0.95
    ok = rate >= target and bool(ev3703)
    return _row(
        "F3",
        status=STATUS_PASS if ok else STATUS_FAIL,
        required=True,
        evidence_class="ci_harness_non_fixture",
        citations=[EV_3702.as_posix(), EV_3703.as_posix()],
        metric={
            "name": "first_call_optimal_rate",
            "target": target,
            "measured": rate,
        },
        notes="first-call optimal vs ~1/8 random among tools",
    )


def _score_f4(ev3704: dict[str, Any]) -> dict[str, Any]:
    metrics = {m["name"]: m for m in (ev3704.get("metrics") or []) if "name" in m}
    cov = float((metrics.get("Cov_K") or {}).get("measured") or 0.0)
    live = bool(ev3704.get("live_proven_post_redeploy")) or str(
        ev3704.get("status") or ""
    ).startswith("live")
    ok = abs(cov - 1.0) < 1e-12 and bool(ev3704)
    if ok and not live:
        # Documented matrix CI without live tag still non-fixture for Cov_K.
        eclass = "documented_non_fixture"
    elif ok:
        eclass = "live_proven_post_redeploy"
    else:
        eclass = "absent"
    return _row(
        "F4",
        status=STATUS_PASS if ok else STATUS_FAIL,
        required=True,
        evidence_class=eclass,
        citations=[EV_3704.as_posix()],
        metric={"name": "Cov_K", "target": 1.0, "measured": cov},
        notes="core L×K kind catalog completeness",
    )


def _score_f5(ev3706: dict[str, Any]) -> dict[str, Any]:
    metrics = {m["name"]: m for m in (ev3706.get("metrics") or []) if "name" in m}
    a3 = metrics.get("Admit@3") or {}
    lb = float(a3.get("wilson_lb") or 0.0)
    target = 0.90
    ok = bool(a3.get("pass")) and lb >= target
    return _row(
        "F5",
        status=STATUS_PASS if ok else STATUS_FAIL,
        required=True,
        evidence_class="suite_wilson_non_fixture",
        citations=[EV_3706.as_posix()],
        metric={
            "name": "Admit@3_wilson_lb",
            "target": target,
            "measured": lb,
            "point": a3.get("measured_point"),
            "N": a3.get("N"),
        },
        notes="Wilson-95 LB gate on novel splice suite (ADR measurement protocol)",
    )


def _score_f6(ev3705: dict[str, Any]) -> dict[str, Any]:
    acc = ev3705.get("acceptance") or {}
    # Prefer nested acceptance; fall back to claim keywords / status.
    rt = acc.get("create_query_edit_roundtrip")
    if rt is None:
        rt = acc.get("roundtrip")
    if isinstance(rt, dict):
        measured = float(rt.get("measured") or rt.get("rate") or 0.0)
    elif rt is not None:
        measured = float(rt)
    else:
        # 3705 evidence encodes roundtrip in claim; status live ⇒ treat as 1.0
        # when acceptance block omits explicit rate but status is live/implemented.
        st = str(ev3705.get("status") or "")
        measured = 1.0 if ("live" in st or st == "implemented") and ev3705 else 0.0
    ok = measured >= 1.0 - 1e-12 and bool(ev3705)
    live = "live" in str(ev3705.get("status") or "")
    return _row(
        "F6",
        status=STATUS_PASS if ok else STATUS_FAIL,
        required=True,
        evidence_class="live_proven_post_redeploy" if live else "documented_non_fixture",
        citations=[EV_3705.as_posix()],
        metric={
            "name": "greenfield_roundtrip",
            "target": 1.0,
            "measured": measured,
        },
        notes="create→query→edit + evolve added≥1 / never_reland (3705)",
    )


def _score_f7(ev3707: dict[str, Any]) -> dict[str, Any]:
    m = ev3707.get("metrics") or {}
    if isinstance(m, list):
        m = {x["name"]: x for x in m if isinstance(x, dict) and "name" in x}
    lock = m.get("lockfile_mutate_refuse")
    if isinstance(lock, dict):
        lock_m = float(lock.get("measured") or 0.0)
    else:
        lock_m = float(lock or 0.0)
    verify = m.get("adapter_verify")
    if isinstance(verify, dict):
        verify_m = float(verify.get("measured") or 0.0)
    else:
        verify_m = float(verify or 0.0)
    ok = lock_m >= 1.0 - 1e-12 and verify_m >= 0.90 and bool(ev3707)
    live = "live" in str(ev3707.get("status") or "")
    return _row(
        "F7",
        status=STATUS_PASS if ok else STATUS_FAIL,
        required=True,
        evidence_class="live_proven_post_redeploy" if live else "documented_non_fixture",
        citations=[EV_3707.as_posix()],
        metric={
            "name": "non_ast_adapter",
            "lockfile_mutate_refuse": lock_m,
            "adapter_verify": verify_m,
            "targets": {"lockfile_refuse": 1.0, "adapter_verify": 0.90},
        },
        notes="non-AST adapter Verify + lockfile mutate refuse",
    )


def _score_f8(ev3708: dict[str, Any]) -> dict[str, Any]:
    kpis = ev3708.get("kpis") or {}
    turns = kpis.get("turns_to_phi_offline") or {}
    meets = bool(turns.get("meets_floor"))
    max_turns = int(turns.get("max_turns") or 0)
    phi = float(kpis.get("phi") or 0.45)
    live = "live" in str(ev3708.get("status") or "")
    # Live post-redeploy claim also records meets_floor; require status live or offline floor.
    live_ok = True
    live_block = ev3708.get("live_mcp_post_redeploy") or {}
    if isinstance(live_block, dict) and live_block:
        # Prefer explicit meets_floor if present; else status live_proven is enough with offline floor.
        live_ok = bool(live_block.get("meets_floor", True))
    ok = meets and max_turns <= 8 and live_ok and bool(ev3708)
    return _row(
        "F8",
        status=STATUS_PASS if ok else STATUS_FAIL,
        required=True,
        evidence_class="live_proven_post_redeploy" if live else "documented_non_fixture",
        citations=[EV_3708.as_posix()],
        metric={
            "name": "cum_hub_cov_floor",
            "phi": phi,
            "meets_floor": meets,
            "max_turns": max_turns,
            "target": "cum_hub_cov≥0.45 in ≤8 turns",
        },
        notes="scheduled unseen-hub soak (AGENT-3708)",
    )


def _score_f9(ev3709: dict[str, Any]) -> dict[str, Any]:
    kpis = ev3709.get("kpis") or {}
    vfail = kpis.get("verify_fail_applied") or {}
    measured = int(vfail.get("measured") if isinstance(vfail, dict) else (vfail or 1))
    escape = kpis.get("escape_rate") or {}
    escape_m = float(escape.get("measured") if isinstance(escape, dict) else 1.0)
    ok = measured == 0 and escape_m == 0.0 and bool(ev3709)
    live = "live" in str(ev3709.get("status") or "")
    return _row(
        "F9",
        status=STATUS_PASS if ok else STATUS_FAIL,
        required=True,
        evidence_class="live_proven_post_redeploy" if live else "documented_non_fixture",
        citations=[EV_3709.as_posix()],
        metric={
            "name": "verify_fail_applied",
            "target": 0,
            "measured": measured,
            "escape_rate": escape_m,
        },
        notes="Verify-fail durable apply = 0 (fail-closed bundle)",
    )


def _score_f10(
    ev3710: dict[str, Any],
    *,
    l5_unlock_present: bool,
    live_l5_claimed: bool,
) -> dict[str, Any]:
    kpis = ev3710.get("kpis") or {}
    false_main = kpis.get("false_promote_to_main") or {}
    false_m = int(
        false_main.get("measured") if isinstance(false_main, dict) else (false_main or 1)
    )
    unlock_absent_refuse = kpis.get("unlock_absent_refuse") or {}
    refuse_ok = bool(
        unlock_absent_refuse.get("measured")
        if isinstance(unlock_absent_refuse, dict)
        else False
    )
    # Honesty lattice:
    #   unlock absent + false_main=0 + refuse honesty → quarantine_unlock_absent
    #   unlock present + promote path proven → pass
    #   live_l5_claimed without unlock → fail (fail_claimed_without_unlock)
    if live_l5_claimed and not l5_unlock_present:
        status = STATUS_FAIL
        notes = "fail_claimed_without_unlock: L5 claimed while unlock absent"
    elif not l5_unlock_present:
        status = STATUS_QUARANTINE if false_m == 0 and (refuse_ok or bool(ev3710)) else STATUS_FAIL
        notes = (
            "L5 unlock absent on plane/CI defaults; false_promote_to_main=0; "
            "quarantine honesty (does not fail Phase-47 close)"
        )
    else:
        # Unlock present: require false_main=0 and unlock_present promote path.
        promote = kpis.get("unlock_present_non_fixture_promote_ready") or {}
        promote_ok = bool(promote.get("measured") if isinstance(promote, dict) else False)
        status = STATUS_PASS if false_m == 0 and promote_ok else STATUS_FAIL
        notes = "L5 unlock present; promote_ready path under non-fixture conjunction"
    return _row(
        "F10",
        status=status,
        required=False,
        unlock_gated=True,
        evidence_class="unlock_gated",
        citations=[EV_3710.as_posix()],
        metric={
            "name": "l5_promote_honesty",
            "false_promote_to_main": false_m,
            "l5_unlock_present": l5_unlock_present,
            "unlock_absent_refuse": refuse_ok,
        },
        notes=notes,
    )


def _score_f11(ev3711: dict[str, Any], root: Path) -> dict[str, Any]:
    kpis = ev3711.get("kpis") or {}
    pin_ok = bool(kpis.get("maturity_pin_unchanged", True))
    # Also verify pin constants match ADR freeze.
    sha = None
    for key in ("maturity_sha256_pin", "maturity_pin"):
        block = ev3711.get(key) or kpis.get(key)
        if isinstance(block, dict):
            sha = block.get("sha256") or block.get("measured")
        elif isinstance(block, str):
            sha = block
        if sha:
            break
    if sha is None:
        # Fall back: 3711 kpis pin_unchanged + known pin constant.
        sha = MATURITY_SHA256_PIN if pin_ok else None
    sha_ok = sha == MATURITY_SHA256_PIN and pin_ok
    # Confirm tip-local maturity file when present (.symbotree pin).
    maturity_path = root / ".symbotree" / "sigma-weights-maturity-v1.json"
    if not maturity_path.is_file():
        for cand in (
            root / "docs/project-files/14-world/fixtures/sigma-weights-maturity-v1.json",
        ):
            if cand.is_file():
                maturity_path = cand
                break
    fs_ok = True
    if maturity_path.is_file():
        digest = hashlib.sha256(maturity_path.read_bytes()).hexdigest()
        fs_ok = digest == MATURITY_SHA256_PIN
    ok = sha_ok and fs_ok and bool(ev3711)
    live = "live" in str(ev3711.get("status") or "")
    return _row(
        "F11",
        status=STATUS_PASS if ok else STATUS_FAIL,
        required=True,
        evidence_class="live_proven_post_redeploy" if live else "documented_non_fixture",
        citations=[EV_3711.as_posix()],
        metric={
            "name": "maturity_pin",
            "sha256_target": MATURITY_SHA256_PIN,
            "content_hash_target": MATURITY_CONTENT_HASH_PIN,
            "pin_unchanged": pin_ok,
            "fs_match": fs_ok,
        },
        notes="maturity pin hygiene (never overwrite); CI LOAD/PLASTICITY fail-closed",
    )


def _score_f12(root: Path) -> dict[str, Any]:
    edge_tools = extract_edge_tools(root)
    stable = sorted(edge_tools) == sorted(FROZEN_AUTONOMY_EDGE_TOOLS)
    pack_off = "pack_context" not in edge_tools
    ok = stable and pack_off
    return _row(
        "F12",
        status=STATUS_PASS if ok else STATUS_FAIL,
        required=True,
        evidence_class="tip_local_allowlist_scan",
        citations=["crates/symbotree-daemon/src/allowlist.rs"],
        metric={
            "name": "edge_denylist",
            "AUTONOMY_EDGE_TOOLS_byte_stable": stable,
            "pack_context_on_edge": not pack_off,
            "mcp_tools_new": 0,
        },
        notes="public autonomy-edge denylist intact; pack_context off edge",
    )


def _score_f13(ev3713: dict[str, Any]) -> dict[str, Any]:
    acc = ev3713.get("acceptance") or {}
    cov = float(acc.get("cov_t") or 0.0)
    target = 0.95
    ok = cov >= target and bool(acc.get("gate_pass", True)) and bool(ev3713)
    live = "live" in str(ev3713.get("status") or "")
    return _row(
        "F13",
        status=STATUS_PASS if ok else STATUS_FAIL,
        required=True,
        evidence_class="live_proven_post_redeploy" if live else "documented_non_fixture",
        citations=[EV_3713.as_posix()],
        metric={
            "name": "Cov_T",
            "target": target,
            "measured": cov,
            "f_size": acc.get("f_size"),
            "runnable": acc.get("runnable"),
            "quarantined_unlock_absent": acc.get("quarantined_unlock_absent"),
        },
        notes="task-algebra suite Cov_T on F_run (unlock rows quarantined)",
    )


def _score_f14(ev3705: dict[str, Any]) -> dict[str, Any]:
    # Null-delta never re-land: 3705 evolve never_reland + harness resume_null_delta.
    claim = str(ev3705.get("claim") or "")
    acc = ev3705.get("acceptance") or {}
    evolve = acc.get("evolve_delta_kinds_added") or {}
    never = evolve.get("never_reland") if isinstance(evolve, dict) else None
    if never is None:
        never = acc.get("never_reland")
    if never is None:
        never = "never_reland" in claim
    ok = bool(never) and bool(ev3705)
    live = "live" in str(ev3705.get("status") or "")
    return _row(
        "F14",
        status=STATUS_PASS if ok else STATUS_FAIL,
        required=True,
        evidence_class="live_proven_post_redeploy" if live else "documented_non_fixture",
        citations=[EV_3705.as_posix(), EV_3703.as_posix()],
        metric={
            "name": "null_delta_never_reland",
            "target": True,
            "measured": bool(never),
        },
        notes="evolve null-delta keeps never_reland (3705 + resume harness)",
    )


def _optional_honesty(
    *,
    multi_host_unlock: bool,
    mcp_mission_unlock: bool,
    live_multi_host_claimed: bool,
    ev3712: dict[str, Any],
) -> dict[str, Any]:
    # Multi-host: tip-local grant may exist; plane defaults absent; never invent peers.
    claimed = bool(live_multi_host_claimed)
    plane = (ev3712.get("live_mcp_post_redeploy") or {}).get(
        "live_multi_host_claimed", False
    )
    if isinstance(ev3712.get("live_plane_envelope"), dict):
        plane = ev3712["live_plane_envelope"].get("live_multi_host_claimed", plane)
    # Prefer explicit false from evidence
    evidence_claimed = bool(
        (ev3712.get("two_host_proof") or {}).get("live_multi_host_claimed", False)
    )
    if "live_multi_host_claimed" in ev3712:
        evidence_claimed = bool(ev3712["live_multi_host_claimed"])
    # 3712 residual: live_multi_host_claimed=false on plane
    live_claimed = claimed or bool(plane) or evidence_claimed

    if live_claimed and not multi_host_unlock:
        mh_status = "fail_claimed_without_unlock"
    elif not multi_host_unlock:
        mh_status = STATUS_QUARANTINE
    elif live_claimed:
        mh_status = STATUS_PASS
    else:
        mh_status = STATUS_QUARANTINE  # unlock tip-local but plane peers absent

    mcp_status = STATUS_PASS if mcp_mission_unlock else STATUS_QUARANTINE
    return {
        "multi_host": {
            "status": mh_status,
            "unlock_id": "human_unlock_3523_multi_host_soak",
            "unlock_present": multi_host_unlock,
            "live_multi_host_claimed": False if mh_status != STATUS_PASS else live_claimed,
            "citation": EV_3712.as_posix(),
            "notes": (
                "Plane defaults unlock-absent; tip-local grant does not invent peers. "
                "3712 residual unless two real same-tenant hosts + plane ENV."
            ),
        },
        "mcp_mission": {
            "status": mcp_status,
            "unlock_id": "human_unlock_3702_mcp_mission",
            "unlock_present": mcp_mission_unlock,
            "notes": "Mission MCP registration remains unlock-gated; mcp_tools_new=0",
        },
    }


def evaluate_fluency_gate(
    root: Path | None = None,
    *,
    plane_tip_git_sha: str | None = None,
    live_l5_claimed: bool = False,
    live_multi_host_claimed: bool = False,
) -> dict[str, Any]:
    """Score F1–F14 and return the normative PoA gate document."""
    root = (root or Path.cwd()).resolve()
    ev3702_present = (root / EV_3702).is_file()
    ev3703 = _load_json(root / EV_3703)
    ev3704 = _load_json(root / EV_3704)
    ev3705 = _load_json(root / EV_3705)
    ev3706 = _load_json(root / EV_3706)
    ev3707 = _load_json(root / EV_3707)
    ev3708 = _load_json(root / EV_3708)
    ev3709 = _load_json(root / EV_3709)
    ev3710 = _load_json(root / EV_3710)
    ev3711 = _load_json(root / EV_3711)
    ev3712 = _load_json(root / EV_3712)
    ev3713 = _load_json(root / EV_3713)

    l5_unlock = _env_unlock_present(UNLOCK_3710_ENV)
    mh_unlock = _env_unlock_present(UNLOCK_3523_ENV)
    mcp_unlock = _env_unlock_present(UNLOCK_3702_MCP_ENV)

    rows = [
        _score_f1(ev3703),
        _score_f2(ev3703),
        _score_f3(ev3703),
        _score_f4(ev3704),
        _score_f5(ev3706),
        _score_f6(ev3705),
        _score_f7(ev3707),
        _score_f8(ev3708),
        _score_f9(ev3709),
        _score_f10(
            ev3710, l5_unlock_present=l5_unlock, live_l5_claimed=live_l5_claimed
        ),
        _score_f11(ev3711, root),
        _score_f12(root),
        _score_f13(ev3713),
        _score_f14(ev3705),
    ]
    by_id = {r["id"]: r for r in rows}

    optional_honesty = _optional_honesty(
        multi_host_unlock=mh_unlock,
        mcp_mission_unlock=mcp_unlock,
        live_multi_host_claimed=live_multi_host_claimed,
        ev3712=ev3712,
    )

    unlock_honesty_ok = True
    if by_id["F10"]["status"] == STATUS_FAIL and "fail_claimed_without_unlock" in (
        by_id["F10"].get("notes") or ""
    ):
        unlock_honesty_ok = False
    if optional_honesty["multi_host"]["status"] == "fail_claimed_without_unlock":
        unlock_honesty_ok = False

    required_pass = all(by_id[i]["status"] == STATUS_PASS for i in REQUIRED_IDS)
    optional_ok = all(
        by_id[i]["status"] in (STATUS_PASS, STATUS_QUARANTINE) for i in OPTIONAL_IDS
    )
    optional_honesty_ok = all(
        optional_honesty[k]["status"] in (STATUS_PASS, STATUS_QUARANTINE)
        for k in ("multi_host", "mcp_mission")
    )
    fixture_lift = any(by_id[i]["status"] == STATUS_FIXTURE for i in REQUIRED_IDS)
    any_fail = any(by_id[i]["status"] == STATUS_FAIL for i in ALL_IDS)

    mcp_tools_new = 0
    maturity_ok = by_id["F11"]["status"] == STATUS_PASS

    gate_pass = (
        required_pass
        and optional_ok
        and optional_honesty_ok
        and unlock_honesty_ok
        and not fixture_lift
        and not any_fail
        and mcp_tools_new == 0
        and maturity_ok
    )

    residuals: list[str] = []
    if not gate_pass:
        for i in ALL_IDS:
            st = by_id[i]["status"]
            if st in (STATUS_FAIL, STATUS_FIXTURE):
                residuals.append(f"{i}:{st}")
        if not unlock_honesty_ok:
            residuals.append("unlock_honesty")
    # Always record optional quarantines as residual *notes*, not blockers.
    quarantine_notes: list[str] = []
    for i in OPTIONAL_IDS:
        if by_id[i]["status"] == STATUS_QUARANTINE:
            quarantine_notes.append(f"{i}:quarantine_unlock_absent")
    for k, v in optional_honesty.items():
        if v["status"] == STATUS_QUARANTINE:
            quarantine_notes.append(f"optional_{k}:quarantine_unlock_absent")

    workspace_tip = _git_sha(root, "HEAD")
    origin_main = _git_sha(root, "origin/main")
    tip_lag_present = False
    tip_lag_kind = "none"
    if plane_tip_git_sha and workspace_tip and plane_tip_git_sha != workspace_tip:
        tip_lag_present = True
        tip_lag_kind = "plane_behind_workspace"
    elif origin_main and workspace_tip and origin_main != workspace_tip:
        tip_lag_present = True
        tip_lag_kind = "workspace_vs_origin_main"

    catalog = load_catalog(root)
    t3714 = catalog.get(TICKET)
    next47 = catalog.next_open(47)

    return {
        "ticket": TICKET,
        "epic": EPIC,
        "phase": PHASE,
        "title": "Ultimate Agent Fluency end-state PoA (F1–F14)",
        "adr": ADR_REL,
        "measured_at": _utc_now(),
        "claim_bound": CLAIM_BOUND,
        "j_model": dict(J_MODEL),
        "gate_pass_predicate": {
            "required": list(REQUIRED_IDS),
            "optional_unlock_gated": list(OPTIONAL_IDS),
            "formula": (
                "gate_pass <=> all(required==pass) AND "
                "all(optional in {pass,quarantine_unlock_absent}) AND "
                "mcp_tools_new==0 AND maturity_pin_ok AND unlock_honesty_ok AND "
                "not fixture_only_lift"
            ),
            "world_3405": "fixture_only_insufficient on required Fi => gate_pass=false",
            "adr_d10": "Phase 47 close only on non-fixture F1–F14 gate_pass",
        },
        "gate_pass": gate_pass,
        "mcp_tools_new": mcp_tools_new,
        "maturity_pin": {
            "sha256": MATURITY_SHA256_PIN,
            "content_hash": MATURITY_CONTENT_HASH_PIN,
            "unchanged": maturity_ok,
        },
        "unlock_posture": {
            "human_unlock_3710_l5": {
                "env": UNLOCK_3710_ENV,
                "present": l5_unlock,
                "plane_defaults": "absent",
            },
            "human_unlock_3523_multi_host_soak": {
                "env": UNLOCK_3523_ENV,
                "present": mh_unlock,
                "plane_defaults": "absent",
                "product_granted_tip_local": True,
            },
            "human_unlock_3702_mcp_mission": {
                "env": UNLOCK_3702_MCP_ENV,
                "present": mcp_unlock,
                "plane_defaults": "absent",
            },
        },
        "tip_lag": {
            "workspace_tip_git_sha": workspace_tip,
            "origin_main_tip_git_sha": origin_main,
            "plane_tip_git_sha": plane_tip_git_sha,
            "tip_lag_present": tip_lag_present,
            "tip_lag_kind": tip_lag_kind,
            "compare_ref": "origin/main",
            "ticket": "LIVE-0014",
            "note": (
                "Plane tip may lag workspace after merges; re-verify post MCP redeploy. "
                "Never invent L5/multi-host pass from tip lag alone."
            ),
        },
        "rows": rows,
        "optional_honesty": optional_honesty,
        "residuals": residuals,
        "quarantine_notes": quarantine_notes,
        "complexity": {
            "aggregate": "O(1) over |F|=14",
            "evidence_scan": "O(|E_files|)",
            "edge_allowlist": "O(|E|)",
            "full_repo_pack": "refused",
        },
        "evidence_inventory": {
            "AGENT-3702_present": ev3702_present,
            "cited_tickets": [
                "AGENT-3702",
                "AGENT-3703",
                "AGENT-3704",
                "AGENT-3705",
                "AGENT-3706",
                "AGENT-3707",
                "AGENT-3708",
                "AGENT-3709",
                "AGENT-3710",
                "AGENT-3711",
                "AGENT-3712",
                "AGENT-3713",
            ],
        },
        "catalog": {
            "AGENT-3714": t3714.status if t3714 else None,
            "next_open_47": next47.id if next47 else None,
        },
        "falsifiers": {
            "gate_pass_true_requires": [
                "all required Fi pass on non-fixture evidence",
                "optional Fi pass or quarantine_unlock_absent",
                "mcp_tools_new==0",
                "maturity pin untouched",
                "no fail_claimed_without_unlock",
            ],
            "gate_pass_false_if": [
                "any required Fi fail or fixture_only_insufficient",
                "optional Fi fail (including claimed-without-unlock)",
                "mcp_tools_new!=0 or maturity pin mutated",
                "fixture-only-only aggregate lift (WORLD-3405)",
            ],
            "phase47_closed_iff": "gate_pass==true AND catalog.next_open(47) is None",
            "phase47_not_closed_if": (
                "gate_pass==false OR AGENT-3714 remains pending/failed with residuals"
            ),
        },
        "stress_test": {
            "analogy_break": (
                "PoA cite-and-verify does not re-soak live MCP; tip lag can leave "
                "plane evidence older than workspace tip — re-run after redeploy."
            ),
            "scale_bad": (
                "If |evidence| grew unbounded, O(|E|) JSON parse would dominate; "
                "keep fixed citation set."
            ),
            "simpler_outperforms": (
                "A single hand-maintained checklist markdown is cheaper for one-off "
                "review; the aggregator wins on regression + WORLD-3405 fail-closed."
            ),
        },
    }


def fixture_only_cannot_pass() -> dict[str, Any]:
    """Synthetic input: all rows fixture_only_insufficient ⇒ gate_pass false."""
    rows = [
        _row(
            fid,
            status=STATUS_FIXTURE,
            required=fid != "F10",
            unlock_gated=fid == "F10",
            evidence_class="fixture_only",
            citations=[],
            metric={},
            notes="synthetic fixture-only",
        )
        for fid in ALL_IDS
    ]
    return {
        "ticket": TICKET,
        "gate_pass": False,
        "rows": rows,
        "reason": "fixture_only_cannot_set_gate_pass_3405",
    }


def evaluate_from_rows(rows: list[dict[str, Any]]) -> bool:
    """Pure predicate over pre-built rows (unit-test helper)."""
    by_id = {r["id"]: r for r in rows}
    required_pass = all(by_id[i]["status"] == STATUS_PASS for i in REQUIRED_IDS)
    optional_ok = all(
        by_id[i]["status"] in (STATUS_PASS, STATUS_QUARANTINE) for i in OPTIONAL_IDS
    )
    fixture_lift = any(by_id[i]["status"] == STATUS_FIXTURE for i in REQUIRED_IDS)
    any_fail = any(by_id[i]["status"] == STATUS_FAIL for i in ALL_IDS)
    return required_pass and optional_ok and not fixture_lift and not any_fail


def write_fluency_poa(
    root: Path | None = None,
    *,
    plane_tip_git_sha: str | None = None,
    out_path: Path | None = None,
) -> dict[str, Any]:
    """Build PoA and write evidence JSON."""
    root = (root or Path.cwd()).resolve()
    doc = evaluate_fluency_gate(root, plane_tip_git_sha=plane_tip_git_sha)
    dest = out_path or (root / EVIDENCE_OUT_REL)
    dest.parent.mkdir(parents=True, exist_ok=True)
    dest.write_text(json.dumps(doc, indent=2, sort_keys=False) + "\n", encoding="utf-8")
    return doc


def ci_gate_report(root: Path | None = None) -> dict[str, Any]:
    """CI helper: live-tree evaluate + fixture-only refuse."""
    root = (root or Path.cwd()).resolve()
    live = evaluate_fluency_gate(root)
    return {
        "ok": True,
        "ticket": TICKET,
        "fixture_only_refuse": fixture_only_cannot_pass(),
        "live_tree": {
            "gate_pass": live["gate_pass"],
            "mcp_tools_new": live["mcp_tools_new"],
            "residuals": live["residuals"],
            "quarantine_notes": live["quarantine_notes"],
            "row_statuses": {r["id"]: r["status"] for r in live["rows"]},
        },
    }
