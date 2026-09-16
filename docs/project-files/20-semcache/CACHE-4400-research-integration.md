# CACHE-4400 Research Integration — proposal → Symbotree

**Date:** 2026-09-16  
**Input:** external “encrypted structural context blobs” design note (Tree-sitter, SHA-256, AES-GCM SQLite, LSH, local embeddings)  
**Method:** Fluency `council_design` pack of `platform.rs` + comprehend of `hash.rs` / `vault.rs` / `mask.rs` → gap matrix → triage (ship / rebin / park / refuse) → Phase 54 tickets  
**Council compile:** `council_design` Ĵ=90 → `pack_context` comprehend `crates/symbotree-daemon/src/platform.rs` → continuation `done`

---

## 1. What the note actually proposes

Three layers plus two fragility mitigations:

1. **Parser engine** — Tree-sitter, incremental, syntax-error tolerant, Python-first.  
2. **Hashing layer** — deterministic cryptographic fingerprint of a canonical AST.  
3. **Storage layer** — local KV/SQLite mapping fingerprint → encrypted “high-level semantic context.”  
4. **LSH** — similar hashes for small AST edits (declaration reorder, etc.).  
5. **Semantic vector search** — local embeddings for functional equivalence when hashes miss.

Pros claimed: proprietary logic never leaves the box; cached logic paths skip redundant inference.  
Cons claimed: key-management overhead; cryptographic hashes are brittle.

---

## 2. What already exists (do not rebuild)

### 2.1 Parser — already broader than the note

`symbotree-parser` binds Tree-sitter grammars including Python (`Language::Python` → `tree_sitter_python`). Incomplete / errored source is tolerated. Worker-pool parse is shared by `pack_context`, `query_ast_node`, SAST, and surgery. KERNEL-4201 stamps `parse_count==1` per `(file, contract, epoch)`.

A Python-only greenfield parser would **regress** polyglot coverage (Rust, TS/TSX, Go, Java, …).

### 2.2 Canonicalization + hashing — already two keys

`crates/symbotree-core/src/hash.rs` (CACHE-202):

| Digest | Preimage | Stable under |
|--------|----------|----------------|
| `H_node` (`structural_hash`) | kind + **ordered** child structural hashes; comments/format dropped | reformat, comments, **identifier rename** |
| `content_hash` | same + leaf token text | only pure trivia |

Domain separators: `symbotree/h_node/structural/v1` and `…/content/v1`. SHA-256. Merkle roll-up to file `root_hash`.

The note’s “rearranging variable declarations invalidates the hash” is **true for `H_node`** and is covered by the unit `structural_hash_depends_on_child_order`. That brittleness is **load-bearing**: surgery, stale-hash refuse, and CACHE-202 invalidation need ordered structure. It is not a bug to “fix” by making identity fuzzy.

CTXPACK-1803 already records that one `H_node` matches many sites; **`node_id` is the unique selector**.

### 2.3 Storage — SQLite AST cache + session pack, not encrypted logic blobs

CACHE-201 SQLite: `files`, `nodes`, `edges`, … keyed by structural hash. This is the “dictionary of fingerprints.” It stores **AST coordinates**, not LLM “business logic” essays.

CTXPACK-4303 `store_session_pack` / `lookup_session_pack` caches the **thresholded STREAM body** on `digest_id` ‖ cutoff ‖ schema. That is the retrievable context blob the note wants — exact match only, in-process.

WORLD-4002 engram ledger is an append-only trail per `H_node`/`node_id`, not a second hash algorithm.

### 2.4 Encryption + privacy — already present, different shape

| Note | Tip |
|------|-----|
| AES-GCM over “semantic context” | CACHE-203 `SecretVault` is **ChaCha20-Poly1305** (key file 0600, env override, nonce+tag, colliding masks widen) |
| Secrets never leave | `mask.rs` replaces credentials **before parse**; STREAM never echoes literals |
| Agents never see proprietary source | `pack_context` comprehend emits IntentOp markers; edit is byte-exact **one node** after hash+`node_id` |
| Public APIs | `autonomy-edge` inspect-only; catechism §447: encryption-at-rest of the kernel cache is **host disk encryption**, not a kernel cipher |

