#!/usr/bin/env python3
"""Sidecar entry for Astra SurgeryIntent proposal (source-free)."""

from __future__ import annotations

import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "python" / "symbotree_orchestrator"))

from symbotree_orchestrator.explabs_intent import main

if __name__ == "__main__":
    raise SystemExit(main())
