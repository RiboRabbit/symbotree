"""CLI entrypoint for the Symbotree LangGraph orchestrator."""

from __future__ import annotations

import json
from pathlib import Path
from typing import Optional

import typer
from rich.console import Console
from rich.table import Table

from symbotree_orchestrator.catalog import load_catalog, repo_root_from
from symbotree_orchestrator.graph import plan_phase, run_orchestrator

app = typer.Typer(
    add_completion=False,
    no_args_is_help=True,
    help="LangGraph planner/executor for Symbotree EPIC tickets",
)
console = Console()


def _root_opt(root: Optional[Path]) -> Path:
    return root or repo_root_from()


@app.command("status")
def status(
    phase: Optional[int] = typer.Option(None, "--phase", help="Filter by roadmap phase"),
    root: Optional[Path] = typer.Option(None, "--root", help="Repository root"),
) -> None:
    """Show ticket completion summary."""
    catalog = load_catalog(_root_opt(root))
    summary = catalog.summary(phase)
    table = Table(title="Symbotree ticket status")
    table.add_column("Metric")
    table.add_column("Count", justify="right")
    for key, value in summary.items():
        table.add_row(key, str(value))
    console.print(table)

    open_table = Table(title="Open tickets (priority order)")
    open_table.add_column("ID")
    open_table.add_column("Phase")
    open_table.add_column("Status")
    open_table.add_column("Title")
    for ticket in catalog.by_phase(phase):
        if ticket.needs_work:
            open_table.add_row(
                ticket.id,
                str(ticket.phase_id),
                ticket.status,
                ticket.title,
            )
    console.print(open_table)


@app.command("plan")
def plan(
    phase: int = typer.Option(1, "--phase", help="Roadmap phase to plan"),
    root: Optional[Path] = typer.Option(None, "--root", help="Repository root"),
    as_json: bool = typer.Option(False, "--json", help="Emit JSON"),
) -> None:
    """Plan all tickets in a phase via the LangGraph planner."""
    result = plan_phase(phase, _root_opt(root))
    if as_json:
        console.print_json(json.dumps(result))
        return
    console.print(f"[bold]Phase {phase} plan[/bold] summary={result['summary']}")
    for item in result["plans"]:
        console.print(f"\n[cyan]{item['ticket_id']}[/cyan] ({item['status']}) — {item['title']}")
        for idx, step in enumerate(item["steps"], start=1):
            console.print(f"  {idx}. {step}")


@app.command("next")
def next_ticket(
    phase: Optional[int] = typer.Option(None, "--phase", help="Restrict to phase"),
    root: Optional[Path] = typer.Option(None, "--root", help="Repository root"),
    as_json: bool = typer.Option(False, "--json", help="Emit JSON"),
) -> None:
    """Select and plan the next open ticket."""
    state = run_orchestrator(root=_root_opt(root), phase=phase, dry_run=True, max_tickets=1)
    payload = {
        "selected": state.get("selected"),
        "plan": state.get("plan"),
        "messages": state.get("messages"),
        "summary": state.get("status_summary"),
    }
    if as_json:
        console.print_json(json.dumps(payload))
        return
    selected = state.get("selected")
    if not selected:
        console.print("[yellow]No open tickets.[/yellow]")
        return
    console.print(
        f"[bold green]Next:[/bold green] {selected['id']} — {selected['title']} "
        f"[{selected['status']}]"
    )
    plan = state.get("plan") or {}
    for idx, step in enumerate(plan.get("steps", []), start=1):
        console.print(f"  {idx}. {step}")


@app.command("execute")
def execute(
    ticket: Optional[str] = typer.Option(None, "--ticket", help="Ticket ID to execute"),
    phase: Optional[int] = typer.Option(None, "--phase", help="Phase filter when selecting next"),
    root: Optional[Path] = typer.Option(None, "--root", help="Repository root"),
    dry_run: bool = typer.Option(True, "--dry-run/--no-dry-run", help="Plan + path checks only"),
    apply: bool = typer.Option(False, "--apply", help="Run verification commands"),
    as_json: bool = typer.Option(False, "--json", help="Emit JSON"),
) -> None:
    """Plan and execute (or dry-run) a ticket through the LangGraph."""
    state = run_orchestrator(
        root=_root_opt(root),
        phase=phase,
        ticket_id=ticket,
        dry_run=dry_run and not apply,
        apply=apply,
        max_tickets=1,
    )
    if as_json:
        console.print_json(
            json.dumps(
                {
                    "selected": state.get("selected"),
                    "plan": state.get("plan"),
                    "execution": state.get("execution"),
                    "messages": state.get("messages"),
                    "completed": state.get("completed"),
                }
            )
        )
        return
    for message in state.get("messages") or []:
        console.print(f"• {message}")
    execution = state.get("execution") or {}
    console.print(f"\nResult ok={execution.get('ok')} mode={execution.get('mode')}")


if __name__ == "__main__":
    app()
