"""AGENT-3702 mission compiler — Python orchestrator mirror.

Mirrors Rust `symbotree_daemon::mission_compiler` reply shape for Cursor skill /
LangGraph consumers. Prefers invoking the Rust bin when available; falls back to
an equivalent SelectPlaybook + MissionStep implementation so unit tests stay
offline.

MCP tool `mission` is NOT registered (mcp_tools_new=0). Unlock
`human_unlock_3702_mcp_mission` only documents the refuse path.
"""

from __future__ import annotations

import json
import os
import re
import subprocess
from pathlib import Path
from typing import Any

TICKET = "AGENT-3702"
EPIC = "AGENT-3700"
UNLOCK_ID = "human_unlock_3702_mcp_mission"
UNLOCK_ENV = "SYMBOTREE_HUMAN_UNLOCK_3702_MCP_MISSION"
UNLOCK_ARTIFACT_REL = ".symbotree/human_unlock_3702_mcp_mission.json"
MAX_PLAYBOOKS = 32
ALPHA, BETA, GAMMA = 1.0, 50.0, 200.0
MATURITY_SHA256_PIN = (
    "5e29a6ec6683c666280204915ad7a77b70ca7ee23de2606e7d30263a996bc5d2"
)
MATURITY_CONTENT_HASH = (
    "57319b315ba20d4fe6f2178dae4e0cbab68f4ce60e3ae92dbd416dc23de5a740"
)
LAND_ON_KNOWN_DELTA_J_FLOOR = 1154.0

# Phase-0 optimal J from COGARCH-3525 / agent_tool_paths.
_OPT_J = {
    "locate_edit_known_symbol": 120.0 + 50.0 * 2.0,  # 220
    "explore_unknown_crate": (1104.0 + 419.0) + 50.0 * 2.0,
    "heal_sast_known_file": 40.0 + 50.0 * 2.0,
    "world_navigate": 2070.0 + 50.0 * 4.0,
    "closed_loop_status": 80.0 + 50.0 * 2.0,
}

_PLAYBOOKS: list[dict[str, Any]] = [
    {
        "id": "locate_edit_known_symbol",
        "maturity": "full",
        "steps": ["INIT", "LOC", "READ", "DONE"],
        "stop_when": "hash_match_count checked; edit bytes in hand (node_id unique)",
        "refuse_if": [
            "pack_context mode=land",
            "pack_context mode=roam",
            "bare query_ast_node without name",
        ],
        "j_hat": _OPT_J["locate_edit_known_symbol"],
    },
    {
        "id": "explore_unknown_crate",
        "maturity": "full",
        "steps": ["INIT", "NAV", "LOC", "READ", "DONE"],
        "stop_when": "hub/path identified; do not re-land",
        "refuse_if": [
            "blank world_id",
            "land budget_tokens<3600",
            "roam focus=directory",
        ],
        "j_hat": _OPT_J["explore_unknown_crate"],
    },
    {
        "id": "heal_sast_known_file",
        "maturity": "full",
        "steps": ["INIT", "LOC", "READ", "DONE"],
        "stop_when": "scan/heal aggregates returned; skip land",
        "refuse_if": ["pack_context mode=land before sast/heal"],
        "j_hat": _OPT_J["heal_sast_known_file"],
    },
    {
        "id": "world_navigate",
        "maturity": "full",
        "steps": ["INIT", "NAV", "LOC", "READ", "DONE"],
        "stop_when": "probe k=1 corridor; full_dest_dump=false; evolve not re-land",
        "refuse_if": [
            "land budget_tokens<3600",
            "roam focus=directory",
            "blank world_id",
        ],
        "j_hat": _OPT_J["world_navigate"],
    },
    {
        "id": "closed_loop_status",
        "maturity": "full",
        "steps": ["INIT", "LOC", "READ", "DONE"],
        "stop_when": "status honesty; never apply by default",
        "refuse_if": ["run_closed_loop apply without verify bundle"],
        "j_hat": _OPT_J["closed_loop_status"],
    },
    {
        "id": "mutate_via_template",
        "maturity": "stub_not_yet",
        "steps": ["INIT", "MUT", "DONE"],
        "stop_when": "stub — AGENT-3704 kind catalog",
        "refuse_if": ["emitting Mut before Cov_K=1"],
        "j_hat": float("inf"),
    },
    {
        "id": "greenfield_inject",
        "maturity": "stub_not_yet",
        "steps": ["INIT", "MUT", "DONE"],
        "stop_when": "stub — AGENT-3705 FileRoot",
        "refuse_if": ["Inject without FileRoot"],
        "j_hat": float("inf"),
    },
    {
        "id": "novel_splice",
        "maturity": "stub_not_yet",
        "steps": ["INIT", "MUT", "DONE"],
        "stop_when": "stub — AGENT-3706 ast_splice_v1",
        "refuse_if": ["freeform file dump as Mut authority"],
        "j_hat": float("inf"),
    },
    {
        "id": "verify_on_apply",
        "maturity": "stub_not_yet",
        "steps": ["INIT", "VER", "DONE"],
        "stop_when": "stub — AGENT-3709 verify bundle",
        "refuse_if": ["apply without Verify"],
        "j_hat": float("inf"),
    },
]

