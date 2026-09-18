# AGENT-3742 | PLAYBOOKS fingerprint sidecar

**Status:** implemented  
**Epic:** AGENT-3700 / research WORLD-4010 §3.12, §5 ticket AGENT-3742, §7 ECC `hooks.metadata.json`  
**Depends on:** AGENT-3703 `PLAYBOOKS` goldens, AGENT-3721 PromptIR goldens (append-only spirit)  
**mcp_tools_new:** 0

Not a new MCP tool. No 21st playbook (`|P|=20≤32` byte-stable). Not a `select_playbook` input. Not Ĵ. Not SGD. No new `pack_context` mode.

---

## 1. Intent

WORLD-4010 §3.12 / §7: ECC’s `hooks.json` + `hooks.metadata.json` fingerprint (matcher+command) so a reorder cannot silently swap IDs. Fluency analog (rebin, not a JS port): commit a sidecar of `{id, fingerprint}` for each playbook in `PLAYBOOKS`. Fingerprint the canonical `next_calls[0]` **matcher** (tool + mode / name-required), not goal-specific `path` / `hash` / `node_id`.

CI fails on drift the way ECC `validate-hooks.js --update-fingerprints` does. Updating fingerprints is an explicit regen (`symbotree-mission-compiler update-fingerprints` or `#[ignore]` test). `compile_mission` never writes the sidecar.

Optional second table (same sidecar): soak MCP `tools/list` descriptors `{name, fingerprint}` of `inputSchema.properties` keys. Public `AUTONOMY_EDGE_TOOLS` stays byte-stable (KERNEL-4203). Still no `god_nodes` / `query_graph`.

## 2. Algebra (reuse, do not invent)

In-tree `call_fingerprint` already strips `note`. 3742 canonicalizes first, then calls that function:

| Keep | Strip (goal fills / nested bodies) |
|------|-------------------------------------|
| tool | `path` / `paths` |
| `mode` | `hash` / `node_id` / `world_id` |
| `name` / `target_name` as **required-bool** | `from` / `to` / `focus` / `since` |
| `replacement_kind`, `dry_run`, `budget_tokens`, `k`, `policy`, `demo` | `note`, `media_patch`, `splice_ir` |

Job A `edit allowlist.rs::from_names` and `edit platform.rs::dispatch` share `query_ast_node:{"name":true}`. Continent `world_navigate` canonical first-call is `pack_context` `mode=land`. AGENT-3740 connect/trace still emits `query_ast_node` first; that specialization must not steal the sidecar (canonical `world_navigate` stays land).

Select stays \(O(|P|)\) argmin \(\hat J\). Fingerprints are not a playbook input.

## 3. Canonical emit

Walk `PLAYBOOKS` + `emit_calls_for` with empty path/name/`world_id`, empty goal text, `r1b_cheap_first=false`. Empty goal keeps `graph_path` off, so connect/trace cannot rewrite the `world_navigate` row. Documented defaults are the playbook match-arm unwraps in `emit_calls_for`.

CI also force-compiles each id (`force_playbook`) and checks `next_calls[0]` against the same sidecar.

## 4. Regen

```text
cargo run -p symbotree-daemon --bin symbotree-mission-compiler -- update-fingerprints --root .
cargo test -p symbotree-daemon fluency_3742_update_fingerprints -- --ignored --exact
```

Silent rewrite on the compile hot path is forbidden.

## 5. Non-goals

21st playbook. Persona playbooks. Feed fingerprints into select / Ĵ / Q. Port ECC `validate-hooks.js`. Host `/compact`. Reopen AGENT-3741 / 3740. AGENT-3743 observation JSONL. CACHE-4406 MinHash. New MCP `query_graph` / `god_nodes`. Widen public autonomy-edge. Maturity pin rewrite. SGD. L5 auto-merge main.

## 6. DoD

- [x] Committed `{id, fingerprint}` sidecar covers every `PLAYBOOKS` id (`|P|=20`)
- [x] Live `emit_calls_for` first-call matcher matches; id↔fingerprint swap fails the check
- [x] Path/name fills do not churn Job A
- [x] Connect/trace first call stays `query_ast_node`; canonical `world_navigate` stays land
- [x] Optional soak `mcp_tools` table; `AUTONOMY_EDGE_TOOLS` byte-stable; no `god_nodes`
- [x] Explicit `--update-fingerprints` / `#[ignore]` regen; no hot-path write
- [x] Catalog `|P|≤32`; `mcp_tools_new=0`; 3703 / 3717 / 3721 / 3722 / 3740 / 3741 goldens unchanged
