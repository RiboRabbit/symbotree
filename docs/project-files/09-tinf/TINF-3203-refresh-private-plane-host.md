# TINF-3203 | Refresh script (git fetch + incremental build + restart)

**Type:** Ticket  
**Epic:** TINF-3200  
**Status:** Proposed  
**Depends on:** TINF-3202

## Intent

Ship `scripts/refresh_private_plane_host.sh` (product) + infra mirror apply:
`git fetch` → checkout ref → submodule sync → incremental
`cargo build --release -p <daemon>` → restart daemon → `/health` + tools assert.
Skip bpftime rebuild unless pin/SHA changed.

## DoD

- [ ] Scripted refresh against sticky host  
- [ ] Evidence JSON: before/after SHA, `bpftime_rebuilt`, `refresh_minutes` vs cold n1 baseline  
- [ ] Normal main-merge refresh does not re-bootstrap bpftime  
- [ ] Ephemeral n1 untouched as escape hatch  
