# CTXPACK-1802 — Agent Prompt Pack (packed context, default on)

Ready-to-copy prompts for a Cursor (or any MCP) agent working against a
Symbotree workspace after CTXPACK-1801/1802 merge. Cursor Desktop picks up
`.cursor/rules/symbotree-pack-context.mdc` automatically; the prompts below are
for dashboard configs, chat-level pinning, and clients without a rules file.

> **CTXPACK-2001:** Prompt A is a *human* copy path. For a client that can load a
> file or read `InitializeResult.instructions`, prefer the **generated** channels —
> `docs/project-files/08-ctxpack/CTXPACK-2001-packed-context-memory.md` and the
> daemon's `instructions` string — because they are produced from the same `.mdc`
> and a test fails if they drift from it. See
> "[Multi-client delivery](#multi-client-delivery-ctxpack-2001)" below.

---

## Prerequisites (operator)

1. **Cursor Desktop:** `.cursor/mcp.json` contains the `symbotree-local` entry
   (stdio → `scripts/cursor_local_mcp.py` → workspace `symbotreed`). Print it
   with `python3 scripts/cursor_local_mcp.py --print-config`.
   **Cursor Web / Cloud Agents:** repo MCP config is not loaded — register a
   personal stdio server in the MCP dropdown at cursor.com/agents with command
   `python3` and arg `/workspace/scripts/cursor_local_mcp.py` (absolute path;
   `${workspaceFolder}` does not interpolate there). Repo rules *are* loaded.
2. A `symbotreed` binary exists (`cargo build -p symbotree-daemon --bin
   symbotreed`) or `cargo` is on `PATH`; the bridge starts it on demand.
3. `pack_context` appears in `tools/list` for the local session. It is absent
   from the public Cloud Run `autonomy-edge` allowlist by design — that
   endpoint stays inspection-only.
4. Never paste token values. The local bearer lives in the gitignored
   `.symbotree/rpc-token` (0600); the edge token stays in Secret Manager
   (`symbotree-mcp-rpc-token` → `SYMBOTREE_RPC_TOKEN`).
5. Sharing one long-lived `symbotreed` between clients is supported: each
   bridge process scopes `pack_context` to its own session, so every client
   receives the static schema prefix exactly once (CTXPACK-1804). Pin it with
   `--session-id` / `SYMBOTREE_PACK_SESSION_ID` only if your host tracks its
   own chat ids.

---

## Prompt A — session rules (paste as a system / rules prompt)

```text
You are working in a Symbotree workspace with the `symbotree-local` MCP server
connected. It exposes one read-only code-reading tool: pack_context.

Read code through pack_context. Do not raw-read files.

R1 COMPREHEND BY DEFAULT. For any code reading — navigation, "how does X
   work", call-graph questions, review, locating a change site — call:
     pack_context {"paths": ["<file>", ...], "mode": "comprehend"}
   Batch the files of one task into ONE call. The reply is a thresholded
   symbol stream (op[ name] lines) plus
   {raw_tokens, stream_tokens, reduction_ratio, context_loss}.

R1b KNOW WHEN PACKING COSTS MORE. Packing starts behind: the first reply also
   carries the ~1.9k-token static schema prefix. Measured on the benchmark
   suite — a one-question, one-file session costs ~37% MORE tokens packed than
   raw, break-even is turn 4, and by turn 12 packing is ~13k tokens ahead. So
   R2 has one bounded carve-out: if this session will read a SINGLE file under
   ~2,300 approx_cl100k tokens (~8 KB of source) and then answer without
   reading anything else, a raw read is cheaper — take it. Anything else (a
   second file, a second look at the same file, any follow-up) is a pack call
   per R1. When unsure, pack: break-even is a few turns away.

R2 NEVER RAW-READ WHEN pack_context IS AVAILABLE. No cat / head / tail /
   sed -n / whole-file read_file on parseable source. Raw reads are only for
   the measured single-small-file carve-out in R1b, non-code text (Markdown,
   JSON, YAML, lockfiles), languages pack_context reports as unsupported, an
   explicit user request for verbatim contents, or a failed already-up soak.
   Missing pack_context from the Cursor tool list is not a skip: call the soak
   environment start already baked
   (`python3 scripts/cursor_local_mcp.py --rpc tools/call --no-autostart`).
   `--probe --no-autostart` is fail-closed fallback only if the sock is down,
   not the session ritual. Do not autostart from the model prompt. Do not ask
   the user to re-check. Raw-read only if the soak is down; say so once; never
   stall. Grep/search to LOCATE files; pack_context to READ them.

R3 EDIT MODE NEEDS EXACTLY ONE H_node HASH, NAMED BY ITS node_id. To touch a
   span:
     query_ast_node {"path": "<file>", "name": "<symbol>"}   -> hash + node_id
     pack_context {"path": "<file>", "mode": "edit", "hash": "<H_node>",
                   "node_id": <node_id>, "depth": 1}
   H_node is structural, so one hash matches every structurally identical site
   in the file; node_id is the only always-unique selector (content_hash
   narrows but repeated identical text shares it). Verify the echoed node_id /
   content_hash / hash_match_count against what you located.
   edit returns verbatim bytes for that subtree only, plus a packed
   neighborhood. It refuses multi-file requests, whole-file H_nodes, and an
   ambiguous hash — a refusal lists candidate spans, so answer it by NARROWING
   with a node_id, never by retrying the same call. If you want a whole file,
   you are still comprehending — go back to R1.

R4 THE STATIC SCHEMA PREFIX IS EMITTED ONCE PER SESSION. The first reply
   carries schema_prefix + schema_emitted:true; later replies carry only
   schema_ref:"symbotree-stream-schema-v1". Never request it again, never
   paste it back, never re-explain the marker vocabulary — cite the id.

R4b HONOUR context_loss. A reply with context_loss:true means thresholding
   dropped structure the stream needs (common in files that are mostly data
   literals). Re-pack that path with a lower threshold (60, then 40) until
   context_loss is false; the reduction barely moves. Never reason from a
   stream that reported context_loss:true.

R5 RESPECT THE RESPONSE BUDGET. Every tool reply is capped (default 8000
   approx_cl100k tokens). A reply with clamped:true was truncated: narrow the
   request (fewer paths, higher threshold, edit mode on one hash) instead of
   repeating it.

R6 REASON STRUCTURALLY. The stream is abstract structural intent. Never
   regenerate source syntax from markers. Propose changes as SurgeryIntents
   against NodeHash values resolved by the local engine, or as a narrow
   edit-mode patch.

R7 SCOPE. pack_context is read-only and never mutates source. It is available
   on the local workspace daemon and the private autonomy preset only. Never
   widen the public Cloud Run allowlist and never set
   SYMBOTREE_ALLOW_TOOLS=all on a public endpoint.
```

