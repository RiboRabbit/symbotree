# CACHE-4400 Parking Lot

**Package A locked (2026-09-16):** outline store only; v1 still calls the model; surgery exact-only; Phase 54 = near-match reads + optional wrap; embeddings out. Skip-the-call is Phase 55 (`CACHE-4500`), gated on `CACHE-4501` ghost meter.

**Rule:** parking has no dates and is not a roadmap. If an idea is not CACHE-4401..4405, it lives here or as a red grep.

**Tattoo reminder:** Bytes only at the splice, structure everywhere else.

Phase 52 (KERNEL-4201..4205) stays closed. Phase 53 habit five is implemented (`CTXPACK-4305` closed). Global `next_open` is `CACHE-4403` after 4402/4404. This lot does not steal KERNEL-42 or reopen Phase 53.

---

## A. Phase 54 five (this release window)

| Park id | Name | Catalog | Status |
|---------|------|---------|--------|
| — | identity_vs_retrieval_adr | CACHE-4401 | **implemented** (ADR) |
| PARK-H-1 | order_insensitive_near_match | CACHE-4402 | **implemented** |
| PARK-H-2 | near_reuse_honesty | CACHE-4404 | **implemented** |
| PARK-C-447 | vault_wrap_session_pack | CACHE-4403 | pending (optional; §447 hang-off) |
| PARK-E-1 | embedding_ninth_park | CACHE-4405 | chartered, parked (flag-off) |

Ship order: 4401 → 4402 → 4404 → 4403 → 4405.

---

## B. Refused as written (red greps)

- LSH / MinHash / SimHash as `H_node` or SQLite primary key  
- `aes-gcm` / `aes_gcm` in first-party `Cargo.toml` / crate deps  
- New MCP tool names: `retrieve_blob`, `semantic_search`, `fuzzy_cache`, `embed_context`  
- Kernel cipher over `.symbotree` AST SQLite (catechism §447)  
- Remote embedding HTTP / cloud vector hosts  
- `SYMBOTREE_ALLOW_TOOLS=all` on public; `pack_context` on `autonomy-edge`  
- Treating COGARCH `aid` as `execute_ast_surgery` hash  

---

## C. Later / KPI-gated

- Completion cache / skip-the-call → `CACHE-4500` (ghost meter first; never STREAM table)
- Local stream-only embeddings (never source text) if 4402 near-miss rate is yellow for **semantic** (not structural) refactors  
- mmap / second digest algorithm (KERNEL parking §C)  
- Encrypt-at-rest of the whole AstCache file — still “probably not ever” per §447  

---

## D. Named absences

Python-only parser fork; AES-GCM “because the note said so”; CRDT replica of the blob store; browser/WASM vault.

---

## E. Promotion protocol

1. KPI yellow or red in weekly JSON  
2. Architect names work inside 4402–4405 only  
3. Everything else stays parked — no “while we’re here”
