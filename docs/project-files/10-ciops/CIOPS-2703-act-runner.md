# CIOPS-2703 | act runner supervisor for local CI

**Type:** Implementation  
**Status:** Implemented  
**Epic:** CIOPS-2700  
**Depends on:** CIOPS-2702  

## Problem
Need a mockable supervisor to spawn/wait/cancel `act` with log capture.

## Fix
`crates/symbotree-daemon/src/local_ci_runner.rs`: `LocalCiRunner` trait, `ActRunner`, `MockRunner`. Missing act → structured error.

## Acceptance
- [x] Mock completes/cancels with log file
- [x] Missing binary errors clearly
- [x] No silent fallback to remote Actions

## Out of scope
MCP wiring (CIOPS-2704), cinf install (CIOPS-2705)
