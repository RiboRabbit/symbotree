"""Shared live-toolchain detection for orchestrator dispatch helpers.

PR unit CI sets ``SYMBOTREE_SKIP_LIVE=1`` so soft-live validators skip instead of
cold-compiling via system ``cargo``. Integration jobs leave the env unset.
"""

from __future__ import annotations

import os
import shutil

SKIP_LIVE_ENV = "SYMBOTREE_SKIP_LIVE"


def live_tools_enabled() -> bool:
    """Return False when live cargo/binary dispatch should be skipped."""
    raw = os.environ.get(SKIP_LIVE_ENV, "").strip().lower()
    return raw not in {"1", "true", "yes", "on"}


def cargo_available() -> bool:
    """True when cargo may be used for live dispatch."""
    return live_tools_enabled() and shutil.which("cargo") is not None