assert len(_PLAYBOOKS) <= MAX_PLAYBOOKS


def weight_source() -> str:
    return f"calibrated:{MATURITY_CONTENT_HASH}"


def parse_path_name(goal: str) -> tuple[str | None, str | None]:
    trimmed = goal.strip()
    if not trimmed or "::" not in trimmed:
        return None, None
    left, right = trimmed.rsplit("::", 1)
    left = re.sub(r"^(edit|Edit)\s+", "", left.strip())
    path = left.split()[-1] if left.split() else left
    name = right.strip().split()[0] if right.strip() else ""
    if path and name:
        return path, name
    return None, None


def _base_reply(**kwargs: Any) -> dict[str, Any]:
    out = {
        "ok": False,
        "ticket": TICKET,
        "epic": EPIC,
        "playbook_id": None,
        "next_calls": [],
        "j_estimate": None,
        "stop_when": None,
        "recovery_hint": {},
        "refuse_if": [],
        "refuse_code": None,
        "mission_steps": ["INIT"],
        "mcp_tools_new": 0,
        "maturity_sha256_pin": MATURITY_SHA256_PIN,
        "weight_source": weight_source(),
        "land_emitted": False,
        "known_symbol": False,
        "playbook_maturity": "n/a",
        "select_complexity": "O(|P|), |P|<=32",
        "j_model": {"alpha": ALPHA, "beta": BETA, "gamma": GAMMA},
        "claim_bound": "mission_compiler_orchestrator_skill_first_mcp_unlock_gated",
    }
    out.update(kwargs)
    return out


def _matches(pb: dict[str, Any], goal: str, path: str | None, name: str | None) -> bool:
    g = goal.lower()
    known = bool(path and name)
    pid = pb["id"]
    if pid == "locate_edit_known_symbol":
        return known
    if pid == "explore_unknown_crate":
        return (not known) and any(
            k in g for k in ("explore", "unknown", "atlas", "crate", "where is", "find file")
        )
    if pid == "heal_sast_known_file":
        return any(k in g for k in ("sast", "heal", "scan", "vuln", "security scan"))
    if pid == "world_navigate":
        return any(k in g for k in ("navigate", "travel", "probe", "roam", "path to"))
    if pid == "closed_loop_status":
        return any(
            k in g for k in ("promote", "closed-loop", "closed loop", "status", "list_promote")
        )
    return False


