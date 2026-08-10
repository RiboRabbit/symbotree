#!/usr/bin/env python3
"""CartCLI — simple register / login / add-to-cart terminal shop.

Assumptions (stated):
- "card" means shopping cart.
- Single-process CLI; users + carts persist in a local JSON file.
- Passwords stored as SHA-256 hex (demo only — not production auth).
- Catalog is a fixed in-process list (no network).

Illustrative scenario: Mira opens a terminal booth at a weekend market,
registers shoppers by name, lets them log in, and adds SKUs to a cart.
"""

from __future__ import annotations

import getpass
import hashlib
import json
import sys
from dataclasses import dataclass, field
from pathlib import Path
from typing import Dict, List, Optional

STORE_PATH = Path(__file__).resolve().parent / "store.json"

CATALOG = [
    {"sku": "TEA-01", "name": "Earl Grey tin", "price_cents": 450},
    {"sku": "MUG-02", "name": "Stoneware mug", "price_cents": 1200},
    {"sku": "JAM-03", "name": "Berry jam jar", "price_cents": 650},
    {"sku": "BAG-04", "name": "Cotton tote", "price_cents": 800},
]


def hash_password(password: str) -> str:
    return hashlib.sha256(password.encode("utf-8")).hexdigest()


@dataclass
class Store:
    users: Dict[str, str] = field(default_factory=dict)  # name -> pw hash
    carts: Dict[str, List[dict]] = field(default_factory=dict)  # name -> lines
    path: Path = field(default_factory=lambda: STORE_PATH)

    @classmethod
    def load(cls, path: Optional[Path] = None) -> "Store":
        path = path if path is not None else STORE_PATH
        if not path.is_file():
            return cls(path=path)
        data = json.loads(path.read_text(encoding="utf-8"))
        return cls(
            users=data.get("users", {}),
            carts=data.get("carts", {}),
            path=path,
        )

    def save(self, path: Optional[Path] = None) -> None:
        path = path if path is not None else self.path
        path.write_text(
            json.dumps({"users": self.users, "carts": self.carts}, indent=2),
            encoding="utf-8",
        )


class CartCLI:
    """Menu-driven state machine: ANON -> AUTH -> (cart ops) -> ANON."""

    def __init__(self, store: Optional[Store] = None) -> None:
        self.store = store or Store.load()
        self.session_user: Optional[str] = None

    def register(self, name: str, password: str) -> str:
        name = name.strip()
        if not name:
            return "error: name required"
        if name in self.store.users:
            return "error: name already registered"
        if len(password) < 4:
            return "error: password must be at least 4 characters"
        self.store.users[name] = hash_password(password)
        self.store.carts.setdefault(name, [])
        self.store.save()
        return f"ok: registered '{name}'"

    def login(self, name: str, password: str) -> str:
        name = name.strip()
        expected = self.store.users.get(name)
        if expected is None:
            return "error: unknown user"
        if expected != hash_password(password):
            return "error: bad password"
        self.session_user = name
        self.store.carts.setdefault(name, [])
        return f"ok: logged in as '{name}'"

    def logout(self) -> str:
        if self.session_user is None:
            return "error: not logged in"
        who = self.session_user
        self.session_user = None
        return f"ok: logged out '{who}'"

    def list_catalog(self) -> str:
        lines = ["catalog:"]
        for item in CATALOG:
            dollars = item["price_cents"] / 100.0
            lines.append(f"  {item['sku']:7}  ${dollars:6.2f}  {item['name']}")
        return "\n".join(lines)

    def add_to_cart(self, sku: str, qty: int = 1) -> str:
        if self.session_user is None:
            return "error: login required"
        if qty < 1:
            return "error: qty must be >= 1"
        sku = sku.strip().upper()
        item = next((c for c in CATALOG if c["sku"] == sku), None)
        if item is None:
            return f"error: unknown sku '{sku}'"
        cart = self.store.carts.setdefault(self.session_user, [])
        for line in cart:
            if line["sku"] == sku:
                line["qty"] += qty
                self.store.save()
                return f"ok: cart now has {line['qty']} x {sku}"
        cart.append(
            {
                "sku": sku,
                "name": item["name"],
                "price_cents": item["price_cents"],
                "qty": qty,
            }
        )
        self.store.save()
        return f"ok: added {qty} x {sku}"

    def view_cart(self) -> str:
        if self.session_user is None:
            return "error: login required"
        cart = self.store.carts.get(self.session_user, [])
        if not cart:
            return "cart: (empty)"
        lines = [f"cart for {self.session_user}:"]
        total = 0
        for line in cart:
            sub = line["price_cents"] * line["qty"]
            total += sub
            lines.append(
                f"  {line['sku']:7} x{line['qty']:<3}  ${sub/100.0:7.2f}  {line['name']}"
            )
        lines.append(f"  TOTAL                 ${total/100.0:7.2f}")
        return "\n".join(lines)


def prompt(msg: str) -> str:
    try:
        return input(msg).strip()
    except EOFError:
        return ""


def run_interactive(cli: CartCLI) -> int:
    print("CartCLI — register, login, shop. Type 'help' for commands, 'quit' to exit.")
    while True:
        who = cli.session_user or "guest"
        cmd = prompt(f"[{who}]> ").lower()
        if not cmd:
            continue
        if cmd in {"quit", "exit", "q"}:
            print("bye")
            return 0
        if cmd in {"help", "?"}:
            print(
                "commands: register | login | logout | catalog | add | cart | help | quit"
            )
            continue
        if cmd == "register":
            name = prompt("  name: ")
            password = getpass.getpass("  password: ")
            print(cli.register(name, password))
            continue
        if cmd == "login":
            name = prompt("  name: ")
            password = getpass.getpass("  password: ")
            print(cli.login(name, password))
            continue
        if cmd == "logout":
            print(cli.logout())
            continue
        if cmd == "catalog":
            print(cli.list_catalog())
            continue
        if cmd == "add":
            sku = prompt("  sku: ")
            qty_raw = prompt("  qty [1]: ") or "1"
            try:
                qty = int(qty_raw)
            except ValueError:
                print("error: qty must be an integer")
                continue
            print(cli.add_to_cart(sku, qty))
            continue
        if cmd == "cart":
            print(cli.view_cart())
            continue
        print("error: unknown command (try 'help')")


def run_scripted(cli: CartCLI, tokens: List[str]) -> int:
    """Non-interactive driver for tests: flat token stream of ops + args."""
    i = 0
    while i < len(tokens):
        op = tokens[i].lower()
        i += 1
        if op == "register":
            print(cli.register(tokens[i], tokens[i + 1]))
            i += 2
        elif op == "login":
            print(cli.login(tokens[i], tokens[i + 1]))
            i += 2
        elif op == "logout":
            print(cli.logout())
        elif op == "catalog":
            print(cli.list_catalog())
        elif op == "add":
            sku = tokens[i]
            i += 1
            qty = 1
            if i < len(tokens) and tokens[i].isdigit():
                qty = int(tokens[i])
                i += 1
            print(cli.add_to_cart(sku, qty))
        elif op == "cart":
            print(cli.view_cart())
        else:
            print(f"error: bad script op '{op}'")
            return 1
    return 0


def main(argv: List[str]) -> int:
    cli = CartCLI()
    if len(argv) > 1 and argv[1] == "--script":
        return run_scripted(cli, argv[2:])
    return run_interactive(cli)


if __name__ == "__main__":
    sys.exit(main(sys.argv))
