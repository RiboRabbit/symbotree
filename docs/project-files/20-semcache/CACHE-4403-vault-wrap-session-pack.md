# CACHE-4403 | vault_wrap_session_pack

**Status:** implemented (`not_applicable_in_memory`)  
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

## Decision (this close)

CTXPACK-4303 `store_session_pack` / `lookup_session_pack` still live in a process-local `Mutex<HashMap<PackReuseKey, CachedSessionPack>>` (`LEDGER_CAP` 256) in `parse_epoch.rs`. There is no spill file, no mmap, and no write of pack bytes to AstCache `.sqlite`. The leftover-blob threat does not apply.

Ponytail: do not encrypt RAM. Do not add an unused `SecretVault` wrap helper. Do not add `aes-gcm`. Domain-separated AAD `symbotree/session_pack/v1` + digest + cutoff + schema remains the arming contract **if** a future ticket introduces a spill file.

## Acceptance

1. No AES-GCM dependency.  
2. AST SQLite not kernel-encrypted.  
3. If wrap ships: different key cannot read pack bytes; AAD mismatch fails.  
4. `mcp_tools_new=0`. Flag-off allowed if 4303 never spills.  
5. Evidence JSON records `not_applicable_in_memory: true`.  
6. Catalog: `next_open(52/53)` empty; `next_open(54)` empty; CACHE-4405 stays **parked** (not `next_open`); global `next_open` is CACHE-4501 (not implemented here).

## Local CI (2026-09-16, session unset)

CircleCI-parity on this machine: bootstrap ×2, ruff, pytest unit 717/3 skipped/18 deselected, `cargo fmt --all --check`, clippy `-D warnings` (`SIGMA_WEIGHTS_LOAD=0`), `cargo test --workspace` (daemon lib 562), KERNEL-4203 public-edge (5 tests + `nm==0`), differential SAST vs `origin/main` (`finding_count=0 blocking=0`), MCP `run_sast_scan` `failures=0` `mcp_tools_new=0`. Public `autonomy-edge` allowlist diff vs main is empty. Cloud CI was not dispatched.

## Next

CACHE-4405 remains parked. Do not “while we’re here” encrypt `nodes` rows. Do not implement CACHE-4501 unless asked.