def select_playbook(
    goal: str,
    path: str | None,
    name: str | None,
    force_playbook: str | None = None,
) -> dict[str, Any] | None:
    """O(|P|) argmin J_hat over initiation-matching full playbooks."""
    if force_playbook:
        fid = force_playbook.strip()
        for p in _PLAYBOOKS:
            if p["id"] == fid:
                return p
        return None
    best = None
    best_j = float("inf")
    for p in _PLAYBOOKS:
        if p["maturity"] != "full":
            continue
        if not _matches(p, goal, path, name):
            continue
        j = float(p["j_hat"])
        if j < best_j:
            best_j = j
            best = p
    if best is None and path and name:
        best = next(p for p in _PLAYBOOKS if p["id"] == "locate_edit_known_symbol")
    return best


def _emit_calls(
    pb: dict[str, Any],
    path: str | None,
    name: str | None,
    world_id: str | None,
) -> list[dict[str, Any]]:
    wid = (world_id or "mission-3702").strip() or "mission-3702"
    pid = pb["id"]
    if pid == "locate_edit_known_symbol":
        p = path or "crates/symbotree-daemon/src/allowlist.rs"
        n = name or "from_names"
        return [
            {"tool": "query_ast_node", "arguments": {"path": p, "name": n}},
            {
                "tool": "pack_context",
                "arguments": {
                    "mode": "edit",
                    "path": p,
                    "hash": "<H_node_from_query>",
                    "node_id": "<node_id_from_query>",
                },
            },
        ]
    if pid == "explore_unknown_crate":
        return [
            {
                "tool": "pack_context",
                "arguments": {
                    "mode": "land",
                    "budget_tokens": 3600,
                    "world_id": wid,
                },
            },
            {
                "tool": "pack_context",
                "arguments": {
                    "mode": "roam",
                    "world_id": wid,
                    "focus": ["<source_FILE_not_directory>"],
                },
            },
        ]
    if pid == "heal_sast_known_file":
        p = path or "<known_file.rs>"
        return [
            {"tool": "list_heal_queue", "arguments": {}},
            {"tool": "run_sast_scan", "arguments": {"path": p}},
        ]
    if pid == "world_navigate":
        return [
            {
                "tool": "pack_context",
                "arguments": {
                    "mode": "land",
                    "budget_tokens": 3600,
                    "world_id": wid,
                },
            },
            {
                "tool": "pack_context",
                "arguments": {
                    "mode": "roam",
                    "world_id": wid,
                    "focus": ["<source_FILE>"],
                },
            },
            {
                "tool": "pack_context",
                "arguments": {
                    "mode": "travel",
                    "world_id": wid,
                    "from": "<from>",
                    "to": "<to>",
                    "policy": "fast",
                },
            },
            {
                "tool": "pack_context",
                "arguments": {
                    "mode": "probe",
                    "world_id": wid,
                    "from": "<from>",
                    "to": "<to>",
                    "k": 1,
                },
            },
        ]
    if pid == "closed_loop_status":
        return [
            {"tool": "list_promote_status", "arguments": {}},
            {"tool": "run_closed_loop", "arguments": {"dry_run": True}},
        ]
    return []


def _land_emitted(calls: list[dict[str, Any]]) -> bool:
    for c in calls:
        if c.get("tool") == "pack_context" and (c.get("arguments") or {}).get("mode") == "land":
            return True
    return False


