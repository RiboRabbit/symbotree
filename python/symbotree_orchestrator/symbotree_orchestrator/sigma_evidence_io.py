"""Shared quarantine for incidental WORLD-340x evidence rewrites (COGARCH-3503).

Committed docs under ``docs/project-files/14-world/WORLD-340*.json`` must not be
rewritten by default unit tests — PoA ``sha256_pin``s and ops receipts go stale
otherwise. Mirror ``SYMBOTREE_WRITE_SOAK_EVIDENCE``:

* explicit ``path`` / temp destination → always allowed
* default committed path → only when ``SYMBOTREE_WRITE_SIGMA_EVIDENCE=1``
"""

from __future__ import annotations

import os
from pathlib import Path

WRITE_SIGMA_EVIDENCE_ENV = "SYMBOTREE_WRITE_SIGMA_EVIDENCE"


def sigma_evidence_write_enabled() -> bool:
    raw = os.environ.get(WRITE_SIGMA_EVIDENCE_ENV, "")
    return raw.strip().lower() in {"1", "true", "yes", "on"}


def resolve_committed_write(
    root: Path,
    *,
    path: Path | None,
    default_rel: Path,
) -> Path | None:
    """Return write destination, or ``None`` if the committed default is refused."""
    if path is not None:
        return path
    if sigma_evidence_write_enabled():
        return root / default_rel
    return None
