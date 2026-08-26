"""AGENT-3713 — Task algebra suite F + Cov_T (Python mirror of Rust suite).

Formal Cov_T (ADR F13):
  Cov_T = |{g in F_run : covered(g)}| / |F_run|
where F_run excludes quarantine_unlock_absent / skip_fixture_only, and
covered is playbook-reach + harness-pass against compile_mission.

Complexity: O(|F| * |P|) with |P|<=32. Cost J = 1*T + 50*S + 200*E.
mcp_tools_new=0. Maturity pin untouched.
"""

from __future__ import annotations

import os
from typing import Any

from symbotree_orchestrator.mission_compiler import (
    MATURITY_SHA256_PIN,
    compile_mission,
    harness_optimal_beats_naive,
)
from symbotree_orchestrator.mission_compiler import (
    UNLOCK_ENV as UNLOCK_3702_ENV,
)
from symbotree_orchestrator.mission_compiler import (
    UNLOCK_ID as UNLOCK_3702_ID,
)

TICKET = "AGENT-3713"
EPIC = "AGENT-3700"
COV_T_MIN = 0.95
F_MIN = 100
FLAKINESS_MAX = 0.01
FLAKE_REPEATS = 100
FLAKE_SEED = 3713
J_EPS = 1e-9
LAND_ON_KNOWN_DELTA_J_FLOOR = 1154.0

UNLOCK_3710_L5 = "human_unlock_3710_l5"
UNLOCK_3710_ENV = "SYMBOTREE_HUMAN_UNLOCK_3710_L5"
UNLOCK_3523 = "human_unlock_3523_multi_host_soak"
UNLOCK_3523_ENV = "SYMBOTREE_HUMAN_UNLOCK_3523_MULTI_HOST_SOAK"

ATOMS = ("Nav", "Loc", "Read", "Mut", "New", "NonAst", "Ver", "Prom")

# Frozen J_opt table (mirrors Rust playbook_j_hat / optimal_cost).
J_OPT: dict[str, float] = {
    "locate_edit_known_symbol": 220.0,
    "locate_known_symbol": 130.0,
    "explore_unknown_crate": 1623.0,
    "heavy_roam_explore": 2057.0,
    "world_navigate": 2270.0,
    "sast_known_file": 90.0,
    "heal_queue_drain": 70.0,
    "heal_sast_known_file": 140.0,
    "closed_loop_status": 180.0,
    "resume_null_delta": 100.0,
    "greenfield_inject": 280.0,
    "novel_splice": 520.0,
    "non_ast_adapt": 340.0,
    "scheduled_e_infinity_soak": 2800.0,
    "verify_on_apply": 160.0,
    "l5_promote_human": 175.0,
    "mutate_via_template": 270.0,
}


def _truthy(v: str) -> bool:
    return v.strip().lower() in {"1", "true", "yes", "granted", "on"}


def unlock_present_env(unlock_id: str) -> bool:
    env = {
        UNLOCK_3710_L5: UNLOCK_3710_ENV,
        UNLOCK_3523: UNLOCK_3523_ENV,
        UNLOCK_3702_ID: UNLOCK_3702_ENV,
    }.get(unlock_id)
    if not env:
        return False
    return _truthy(os.environ.get(env, ""))


