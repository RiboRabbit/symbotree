#!/usr/bin/env python3
"""CartCLI unit/script tests — no interactive TTY required."""

from __future__ import annotations

import tempfile
import unittest
from pathlib import Path

import cartcli


class CartCLITests(unittest.TestCase):
    def setUp(self) -> None:
        self.tmp = tempfile.TemporaryDirectory()
        self.store_path = Path(self.tmp.name) / "store.json"
        self.cli = cartcli.CartCLI(cartcli.Store(path=self.store_path))

    def tearDown(self) -> None:
        self.tmp.cleanup()

    def test_register_login_add_cart(self) -> None:
        self.assertTrue(self.cli.register("mira", "pass").startswith("ok:"))
        self.assertTrue(self.cli.login("mira", "pass").startswith("ok:"))
        self.assertTrue(self.cli.add_to_cart("TEA-01", 2).startswith("ok:"))
        self.assertTrue(self.cli.add_to_cart("TEA-01", 1).startswith("ok:"))
        view = self.cli.view_cart()
        self.assertIn("TEA-01", view)
        self.assertIn("x3", view)
        self.assertIn("13.50", view)

    def test_reject_bad_login(self) -> None:
        self.cli.register("mira", "pass")
        self.assertTrue(self.cli.login("mira", "nope").startswith("error:"))

    def test_add_requires_login(self) -> None:
        self.assertTrue(self.cli.add_to_cart("TEA-01").startswith("error:"))

    def test_unknown_sku(self) -> None:
        self.cli.register("mira", "pass")
        self.cli.login("mira", "pass")
        self.assertTrue(self.cli.add_to_cart("NOPE").startswith("error:"))

    def test_duplicate_register(self) -> None:
        self.cli.register("mira", "pass")
        self.assertTrue(self.cli.register("mira", "pass").startswith("error:"))

    def test_empty_name(self) -> None:
        self.assertTrue(self.cli.register("  ", "pass").startswith("error:"))

    def test_short_password(self) -> None:
        self.assertTrue(self.cli.register("mira", "abc").startswith("error:"))

    def test_persistence(self) -> None:
        self.cli.register("mira", "pass")
        self.cli.login("mira", "pass")
        self.cli.add_to_cart("MUG-02", 1)
        again = cartcli.CartCLI(cartcli.Store.load(self.store_path))
        again.login("mira", "pass")
        self.assertIn("MUG-02", again.view_cart())


if __name__ == "__main__":
    unittest.main()
