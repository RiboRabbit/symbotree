# CTXPACK-2102 | Masked `source_hash` warm skip (design A)

**Type:** Ticket (epic CTXPACK-2100)
**Status:** Pending (lands after CTXPACK-2101)
**Severity of the defect it closes:** Medium latency on warm multi-file `pack_context` batches — reopen SQLite + parse + upsert even when masked content is unchanged
**Depends on:** CTXPACK-2101, CACHE-203 secret masking, CTXPACK-1801

---

## 1. The problem, measured

Before this ticket, each path in `pack_context_comprehend`:

1. `open_cache` (per path)
2. `parse_source_file` (always)
3. `upsert_parse` (always)
4. pack

Agent sessions re-pack the same files constantly. The cache already stores
`files.source_hash = hash(masked.text)` from `parse_masked_source`. Comparing
against `hash(raw)` would **false-miss** on secret-bearing files.

`refresh_parse_with` is **not** the fast path: it still runs `diff_parse_with`.

---

## 2. The fix (design A only)

```rust
let mut cache = open_cache(...)?; // once
for path in &paths {
    let raw_source = fs::read_to_string(path)?;
    let masked = mask_source(&raw_source);
    let masked_digest = NodeHash::from_bytes(masked.text.as_bytes());
    if cache.source_hash(path)?.as_ref() != Some(&masked_digest) {
        let parsed = parse_masked_source(path, masked, language)?;
        cache.upsert_parse(&parsed)?;
    }
    // pack with raw_source — same buffer flavor as the historical miss path
    pack_file_at_threshold(&cache, path, raw_source.as_str(), ...)?;
}
```

Cold path still masks → parse → upsert (redactions land). Warm path **warm-hits**
on secret-bearing files.

---

## 3. Acceptance

- [ ] One `AstCache` per comprehend request
- [ ] Warm compare uses **masked** digest only
- [ ] Pack still passes **raw** source
- [ ] `secret_bearing_file_warm_hits_on_second_comprehend` pins `#CRED_` warm-hit
- [ ] No `refresh_parse_with` on this path
- [ ] Parallel upsert not introduced (`&mut AstCache` stays sequential)

## 4. Out of scope

PageRank, surgery, graph-fuse, prepare hoist (CTXPACK-2103).