The privacy pro is already the product: **structure to the model, bytes only at the splice.**

### 2.5 Compute efficiency — already exact reuse

KERNEL-4201 one parse; CTXPACK-4303 pack reuse; CTXPACK-4301 first-tool / tokens-per-goal. Redundant inference is avoided by not sending raw source, not by a second encrypted logic cache.

### 2.6 Existing “fuzzy” layer — quotient atlas, not LSH-as-key

COGARCH-3509 builds an **order-invariant IntentOp set** signature (`aid`, 16-hex SHA-256 prefix) to bucket land hubs. Explicit residual risk: agents must **not** treat `aid` as surgery address. That is the legal place to hang near-match retrieval.

---

## 3. Where the note fights kernel law

| Note demand | Doctrine / tip | Triage |
|-------------|----------------|--------|
| LSH as cache identity | `H_node` ordered Merkle; surgery binds hash+`node_id`; stale_hash refuse | **Refuse as identity.** Rebin as retrieval index (4402). |
| AES-GCM | Vault already ChaCha20-Poly1305; adding AES is a second AEAD | **Refuse.** Reuse vault cipher if wrapping (4403). |
| Encrypt SQLite AST cache | Catechism §447 ninth-module kernel cipher | **Park / refuse.** Host disk encryption. |
| New retrieve-by-hash MCP tool | `mcp_tools_new=0`; one `pack_context` | **Refuse.** Extend reuse honesty fields. |
| Local embedding model | Ninth module; source embeddings leak logic into vector space | **Park** (4405). |
| Python-only pipeline | PARSER-100 polyglot | **Refuse.** |

Hash fragility of **rename** is already solved for `H_node`. Fragility of **reorder / equivalent refactor** is a retrieval problem, not an identity problem.

---

## 4. Target architecture (two-key)

```
source
  → CACHE-203 mask
  → Tree-sitter parse (one epoch)
  → H_node + content_hash + node_id     ← IDENTITY (surgery, stale, Merkle)
  → thresholded STREAM + digest_id      ← EXACT pack reuse (4303)
  → op-set signature (aid-class)        ← RETRIEVAL only (4402)
  → optional ChaCha20 wrap of pack bytes ← AT-REST for session blobs (4403)
```

External agents continue to see STREAM markers + hashes, never vault plaintext, never raw source (modulo edit-mode single-span after bind).

Near-match **must** stamp `session_pack_reuse=near` (not `hit`) and must not satisfy `execute_ast_surgery` target matching.

---

## 5. Complexity / metrics (for implementers)

| Ticket | Complexity | Metric / gate |
|--------|------------|----------------|
| 4401 | docs | ADR D1–D8 frozen; validator green; global `next_open` still 4305 |
| 4402 | O(n) signature map (same as 3509 buckets); no pairwise iso | reorder-only fixture: exact miss + ≥1 near candidate; surgery still needs exact hash+`node_id` |
| 4404 | O(1) stamp | `near` ≠ `hit`; soak that 4303 hit path unchanged |
| 4403 | O(blob) AEAD using existing `SecretVault` cipher | round-trip; different key fails; AST SQLite file remains unencrypted by kernel |
| 4405 | zero code | no `candle`/`ort`/`sqlite-vec` in first-party Cargo.toml; no new tool |

**J:** exact reuse already cuts S (parse/pack). Near-match may cut S on refactor-heavy sessions; it **increases E** if it poisons surgery. Honesty field (4404) is the E control. Embeddings are high-E / high-T — parked.

---

## 6. Promotion protocol

1. Charter+ADR (this PR).  
2. CTXPACK-4305 ships (global `next_open`).  
3. Ponytail implement 4402 → 4404.  
4. 4403 only if session-pack files persist on disk **and** host LUKS/FileVault is not the accepted control.  
5. 4405 never leaves the parking lot without a yellow KPI in weekly JSON.