def compile_mission(
    goal: str = "",
    *,
    path: str | None = None,
    name: str | None = None,
    force_playbook: str | None = None,
    world_id: str | None = None,
) -> dict[str, Any]:
    """SelectPlaybook + MissionStep → next_calls / J_estimate / stop_when."""
    if (
        not goal.strip()
        and not (path or "").strip()
        and not (name or "").strip()
        and not force_playbook
    ):
        return _base_reply(
            refuse_code="goal_blank",
            refuse_if=["blank_or_whitespace_goal"],
            recovery_hint={
                "action": "provide_nonblank_goal",
                "next_call": {
                    "note": "Pass a non-empty goal and/or path+name. refuse_code=goal_blank (not opaque -32000).",
                    "tool": "mission_compiler",
                },
            },
        )

    p = (path or "").strip() or None
    n = (name or "").strip() or None
    if not p or not n:
        gp, gn = parse_path_name(goal)
        p = p or gp
        n = n or gn
    known = bool(p and n)

    selected = select_playbook(goal, p, n, force_playbook)
    if force_playbook and selected is None:
        return _base_reply(
            known_symbol=known,
            refuse_code="unknown_force_playbook",
            refuse_if=["unknown_force_playbook"],
            recovery_hint={
                "action": "use_known_playbook_id",
                "next_call": {"catalog": [x["id"] for x in _PLAYBOOKS]},
            },
        )
    if selected is None:
        return _base_reply(
            known_symbol=known,
            refuse_code="no_matching_playbook",
            refuse_if=["no_matching_playbook"],
            recovery_hint={
                "action": "narrow_goal_or_force_playbook",
                "next_call": {
                    "note": "Add path::name or explore/sast/navigate/status keywords",
                    "tool": "mission_compiler",
                },
            },
        )

    if selected["maturity"] == "stub_not_yet":
        return _base_reply(
            playbook_id=selected["id"],
            known_symbol=known,
            refuse_code="playbook_stub_not_yet",
            refuse_if=list(selected["refuse_if"]),
            stop_when=selected["stop_when"],
            mission_steps=list(selected["steps"]),
            playbook_maturity="stub_not_yet",
            recovery_hint={
                "action": "wait_for_owner_ticket",
                "next_call": {
                    "note": "stub_not_yet — use a Full Phase-0 playbook",
                    "playbook_id": selected["id"],
                },
            },
        )

    forced = bool(force_playbook)
    effective = selected
    if known and not forced:
        effective = next(x for x in _PLAYBOOKS if x["id"] == "locate_edit_known_symbol")

    steps = list(effective["steps"])
    if known and effective["id"] == "locate_edit_known_symbol":
        steps = [s for s in steps if s != "NAV"]

    calls = _emit_calls(effective, p, n, world_id)
    land = _land_emitted(calls)
    if known and land:
        return _base_reply(
            playbook_id=effective["id"],
            known_symbol=True,
            land_emitted=True,
            refuse_code="land_on_known_symbol",
            refuse_if=["land_on_known_symbol"],
            j_estimate=_OPT_J["locate_edit_known_symbol"] + LAND_ON_KNOWN_DELTA_J_FLOOR,
            mission_steps=steps,
            playbook_maturity="full",
            recovery_hint={
                "action": "use_r3_query_edit",
                "next_call": {
                    "tool": "query_ast_node",
                    "arguments": {"path": p, "name": n},
                },
                "delta_j_floor": LAND_ON_KNOWN_DELTA_J_FLOOR,
            },
        )

    j_est = effective["j_hat"] if effective["j_hat"] != float("inf") else None
    return _base_reply(
        ok=True,
        playbook_id=effective["id"],
        next_calls=calls,
        j_estimate=j_est,
        stop_when=effective["stop_when"],
        recovery_hint={
            "action": "follow_next_calls_in_order",
            "note": "Consume next_calls[] sequentially; on clamped=true narrow; on context_loss=true lower threshold.",
        },
        refuse_if=list(effective["refuse_if"]),
        mission_steps=steps,
        land_emitted=land,
        known_symbol=known,
        playbook_maturity="full",
    )


def resolve_unlock(root: Path | str) -> dict[str, Any]:
    root = Path(root)
    env = os.environ.get(UNLOCK_ENV, "")
    if env in ("1", "true", "TRUE", "granted", "Granted"):
        return {"status": "present", "source": "env", "present": True}
    art = root / UNLOCK_ARTIFACT_REL
    if art.is_file():
        text = art.read_text(encoding="utf-8")
        if UNLOCK_ID in text and "granted" in text:
            return {"status": "present", "source": "artifact", "present": True}
        return {
            "status": "absent",
            "reason": "artifact_present_but_not_granted",
            "present": False,
        }
    return {"status": "absent", "reason": "unlock_absent", "present": False}