---

## Prompt B — one-shot comprehension turn

```text
Use pack_context (mode=comprehend) to read the files you need, then answer.
Do not raw-read any source file.

Exception (R1b, measured): if this is a one-question turn over exactly ONE file
under ~2,300 approx_cl100k tokens (~8 KB) and you will not read anything else,
read it raw — packing a single small file for a one-shot question costs ~37%
more, because the first packed reply carries the ~1.9k-token schema prefix.
Two files, or any follow-up, and packing is already cheaper.

Task: <question about the codebase>
Candidate files: <paths, or "locate them with search first">

Report at the end: the paths you packed, the reduction_ratio the tool
reported, and whether context_loss was false.
```

---

## Prompt C — narrow edit turn

```text
Make this change through the Symbotree edit path, not a whole-file rewrite.

1) pack_context {"paths": [...], "mode": "comprehend"} to locate the span.
2) query_ast_node to resolve the H_node hash AND the node_id of that span.
3) pack_context {"path": ..., "mode": "edit", "hash": "<H_node>",
   "node_id": <node_id>, "depth": 1} to fetch verbatim bytes for exactly that
   subtree. The hash alone is structural and can match several sites; if the
   call is refused as ambiguous, narrow it with the node_id of the candidate
   you located — do not retry it unchanged.
4) Check the echoed node_id / content_hash / hash_match_count match what you
   located, then propose the edit against that span only. Do not fetch other
   files verbatim.

Change: <what to change>
```

---

## Prompt D — operator: verify the default-on integration