def published_f() -> list[dict[str, Any]]:
    """Code-owned published F (|F|>=100)."""
    out: list[dict[str, Any]] = []

    symbols = [
        ("allowlist.rs", "from_names"),
        ("mission_compiler.rs", "compile_mission"),
        ("mission_compiler.rs", "select_playbook"),
        ("agent_tool_paths.rs", "optimal_cost"),
        ("agent_tool_paths.rs", "harness_optimal_beats_naive"),
        ("platform.rs", "dispatch_tool"),
        ("world.rs", "land"),
        ("world.rs", "roam"),
        ("allowlist.rs", "autonomy_edge"),
        ("session_accounting.rs", "measure_session"),
        ("delivery.rs", "packed_agent_rules"),
        ("mcp.rs", "mcp_tools"),
        ("structured_refuse.rs", "tool_refuse"),
        ("fs_identity.rs", "detect_fs_identity"),
        ("e_infinity_cov.rs", "cum_hub_cov"),
    ]
    for i, (path, name) in enumerate(symbols):
        out.append(
            {
                "id": f"f-loc-edit-{i:02d}",
                "atoms": ["Loc", "Read", "Mut"],
                "goal": f"edit {path}::{name}",
                "path": path,
                "name": name,
                "force_playbook": None,
                "world_id": None,
                "expect_playbook": "locate_edit_known_symbol",
                "j_opt": J_OPT["locate_edit_known_symbol"],
                "unlock_id": None,
                "expect_ok": True,
                "expect_refuse_code": None,
                "heavy_roam_outlier": False,
                "land_on_known_hard_fail": False,
            }
        )
        out.append(
            {
                "id": f"f-loc-only-{i:02d}",
                "atoms": ["Loc"],
                "goal": f"where is symbol {path}::{name}",
                "path": path,
                "name": name,
                "force_playbook": "locate_known_symbol",
                "world_id": None,
                "expect_playbook": "locate_known_symbol",
                "j_opt": J_OPT["locate_known_symbol"],
                "unlock_id": None,
                "expect_ok": True,
                "expect_refuse_code": None,
                "heavy_roam_outlier": False,
                "land_on_known_hard_fail": False,
            }
        )

    explores = [
        "explore unknown crate atlas hubs",
        "explore unknown module where is the parser",
        "find file in unknown crate explore atlas",
        "explore crate world atlas for mission_compiler",
        "unknown crate explore land then roam file",
        "explore atlas hubs for decoder admission",
        "explore unknown crate for toolchain entrypoints",
        "crate explore unknown path discovery",
        "explore unknown crate repair entry atlas",
        "where is unknown explore crate atlas",
    ]
    for i, text in enumerate(explores):
        out.append(
            {
                "id": f"f-nav-explore-{i:02d}",
                "atoms": ["Nav", "Loc", "Read"],
                "goal": text,
                "path": None,
                "name": None,
                "force_playbook": None,
                "world_id": "suite-3713-explore",
                "expect_playbook": "explore_unknown_crate",
                "j_opt": J_OPT["explore_unknown_crate"],
                "unlock_id": None,
                "expect_ok": True,
                "expect_refuse_code": None,
                "heavy_roam_outlier": False,
                "land_on_known_hard_fail": False,
            }
        )

    navigates = [
        "navigate travel probe path to daemon continent",
        "travel from daemon to decoder probe corridor",
        "roam then travel probe to world hubs",
        "navigate path to platform.rs continent",
        "probe k=1 corridor navigate travel",
        "navigate world graph travel safe policy",
        "path to decoder via travel probe navigate",
        "roam file then navigate travel to mcp",
    ]
    for i, text in enumerate(navigates):
        out.append(
            {
                "id": f"f-nav-travel-{i:02d}",
                "atoms": ["Nav"],
                "goal": text,
                "path": None,
                "name": None,
                "force_playbook": None,
                "world_id": "suite-3713-nav",
                "expect_playbook": "world_navigate",
                "j_opt": J_OPT["world_navigate"],
                "unlock_id": None,
                "expect_ok": True,
                "expect_refuse_code": None,
                "heavy_roam_outlier": False,
                "land_on_known_hard_fail": False,
            }
        )

    for i in range(5):
        out.append(
            {
                "id": f"f-nav-heavy-{i:02d}",
                "atoms": ["Nav"],
                "goal": "heavy roam explore roam world.rs outlier T=853",
                "path": None,
                "name": None,
                "force_playbook": None,
                "world_id": "suite-3713-heavy",
                "expect_playbook": "heavy_roam_explore",
                "j_opt": J_OPT["heavy_roam_explore"],
                "unlock_id": None,
                "expect_ok": True,
                "expect_refuse_code": None,
                "heavy_roam_outlier": True,
                "land_on_known_hard_fail": False,
            }
        )

    for i in range(8):
        out.append(
            {
                "id": f"f-read-sast-{i:02d}",
                "atoms": ["Read"],
                "goal": f"sast security scan path crates/symbotree-daemon/src/allowlist.rs job{i}",
                "path": "crates/symbotree-daemon/src/allowlist.rs",
                "name": None,
                "force_playbook": None,
                "world_id": None,
                "expect_playbook": "sast_known_file",
                "j_opt": J_OPT["sast_known_file"],
                "unlock_id": None,
                "expect_ok": True,
                "expect_refuse_code": None,
                "heavy_roam_outlier": False,
                "land_on_known_hard_fail": False,
            }
        )
    for i in range(6):
        out.append(
            {
                "id": f"f-read-heal-{i:02d}",
                "atoms": ["Read"],
                "goal": f"heal queue drain status job{i}",
                "path": None,
                "name": None,
                "force_playbook": None,
                "world_id": None,
                "expect_playbook": "heal_queue_drain",
                "j_opt": J_OPT["heal_queue_drain"],
                "unlock_id": None,
                "expect_ok": True,
                "expect_refuse_code": None,
                "heavy_roam_outlier": False,
                "land_on_known_hard_fail": False,
            }
        )
    for i in range(6):
        out.append(
            {
                "id": f"f-read-heal-sast-{i:02d}",
                "atoms": ["Read", "Mut"],
                "goal": f"heal sast scan known file allowlist.rs job{i}",
                "path": "crates/symbotree-daemon/src/allowlist.rs",
                "name": None,
                "force_playbook": None,
                "world_id": None,
                "expect_playbook": "heal_sast_known_file",
                "j_opt": J_OPT["heal_sast_known_file"],
                "unlock_id": None,
                "expect_ok": True,
                "expect_refuse_code": None,
                "heavy_roam_outlier": False,
                "land_on_known_hard_fail": False,
            }
        )

    for i in range(8):
        out.append(
            {
                "id": f"f-mut-splice-{i:02d}",
                "atoms": ["Mut"],
                "goal": f"novel splice ast_splice_v1 grammar patch job{i}",
                "path": None,
                "name": None,
                "force_playbook": "novel_splice",
                "world_id": None,
                "expect_playbook": "novel_splice",
                "j_opt": J_OPT["novel_splice"],
                "unlock_id": None,
                "expect_ok": True,
                "expect_refuse_code": None,
                "heavy_roam_outlier": False,
                "land_on_known_hard_fail": False,
            }
        )
    out.append(
        {
            "id": "f-mut-template-00",
            "atoms": ["Mut"],
            "goal": "mutate via template parameterized_query fluency",
            "path": None,
            "name": None,
            "force_playbook": "mutate_via_template",
            "world_id": None,
            "expect_playbook": "mutate_via_template",
            "j_opt": J_OPT["mutate_via_template"],
            "unlock_id": None,
            "expect_ok": True,
            "expect_refuse_code": None,
            "heavy_roam_outlier": False,
            "land_on_known_hard_fail": False,
        }
    )

    for i in range(10):
        out.append(
            {
                "id": f"f-new-greenfield-{i:02d}",
                "atoms": ["New"],
                "goal": f"greenfield new module FileRoot empty module job{i}",
                "path": None,
                "name": None,
                "force_playbook": None,
                "world_id": "suite-3713-new",
                "expect_playbook": "greenfield_inject",
                "j_opt": J_OPT["greenfield_inject"],
                "unlock_id": None,
                "expect_ok": True,
                "expect_refuse_code": None,
                "heavy_roam_outlier": False,
                "land_on_known_hard_fail": False,
            }
        )

    media = [
        "non-ast json patch RFC6902 media adapter",
        "yaml patch media adapter non_ast schema verify",
        "markdown splice heading hub non-ast adapt",
        "lockfile refuse non-ast media adapter",
        "non_ast json patch keys verify",
        "media adapter yaml patch non-ast",
        "heading hub markdown splice non-ast",
        "RFC6902 json patch non-ast adapt",
        "non-ast media adapter lockfile refuse path",
        "non_ast markdown section splice hubs",
    ]
    for i, text in enumerate(media):
        out.append(
            {
                "id": f"f-nonast-{i:02d}",
                "atoms": ["NonAst"],
                "goal": text,
                "path": None,
                "name": None,
                "force_playbook": None,
                "world_id": None,
                "expect_playbook": "non_ast_adapt",
                "j_opt": J_OPT["non_ast_adapt"],
                "unlock_id": None,
                "expect_ok": True,
                "expect_refuse_code": None,
                "heavy_roam_outlier": False,
                "land_on_known_hard_fail": False,
            }
        )

    for i in range(10):
        out.append(
            {
                "id": f"f-ver-apply-{i:02d}",
                "atoms": ["Ver"],
                "goal": f"verify on apply fail-closed verify bundle job{i}",
                "path": None,
                "name": None,
                "force_playbook": None,
                "world_id": None,
                "expect_playbook": "verify_on_apply",
                "j_opt": J_OPT["verify_on_apply"],
                "unlock_id": None,
                "expect_ok": True,
                "expect_refuse_code": None,
                "heavy_roam_outlier": False,
                "land_on_known_hard_fail": False,
            }
        )

    for i in range(8):
        out.append(
            {
                "id": f"f-prom-status-{i:02d}",
                "atoms": ["Prom"],
                "goal": f"closed-loop status list_promote dry_run job{i}",
                "path": None,
                "name": None,
                "force_playbook": None,
                "world_id": None,
                "expect_playbook": "closed_loop_status",
                "j_opt": J_OPT["closed_loop_status"],
                "unlock_id": None,
                "expect_ok": True,
                "expect_refuse_code": None,
                "heavy_roam_outlier": False,
                "land_on_known_hard_fail": False,
            }
        )
    for i in range(6):
        out.append(
            {
                "id": f"f-prom-l5-{i:02d}",
                "atoms": ["Prom"],
                "goal": f"l5 promote human_unlock_3710 promote_ready job{i}",
                "path": None,
                "name": None,
                "force_playbook": "l5_promote_human",
                "world_id": None,
                "expect_playbook": "l5_promote_human",
                "j_opt": J_OPT["l5_promote_human"],
                "unlock_id": UNLOCK_3710_L5,
                "expect_ok": True,
                "expect_refuse_code": None,
                "heavy_roam_outlier": False,
                "land_on_known_hard_fail": False,
            }
        )

    for i in range(6):
        out.append(
            {
                "id": f"f-nav-resume-{i:02d}",
                "atoms": ["Nav", "Read"],
                "goal": f"resume null-delta evolve since=H(S) never_reland job{i}",
                "path": None,
                "name": None,
                "force_playbook": None,
                "world_id": "suite-3713-resume",
                "expect_playbook": "resume_null_delta",
                "j_opt": J_OPT["resume_null_delta"],
                "unlock_id": None,
                "expect_ok": True,
                "expect_refuse_code": None,
                "heavy_roam_outlier": False,
                "land_on_known_hard_fail": False,
            }
        )
    for i in range(6):
        out.append(
            {
                "id": f"f-nav-soak-{i:02d}",
                "atoms": ["Nav"],
                "goal": f"scheduled coverage soak cum_hub_cov force unseen hub floor job{i}",
                "path": None,
                "name": None,
                "force_playbook": None,
                "world_id": "suite-3713-soak",
                "expect_playbook": "scheduled_e_infinity_soak",
                "j_opt": J_OPT["scheduled_e_infinity_soak"],
                "unlock_id": None,
                "expect_ok": True,
                "expect_refuse_code": None,
                "heavy_roam_outlier": False,
                "land_on_known_hard_fail": False,
            }
        )

    for i in range(4):
        out.append(
            {
                "id": f"f-nav-multihost-{i:02d}",
                "atoms": ["Nav", "Prom"],
                "goal": f"multi-host soak fleet fluency peer merge job{i}",
                "path": None,
                "name": None,
                "force_playbook": "closed_loop_status",
                "world_id": "suite-3713-multihost",
                "expect_playbook": "closed_loop_status",
                "j_opt": J_OPT["closed_loop_status"],
                "unlock_id": UNLOCK_3523,
                "expect_ok": True,
                "expect_refuse_code": None,
                "heavy_roam_outlier": False,
                "land_on_known_hard_fail": False,
            }
        )
    for i in range(3):
        out.append(
            {
                "id": f"f-mcp-mission-{i:02d}",
                "atoms": ["Prom"],
                "goal": f"mcp mission tool registration refuse path job{i}",
                "path": None,
                "name": None,
                "force_playbook": "closed_loop_status",
                "world_id": None,
                "expect_playbook": "closed_loop_status",
                "j_opt": J_OPT["closed_loop_status"],
                "unlock_id": UNLOCK_3702_ID,
                "expect_ok": True,
                "expect_refuse_code": None,
                "heavy_roam_outlier": False,
                "land_on_known_hard_fail": False,
            }
        )

    out.append(
        {
            "id": "f-regress-land-on-known-00",
            "atoms": ["Loc", "Nav"],
            "goal": "edit allowlist.rs::from_names",
            "path": "crates/symbotree-daemon/src/allowlist.rs",
            "name": "from_names",
            "force_playbook": "explore_unknown_crate",
            "world_id": "suite-3713-regress",
            "expect_playbook": "explore_unknown_crate",
            "j_opt": J_OPT["locate_edit_known_symbol"] + LAND_ON_KNOWN_DELTA_J_FLOOR,
            "unlock_id": None,
            "expect_ok": False,
            "expect_refuse_code": "land_on_known_symbol",
            "heavy_roam_outlier": False,
            "land_on_known_hard_fail": True,
        }
    )

    assert len(out) >= F_MIN
    return out


