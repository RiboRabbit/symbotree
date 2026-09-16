# CACHE-4502 | completion_store

**Status:** chartered (**parked**) — **blocked on CACHE-4501 gate_pass=false**  
**Epic:** CACHE-4500  
**Catechism name:** `completion_store`  
**mcp_tools_new:** 0  
**Depends on:** CACHE-4501, CACHE-203, KERNEL-4205

---

## Aim

Separate table from STREAM / `session_pack`. Key = composite digest. Value = ChaCha20-Poly1305 of a **SurgeryIntent batch** (+ schema version). AAD = the composite key bytes. Wrong key / AAD mismatch fails closed.

## Non-goals

STREAM rows; assistant prose as the apply payload; AES-GCM; fuzzy lookup.

## Acceptance

Round-trip under the same composite key; different prompt-hash cannot decrypt/serve; AstCache SQLite remains unencrypted by this ticket (host disk + 4403 wrap story unchanged).