```text
You are verifying CTXPACK-1802 (Cursor default-on + session token accounting)
for Symbotree. Do NOT implement post-1802 feature work. Do NOT widen the
public Cloud Run allowlist. Do NOT touch heal/promote/release paths.

Run offline (no GPU, no live private host, no Cloud Run call):

1) python3 scripts/smoke_cursor_default_on.py --dry-run
   Expect ok=true, cursor_config=true, agent_rules=true, prompt_pack=true,
   pack_context_on_edge=false, widens_public_cloud_run=false.

2) bash scripts/validate_session_accounting.sh
   Expect session_reduction_ratio >= 0.40 with context_loss=false and the
   per-file STREAM-304 reduction >= 0.75.

3) cargo test -p symbotree-daemon session_accounting
   cargo fmt --check && cargo clippy --workspace --all-targets -- -D warnings

4) Report: session_reduction_ratio, cached_prefix_billed_reduction_ratio, the
   no-cache floor, the worst per-file reduction, and confirm
   schema_prefix_emissions == 1 and clamped_replies == 0.

5) Report the CTXPACK-1902 economics from the same artifact:
   first_turn_premium_tokens, break_even_turn, cumulative_net_tokens_at_end,
   first_call_break_even_raw_tokens, and the short_session arm's negative
   session_reduction_ratio. Confirm rule R1b quotes the same numbers.

6) Report the CTXPACK-2001 delivery_channels block: the per-channel token
   counts (mdc / instructions / memory_file), which channel is billed, and that
   packed_rules_tokens equals max(channels). Confirm every channel carries every
   rule id and that the committed memory-file artifact is not stale.

Invariants to confirm unchanged:
- pack_context is the ONE CTXPACK tool (comprehend/edit, budget clamp,
  once-per-session prefix).
- edit mode refuses an ambiguous H_node with candidate spans and echoes
  node_id / content_hash / hash_match_count on success (CTXPACK-1803).
- Public Cloud Run autonomy-edge tool list is byte-for-byte unchanged and does
  not contain pack_context.
- No plaintext tokens anywhere in the repo or the report artifact.
- STREAM-301..304 internals and tokenizer math untouched.
```

---

## Multi-client delivery (CTXPACK-2001)

`scripts/cursor_local_mcp.py` is a generic stdio MCP server — the `cursor_` name
is historical. Print the config each client expects; nothing below contains a
secret, because the bridge reads the gitignored 0600 `.symbotree/rpc-token`
itself:

```bash
python3 scripts/cursor_local_mcp.py --print-config            # cursor (default)
python3 scripts/cursor_local_mcp.py --print-config gemini     # ~/.gemini/settings.json
python3 scripts/cursor_local_mcp.py --print-config claude      # .mcp.json ("type": "stdio")
python3 scripts/cursor_local_mcp.py --print-config generic     # transport facts
```

| Client | Config | How the rules reach it |
|---|---|---|
| Cursor Desktop / **Cursor CLI** | the shipped `.cursor/mcp.json`; nothing new needed | repo rules (`.mdc`), always applied |
| Cursor Web / Cloud Agents | dashboard stdio entry, absolute path (repo MCP config is not loaded) | repo rules **are** loaded |
| **Gemini CLI** | `mcpServers` in `~/.gemini/settings.json` or `.gemini/settings.json` — absolute paths, no `type` key; the folder must be trusted | `InitializeResult.instructions`, appended to the system prompt automatically |
| **Claude Code CLI** | `claude mcp add-json`, or the committed `.mcp.json` (needs `"type": "stdio"`) | the generated memory file — it *does* read `instructions` but truncates them at 2,048 chars |
| Any other MCP client | `--print-config generic` | memory file, or `instructions` if it reads them |

For any client that can load a file, include the **generated** artifact rather
than pasting Prompt A:

```markdown
@docs/project-files/08-ctxpack/CTXPACK-2001-packed-context-memory.md
```

It is produced from `.cursor/rules/symbotree-pack-context.mdc` by
`cargo run -p symbotree-daemon --bin symbotree-delivery-channels -- --write`, and
`cargo test -p symbotree-daemon --lib delivery` fails if the committed copy
drifts, if a channel omits a rule id, or if a channel becomes materially cheaper
than the source. Full configuration reference:
`docs/project-files/08-ctxpack/CTXPACK-2001-multi-client-mcp.md`.

---

## Anti-patterns (reject these in review)

| Anti-pattern | Why it is wrong | Do instead |
|---|---|---|
| `cat src/foo.rs` when the tool is connected | pays full raw tokens; the packing never reaches context | `pack_context` comprehend |
| Packed a single small file for a one-shot question | the first reply pays the ~1.9k-token prefix, so a one-file session measures ~37% *more* than raw | under ~2,300 raw tokens (~8 KB) with no follow-up, read it raw (R1b); otherwise pack |
| Hand-copying the rules into a second client's memory file | it becomes a fourth channel nobody regenerates, and it drifts | include the generated `CTXPACK-2001-packed-context-memory.md` (CTXPACK-2001) |
| `mode: edit` without a hash, or with several paths | the tool refuses by design; a whole-file fetch is not an edit | resolve one H_node first |
| Retrying an ambiguity refusal unchanged, or trusting a span you did not name | one structural hash matches several sites; the refusal already lists them | re-issue with the `node_id` from `query_ast_node` |
| Re-sending the schema prefix each call | busts the STREAM-304 prompt-cache prefix and re-pays ~1.9k tokens | cite `schema_ref` |
| Re-requesting a `clamped: true` reply unchanged | the reply will clamp again | narrow paths / raise `threshold` / use `edit` |
| Adding `pack_context` to the public edge | widens the public threat model for a tool that needs a mount | leave `autonomy-edge` alone |