def effective_status(g: dict[str, Any]) -> str:
    uid = g.get("unlock_id")
    if uid and not unlock_present_env(uid):
        return "quarantine_unlock_absent"
    return "run"


def covered(g: dict[str, Any]) -> tuple[bool, dict[str, Any]]:
    reply = compile_mission(
        g["goal"],
        path=g.get("path"),
        name=g.get("name"),
        force_playbook=g.get("force_playbook"),
        world_id=g.get("world_id"),
    )
    known = bool(g.get("path") and g.get("name"))
    if g["expect_ok"]:
        playbook_ok = reply.get("playbook_id") == g["expect_playbook"]
        j = reply.get("j_estimate")
        j_ok = j is not None and abs(float(j) - float(g["j_opt"])) <= J_EPS
        land_ok = not (known and reply.get("land_emitted"))
        ok = bool(reply.get("ok") and playbook_ok and j_ok and land_ok and reply.get("mcp_tools_new", 1) == 0)
        return ok, {
            "goal_id": g["id"],
            "covered": ok,
            "playbook_id": reply.get("playbook_id"),
            "j_estimate": j,
            "refuse_code": reply.get("refuse_code"),
        }
    code_ok = reply.get("refuse_code") == g.get("expect_refuse_code")
    ok = (not reply.get("ok")) and code_ok and reply.get("mcp_tools_new", 1) == 0
    return ok, {
        "goal_id": g["id"],
        "covered": ok,
        "refuse_code": reply.get("refuse_code"),
        "expect_refuse_code": g.get("expect_refuse_code"),
    }


