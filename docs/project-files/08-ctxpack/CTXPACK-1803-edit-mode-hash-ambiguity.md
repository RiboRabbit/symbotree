# CTXPACK-1803 | Bug: `pack_context` edit mode resolves an ambiguous H_node silently

**Type:** Bug (epic CTXPACK-1800)
**Status:** Fixed (implemented as proposed in §4; see §8)
**Severity:** High — silently returns the wrong span; an agent that edits from
it corrupts a different site than the one it located
**Found:** CTXPACK-1802 acceptance run against merged `main` (`0320501`), using
the shipped `.cursor` default-on path
**Depends on:** CTXPACK-1801 (`pack_context` comprehend/edit), CTXPACK-1802
(default-on rules that make the comprehend→edit flow the documented path)

---

## 1. Summary

`pack_context` `mode=edit` promises "verbatim bytes for exactly that H_node
subtree". H_node is a **structural** hash (CACHE-201/202: token text is
deliberately excluded), so one hash routinely matches several sites in a single
file. Edit mode resolves it with `AstCache::node_by_hash`, which is documented
as returning *the first* cached node for that hash, and returns those bytes
without telling the caller that the hash was ambiguous.

The result is byte-exact for the node it picked and wrong for the node the
caller asked about. The documented rule-R3 workflow — `query_ast_node` to
resolve a hash, then `pack_context` `edit` with it — therefore hands back a
different span than the one the agent located, with nothing in the reply
indicating a substitution happened.

This is a correctness bug in the honesty contract of the epic: the
comprehend/edit boundary exists precisely so the model knows when it is holding
real bytes.

## 2. Reproduction (deterministic, offline)

Against `crates/symbotree-daemon/src/allowlist.rs` on `main`:

```jsonc
// 1. locate the span, exactly as agent rule R3 prescribes
query_ast_node {"path": ".../allowlist.rs", "name": "AUTONOMY_EDGE_TOOLS"}
// -> node_id 567, span 3892..3927, hash 341ede02…, content_hash d456d2cc…

// 2. fetch verbatim bytes for that hash
pack_context {"path": ".../allowlist.rs", "mode": "edit", "hash": "341ede02…"}
// -> span 3724..3763, bytes "AUTONOMY_READONLY_TOOLS.iter().copied()"
```

The returned span belongs to `node_id` 526, not 567. Querying the same hash
enumerates five structurally identical nodes:

| node_id | span | content_hash | text |
|--------:|------|--------------|------|
| 526 | 3724..3763 | `051b775f…` | `AUTONOMY_READONLY_TOOLS.iter().copied()` |
| **567** | **3892..3927** | **`d456d2cc…`** | **`AUTONOMY_EDGE_TOOLS.iter().copied()`** |
| 1220 | 5797..5816 | `ef466b81…` | `set.iter().cloned()` |
| 1568 | 6787..6808 | `a491d9d8…` | `list.names().unwrap()` |
| 1897 | 7830..7851 | `a491d9d8…` | `list.names().unwrap()` |

Note the last two share a `content_hash` as well, so **`node_id` is the only
unique disambiguator**; `content_hash` narrows but does not always resolve.

## 3. Root cause

`pack_context_edit` in `crates/symbotree-daemon/src/platform.rs` resolves the
target with:

```rust
let hit = cache
    .node_by_hash(path, &target_hash)?
    .ok_or_else(|| /* no cached H_node matches … */)?;
```

`AstCache::node_by_hash` (`crates/symbotree-cache/src/lib.rs`) is
`nodes_by_hash(path, hash)?.into_iter().next()` — first row by `node_id ASC`.
The multi-match enumeration already exists and is already used by
`query_ast_node`; edit mode simply discards it.

Nothing else is wrong: byte offsets are correct byte offsets (a first read of
this looked like a 4-byte drift, which was an artifact of comparing byte
offsets against character offsets in a file containing em dashes), masking is
applied, and the whole-file / multi-file refusals work as designed.

## 4. Fix (proposed)

Keep one tool and keep the refusal-first style edit mode already uses.

1. Resolve with `nodes_by_hash` instead of `node_by_hash`.
2. Accept optional disambiguators on the existing tool schema: `node_id`
   (integer, already returned by `query_ast_node`) and optionally
   `content_hash`. Apply them as filters over the match set.
