# CACHE-4403 | vault_wrap_session_pack

**Status:** chartered (pending)  
**Epic:** CACHE-4400  
**Catechism name:** `vault_wrap_session_pack`  
**Park id:** PARK-C-447  
**Priority:** 263  
**mcp_tools_new:** 0  
**Depends on:** CACHE-4401, CACHE-203

---

## Aim

If session-pack payloads are **persisted on disk** (today 4303 is process-local; this ticket only arms if that changes or a spill file exists), wrap those **pack bytes** with the existing `SecretVault` ChaCha20-Poly1305 cipher. Do not encrypt the AST SQLite file. Do not add AES-GCM.

## Before / after

| Before | After |
|--------|-------|
| Note asks AES-GCM over all “context blobs” | Optional AEAD wrap of session-pack payloads only; AST cache stays host-disk encrypted |

## Council plan

| Lens | Verdict |
|------|---------|
| Security | Catechism §447 stands for the kernel cache. Reusing ChaCha20 avoids a second AEAD. Key file 0600 / env key already exist. |
| Senior Dev | Call `SecretVault` encrypt/decrypt helpers; domain-separate AAD (`symbotree/session_pack/v1` + digest + cutoff + schema). No `aes-gcm` crate. |
| QA* | Round-trip; wrong key fails authentication; `Cargo.toml` greps have no `aes-gcm`. AstCache `.sqlite` bytes are not ChaCha frames. |
| Systems Architect | Skip implementation if packs remain memory-only and the threat is “disk leftover.” Document skip in evidence JSON (`not_applicable_in_memory`). |

## Acceptance

1. No AES-GCM dependency.  
2. AST SQLite not kernel-encrypted.  
3. If wrap ships: different key cannot read pack bytes; AAD mismatch fails.  
4. `mcp_tools_new=0`. Flag-off allowed if 4303 never spills.

## Next

CACHE-4405 remains parked. Do not “while we’re here” encrypt `nodes` rows.
