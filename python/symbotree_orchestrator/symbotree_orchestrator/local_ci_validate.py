"""CIOPS-2700 LangGraph validation chunks for local CI tickets.

Each ticket activates only its chunk; other tickets get noop/skipped.
"""

from __future__ import annotations

from pathlib import Path
from typing import Any

LOCAL_CI_TICKETS = {
    "CIOPS-2701",
    "CIOPS-2702",
    "CIOPS-2703",
    "CIOPS-2704",
    "CIOPS-2705",
    "CIOPS-2706",
    "CIOPS-2801",
    "CIOPS-2901",
    "CIOPS-2902",
}

CAPACITY_REL = Path("crates/symbotree-daemon/src/local_ci_capacity.rs")
WORKSPACE_REL = Path("crates/symbotree-daemon/src/local_ci_workspace.rs")
RUNNER_REL = Path("crates/symbotree-daemon/src/local_ci_runner.rs")
LOCAL_CI_REL = Path("crates/symbotree-daemon/src/local_ci.rs")
SMOKE_REL = Path("scripts/smoke_local_ci_mcp.py")
EPIC_REL = Path("docs/project-files/10-ciops/CIOPS-2700-capacity-aware-local-ci-mcp.md")


def _read(root: Path, rel: Path) -> str:
    return (root / rel).read_text(encoding="utf-8", errors="replace")


def check_capacity_governor(root: Path) -> dict[str, Any]:
    path = root / CAPACITY_REL
    if not path.is_file():
        return {"ok": False, "reason": f"missing {CAPACITY_REL.as_posix()}"}
    text = _read(root, CAPACITY_REL)
    required = [
        "fn compute_capacity",
        "fn admit",
        "capacity_exceeded",
        "SYMBOTREE_LOCAL_CI_HEADROOM",
        "DEFAULT_HEADROOM",
    ]
    missing = [r for r in required if r not in text]
    epic_ok = (root / EPIC_REL).is_file()
    return {
        "ok": not missing and epic_ok,
        "missing_symbols": missing,
        "epic_doc": epic_ok,
        "path": CAPACITY_REL.as_posix(),
    }


def check_workspace_sync(root: Path) -> dict[str, Any]:
    path = root / WORKSPACE_REL
    if not path.is_file():
        return {"ok": False, "skipped": False, "reason": f"missing {WORKSPACE_REL.as_posix()}"}
    text = _read(root, WORKSPACE_REL)
    required = ["SYMBOTREE_LOCAL_CI_ROOT", "sync_workspace", "assert_repo_allowed"]
    missing = [r for r in required if r not in text]
    return {"ok": not missing, "missing_symbols": missing, "path": WORKSPACE_REL.as_posix()}


def check_act_runner(root: Path) -> dict[str, Any]:
    path = root / RUNNER_REL
    if not path.is_file():
        return {"ok": False, "reason": f"missing {RUNNER_REL.as_posix()}"}
    text = _read(root, RUNNER_REL)
    required = ["trait LocalCiRunner", "SYMBOTREE_ACT_BIN", "cancel"]
    missing = [r for r in required if r not in text]
    return {"ok": not missing, "missing_symbols": missing, "path": RUNNER_REL.as_posix()}


def check_mcp_tools(root: Path) -> dict[str, Any]:
    path = root / LOCAL_CI_REL
    allow = root / "crates/symbotree-daemon/src/allowlist.rs"
    if not path.is_file():
        return {"ok": False, "reason": f"missing {LOCAL_CI_REL.as_posix()}"}
    text = _read(root, LOCAL_CI_REL)
    allow_text = allow.read_text(encoding="utf-8", errors="replace") if allow.is_file() else ""
    tools = [
        "run_local_ci",
        "list_local_ci_runs",
        "get_local_ci_run",
        "get_local_ci_logs",
        "cancel_local_ci_run",
        "get_local_ci_capacity",
    ]
    missing = [t for t in tools if t not in text or t not in allow_text]
    return {"ok": not missing, "missing_tools": missing, "path": LOCAL_CI_REL.as_posix()}


def check_smoke(root: Path) -> dict[str, Any]:
    path = root / SMOKE_REL
    if not path.is_file():
        return {"ok": False, "reason": f"missing {SMOKE_REL.as_posix()}"}
    text = _read(root, SMOKE_REL)
    return {
        "ok": "get_local_ci_capacity" in text and "run_local_ci" in text,
        "path": SMOKE_REL.as_posix(),
    }


def check_act_event_payload(root: Path) -> dict[str, Any]:
    path = root / RUNNER_REL
    if not path.is_file():
        return {"ok": False, "reason": f"missing {RUNNER_REL.as_posix()}"}
    text = _read(root, RUNNER_REL)
    required = [
        "fn build_act_event_json",
        "default_branch",
        "workflow_dispatch",
        "-e",
        "write_act_event_file",
    ]
    missing = [r for r in required if r not in text]
    return {
        "ok": not missing,
        "missing_symbols": missing,
        "path": RUNNER_REL.as_posix(),
    }


