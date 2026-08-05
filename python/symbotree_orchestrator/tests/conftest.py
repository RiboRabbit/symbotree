"""Pytest hooks for Symbotree orchestrator tests."""

from __future__ import annotations

import pytest


def pytest_configure(config: pytest.Config) -> None:
    config.addinivalue_line(
        "markers",
        "integration: live cargo/symbotree/symbotreed subprocess tests",
    )
