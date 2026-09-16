# CACHE-4500 | Gated completion cache (Phase 55)

**Status:** arrived (charter) — Package **A** locked; 4501 ghost meter **implemented** (`gate_pass=false`); 4502–4505 parked (stop at the meter is success)  
**Epic id:** CACHE-4500  
**Catalog phase:** 55  
**Parent lineage:** CACHE-4400 (Package A) → **this epic is skip-the-call, not a STREAM-table bolt-on**  
**Tattoo:** Bytes only at the splice, structure everywhere else.  
**Kill criterion:** serve a completion whose composite key does not equal live `(code, prompt, model, policy)`, or retrieve a completion by near-match → **disable the feature at runtime**. Miss rate is a knob. Invariants are not.

**mcp_tools_new:** 0  
**ErrorId cap:** 20  
**Public edge:** inspect-only; no completion serve on `autonomy-edge`.

---

## 0. Package A (locked)

| # | Lock |
|---|------|
| 1 | STREAM store holds packed outlines only. Completions never share that table. |
| 3 | v1 calls the model. Skip re-parse/re-pack only (`CTXPACK-4303`). |
| 5 | Writes = hash + `node_id` surgery. No dictionary paste. |
| 8 | Phase 54 = near-match **reads** + optional wrap. Embeddings out. Completion-cache **out of 54**. |

This epic is how the note’s **compute pro** (skip inference) may ship **later**, only if 4501 numbers justify it.

---

## 1. What “required” means

Skip-the-call is **not** a STREAM hit. It is a second store:

```
key = H(canonical AST digest ‖ prompt digest ‖ model_id ‖ policy_id)
value = AEAD(intent batch + metadata)
```

Serve = replay **already-shaped SurgeryIntents** through `decode_with_rollback`. Do not replay assistant prose into the file.

---

## 2. Prerequisites (must be true before 4502 serves)

| Gate | Why |
|------|-----|
| `CTXPACK-4305` implemented | Miss path never falls back to raw source |
| Package A Phase 54 not mixing tables | `CACHE-4402` near-match is read-only; never a completion lookup |
| `CACHE-203` vault + ChaCha20 | One AEAD; wrap completion blobs; AAD binds the composite key |
| KERNEL-4205 `digest_id` | Code component of the key tracks pack identity |
| Surgery exact-anchor | Replay still refuses `stale_hash` if the file moved |

Ship order vs catalog: global `next_open` stays `CTXPACK-4305`, then `CACHE-4402`. Phase 55 does not steal those.

---

## 3. The five tickets

| Order | Id | Name | Before → after |
|------:|----|------|----------------|
| 1 | CACHE-4501 | `ghost_completion_meter` | no evidence → log would-be hits; **serve nothing** |
| 2 | CACHE-4502 | `completion_store` | no table → separate SQLite/table, composite key, ChaCha20+AAD |
| 3 | CACHE-4503 | `exact_only_serve` | temptation to fuzzy-fetch answers → equality assert; violation disables |
| 4 | CACHE-4504 | `byte_invalidation` | out-of-band MCP/editor write still serves old intents → code-digest miss |
| 5 | CACHE-4505 | `no_new_mcp_tool` | `retrieve_completion` temptation → replay via existing surgery/decode path |

**4502–4505 do not start** until 4501 evidence names a hit-rate threshold **and** `gate_pass=true`. 4501 shipped with `gate_pass=false` (n=26, would_hit_rate≈0.1538, floor n≥50 and rate≥0.25). Phase 55 stops at the meter. That is a success: skip-the-call is not justified yet.

---

## 4. Ghost gate (4501)

On every real model turn that produced an intent batch:

- Compute the composite key (do not need to persist ciphertext yet).
- Record `would_hit` if that key was seen this process/session/disk log.
- Stamp `would_hit_rate`, `n`, model_id, policy_id, and AGENT-3735 `source: mock|live` (mock default).
- **Serve nothing.** `applied=0` from this path.

Promote 4502 only if the committed JSON says the rate is worth a store. If not, Phase 55 stops at the meter. That is a success: you learned skip-the-call is not justified.

---

## 5. Non-goals

- Putting completions in `session_pack` / `nodes.hash`
- LSH / embeddings / near-match on answers
- Dictionary rehydration of model source
- New MCP tool
- AES-GCM
- Skip-the-call before 4501 `gate_pass`
- Public-edge completion replay

---

## 6. Invalidation (preview of 4504)

Out-of-band file writes are detected on the **next** pack/query/apply: new masked `source_hash` → code component of the composite key misses → no replay. Do not subscribe to every MCP server. Prompt/model/policy changes miss even if bytes are unchanged.
