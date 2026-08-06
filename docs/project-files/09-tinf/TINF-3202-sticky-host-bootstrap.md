# TINF-3202 | One-time sticky host bootstrap

**Type:** Ticket  
**Epic:** TINF-3200  
**Status:** Proposed  
**Depends on:** TINF-3201

## Intent

Idempotent first-boot (or image): Rust toolchain, bpftime deps via
`bootstrap_bpftime.sh`, workspace checkout layout, systemd/user unit for
`symbotreed` with bpftime on PATH (`--allow-tools all` gated private-only).

## DoD

- [ ] Fresh host bootstrap reaches live bpftime smoke  
- [ ] Re-run bootstrap is cheap / mostly no-op  
- [ ] Daemon unit inherits bpftime (TINF-3102 lesson)  
- [ ] Secrets via file/SM only  
