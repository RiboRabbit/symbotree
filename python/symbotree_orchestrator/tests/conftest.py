"""Pytest hooks for Symbotree orchestrator tests."""

from __future__ import annotations

import hashlib
from pathlib import Path

import pytest

# COGARCH-3508/3517/3518: calibrated maturity pin must remain byte-identical
# across the unit suite when any harness accidentally mutates it.
_EXPECTED_MATURITY_SHA256 = (
    "5e29a6ec6683c666280204915ad7a77b70ca7ee23de2606e7d30263a996bc5d2"
)
_MATURITY_REL = Path(".symbotree/sigma-weights-maturity-v1.json")


def pytest_configure(config: pytest.Config) -> None:
    config.addinivalue_line(
        "markers",
        "integration: live cargo/symbotree/symbotreed subprocess tests",
    )


def _repo_root() -> Path:
    # tests/conftest.py → …/python/symbotree_orchestrator/tests → workspace
    return Path(__file__).resolve().parents[3]


@pytest.fixture(scope="session")
def _maturity_pin_bytes() -> bytes | None:
    path = _repo_root() / _MATURITY_REL
    if not path.is_file():
        return None
    data = path.read_bytes()
    got = hashlib.sha256(data).hexdigest()
    if got != _EXPECTED_MATURITY_SHA256:
        # Session started dirty — do not snapshot wrong bytes as the pin.
        return None
    return data


@pytest.fixture(autouse=True)
def _restore_maturity_pin(_maturity_pin_bytes: bytes | None) -> None:
    """Restore calibrated maturity bytes after every test (3517/3518 hygiene)."""
    yield
    if _maturity_pin_bytes is None:
        return
    path = _repo_root() / _MATURITY_REL
    path.parent.mkdir(parents=True, exist_ok=True)
    if not path.is_file() or path.read_bytes() != _maturity_pin_bytes:
        path.write_bytes(_maturity_pin_bytes)
