"""Load and query the machine-readable Symbotree ticket catalog."""

from __future__ import annotations

from dataclasses import dataclass, field
from pathlib import Path
from typing import Any

import yaml

ACTIVE = {"pending", "scaffolded", "partial"}
# Named parks (e.g. CACHE-4405 embeddings) are not work and not shipped.
# next_open skips them; they are not identity/product implementation.
PARKED = {"parked"}
# cancelled / discontinued are terminal — not work, not counted as pending.
DONE = {
    "implemented",
    "done",
    "complete",
    "accepted",
    "cancelled",
    "canceled",
    "discontinued",
}

# Product-asked successor epics may own global next_open after a closed phase.
# Closed-phase validators reuse this list so a later epic is not treated as a
# silent STREAM/heal reopen. Append a prefix here when opening a new phase.
SUCCESSOR_NEXT_OPEN_PREFIXES: tuple[str, ...] = (
    "WORLD-330",
    "CLOUD-16",
    "AGENT-37",
    "SYMBODOC-39",
    "WORLD-400",
    "KERNEL-42",
    "CTXPACK-43",
    "CACHE-44",
    "CACHE-45",
)


@dataclass
class Ticket:
    id: str
    title: str
    epic: str
    priority: int
    status: str
    phase_id: int
    phase_name: str
    paths: list[str] = field(default_factory=list)

    @property
    def is_done(self) -> bool:
        return self.status.lower() in DONE

    @property
    def is_parked(self) -> bool:
        return self.status.lower() in PARKED

    @property
    def needs_work(self) -> bool:
        return self.status.lower() in ACTIVE


@dataclass
class Catalog:
    version: int
    architecture: str
    tickets: list[Ticket]

    def by_phase(self, phase: int | None = None) -> list[Ticket]:
        tickets = sorted(self.tickets, key=lambda t: t.priority)
        if phase is None:
            return tickets
        return [t for t in tickets if t.phase_id == phase]

    def get(self, ticket_id: str) -> Ticket | None:
        needle = ticket_id.upper()
        for ticket in self.tickets:
            if ticket.id.upper() == needle:
                return ticket
        return None

    def next_open(self, phase: int | None = None) -> Ticket | None:
        for ticket in self.by_phase(phase):
            if ticket.needs_work:
                return ticket
        return None

    def summary(self, phase: int | None = None) -> dict[str, int]:
        tickets = self.by_phase(phase)
        return {
            "total": len(tickets),
            "implemented": sum(1 for t in tickets if t.status == "implemented"),
            "partial": sum(1 for t in tickets if t.status == "partial"),
            "scaffolded": sum(1 for t in tickets if t.status == "scaffolded"),
            "pending": sum(1 for t in tickets if t.status == "pending"),
        }


def is_allowed_successor_next_open(ticket_id: str | None) -> bool:
    """True when global next_open is empty or a product-asked successor epic."""
    if ticket_id is None:
        return True
    tid = str(ticket_id)
    return any(tid.startswith(prefix) for prefix in SUCCESSOR_NEXT_OPEN_PREFIXES)


def repo_root_from(start: Path | None = None) -> Path:
    cur = (start or Path.cwd()).resolve()
    for candidate in [cur, *cur.parents]:
        if (candidate / "agents" / "tickets.yaml").exists():
            return candidate
        if (candidate / "docs" / "project-files" / "README.md").exists() and (
            candidate / "Cargo.toml"
        ).exists():
            return candidate
    return cur


def load_catalog(root: Path | None = None) -> Catalog:
    root = root or repo_root_from()
    path = root / "agents" / "tickets.yaml"
    raw: dict[str, Any] = yaml.safe_load(path.read_text(encoding="utf-8"))
    tickets: list[Ticket] = []
    for phase in raw.get("phases", []):
        for item in phase.get("tickets", []):
            tickets.append(
                Ticket(
                    id=item["id"],
                    title=item["title"],
                    epic=item.get("epic", ""),
                    priority=int(item["priority"]),
                    status=item.get("status", "pending"),
                    phase_id=int(phase["id"]),
                    phase_name=phase.get("name", ""),
                    paths=list(item.get("paths") or []),
                )
            )
    return Catalog(
        version=int(raw.get("version", 1)),
        architecture=str(raw.get("architecture", "")),
        tickets=tickets,
    )
