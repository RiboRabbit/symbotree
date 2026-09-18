# CACHE-4400 | Structural context retrieval (Phase 54)

**Status:** arrived (charter) — CACHE-4401 ADR implemented; 4402 / 4404 implemented; 4403 closed `not_applicable_in_memory`; 4405 parked (not `next_open`)  
**Epic id:** CACHE-4400  
**Catalog phase:** 54  
**Parent lineage:** CACHE-200 → CTXPACK-1800 → KERNEL-4200 → CTXPACK-4300 → **this epic rebinns a privacy/hash-fragility proposal into cache + session**  
**Tattoo:** Bytes only at the splice, structure everywhere else.  
**Kill criterion:** if a near-match is ever used as a surgery address (`execute_ast_surgery` hash without an exact `H_node`+`node_id` bind), revert 4402 and keep exact-hit reuse only.

**mcp_tools_new:** 0  
**ErrorId cap:** 20 (no 21st id)  
**Public edge:** inspect-only; never widen `autonomy-edge`; never `SYMBOTREE_ALLOW_TOOLS=all` on public; no `pack_context` on the public edge.

---

## 0. Council verdict (MODE 1)

Input: an external design note proposing Tree-sitter → SHA-256 AST fingerprint → AES-GCM encrypted SQLite blobs, plus LSH and local vector search as hash-fragility fallbacks.

Assumptions: PARSER-100 / CACHE-201..204 / CACHE-203 vault / CTXPACK-1800..4304 already ship the parser, Merkle cache, secret AEAD, and packed-context egress. Catechism §447 parks a kernel cipher. COGARCH-3509 already buckets land hubs by an order-insensitive op-set signature. `aid` is not a surgery address.

| Lens | Verdict |
|------|---------|
| Systems Architect | Do not rebuild the pipeline. Split **identity** (`H_node` + `node_id`) from **retrieval** (near-match). Rebin into cache + session. No ninth module. |
| Senior Dev | Reuse `hash.rs` SHA-256, `AstCache` SQLite, `SecretVault` ChaCha20-Poly1305, `store_session_pack`, quotient `aid`. No AES-GCM crate. No new MCP tool. |
| Algorithmic Master | Exact reuse stays digest‖cutoff‖schema (4303). Near-match is a second index over op-set signatures, never a substitute preimage for `H_node`. |
| QA* | Exact `session_pack_reuse=hit` must not fire on reorder-only trees. Surgery on a near-match hash must refuse. Adding `aes-gcm` to first-party `Cargo.toml` must go red. |
| Security | Host disk encryption remains the AST-cache at-rest story (§447). Vault-wrap is optional and only for session-pack payloads. Embeddings of source are refused; even stream embeddings stay parked until a KPI is yellow. |

**PR split:** 4400+4401 land as charter+ADR. Upgrade path = Ponytail implement 4402 after CTXPACK-4305. Do not auto-implement from this design goal.

---

## 1. The five tickets

| Order | Id | Catechism name | Park | Before → after |
|------:|----|----------------|------|----------------|
| 1 | CACHE-4401 | `identity_vs_retrieval_adr` | — | proposal treated as greenfield → frozen two-key ADR |
| 2 | CACHE-4402 | `order_insensitive_near_match` | PARK-H-1 | declaration reorder = exact miss only → retrieval index, not identity |
| 3 | CACHE-4404 | `near_reuse_honesty` | PARK-H-2 | near-hit looks like 4303 `hit` → `session_pack_reuse=near` + exact surgery bind |
| 4 | CACHE-4403 | `vault_wrap_session_pack` | PARK-C-447 | leftover session blobs plaintext on disk → optional ChaCha20 wrap of pack payloads |
| 5 | CACHE-4405 | `embedding_ninth_park` | PARK-E-1 | vector DB / remote embed temptation → named park, no crate, no MCP tool |

