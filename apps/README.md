# External apps

These folders are **not** Symbotree product crates. They do not join the
Cargo workspace or the orchestrator test suite. Do not add them to CI.

| App | Purpose |
|---|---|
| `loan-id-resolver` | Internal ops tool for `carbn_loan_id` resolution |
| `story-canvas` | Storytelling presentation canvas (dev ↔ QA, students). Standalone: `desktop.py` / `build_desktop.*` |