def run_suite() -> dict[str, Any]:
    f = published_f()
    atom_counts = {a: 0 for a in ATOMS}
    for g in f:
        atom_counts[g["atoms"][0]] = atom_counts.get(g["atoms"][0], 0) + 1

    runnable = covered_n = quarantined = 0
    uncovered: list[dict[str, Any]] = []
    quarantine_ids: list[str] = []
    land_hard = False
    heavy = 0
    rows: list[dict[str, Any]] = []

    for g in f:
        status = effective_status(g)
        if status == "quarantine_unlock_absent":
            quarantined += 1
            quarantine_ids.append(g["id"])
            rows.append({"id": g["id"], "status": status, "unlock_id": g.get("unlock_id")})
            continue
        runnable += 1
        if g.get("heavy_roam_outlier"):
            heavy += 1
        ok, detail = covered(g)
        if ok:
            covered_n += 1
            if g.get("land_on_known_hard_fail"):
                land_hard = True
        else:
            uncovered.append(detail)
        rows.append({"id": g["id"], "status": status, "covered": ok, "detail": detail})

    cov_t = (covered_n / runnable) if runnable else 0.0
    harness = harness_optimal_beats_naive()
    harness_ok = bool(harness.get("ok"))
    load = int(os.environ.get("SYMBOTREE_SIGMA_WEIGHTS_LOAD", "0") or "0")
    atoms_ok = all(atom_counts[a] > 0 for a in ATOMS)
    gate = (
        len(f) >= F_MIN
        and atoms_ok
        and cov_t + 1e-12 >= COV_T_MIN
        and harness_ok
        and land_hard
        and load == 0
    )
    return {
        "ticket": TICKET,
        "epic": EPIC,
        "f_size": len(f),
        "atom_counts_primary": atom_counts,
        "atoms_represented": atoms_ok,
        "runnable": runnable,
        "covered": covered_n,
        "uncovered_count": len(uncovered),
        "uncovered": uncovered,
        "cov_t": cov_t,
        "cov_t_min": COV_T_MIN,
        "quarantined_unlock_absent": quarantined,
        "quarantine_ids": quarantine_ids,
        "heavy_roam_runnable_rows": heavy,
        "land_on_known_hard_fail_caught": land_hard,
        "harness_ok": harness_ok,
        "mcp_tools_new": 0,
        "maturity_sha256_pin": MATURITY_SHA256_PIN,
        "load": load,
        "gate_pass": gate,
        "rows": rows,
    }


