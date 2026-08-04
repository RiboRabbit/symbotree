"""Async QUANT-903 Z3 structural risk gatekeeping verification.

Fans concurrent accept (sound OrderExecution⇒RiskCheckPassed) and reject
(exception-branch risk bypass) fixture checks through
`symbotree generate-module --smt-gate` without blocking the LangGraph event
loop.
"""

from __future__ import annotations

import asyncio
import json
from pathlib import Path
from typing import Any

from symbotree_orchestrator.parser_pool import locate_symbotree_binary
from symbotree_orchestrator.toolchain import cargo_available

#: QUANT-903 fixtures — MA crossover gains a risk scaffold under --smt-gate.
MA_CROSSOVER = "samples/quant/ma_crossover.py"

SMT_VALIDATION_FAILURE = 2

QUANT_RISK_GATE_CHUNKS: list[str] = [
    "risk_gate_accept",
    "risk_gate_reject",
    "risk_gate_unit",
]


def _cargo_available() -> bool:
    return cargo_available()


async def _run_cmd(
    root: Path,
    args: list[str],
    *,
    timeout_s: float,
) -> dict[str, Any]:
    try:
        proc = await asyncio.create_subprocess_exec(
            *args,
            cwd=root,
            stdout=asyncio.subprocess.PIPE,
            stderr=asyncio.subprocess.PIPE,
        )
        stdout, stderr = await asyncio.wait_for(proc.communicate(), timeout=timeout_s)
    except (OSError, TimeoutError) as exc:
        return {
            "ok": False,
            "skipped": False,
            "reason": str(exc),
            "cmd": args,
        }

    return {
        "ok": proc.returncode == 0,
        "skipped": False,
        "cmd": args,
        "returncode": proc.returncode,
        "stdout": stdout.decode("utf-8", "replace"),
        "stderr": stderr.decode("utf-8", "replace")[-6000:],
    }


def _symbotree_cmd(root: Path) -> list[str] | None:
    binary = locate_symbotree_binary(root)
    if binary is not None:
        return [binary]
    if _cargo_available():
        return [
            "cargo",
            "run",
            "--quiet",
            "-p",
            "symbotree-cli",
            "--bin",
            "symbotree",
            "--",
        ]
    return None


async def dispatch_risk_gate_accept(
    root: Path,
    *,
    timeout_s: float = 600.0,
) -> dict[str, Any]:
    """Sound path: scaffolded module must be SMT-approved and admitted."""
    cmd_prefix = _symbotree_cmd(root)
    if cmd_prefix is None:
        return {
            "ok": False,
            "skipped": True,
            "reason": "neither a built symbotree binary nor cargo is available",
        }

    args = [
        *cmd_prefix,
        "--format",
        "json",
        "generate-module",
        "--benchmark",
        "false",
        "--smt-gate",
        MA_CROSSOVER,
    ]
    result = await _run_cmd(root, args, timeout_s=timeout_s)
    stdout = result.get("stdout") or ""
    admitted = False
    axiom_holds = False
    try:
        doc = json.loads(stdout)
        for item in doc.get("results") or []:
            gate = item.get("risk_gate") or {}
            gk = gate.get("gatekeeping") or {}
            if gate.get("module_admitted") and gk.get("verdict") == "approved":
                admitted = True
            if gate.get("axiom_holds"):
                axiom_holds = True
    except json.JSONDecodeError:
        pass

    ok = bool(result.get("ok")) and admitted and axiom_holds
    result["ok"] = ok
    result["module_admitted"] = admitted
    result["axiom_holds"] = axiom_holds
    return result


async def dispatch_risk_gate_reject(
    root: Path,
    *,
    timeout_s: float = 600.0,
) -> dict[str, Any]:
    """Reject path: exception-branch bypass must UNSAT and block emission."""
    cmd_prefix = _symbotree_cmd(root)
    if cmd_prefix is None:
        return {
            "ok": False,
            "skipped": True,
            "reason": "neither a built symbotree binary nor cargo is available",
        }

    args = [
        *cmd_prefix,
        "--format",
        "json",
        "generate-module",
        "--benchmark",
        "false",
        "--smt-gate",
        "--inject-risk-bypass",
        MA_CROSSOVER,
    ]
    result = await _run_cmd(root, args, timeout_s=timeout_s)
    stdout = result.get("stdout") or ""
    rejected = False
    blocked = False
    bypass_flagged = False
    try:
        doc = json.loads(stdout)
        for item in doc.get("results") or []:
            blocked = blocked or bool(item.get("module_blocked"))
            gate = item.get("risk_gate") or {}
            gk = gate.get("gatekeeping") or {}
            if gk.get("verdict") == "rejected" and not gate.get("module_admitted"):
                rejected = True
            if gate.get("exception_bypass_injected"):
                bypass_flagged = True
            for violation in gk.get("violations") or []:
                if isinstance(violation, str) and (
                    "bypass" in violation or "P(OrderExecution)" in violation
                ):
                    bypass_flagged = True
    except json.JSONDecodeError:
        pass

    ok = (
        result.get("returncode") == SMT_VALIDATION_FAILURE
        and rejected
        and blocked
        and bypass_flagged
    )
    result["ok"] = ok
    result["rejected"] = rejected
    result["module_blocked"] = blocked
    result["risk_bypass_flagged"] = bypass_flagged
    return result


async def dispatch_risk_gate_unit(
    root: Path,
    *,
    timeout_s: float = 900.0,
) -> dict[str, Any]:
    """Fan the QUANT-903 integration suite via cargo test."""
    if not _cargo_available():
        return {
            "ok": False,
            "skipped": True,
            "reason": "cargo is not available",
        }
    args = [
        "cargo",
        "test",
        "-p",
        "symbotree-quant",
        "--test",
        "risk_gate",
        "--",
        "--nocapture",
    ]
    return await _run_cmd(root, args, timeout_s=timeout_s)


async def verify_quant_risk_gate(root: Path) -> dict[str, Any]:
    """Concurrently verify QUANT-903 accept/reject fixtures without blocking."""
    accept_task = asyncio.create_task(dispatch_risk_gate_accept(root))
    reject_task = asyncio.create_task(dispatch_risk_gate_reject(root))
    unit_task = asyncio.create_task(dispatch_risk_gate_unit(root))
    accept, reject, unit = await asyncio.gather(accept_task, reject_task, unit_task)

    chunks = {
        "risk_gate_accept": accept,
        "risk_gate_reject": reject,
        "risk_gate_unit": unit,
    }
    skipped = all(bool(c.get("skipped")) for c in chunks.values())
    if skipped:
        ok = False
    else:
        ok = all(bool(c.get("ok")) for c in chunks.values() if not c.get("skipped"))

    return {
        "ok": ok,
        "skipped": skipped,
        "chunk_count": len(chunks),
        "chunks": chunks,
        "has_accept": bool(accept.get("module_admitted")),
        "has_reject": bool(reject.get("risk_bypass_flagged")),
    }
