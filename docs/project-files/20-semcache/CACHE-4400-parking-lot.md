# CACHE-4400 Parking Lot

**Package A locked (2026-09-16):** outline store only; v1 still calls the model; surgery exact-only; Phase 54 = near-match reads + optional wrap; embeddings out. Skip-the-call is Phase 55 (`CACHE-4500`), gated on `CACHE-4501` ghost meter.

**Rule:** parking has no dates and is not a roadmap. If an idea is not CACHE-4401..4405, it lives here or as a red grep. CACHE-4406 is a **named park** (file MinHash as retrieval only). It does **not** un-refuse LSH/MinHash/SimHash as `H_node` or SQLite primary key.

**Tattoo reminder:** Bytes only at the splice, structure everywhere else.

Phase 52 (KERNEL-4201..4205) stays closed. Phase 53 habit five is implemented (`CTXPACK-4305` closed). CACHE-4403 closed as `not_applicable_in_memory`. CACHE-4405 stays parked (not `next_open`). CACHE-4406 is the named retrieval park for file MinHash (not a 6th Phase-54 child; not identity). SCIP ingest is WORLD-4015 (extractor adapter beside WORLD-4011), not embeddings, not a Phase-54 child. CACHE-4501 ghost meter shipped with `gate_pass=false`; 4502–4505 parked (stop at the meter). This lot does not steal KERNEL-42, reopen Phase 53, unpark embeddings, or implement CACHE-4502.

---

## A. Phase 54 five (this release window)

| Park id | Name | Catalog | Status |
|---------|------|---------|--------|
| — | identity_vs_retrieval_adr | CACHE-4401 | **implemented** (ADR) |
| PARK-H-1 | order_insensitive_near_match | CACHE-4402 | **implemented** |
| PARK-H-2 | near_reuse_honesty | CACHE-4404 | **implemented** |
| PARK-C-447 | vault_wrap_session_pack | CACHE-4403 | **implemented** (`not_applicable_in_memory`; no spill) |
| PARK-E-1 | embedding_ninth_park | CACHE-4405 | **parked** (flag-off; not `next_open`) |

Ship order: 4401 → 4402 → 4404 → 4403 → 4405.

### Named park outside the five

| Park id | Name | Catalog | Status |
|---------|------|---------|--------|
| PARK-H-3 | minhash_file_dedup_retrieval | CACHE-4406 | **parked as retrieval** (not identity; not a Phase-54 catalog child) |
| PARK-W-15 | scip_ingest_extractor_adapter | WORLD-4015 | **parked as extractor adapter** (not identity; not a Phase-54 catalog child) |

CACHE-4406 does not join the Phase-54 five. LSH-as-key remains refused. WORLD-4015 does not un-refuse SCIP/LSH as `H_node`.

---

## B. Refused as written (red greps)

- LSH / MinHash / SimHash / SCIP as `H_node` or SQLite primary key (CACHE-4406 file MinHash is retrieval only; WORLD-4015 SCIP is an extractor adapter; the identity refuse still holds)  
- `aes-gcm` / `aes_gcm` in first-party `Cargo.toml` / crate deps  
- New MCP tool names: `retrieve_blob`, `semantic_search`, `fuzzy_cache`, `embed_context`, `retrieve_completion`  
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