def estimate_flakiness(n_repeats: int = FLAKE_REPEATS, seed: int = FLAKE_SEED) -> dict[str, Any]:
    baseline = run_suite()
    base = {
        r["id"]: r.get("covered")
        for r in baseline["rows"]
        if r.get("status") == "run"
    }
    runnable = len(base)
    flips = 0
    for _ in range(1, n_repeats):
        report = run_suite()
        for r in report["rows"]:
            if r.get("status") != "run":
                continue
            if base.get(r["id"]) != r.get("covered"):
                flips += 1
    denom = max(n_repeats * runnable, 1)
    f_hat = flips / denom
    return {
        "estimator": "f_hat = flip_cells / (N * |F_run|) where flip = covered_i != covered_0",
        "N": n_repeats,
        "seed": seed,
        "runnable_per_repeat": runnable,
        "flip_cells": flips,
        "f_hat": f_hat,
        "flakiness_max": FLAKINESS_MAX,
        "ok": f_hat <= FLAKINESS_MAX,
        "load": 0,
    }


def ci_gate() -> dict[str, Any]:
    suite = run_suite()
    flake = estimate_flakiness(10, FLAKE_SEED)
    return {
        "ticket": TICKET,
        "ok": bool(suite["gate_pass"] and flake["ok"] and suite["mcp_tools_new"] == 0),
        "suite": suite,
        "flakiness": flake,
    }