def mcp_mission_refuse(root: Path | str = ".") -> dict[str, Any]:
    """Structured refuse for MCP `mission` — tool not in default catalog."""
    unlock = resolve_unlock(root)
    if unlock["present"]:
        return {
            "ok": False,
            "tool": "mission",
            "refuse_code": "mission_mcp_not_registered",
            "ticket": TICKET,
            "reason": (
                "Unlock present but AGENT-3702 keeps mcp_tools_new=0: use "
                "library/bin/orchestrator/skill."
            ),
            "recovery_hint": {
                "action": "use_library_or_bin",
                "next_call": {
                    "tool": "symbotree-mission-compiler",
                    "note": "compile_mission — not MCP",
                },
            },
            "unlock_id": UNLOCK_ID,
            "unlock_present": True,
            "mcp_tools_new": 0,
        }
    return {
        "ok": False,
        "tool": "mission",
        "refuse_code": "mission_mcp_locked",
        "ticket": TICKET,
        "reason": (
            "MCP tool `mission` is locked: unlock human_unlock_3702_mcp_mission absent. "
            "Use Rust library / bin / Python orchestrator / Cursor skill."
        ),
        "recovery_hint": {
            "action": "use_orchestrator_or_skill",
            "next_call": {
                "tool": "mission_compiler",
                "note": "compile_mission(goal); follow next_calls[]",
            },
            "unlock_id": UNLOCK_ID,
            "unlock_artifact": UNLOCK_ARTIFACT_REL,
            "unlock_env": UNLOCK_ENV,
        },
        "unlock_present": False,
        "mcp_tools_new": 0,
    }


def run_scripted_eval() -> dict[str, Any]:
    fixtures = [
        {
            "goal": "edit allowlist.rs::from_names",
            "expect_playbook": "locate_edit_known_symbol",
            "expect_first": "query_ast_node",
            "expect_seq": ["query_ast_node", "pack_context"],
            "no_land": True,
        },
        {
            "goal": "explore unknown crate atlas",
            "expect_playbook": "explore_unknown_crate",
            "expect_first": "pack_context",
            "expect_seq": ["pack_context", "pack_context"],
            "no_land": False,
        },
        {
            "goal": "run sast scan on known file",
            "path": "samples/intent/raw_sql.c",
            "expect_playbook": "heal_sast_known_file",
            "expect_first": "list_heal_queue",
            "expect_seq": ["list_heal_queue", "run_sast_scan"],
            "no_land": True,
        },
        {
            "goal": "closed-loop promote status",
            "expect_playbook": "closed_loop_status",
            "expect_first": "list_promote_status",
            "expect_seq": ["list_promote_status", "run_closed_loop"],
            "no_land": True,
        },
        {
            "goal": "edit allowlist.rs::from_names",
            "path": "crates/symbotree-daemon/src/allowlist.rs",
            "name": "from_names",
            "expect_playbook": "locate_edit_known_symbol",
            "expect_first": "query_ast_node",
            "expect_seq": ["query_ast_node", "pack_context"],
            "no_land": True,
        },
    ]
    land_ok = land_n = first_ok = first_n = follow_ok = follow_n = 0
    for f in fixtures:
        r = compile_mission(
            f["goal"],
            path=f.get("path"),
            name=f.get("name"),
        )
        if f["no_land"] or r.get("known_symbol"):
            land_n += 1
            if not r.get("land_emitted"):
                land_ok += 1
        first_n += 1
        first = (r.get("next_calls") or [{}])[0].get("tool")
        if r.get("ok") and first == f["expect_first"] and r.get("playbook_id") == f["expect_playbook"]:
            first_ok += 1
        if r.get("ok") and f["expect_seq"]:
            follow_n += 1
            got = [c.get("tool") for c in r.get("next_calls") or []]
            if got == list(f["expect_seq"]):
                follow_ok += 1

    bare_j = _OPT_J["locate_edit_known_symbol"]
    known = compile_mission("edit allowlist.rs::from_names")
    j_eq = (
        bool(known.get("ok"))
        and known.get("j_estimate") == bare_j
        and not known.get("land_emitted")
    )
    land_skip = 1.0 if land_n == 0 else land_ok / land_n
    first_rate = 1.0 if first_n == 0 else first_ok / first_n
    follow_rate = 1.0 if follow_n == 0 else follow_ok / follow_n
    gate = land_skip >= 1.0 and first_rate >= 0.95 and follow_rate >= 0.90 and j_eq
    return {
        "fixture_count": len(fixtures),
        "land_skip_rate": land_skip,
        "first_call_optimal_rate": first_rate,
        "follow_rate": follow_rate,
        "known_symbol_j_equals_bare_query_edit": j_eq,
        "bare_query_edit_j": bare_j,
        "mcp_tools_new": 0,
        "gate_pass": gate,
    }