def check_act_event_in_checkout(root: Path) -> dict[str, Any]:
    path = root / RUNNER_REL
    if not path.is_file():
        return {"ok": False, "reason": f"missing {RUNNER_REL.as_posix()}"}
    text = _read(root, RUNNER_REL)
    required = [
        "ACT_EVENT_FILE_NAME",
        ".symbotree-act.event.json",
        "checkout.join(ACT_EVENT_FILE_NAME)",
        'arg(ACT_EVENT_FILE_NAME)',
    ]
    missing = [r for r in required if r not in text]
    return {
        "ok": not missing,
        "missing_symbols": missing,
        "path": RUNNER_REL.as_posix(),
    }


def check_act_noninteractive(root: Path) -> dict[str, Any]:
    path = root / RUNNER_REL
    n1 = root / "docs/project-files/10-ciops/n1.yml"
    if not path.is_file():
        return {"ok": False, "reason": f"missing {RUNNER_REL.as_posix()}"}
    text = _read(root, RUNNER_REL)
    n1_text = n1.read_text(encoding="utf-8", errors="replace") if n1.is_file() else ""
    required = [
        "fn platform_args",
        "DEFAULT_ACT_IMAGE",
        "stdin(Stdio::null())",
        "-P",
    ]
    missing = [r for r in required if r not in text]
    actrc_ok = "actrc" in n1_text and "ubuntu-latest=catthehacker" in n1_text
    return {
        "ok": not missing and actrc_ok,
        "missing_symbols": missing,
        "actrc_seeded": actrc_ok,
        "path": RUNNER_REL.as_posix(),
    }


async def verify_local_ci(root: Path, ticket_id: str | None = None) -> dict[str, Any]:
    tid = (ticket_id or "").upper()
    if tid and tid not in LOCAL_CI_TICKETS:
        return {
            "ok": True,
            "skipped": True,
            "reason": f"noop for ticket {ticket_id}",
            "chunk_count": 0,
            "chunks": {},
        }

    chunks: dict[str, Any] = {}
    if tid in ("", "CIOPS-2701"):
        chunks["capacity_governor"] = check_capacity_governor(root)
    if tid in ("", "CIOPS-2702"):
        chunks["workspace_sync"] = check_workspace_sync(root)
    if tid in ("", "CIOPS-2703"):
        chunks["act_runner"] = check_act_runner(root)
    if tid in ("", "CIOPS-2704"):
        chunks["mcp_tools"] = check_mcp_tools(root)
    if tid in ("", "CIOPS-2705"):
        n1 = root / "docs/project-files/10-ciops/n1.yml"
        text = n1.read_text(encoding="utf-8", errors="replace") if n1.is_file() else ""
        chunks["cinf_wire"] = {
            "ok": "act" in text.lower() and "SYMBOTREE_LOCAL_CI_ROOT" in text,
            "path": "docs/project-files/10-ciops/n1.yml",
        }
    if tid in ("", "CIOPS-2706"):
        chunks["smoke"] = check_smoke(root)
        chunks["capacity_governor"] = check_capacity_governor(root)
    if tid in ("", "CIOPS-2801"):
        chunks["act_noninteractive"] = check_act_noninteractive(root)
    if tid in ("", "CIOPS-2901"):
        chunks["act_event_payload"] = check_act_event_payload(root)
    if tid in ("", "CIOPS-2902"):
        chunks["act_event_in_checkout"] = check_act_event_in_checkout(root)

    if tid == "CIOPS-2701":
        chunks = {"capacity_governor": chunks["capacity_governor"]}
    elif tid == "CIOPS-2702":
        chunks = {"workspace_sync": chunks.get("workspace_sync", {"ok": False})}
    elif tid == "CIOPS-2703":
        chunks = {"act_runner": chunks.get("act_runner", {"ok": False})}
    elif tid == "CIOPS-2704":
        chunks = {"mcp_tools": chunks.get("mcp_tools", {"ok": False})}
    elif tid == "CIOPS-2705":
        chunks = {"cinf_wire": chunks.get("cinf_wire", {"ok": False})}
    elif tid == "CIOPS-2706":
        chunks = {
            "smoke": chunks.get("smoke", {"ok": False}),
            "capacity_governor": chunks.get("capacity_governor", {"ok": False}),
        }
    elif tid == "CIOPS-2801":
        chunks = {"act_noninteractive": chunks.get("act_noninteractive", {"ok": False})}
    elif tid == "CIOPS-2901":
        chunks = {"act_event_payload": chunks.get("act_event_payload", {"ok": False})}
    elif tid == "CIOPS-2902":
        chunks = {"act_event_in_checkout": chunks.get("act_event_in_checkout", {"ok": False})}

    ok = all(bool(c.get("ok")) for c in chunks.values()) if chunks else False
    return {
        "ok": ok,
        "skipped": False,
        "ticket_id": tid or None,
        "chunk_count": len(chunks),
        "chunks": chunks,
    }