3. If the filtered set has more than one element, **refuse** with an explicit
   error naming the candidates (`node_id`, `kind`, `start_byte`, `end_byte`,
   `content_hash`) so the caller can re-issue with `node_id` — the same
   posture as the existing "refuses multi-file dumps" / "refuses whole-file
   dumps" errors.
4. On success, echo `node_id`, `content_hash`, and `hash_match_count` in the
   reply so a client can verify it received the span it asked for.
5. A hash that matches exactly one node keeps working unchanged (back-compat
   for existing callers and tests).

## 5. Delivery-path follow-through (CTXPACK-1802 surfaces)

- Agent rule R3 (`.cursor/rules/symbotree-pack-context.mdc`) and the prompt
  pack must instruct passing `node_id` from `query_ast_node` into the `edit`
  call, and must state that an ambiguity refusal is answered by narrowing, not
  retrying.
- The session accounting report is regenerated because the rules file changes
  the packed arm's system-prompt tokens. `session_reduction_ratio` must stay
  ≥ 0.40 with `context_loss=false`, and per-file STREAM-304 reduction ≥ 0.75.

## 6. Invariants (unchanged by this fix)

1. `pack_context` remains the one CTXPACK MCP tool — no second tool, no new
   server or gateway.
2. Comprehend mode, the dispatch-point response budget clamp, and the
   once-per-session static schema prefix are untouched.
3. STREAM-301..304 internals, tokenizer math, and CACHE hashing semantics are
   untouched — structural collisions are *correct* H_node behavior; this
   ticket fixes how edit mode handles them, not the hash.
4. Public Cloud Run `autonomy-edge` tool list stays byte-for-byte unchanged;
   `pack_context` stays off the edge; never `SYMBOTREE_ALLOW_TOOLS=all`.
5. No heal / promote / release surfaces, no SELFOPT surfaces, no Z3/BMC/decoder
   gate changes, no plaintext secrets.

## 7. Acceptance

- Ambiguous hash without a disambiguator is refused with candidate spans, never
  silently substituted.
- `hash` + `node_id` returns byte-exact bytes for exactly that node; the
  `allowlist.rs` repro above returns span 3892..3927.
- Unique-hash edit calls behave exactly as before.
- Fixture test over a file containing repeated structure covers: refusal,
  `node_id` disambiguation, byte-exactness, unchanged single-match path, and
  the unchanged whole-file / multi-file refusals.
- `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo test --workspace`, orchestrator `ruff` + `pytest` all pass.

## 8. Resolution (as shipped)

`platform::resolve_edit_target` now enumerates every node sharing the requested
H_node with `AstCache::nodes_by_hash`, applies the optional `node_id` /
`content_hash` filters from the same `pack_context` schema, and either resolves
exactly one node or refuses:

- ambiguous set → refusal naming up to `MAX_EDIT_CANDIDATES_REPORTED`
  candidates (`node_id`, `kind`, `start_byte`, `end_byte`, `content_hash`) and
  summarizing any remainder as a count, so the refusal itself stays small;
- empty set after filtering → error reporting the disambiguators that matched
  nothing plus the nodes that do share the hash (no fallback to a near miss);
- single match → the previous reply plus `node_id`, `content_hash`, and
  `hash_match_count`.

The `allowlist.rs` repro is now a test
(`edit_mode_returns_the_span_query_ast_node_located_for_the_report_repro`): the
bare hash is refused, and `hash` + `node_id` returns span 3892..3927 with the
text `AUTONOMY_EDGE_TOOLS.iter().copied()`. A second test drives a fixture with
repeated structure (identical statements that share both hashes) through
refusal, `node_id` and `content_hash` disambiguation, byte-exactness, the
unchanged single-match path, the whole-file / multi-file refusals, and masked
credential retention.

Delivery-path follow-through: rule R3 and prompt-pack prompts A/C now pass
`node_id` and state that an ambiguity refusal is answered by narrowing. The
session report was regenerated — session reduction 50.41% (from 51.22%, since
the rules file grew 973 → 1,106 tokens and the tool schema block 4,080 → 4,237)
with `context_loss=false` and per-file STREAM-304 reduction unchanged at 89.33%
aggregate / 86.90% worst file.