def ci_gate_report(root: Path | str = ".") -> dict[str, Any]:
    root = Path(root)
    unlock = resolve_unlock(root)
    eval_r = run_scripted_eval()
    blank = compile_mission("   ")
    force = compile_mission("anything", force_playbook="closed_loop_status")
    return {
        "ticket": TICKET,
        "epic": EPIC,
        "ok": bool(
            eval_r["gate_pass"]
            and blank.get("refuse_code") == "goal_blank"
            and force.get("ok")
            and force.get("playbook_id") == "closed_loop_status"
            and not unlock["present"]
        ),
        "scripted_eval": eval_r,
        "blank_goal_refuse_code": blank.get("refuse_code"),
        "force_playbook_ok": force.get("ok"),
        "force_playbook_id": force.get("playbook_id"),
        "mcp_mission_refuse": mcp_mission_refuse(root),
        "mcp_tools_new": 0,
        "mission_on_edge": False,
        "unlock_id": UNLOCK_ID,
        "unlock_present": unlock["present"],
        "maturity_sha256_pin": MATURITY_SHA256_PIN,
        "weight_source": weight_source(),
        "j_model": {"alpha": ALPHA, "beta": BETA, "gamma": GAMMA},
        "playbook_count": len(_PLAYBOOKS),
        "max_playbooks": MAX_PLAYBOOKS,
        "land_on_known_delta_j_floor": LAND_ON_KNOWN_DELTA_J_FLOOR,
        "stress_test": {
            "when_mission_worse_than_bare_query_edit": (
                "If compiler prepended land/roam/comprehend on known (path,name) "
                f"— ΔJ ≥ +{LAND_ON_KNOWN_DELTA_J_FLOOR} vs J_opt=220"
            ),
            "proof": (
                "compile_mission(allowlist.rs::from_names).j_estimate == 220; "
                "land_emitted=false"
            ),
        },
    }


def locate_mission_bin(root: Path | str | None = None) -> Path | None:
    root = Path(root) if root else Path(__file__).resolve().parents[3]
    candidates = [
        root / "target" / "debug" / "symbotree-mission-compiler",
        root / "target" / "release" / "symbotree-mission-compiler",
    ]
    for c in candidates:
        if c.is_file():
            return c
    return None


def run_mission_bin(args: list[str], root: Path | str | None = None) -> dict[str, Any]:
    bin_path = locate_mission_bin(root)
    if bin_path is None:
        raise RuntimeError("symbotree-mission-compiler binary not found; build daemon first")
    proc = subprocess.run(
        [str(bin_path), *args],
        check=False,
        capture_output=True,
        text=True,
    )
    if proc.returncode != 0:
        raise RuntimeError(proc.stderr or proc.stdout or "mission bin failed")
    return json.loads(proc.stdout)
