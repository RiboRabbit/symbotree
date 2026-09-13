# KERNEL-4204 | error_id_table_20

**Status:** pending  
**Epic:** KERNEL-4200  
**Catechism name:** `error_id_table_20` (Set 5 §496, §498)  
**Priority:** 250  
**mcp_tools_new:** 0

---

## Aim

Replace per-tool prose errors with a frozen table of **twenty** `refuse_code` identities. Each id has exactly one soak. CI fails if the Rust enum and the soak table diverge.

## Before / after

| Before | After |
|--------|-------|
| Per-tool prose errors with unmapped recovery | Twenty frozen ids, each with one soak; CI red if enum ≠ soak table |

## Design notes

- Agents key off `refuse_code`, never free text (`structured_refuse.rs` already teaches this).  
- Table is the vocabulary moat; engines are replaceable (Set 1 §486).  
- Recovery_hint may carry the next pack/query call; code stays stable.  
- Cap = 20 for this release; growth is a new ticket, not silent append.

## Acceptance

1. Canonical table doc + `enum` with exactly 20 Phase-52-owned ids (LIVE-* may map or alias — declare mapping).  
2. One soak fixture per id.  
3. CI: `enum` variants ↔ table rows bijection.  
4. Fluency continuation still binds `recovery_hint.next_call` for listed codes.

## Paths (expected)

`crates/symbotree-daemon/src/structured_refuse.rs`, soak fixtures, Fluency recovery map

## Depends on

KERNEL-4201 (stable epoch for soak replay)
