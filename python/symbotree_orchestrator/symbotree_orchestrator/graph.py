"""LangGraph state machine for Symbotree ticket planning & execution."""

from __future__ import annotations

import operator
from pathlib import Path
from typing import Annotated, Any, Literal, TypedDict

from langgraph.graph import END, START, StateGraph

from symbotree_orchestrator.catalog import Ticket, load_catalog, repo_root_from
from symbotree_orchestrator.executor import execute_ticket
from symbotree_orchestrator.planner import plan_ticket


class OrchestratorState(TypedDict, total=False):
    root: str
    phase: int | None
    ticket_id: str | None
    dry_run: bool
    apply: bool
    max_tickets: int
    catalog_version: int
    architecture: str
    selected: dict[str, Any] | None
    plan: dict[str, Any] | None
    execution: dict[str, Any] | None
    completed: Annotated[list[str], operator.add]
    messages: Annotated[list[str], operator.add]
    status_summary: dict[str, int]
    done: bool


def _ticket_dict(ticket: Ticket) -> dict[str, Any]:
    return {
        "id": ticket.id,
        "title": ticket.title,
        "epic": ticket.epic,
        "priority": ticket.priority,
        "status": ticket.status,
        "phase_id": ticket.phase_id,
        "phase_name": ticket.phase_name,
        "paths": ticket.paths,
    }


def load_catalog_node(state: OrchestratorState) -> dict[str, Any]:
    root = Path(state.get("root") or repo_root_from())
    catalog = load_catalog(root)
    summary = catalog.summary(state.get("phase"))
    return {
        "root": str(root),
        "catalog_version": catalog.version,
        "architecture": catalog.architecture,
        "status_summary": summary,
        "messages": [
            (
                f"Loaded catalog v{catalog.version} ({catalog.architecture}) "
                f"summary={summary}"
            )
        ],
    }


def select_next_node(state: OrchestratorState) -> dict[str, Any]:
    root = Path(state["root"])
    catalog = load_catalog(root)
    phase = state.get("phase")
    ticket_id = state.get("ticket_id")

    ticket: Ticket | None
    if ticket_id:
        ticket = catalog.get(ticket_id)
    else:
        ticket = catalog.next_open(phase)

    if ticket is None:
        return {
            "selected": None,
            "done": True,
            "messages": ["No open tickets remain for the requested scope."],
        }

    completed = state.get("completed") or []
    max_tickets = int(state.get("max_tickets") or 1)
    if len(completed) >= max_tickets and not ticket_id:
        return {
            "selected": None,
            "done": True,
            "messages": [f"Reached max_tickets={max_tickets}."],
        }

    return {
        "selected": _ticket_dict(ticket),
        "done": False,
        "messages": [f"Selected {ticket.id}: {ticket.title} [{ticket.status}]"],
    }


def plan_node(state: OrchestratorState) -> dict[str, Any]:
    selected = state.get("selected")
    if not selected:
        return {"plan": None}
    ticket = Ticket(
        id=selected["id"],
        title=selected["title"],
        epic=selected["epic"],
        priority=selected["priority"],
        status=selected["status"],
        phase_id=selected["phase_id"],
        phase_name=selected["phase_name"],
        paths=selected.get("paths") or [],
    )
    plan = plan_ticket(ticket)
    return {"plan": plan, "messages": [f"Planned {ticket.id} with {len(plan['steps'])} steps"]}


def execute_node(state: OrchestratorState) -> dict[str, Any]:
    selected = state.get("selected")
    if not selected:
        return {"execution": None}
    root = Path(state["root"])
    ticket = Ticket(
        id=selected["id"],
        title=selected["title"],
        epic=selected["epic"],
        priority=selected["priority"],
        status=selected["status"],
        phase_id=selected["phase_id"],
        phase_name=selected["phase_name"],
        paths=selected.get("paths") or [],
    )
    result = execute_ticket(
        root,
        ticket,
        dry_run=bool(state.get("dry_run", True)),
        apply=bool(state.get("apply", False)),
    )
    completed = [ticket.id] if result.get("ok") else []
    return {
        "execution": result,
        "completed": completed,
        "messages": [
            f"Executed {ticket.id} mode={result.get('mode')} ok={result.get('ok')}"
        ],
    }


def verify_node(state: OrchestratorState) -> dict[str, Any]:
    execution = state.get("execution") or {}
    selected = state.get("selected") or {}
    ok = bool(execution.get("ok"))
    msg = f"Verified {selected.get('id', '?')}: {'PASS' if ok else 'NEEDS_WORK'}"
    # Loop control: single-ticket runs finish here; multi-ticket continues via router.
    return {"messages": [msg], "done": True}


def route_after_select(state: OrchestratorState) -> Literal["plan_ticket", "done"]:
    if state.get("done") or not state.get("selected"):
        return "done"
    return "plan_ticket"


def build_orchestrator_graph():
    graph = StateGraph(OrchestratorState)
    graph.add_node("load_catalog", load_catalog_node)
    graph.add_node("select_next", select_next_node)
    graph.add_node("plan_ticket", plan_node)
    graph.add_node("execute_ticket", execute_node)
    graph.add_node("verify_ticket", verify_node)

    graph.add_edge(START, "load_catalog")
    graph.add_edge("load_catalog", "select_next")
    graph.add_conditional_edges(
        "select_next",
        route_after_select,
        {"plan_ticket": "plan_ticket", "done": END},
    )
    graph.add_edge("plan_ticket", "execute_ticket")
    graph.add_edge("execute_ticket", "verify_ticket")
    graph.add_edge("verify_ticket", END)
    return graph.compile()


def run_orchestrator(
    *,
    root: Path | None = None,
    phase: int | None = None,
    ticket_id: str | None = None,
    dry_run: bool = True,
    apply: bool = False,
    max_tickets: int = 1,
) -> OrchestratorState:
    app = build_orchestrator_graph()
    initial: OrchestratorState = {
        "root": str(root or repo_root_from()),
        "phase": phase,
        "ticket_id": ticket_id,
        "dry_run": dry_run,
        "apply": apply,
        "max_tickets": max_tickets,
        "completed": [],
        "messages": [],
        "done": False,
    }
    return app.invoke(initial)


def plan_phase(phase: int, root: Path | None = None) -> dict[str, Any]:
    """Plan all tickets in a phase without executing side effects."""
    catalog = load_catalog(root or repo_root_from())
    tickets = catalog.by_phase(phase)
    return {
        "phase": phase,
        "summary": catalog.summary(phase),
        "plans": [plan_ticket(t) for t in tickets],
    }