Ship order: **4401 → 4402 → 4404 → 4403 → 4405**. 4405 stays flag-off / parked unless a measured KPI is yellow. CACHE-4406 (WORLD-4010 §3.14 MinHash file-dedup) is a **named retrieval park** beside 4402 `aid`; it is not a 6th Phase-54 child and does not un-refuse LSH as `H_node`.

---

## 2. Hang-off (do not regress)

- CACHE-202 two hashes (`H_node` structural, `content_hash` leaf-text) + child-order Merkle roll-up  
- CTXPACK-1803 `node_id` disambiguation of ambiguous `H_node`  
- CTXPACK-4303 exact session-pack reuse on digest‖cutoff‖schema  
- KERNEL-4201 `parse_count==1`; KERNEL-4205 one `digest_id`  
- CACHE-203 ChaCha20-Poly1305 vault for secrets only (until 4403 reuses the same cipher)  
- COGARCH-3509: `aid` is a land-hub signature, not CACHE equality  
- CTXPACK-4305 remains closed; global `next_open` is `CACHE-4501` (do not implement here)  
- Public `autonomy-edge` inspect-only; `mcp_tools_new=0`; ErrorId cap 20  

---

## 3. Non-goals

- LSH / MinHash / SimHash as the `H_node` preimage or SQLite primary key  
- AES-GCM (or a second AEAD) beside ChaCha20-Poly1305  
- Kernel cipher over the AST SQLite file (catechism §447: host disk encryption)  
- Python-only parser (PARSER-100 is already polyglot, including Python)  
- New MCP tool (`retrieve_blob`, `semantic_search`, `fuzzy_cache`)  
- Remote or cloud embeddings; source-text embedding  
- Sixth Phase-54 child; Phase 52/53 reopen; CTXPACK-2700  
- Silent maturity-pin rewrite; public-edge `pack_context`  

---

## 4. Integration score (council)

| Proposal layer | Tip today | Fit |
|----------------|-----------|-----|
| Tree-sitter parser | PARSER-100, incremental, error-tolerant, Python + many grammars | **Shipped** — do not fork |
| Canonical AST (drop comments/format) | `is_formatting_only_kind`; `H_node` ignores leaf text | **Shipped** |
| SHA-256 fingerprint | `symbotree-core` `hash.rs` domain-separated SHA-256 | **Shipped** |
| SQLite hash → context map | CACHE-201 `files`/`nodes`/`edges`; 4303 session pack | **Shipped** (exact key) |
| AES-GCM encrypted blobs | CACHE-203 ChaCha20-Poly1305 vault; AST DB is host-disk | **Refuse AES-GCM**; optional vault-wrap = 4403 |
| Privacy vs agents | `pack_context` STREAM body; secret mask; public edge inspect-only | **Shipped** (4305 still pending to refuse raw) |
| Compute / cache reuse | 4303 exact hit; KERNEL-4201 one parse | **Shipped** for exact; near-match = 4402 |
| Hash fragility (reorder) | `structural_hash_depends_on_child_order` is **load-bearing** | **Retrieval gap only** — 4402/4404 |
| LSH fallback | none as identity; COGARCH-3509 op-set `aid` for land | **Rebin**, do not replace `H_node` |
| Semantic vector search | none | **Park** 4405 (ninth module) |

Net: the note describes a system Symbotree already is, plus two fallbacks that would break surgery identity if taken literally. Phase 54 ships the ADR now and queues the non-breaking remainder.

---

## 5. LangGraph integration

Catalog: `agents/tickets.yaml` Phase 54.  
Successor prefix: `CACHE-44` in `catalog.py` `SUCCESSOR_NEXT_OPEN_PREFIXES`.  
Validate node: `semcache_validate.py`.  
Orchestrator: after 4403, global `next_open` was `CACHE-4501`; 4501 shipped with `gate_pass=false` (stop at the meter). CACHE-4405 stays parked.

No new MCP tool. Private plane only.

---

## 6. Ponytail note

Phase 52/53 stay on their rails. After 4305, a **new** implement/yagni goal selects Ponytail for 4402. This design goal is `done` (council). Never emit `execute_ast_surgery` from the charter last-reply.
